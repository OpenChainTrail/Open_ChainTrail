//! A transaction confirmed by the history lists instead of on its own, and the quick check of
//! the facts an answer rests on (ADR-0093), on scripted sources (no network): the lists save the
//! requests, never a check: a wrong fact is still found.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use async_trait::async_trait;
use ct_core::{AccountSummary, Address, Amount, Asset, Chain, HistoryPage, Transfer, TransferKind};
use ct_providers::{ProviderError, Result};
use ct_trace::account::testing::AccountRecording;
use ct_verify::account::{
    Activity, AnswerFacts, FactSource, HistoryFacts, Listed, Move, Sees, Span, TxFacts,
    verify_account_recording, verify_account_recording_with,
};
use ct_verify::{CheckScope, Progress, Severity, Verification};

const A: &str = "0x00000000000000000000000000000000000000a1";
const B: &str = "0x00000000000000000000000000000000000000b2";
const C: &str = "0x00000000000000000000000000000000000000c3";
const TOKEN: &str = "0x00000000000000000000000000000000000000ee";

fn addr(s: &str) -> Address {
    Address::parse(Chain::Ethereum, s).unwrap()
}

fn h(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(32))
}

/// The time of block `b` on the scripted chain.
fn time_of(b: u64) -> u64 {
    1_700_000_000 + 3 * b
}

fn transfer(n: u8, from: &str, to: &str, amount: u128, block: u64) -> Transfer {
    Transfer {
        tx_hash: h(n),
        index: n as u32,
        block_height: block,
        tx_index: 0,
        time: time_of(block),
        from: addr(from),
        to: addr(to),
        asset: Asset {
            chain: Chain::Ethereum,
            symbol: "TOK".into(),
            decimals: 6,
            contract: Some(addr(TOKEN)),
        },
        amount: Amount {
            raw: amount,
            decimals: 6,
        },
        kind: TransferKind::Token,
    }
}

fn moved(t: &Transfer) -> Move {
    Move {
        kind: t.kind,
        from: t.from.to_string(),
        to: t.to.to_string(),
        token: t.asset.contract.as_ref().map(|c| c.to_string()),
        amount: t.amount.raw,
    }
}

fn summary(a: &str, tx_count: u64) -> AccountSummary {
    AccountSummary {
        address: addr(a),
        is_contract: false,
        contract_name: None,
        contract_name_source: None,
        code_hash: None,
        tx_count,
        token_transfer_count: 2,
        tx_count_at_least: false,
        token_transfer_count_at_least: false,
        balance: 0,
        first_seen: None,
        last_seen: None,
    }
}

/// The chain: B pays A 500 in block 100, A pays C 300 in block 110.
fn chain() -> Vec<Transfer> {
    vec![transfer(1, B, A, 500, 100), transfer(2, A, C, 300, 110)]
}

/// The trace read A's history of TOK whole, as `rows` (from "reader", complete to block 200 when
/// read), and A's and C's address facts.
fn recording(rows: Vec<Transfer>) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Ethereum),
        tip_height: Some(200),
        history_source: Some("reader".into()),
        tx_source: Some("reader".into()),
        ..Default::default()
    };
    rec.history.insert(
        format!("{A}|{TOKEN}|"),
        HistoryPage {
            unaddressed: Vec::new(),
            transfers: rows,
            fees: Vec::new(),
            next: None,
            unlisted: Vec::new(),
            complete_to: Some(200),
        },
    );
    rec.accounts.insert(A.into(), summary(A, 12));
    rec.accounts.insert(C.into(), summary(C, 2));
    rec
}

/// A second source: lists A's history (with times) and answers transactions as `chain` has
/// them; counts every request for a transaction.
struct Lister {
    /// Lists asked for so far, of which the first `refused` were refused for the moment.
    list_requests: AtomicUsize,
    refused: usize,
    chain: Vec<Transfer>,
    /// `false`: listing fails.
    lists: bool,
    tx_requests: AtomicUsize,
    /// Counts movements (at most this many of each kind), one step at a time.
    activity: u64,
    count_requests: AtomicUsize,
}

impl Lister {
    fn new(chain: Vec<Transfer>) -> Self {
        Lister {
            list_requests: AtomicUsize::new(0),
            refused: 0,
            chain,
            lists: true,
            tx_requests: AtomicUsize::new(0),
            activity: 12,
            count_requests: AtomicUsize::new(0),
        }
    }
}

fn facts_of(chain: &[Transfer], hash: &str, time: impl Fn(u64) -> u64) -> Option<TxFacts> {
    let t = chain.iter().find(|t| t.tx_hash == hash)?;
    Some(TxFacts {
        unaddressed: None,
        block_height: t.block_height,
        time: Some(time(t.block_height)),
        tx_index: None,
        success: true,
        from: Some(t.from.to_string()),
        fee: None,
        moves: chain
            .iter()
            .filter(|x| x.tx_hash == hash)
            .map(moved)
            .collect(),
        sees: Sees {
            native: true,
            internal: false,
            token: true,
        },
        deposits: None,
        delivered: Vec::new(),
    })
}

#[async_trait]
impl FactSource for Lister {
    fn name(&self) -> &str {
        "lister"
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    async fn tx(&self, hash: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
        self.tx_requests.fetch_add(1, Ordering::Relaxed);
        Ok(facts_of(&self.chain, hash, |b| {
            self.chain
                .iter()
                .find(|t| t.block_height == b)
                .map_or(time_of(b), |t| t.time)
        }))
    }
    async fn is_contract(&self, _: &str) -> Result<bool> {
        Ok(false)
    }
    async fn history(
        &self,
        address: &str,
        token: Option<&str>,
        span: Span,
    ) -> Result<HistoryFacts> {
        if self.list_requests.fetch_add(1, Ordering::Relaxed) < self.refused {
            return Err(ProviderError::RateLimited("lister".into()));
        }
        if !self.lists {
            return Err(ProviderError::Unavailable {
                source_name: "lister".into(),
                detail: "down".into(),
            });
        }
        assert_eq!((address, token), (A, Some(TOKEN)));
        Ok(HistoryFacts {
            unaddressed: Vec::new(),
            moves: self
                .chain
                .iter()
                .filter(|t| (span.from_block..=span.to_block).contains(&t.block_height))
                .filter(|t| t.from.as_str() == A || t.to.as_str() == A)
                .map(|t| Listed {
                    tx_hash: t.tx_hash.clone(),
                    block: t.block_height,
                    time: Some(t.time),
                    m: moved(t),
                })
                .collect(),
            fees: Vec::new(),
            sees: Sees {
                native: false,
                internal: false,
                token: true,
            },
            sees_fees: false,
        })
    }
    async fn activity_at_least(&self, _: &str, _: Activity, n: u64, _: u64) -> Result<bool> {
        self.count_requests.fetch_add(1, Ordering::Relaxed);
        Ok(self.activity >= n)
    }
}

/// A node: dates blocks from its headers (`time`), and answers transactions as the chain has
/// them, with its own block times.
struct Node {
    chain: Vec<Transfer>,
    time: fn(u64) -> u64,
    dates: bool,
    tx_requests: AtomicUsize,
}

impl Node {
    fn new(chain: Vec<Transfer>) -> Self {
        Node {
            chain,
            time: time_of,
            dates: true,
            tx_requests: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl FactSource for Node {
    fn name(&self) -> &str {
        "node"
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    async fn tx(&self, hash: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
        self.tx_requests.fetch_add(1, Ordering::Relaxed);
        Ok(facts_of(&self.chain, hash, self.time))
    }
    async fn is_contract(&self, _: &str) -> Result<bool> {
        Ok(false)
    }
    async fn block_times(&self, blocks: &BTreeSet<u64>) -> Result<BTreeMap<u64, u64>> {
        if !self.dates {
            return Err(ProviderError::Unsupported("node: block times".into()));
        }
        Ok(blocks.iter().map(|b| (*b, (self.time)(*b))).collect())
    }
}

async fn verify(rec: &AccountRecording, lister: &Lister, node: &Node) -> Verification {
    let sources: [&dyn FactSource; 2] = [node, lister];
    verify_account_recording(rec, &sources, 0, &mut |_| {}).await
}

#[tokio::test]
async fn rows_a_list_holds_and_a_node_dates_need_no_request_of_their_own() {
    let (lister, node) = (Lister::new(chain()), Node::new(chain()));
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!(v.transactions.checked, 2);
    assert_eq!(v.transactions.agreed, 2);
    assert_eq!(v.histories.agreed, 1);
    // Confirmed by the list and the node's block times: no transaction asked for.
    assert_eq!(lister.tx_requests.load(Ordering::Relaxed), 0);
    assert_eq!(node.tx_requests.load(Ordering::Relaxed), 0);
    assert!(
        v.notes
            .iter()
            .any(|n| n.starts_with("2 transactions the trace read only in address histories were confirmed by the lists lister gives")
                && n.contains("dated by node")),
        "{:?}",
        v.notes
    );
}

#[tokio::test]
async fn a_wrong_amount_is_not_confirmed_by_the_list_and_is_still_wrong() {
    // The trace read 400 where the chain moved 500: the list does not hold that row, so the
    // transaction is checked on its own, and it is wrong.
    let mut rows = chain();
    rows[0].amount.raw = 400;
    let (lister, node) = (Lister::new(chain()), Node::new(chain()));
    let v = verify(&recording(rows), &lister, &node).await;
    assert!(!v.passed());
    assert_eq!(v.transactions.mismatched, 1, "{:#?}", v.findings);
    assert_eq!(v.transactions.agreed, 1, "{:#?}", v.findings);
    assert!(
        v.findings
            .iter()
            .any(|f| f.severity == Severity::Mismatch && f.subject == h(1))
    );
    // Only that one was asked for, of each source (and once more of the node, which confirms the
    // row the history lacks: the list's 500).
    assert_eq!(
        (
            lister.tx_requests.load(Ordering::Relaxed),
            node.tx_requests.load(Ordering::Relaxed)
        ),
        (1, 2),
        "{:#?}",
        v.findings
    );
}

#[tokio::test]
async fn a_wrong_block_or_time_is_not_confirmed_by_the_list_and_is_still_wrong() {
    let mut rows = chain();
    rows[1].block_height = 111;
    let v = verify(&recording(rows), &Lister::new(chain()), &Node::new(chain())).await;
    assert_eq!(v.transactions.mismatched, 1, "{:#?}", v.findings);
    let mut rows = chain();
    rows[1].time += 1;
    let v = verify(&recording(rows), &Lister::new(chain()), &Node::new(chain())).await;
    assert_eq!(v.transactions.mismatched, 1, "{:#?}", v.findings);
}

#[tokio::test]
async fn a_list_whose_block_the_node_dates_otherwise_confirms_nothing() {
    // The list (and the trace's data, taken from it) put the second payment in block 110 at a
    // time the node's block 110 does not have: the block is not the list's to confirm.
    fn other(b: u64) -> u64 {
        if b == 110 { time_of(b) + 9 } else { time_of(b) }
    }
    let lister = Lister::new(chain());
    let mut node = Node::new(chain());
    node.time = other;
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(!v.passed(), "{:#?}", v.findings);
    assert_eq!(v.transactions.agreed, 1, "{:#?}", v.findings);
    // Checked on its own: the node says another time, the list's source agrees: not verified.
    assert_eq!(v.transactions.unverified, 1, "{:#?}", v.findings);
    assert_eq!(node.tx_requests.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn without_a_node_that_dates_blocks_each_transaction_is_checked_on_its_own() {
    let lister = Lister::new(chain());
    let mut node = Node::new(chain());
    node.dates = false;
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!(v.transactions.agreed, 2);
    assert_eq!(lister.tx_requests.load(Ordering::Relaxed), 2);
    assert!(v.notes.is_empty(), "{:?}", v.notes);
}

#[tokio::test(start_paused = true)]
async fn a_history_no_source_could_list_leaves_every_transaction_to_its_own_check() {
    let mut lister = Lister::new(chain());
    lister.lists = false;
    let node = Node::new(chain());
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(!v.passed());
    assert_eq!(v.transactions.agreed, 2, "{:#?}", v.findings);
    assert_eq!(lister.tx_requests.load(Ordering::Relaxed), 2);
}

#[tokio::test(start_paused = true)]
async fn a_list_refused_for_the_moment_is_asked_once_more() {
    // At the end of the check, where its transactions do not wait for it (Ethereum).
    let mut lister = Lister::new(chain());
    lister.refused = 1;
    let node = Node::new(chain());
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!((v.histories.checked, v.histories.agreed), (1, 1));
    assert_eq!(v.transactions.checked, 2);
    assert_eq!(lister.list_requests.load(Ordering::Relaxed), 2);
    // Refused every time: twice asked, not verified, said once.
    let mut lister = Lister::new(chain());
    lister.refused = usize::MAX;
    let v = verify(&recording(chain()), &lister, &node).await;
    assert!(!v.passed());
    assert_eq!((v.histories.checked, v.histories.unverified), (1, 1));
    assert_eq!(v.findings.len(), 1, "{:#?}", v.findings);
    assert_eq!(lister.list_requests.load(Ordering::Relaxed), 2);
}

#[tokio::test(start_paused = true)]
async fn a_tron_list_refused_is_asked_again_before_the_transactions_it_confirms() {
    let mut lister = Lister::new(chain());
    lister.refused = 1;
    let node = Node::new(chain());
    let mut rec = recording(chain());
    rec.chain = Some(Chain::Tron);
    let v = verify(&rec, &lister, &node).await;
    assert_eq!(lister.list_requests.load(Ordering::Relaxed), 2);
    // The list came the second time, so no transaction was asked for on its own.
    assert_eq!(lister.tx_requests.load(Ordering::Relaxed), 0);
    assert_eq!((v.transactions.agreed, v.histories.agreed), (2, 1));
    // Refused both times: no third.
    let mut lister = Lister::new(chain());
    lister.refused = usize::MAX;
    let v = verify(&rec, &lister, &node).await;
    assert_eq!(lister.list_requests.load(Ordering::Relaxed), 2);
    assert_eq!(v.histories.unverified, 1);
}

#[tokio::test]
async fn the_quick_check_checks_the_answers_facts_and_never_passes_as_a_full_check() {
    let (lister, node) = (Lister::new(chain()), Node::new(chain()));
    let sources: [&dyn FactSource; 2] = [&node, &lister];
    let answer = AnswerFacts {
        txs: [h(2)].into(),
        addresses: [C.to_string()].into(),
        ..Default::default()
    };
    let never = AtomicBool::new(false);
    let v = verify_account_recording_with(
        &recording(chain()),
        &sources,
        0,
        &mut |_| {},
        &never,
        Some(&answer),
    )
    .await;
    assert_eq!(v.scope, CheckScope::Answer);
    assert!(v.answer_passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert!(!v.passed());
    // The answer's transaction and address only; no history listed.
    assert_eq!(v.transactions.checked, 1);
    assert_eq!(v.addresses.checked, 1);
    assert_eq!(v.histories.checked, 0);
    assert_eq!(lister.tx_requests.load(Ordering::Relaxed), 1);
    // Saved and read again, it is still a quick check; a full check's record says nothing.
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains(r#""scope":"answer""#), "{json}");
    let back: Verification = serde_json::from_str(&json).unwrap();
    assert!(!back.passed() && back.answer_passed());
    let full = verify(&recording(chain()), &lister, &node).await;
    assert!(!serde_json::to_string(&full).unwrap().contains("scope"));

    // The payment alone, at once: its transaction and the address paid, said as only that.
    let paid = AnswerFacts {
        payment_txs: [h(1)].into(),
        paid: [C.to_string()].into(),
        ..answer.clone()
    };
    let v = verify_account_recording_with(
        &recording(chain()),
        &sources,
        0,
        &mut |_| {},
        &never,
        Some(&paid.payment()),
    )
    .await;
    assert_eq!(v.scope, CheckScope::Payment);
    assert_eq!((v.transactions.checked, v.addresses.checked), (1, 1));
    assert!(
        v.answer_passed() && !v.passed(),
        "{:#?} {:?}",
        v.findings,
        v.gaps
    );

    // A wrong fact behind the answer is found.
    let mut rows = chain();
    rows[1].amount.raw = 299;
    let v = verify_account_recording_with(
        &recording(rows),
        &sources,
        0,
        &mut |_| {},
        &never,
        Some(&answer),
    )
    .await;
    assert_eq!(v.transactions.mismatched, 1, "{:#?}", v.findings);
    assert!(!v.answer_passed() && !v.passed());

    // A transaction of the answer the facts do not hold is a gap, never a pass.
    let answer = AnswerFacts {
        txs: [h(2), h(9)].into(),
        addresses: BTreeSet::new(),
        ..Default::default()
    };
    let v = verify_account_recording_with(
        &recording(chain()),
        &sources,
        0,
        &mut |_| {},
        &never,
        Some(&answer),
    )
    .await;
    assert!(!v.answer_passed());
    assert!(v.gaps.iter().any(|g| g.contains(&h(9))), "{:?}", v.gaps);
}

#[tokio::test]
async fn a_long_count_reports_its_progress_and_the_work_left_only_shrinks() {
    // A busy address: 12,000 movements, counted to 10,000 a thousand at a time.
    let mut lister = Lister::new(chain());
    lister.activity = 12_000;
    let node = Node::new(chain());
    let mut rec = recording(chain());
    rec.accounts.insert(A.into(), summary(A, 12_000));
    rec.accounts.remove(C);
    let seen: Mutex<Vec<Progress>> = Mutex::new(Vec::new());
    let sources: [&dyn FactSource; 2] = [&node, &lister];
    let v =
        verify_account_recording(&rec, &sources, 0, &mut |p| seen.lock().unwrap().push(p)).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    let seen = seen.into_inner().unwrap();
    let counting = seen
        .iter()
        .filter(|p| p.step == ct_trace::CheckStep::Addresses)
        .count();
    // A report at each step of A's count (2,000 to 10,000 of each kind), besides one before and
    // after each address.
    assert!(counting >= 2 + 8 + 2, "{counting}: {seen:#?}");
    // The same answers as counting at once: the band (High) agreed.
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    for w in seen.windows(2) {
        assert!(w[1].work_done >= w[0].work_done, "{w:?}");
        assert!(w[1].work_total >= w[1].work_done, "{w:?}");
    }
    let last = seen.last().unwrap();
    assert_eq!(last.work_done, last.work_total, "{last:?}");
}
