//! Each comparison "Verify facts" makes for one Ethereum or Tron transaction, changed alone on
//! a scripted source (no network). A sweep of planted bugs found thirteen of these
//! comparisons removable, or loosened, with every other test passing: each is pinned here, in
//! the direction that would hide a wrong fact and in the one that would raise a false one.

use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, Amount, Asset, BlockRef, Chain, FeePayment, HistoryPage,
    Transfer, TransferKind, UnaddressedNative,
};
use ct_providers::Result;
use ct_trace::account::testing::AccountRecording;
use ct_verify::account::{
    FactSource, Move, Sees, TxFacts, UnaddressedFact, verify_account_recording,
};
use ct_verify::{Severity, Verification};

const A: &str = "0x00000000000000000000000000000000000000a1";
const B: &str = "0x00000000000000000000000000000000000000b2";
const C: &str = "0x00000000000000000000000000000000000000c3";
const TOKEN: &str = "0x00000000000000000000000000000000000000ee";
const OTHER_TOKEN: &str = "0x00000000000000000000000000000000000000ef";
const BLOCK: u64 = 100;
const TIME: u64 = 1_700_000_100;
const FEE: u128 = 21_000;

fn addr(s: &str) -> Address {
    Address::parse(Chain::Ethereum, s).unwrap()
}

fn hash() -> String {
    format!("0x{}", "11".repeat(32))
}

fn transfer(
    kind: TransferKind,
    from: &str,
    to: &str,
    token: Option<&str>,
    amount: u128,
) -> Transfer {
    Transfer {
        tx_hash: hash(),
        index: 0,
        block_height: BLOCK,
        tx_index: 3,
        time: TIME,
        from: addr(from),
        to: addr(to),
        asset: Asset {
            chain: Chain::Ethereum,
            symbol: if token.is_some() { "TOK" } else { "ETH" }.into(),
            decimals: if token.is_some() { 6 } else { 18 },
            contract: token.map(addr),
        },
        amount: Amount {
            raw: amount,
            decimals: if token.is_some() { 6 } else { 18 },
        },
        kind,
    }
}

fn native(from: &str, to: &str, amount: u128) -> Transfer {
    transfer(TransferKind::Native, from, to, None, amount)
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

fn fee(payer: &str, amount: u128) -> FeePayment {
    FeePayment {
        tx_hash: hash(),
        block_height: BLOCK,
        tx_index: 3,
        time: TIME,
        payer: addr(payer),
        amount,
    }
}

/// A sends B 500 wei in one transaction (fee 21,000, position 3 in block 100); the trace read
/// it whole, and A's native history from its start to its end, which holds it and its fee.
fn recording(transfers: Vec<Transfer>) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Ethereum),
        tip_height: Some(200),
        tx_source: Some("eth-mainnet.g.alchemy.com".into()),
        ..Default::default()
    };
    rec.txs.insert(
        hash(),
        AccountTx {
            chain: Chain::Ethereum,
            hash: hash(),
            block: Some(BlockRef {
                height: BLOCK,
                hash: String::new(),
                time: TIME,
            }),
            tx_index: 3,
            from: addr(A),
            to: Some(addr(B)),
            success: true,
            fee: FEE,
            method: None,
            transfers: transfers.clone(),
            bridge_deposits: None,
            internal_unlisted: false,
        },
    );
    rec.history.insert(
        format!("{A}||"),
        HistoryPage {
            transfers: transfers
                .into_iter()
                .filter(|t| t.asset.contract.is_none())
                .collect(),
            fees: vec![fee(A, FEE)],
            next: None,
            unlisted: Vec::new(),
            unaddressed: Vec::new(),
            complete_to: None,
        },
    );
    rec
}

/// The same transaction as the checking source reads it.
fn facts(moves: &[Transfer]) -> TxFacts {
    TxFacts {
        block_height: BLOCK,
        time: Some(TIME),
        tx_index: Some(3),
        success: true,
        from: Some(A.into()),
        fee: Some(FEE),
        moves: moves.iter().map(moved).collect(),
        sees: Sees {
            native: true,
            internal: true,
            token: true,
        },
        delivered: Vec::new(),
        deposits: None,
        unaddressed: None,
    }
}

/// A source that answers this one transaction as given, and nothing else.
struct Given(TxFacts, bool);

#[async_trait]
impl FactSource for Given {
    fn name(&self) -> &str {
        "given"
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    async fn tx(&self, h: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
        Ok((h == hash()).then(|| self.0.clone()))
    }
    async fn is_contract(&self, _: &str) -> Result<bool> {
        Ok(self.1)
    }
}

async fn verify(rec: &AccountRecording, f: TxFacts) -> Verification {
    let s = Given(f, false);
    let sources: [&dyn FactSource; 1] = [&s];
    verify_account_recording(rec, &sources, 0, &mut |_| {}).await
}

/// The transaction's mismatch, if the check found one.
fn wrong(v: &Verification) -> Option<String> {
    v.findings
        .iter()
        .find(|f| f.severity == Severity::Mismatch && f.subject == hash())
        .map(|f| f.detail.clone())
}

fn agreed(v: &Verification) -> bool {
    v.transactions.agreed == 1 && wrong(v).is_none()
}

#[tokio::test]
async fn the_transaction_as_the_source_reads_it_agrees() {
    let paid = vec![native(A, B, 500)];
    let v = verify(&recording(paid.clone()), facts(&paid)).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

/// A change to the source's reading, and the words each finding must hold.
type Change = (fn(&mut TxFacts), Vec<String>);

#[tokio::test]
async fn a_changed_time_position_sender_or_fee_is_wrong() {
    let paid = vec![native(A, B, 500)];
    let rec = recording(paid.clone());
    let cases: [Change; 5] = [
        (
            |f| f.time = Some(TIME + 1),
            vec![format!("time {TIME} (source: {})", TIME + 1)],
        ),
        (
            |f| f.tx_index = Some(4),
            vec!["position 3 in its block (source: 4)".into()],
        ),
        // The sender is the fee's payer: both the transaction and its fee record are wrong.
        (
            |f| f.from = Some(C.into()),
            vec![
                format!("sent by {A} (source: {C})"),
                format!("fee paid by {A} (source: sent by {C})"),
            ],
        ),
        // Higher or lower: the transaction's fee and the history's record of it.
        (
            |f| f.fee = Some(FEE + 1),
            vec![
                format!("fee {FEE} (source: {})", FEE + 1),
                format!("fee {FEE} in the sender's history (source: {})", FEE + 1),
            ],
        ),
        (
            |f| f.fee = Some(FEE - 1),
            vec![
                format!("fee {FEE} (source: {})", FEE - 1),
                format!("fee {FEE} in the sender's history (source: {})", FEE - 1),
            ],
        ),
    ];
    for (change, expected) in cases {
        let mut f = facts(&paid);
        change(&mut f);
        let v = verify(&rec, f).await;
        let w = wrong(&v).unwrap_or_else(|| panic!("not caught: {expected:?} {:#?}", v.findings));
        for e in &expected {
            assert!(w.contains(e.as_str()), "{e:?} not in {w}");
        }
    }
}

/// A transfer's amount is the source's exactly: one unit less is as wrong as one unit more.
/// Only the amount differs (the transaction and the history hold the same claim), so the match
/// of the move itself has to catch it.
#[tokio::test]
async fn a_transfer_one_unit_off_either_way_is_not_the_one_the_source_reads() {
    for (claimed, token) in [
        (499u128, None),
        (501, None),
        (499, Some(TOKEN)),
        (501, Some(TOKEN)),
    ] {
        let kind = if token.is_some() {
            TransferKind::Token
        } else {
            TransferKind::Native
        };
        let stated = vec![transfer(kind, A, B, token, claimed)];
        let read = vec![transfer(kind, A, B, token, 500)];
        let v = verify(&recording(stated), facts(&read)).await;
        // Said by the match of the move itself, whatever a history adds.
        let w = wrong(&v).unwrap_or_default();
        assert!(
            w.contains("has no "),
            "{claimed} of {token:?} passed against 500: {w} {:#?}",
            v.findings
        );
    }
}

#[tokio::test]
async fn the_fee_a_history_records_is_compared_by_itself() {
    // The transaction's fee is right; the fee A's history records for it is not.
    let paid = vec![native(A, B, 500)];
    let mut rec = recording(paid.clone());
    rec.history.get_mut(&format!("{A}||")).unwrap().fees = vec![fee(A, FEE + 5)];
    let v = verify(&rec, facts(&paid)).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!(
            "fee {} in the sender's history (source: {FEE})",
            FEE + 5
        )),
        "{w}"
    );
    // A fee the history under-states is as wrong as one it over-states.
    let mut rec = recording(paid.clone());
    rec.history.get_mut(&format!("{A}||")).unwrap().fees = vec![fee(A, FEE - 5)];
    let v = verify(&rec, facts(&paid)).await;
    let w = wrong(&v).expect("an under-stated fee is caught");
    assert!(
        w.contains(&format!(
            "fee {} in the sender's history (source: {FEE})",
            FEE - 5
        )),
        "{w}"
    );
    // Paid by another address than the sender, in the trace's record.
    let mut rec = recording(paid.clone());
    rec.history.get_mut(&format!("{A}||")).unwrap().fees = vec![fee(C, FEE)];
    let v = verify(&rec, facts(&paid)).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!("fee paid by {C} (source: sent by {A})")),
        "{w}"
    );
}

/// An older recording lists wrapped ether as minted from the zero address. One wrap on the chain
/// answers for one such row, never for two equal ones.
#[tokio::test]
async fn one_wrap_on_the_chain_does_not_answer_for_two_listed_as_minted() {
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    const WETH: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";
    let row = |from: &str, to: &str| transfer(TransferKind::Token, from, to, Some(WETH), 7);
    for (listed, real) in [(row(ZERO, A), row(WETH, A)), (row(A, ZERO), row(A, WETH))] {
        let one = verify(
            &recording(vec![listed.clone()]),
            facts(std::slice::from_ref(&real)),
        )
        .await;
        assert!(agreed(&one), "{:#?}", one.findings);
        let twice = vec![listed.clone(), listed.clone()];
        let two = verify(
            &recording(twice.clone()),
            facts(std::slice::from_ref(&real)),
        )
        .await;
        let w = wrong(&two).expect("the second row has no wrap of its own");
        assert!(w.contains("has no "), "{w}");
        let both = verify(&recording(twice), facts(&[real.clone(), real])).await;
        assert!(agreed(&both), "{:#?}", both.findings);
    }
}

/// The fee of the transaction itself, where no history records one: only its own comparison
/// names it then (the history is told apart, as lacking its fee), and one unit too high is as
/// wrong as one too low.
#[tokio::test]
async fn the_transactions_own_fee_is_compared_without_a_history_that_records_it() {
    let paid = vec![native(A, B, 500)];
    for stated in [FEE + 1, FEE - 1] {
        let mut rec = recording(paid.clone());
        rec.history.get_mut(&format!("{A}||")).unwrap().fees = Vec::new();
        rec.txs.get_mut(&hash()).unwrap().fee = stated;
        let v = verify(&rec, facts(&paid)).await;
        assert_eq!(
            wrong(&v).as_deref(),
            Some(
                format!(
                    "given: fee {stated} (source: {FEE}); the native history of {A} read by the \
                     trace lacks its fee of {FEE}"
                )
                .as_str()
            ),
            "{:#?}",
            v.findings
        );
    }
}

#[tokio::test]
async fn a_position_the_traces_source_did_not_give_is_not_compared() {
    // Position 0: the trace's source gave none (a history page's rows may not carry it).
    let mut paid = vec![native(A, B, 500)];
    paid[0].tx_index = 0;
    let mut rec = recording(paid.clone());
    rec.txs.get_mut(&hash()).unwrap().tx_index = 0;
    rec.history.get_mut(&format!("{A}||")).unwrap().fees[0].tx_index = 0;
    let v = verify(&rec, facts(&paid)).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

#[tokio::test]
async fn a_token_transfer_of_another_token_is_not_the_one_claimed() {
    let paid = vec![transfer(TransferKind::Token, A, B, Some(TOKEN), 500)];
    let rec = recording(paid.clone());
    let v = verify(&rec, facts(&paid)).await;
    assert!(agreed(&v), "{:#?}", v.findings);
    let other = vec![transfer(TransferKind::Token, A, B, Some(OTHER_TOKEN), 500)];
    let v = verify(&rec, facts(&other)).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!("has no token {A} → {B} 500 of {TOKEN}")),
        "{w}"
    );
}

#[tokio::test]
async fn a_failed_transaction_moves_nothing_but_a_deposits_mint() {
    // Failed, and the trace's history says it moved ether through something that is not an
    // address: wrong, even when the source reads that movement too.
    let mut rec = recording(Vec::new());
    rec.txs.get_mut(&hash()).unwrap().success = false;
    rec.history.get_mut(&format!("{A}||")).unwrap().unaddressed = vec![UnaddressedNative {
        tx_hash: hash(),
        block_height: BLOCK,
        time: TIME,
        inflow: false,
        amount: 7,
        via: "an exchange".into(),
    }];
    let mut f = facts(&[]);
    f.success = false;
    f.unaddressed = Some(vec![UnaddressedFact {
        owner: A.into(),
        inflow: false,
        amount: 7,
    }]);
    let v = verify(&rec, f).await;
    let w = wrong(&v).expect("caught");
    assert!(w.contains("moved value, but the transaction failed"), "{w}");

    // An OP Stack deposit mints its ether even when its call fails: the mint the source lists
    // is no movement of a failed transaction.
    let minted = vec![transfer(TransferKind::Internal, C, A, None, 5)];
    let mut rec = recording(minted.clone());
    rec.txs.get_mut(&hash()).unwrap().success = false;
    let mut f = facts(&minted);
    f.success = false;
    let v = verify(&rec, f).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

#[tokio::test]
async fn a_history_must_hold_each_move_as_often_as_the_transaction_makes_it() {
    // The transaction pays B twice the same amount; A's history holds it once.
    let twice = vec![native(A, B, 500), native(A, B, 500)];
    let mut rec = recording(twice.clone());
    rec.history.get_mut(&format!("{A}||")).unwrap().transfers = vec![native(A, B, 500)];
    let v = verify(&rec, facts(&twice)).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!(
            "the history of {A} read by the trace lacks native {A} → {B} 500"
        )),
        "{w}"
    );
}

#[tokio::test]
async fn a_history_must_hold_the_senders_fee_within_its_blocks_only() {
    let paid = vec![native(A, B, 500)];
    // A's history from its start to its end lacks the fee A paid.
    let mut rec = recording(paid.clone());
    rec.history.get_mut(&format!("{A}||")).unwrap().fees = Vec::new();
    let v = verify(&rec, facts(&paid)).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!(
            "the native history of {A} read by the trace lacks its fee of {FEE}"
        )),
        "{w}"
    );
    // A history read from a later block on does not reach the transaction: nothing is asked
    // of it.
    let mut rec = recording(paid.clone());
    rec.history.clear();
    let later = |n: u8| {
        let mut t = native(B, A, 1);
        t.tx_hash = format!("0x{}", format!("{n:02x}").repeat(32));
        t.block_height = 150;
        t
    };
    rec.history.insert(
        format!("{A}||cursor"),
        HistoryPage {
            transfers: vec![later(0x22)],
            fees: Vec::new(),
            next: None,
            unlisted: Vec::new(),
            unaddressed: Vec::new(),
            complete_to: None,
        },
    );
    let v = verify(&rec, facts(&paid)).await;
    assert!(wrong(&v).is_none(), "{:#?}", v.findings);
}

#[tokio::test]
async fn a_move_of_nothing_need_not_be_in_a_history_and_a_move_of_one_must() {
    let paid = vec![native(A, B, 500)];
    let rec = recording(paid.clone());
    // The source also lists a call of A's that moved 0 wei: no history lists those.
    let v = verify(&rec, facts(&[native(A, B, 500), native(A, C, 0)])).await;
    assert!(agreed(&v), "{:#?}", v.findings);
    // One wei the history lacks is a movement it lacks.
    let v = verify(&rec, facts(&[native(A, B, 500), native(A, C, 1)])).await;
    let w = wrong(&v).expect("caught");
    assert!(
        w.contains(&format!(
            "the history of {A} read by the trace lacks native {A} → {C} 1"
        )),
        "{w}"
    );
}

/// Whether an address is a contract, asked of two sources that do not say the same: neither
/// agreement nor a wrong fact, and said. Both against the trace is wrong.
#[tokio::test]
async fn sources_that_disagree_on_a_contract_are_neither_agreement_nor_a_wrong_fact() {
    let paid = vec![native(A, B, 500)];
    let mut rec = recording(paid.clone());
    let read = AccountSummary {
        address: addr(B),
        is_contract: false,
        contract_name: None,
        contract_name_source: None,
        code_hash: None,
        tx_count: 1,
        token_transfer_count: 0,
        tx_count_at_least: false,
        token_transfer_count_at_least: false,
        balance: 0,
        first_seen: None,
        last_seen: None,
    };
    rec.accounts.insert(B.into(), read);
    let said = async |first: bool, second: bool| {
        let (one, two) = (Given(facts(&paid), first), Given(facts(&paid), second));
        let sources: [&dyn FactSource; 2] = [&one, &two];
        let v = verify_account_recording(&rec, &sources, 0, &mut |_| {}).await;
        let f = v.findings.iter().find(|f| f.subject == B);
        let f = f.unwrap_or_else(|| panic!("nothing said: {:#?}", v.findings));
        (f.severity, f.detail.clone())
    };
    for (first, second) in [(true, false), (false, true)] {
        let (severity, detail) = said(first, second).await;
        assert_ne!(severity, Severity::Mismatch, "{detail}");
        assert!(detail.contains("the sources disagree"), "{detail}");
    }
    let (severity, detail) = said(true, true).await;
    assert_eq!(severity, Severity::Mismatch, "{detail}");
}

/// A transaction read whole states every movement in it: one the source reads and it lacks is
/// wrong, though it touches no address whose history the trace read (nothing else names it).
#[tokio::test]
async fn a_transaction_read_whole_must_hold_every_move_the_source_reads() {
    let token = |to: &str, n: u128| transfer(TransferKind::Token, C, to, Some(TOKEN), n);
    let paid = vec![native(A, B, 500), token(A, 7)];
    let rec = recording(paid.clone());
    let with = |more: &[Transfer]| facts(&[paid.as_slice(), more].concat());
    for (extra, named) in [
        (native(C, B, 5), format!("native {C} → {B} 5")),
        (
            transfer(TransferKind::Internal, C, B, None, 5),
            format!("internal {C} → {B} 5"),
        ),
        (token(B, 5), format!("token {C} → {B} 5 of {TOKEN}")),
        // The same move once more than the trace's reading holds it.
        (token(A, 7), format!("token {C} → {A} 7 of {TOKEN}")),
    ] {
        let v = verify(&rec, with(std::slice::from_ref(&extra))).await;
        let w = wrong(&v).unwrap_or_else(|| panic!("not caught: {named} {:#?}", v.findings));
        assert!(
            w.contains(&format!("the trace's reading of it lacks {named}")),
            "{w}"
        );
    }
    // A move of nothing is not listed by the reader, and is not asked of it.
    let v = verify(&rec, with(&[token(B, 0)])).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

/// Known only from a history, a transaction is known in part: what else it moved, between
/// addresses the trace never read, is no fact of the trace's.
#[tokio::test]
async fn a_transaction_known_from_a_history_alone_is_not_asked_for_its_other_moves() {
    let paid = vec![native(A, B, 500)];
    let mut rec = recording(paid.clone());
    rec.txs.clear();
    let v = verify(&rec, facts(&[native(A, B, 500), native(C, B, 5)])).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

/// The readers leave out tokens whose decimals cannot be read (spam, mostly). One the trace
/// holds nowhere is said, and is not wrong.
#[tokio::test]
async fn a_token_the_trace_holds_nowhere_is_said_not_wrong() {
    let paid = vec![native(A, B, 500)];
    let spam = transfer(TransferKind::Token, C, B, Some(OTHER_TOKEN), 5);
    let v = verify(&recording(paid.clone()), facts(&[paid[0].clone(), spam])).await;
    assert!(agreed(&v), "{:#?}", v.findings);
    assert!(
        v.findings.iter().any(|f| f.severity == Severity::Note
            && f.subject == hash()
            && f.detail.contains(OTHER_TOKEN)),
        "{:#?}",
        v.findings
    );
}

/// Where the trace's source lists no ether moved by contracts, the transaction says so
/// itself: such a move is not asked of it, any other is.
#[tokio::test]
async fn internal_moves_are_not_asked_where_the_traces_source_lists_none() {
    let paid = vec![native(A, B, 500)];
    let mut rec = recording(paid.clone());
    rec.txs.get_mut(&hash()).unwrap().internal_unlisted = true;
    let internal = transfer(TransferKind::Internal, C, B, None, 5);
    let v = verify(&rec, facts(&[paid[0].clone(), internal])).await;
    assert!(agreed(&v), "{:#?}", v.findings);
    // An OP Stack deposit's mint is read from the transaction itself, never unlisted.
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    let mint = transfer(TransferKind::Internal, ZERO, B, None, 5);
    let v = verify(&rec, facts(&[paid[0].clone(), mint])).await;
    assert!(wrong(&v).is_some(), "{:#?}", v.findings);
}

/// A sender, fee or time the source does not give was not compared: the transaction is not
/// verified, and says which.
#[tokio::test]
async fn a_sender_fee_or_time_no_source_gives_is_not_verified() {
    let paid = vec![native(A, B, 500)];
    let whole = recording(paid.clone());
    let mut listed = whole.clone();
    listed.txs.clear();
    type Left = (fn(&mut TxFacts), &'static str);
    let cases: [Left; 3] = [
        (|f| f.from = None, "its sender"),
        (|f| f.fee = None, "its fee"),
        (|f| f.time = None, "its time"),
    ];
    for (change, named) in cases {
        for rec in [&whole, &listed] {
            let mut f = facts(&paid);
            change(&mut f);
            let v = verify(rec, f).await;
            assert_eq!(
                (v.transactions.agreed, v.transactions.unverified),
                (0, 1),
                "{named}: {:#?}",
                v.findings
            );
            let said = |f: &ct_verify::Finding| {
                f.severity == Severity::Unverified && f.detail.contains(named)
            };
            assert!(v.findings.iter().any(said), "{named}: {:#?}", v.findings);
        }
    }
    // Known from the receiver's side only, it states no sender and no fee: neither is asked.
    let mut received = listed.clone();
    received.history.values_mut().next().unwrap().fees.clear();
    let page = received.history.remove(&format!("{A}||")).unwrap();
    received.history.insert(format!("{B}||"), page);
    let mut f = facts(&paid);
    (f.from, f.fee) = (None, None);
    let v = verify(&received, f).await;
    assert!(agreed(&v), "{:#?}", v.findings);
}

/// What moved through something that is not an address is stated by a history, and a
/// transaction read whole has no place for it: it is asked of the owner's history where the
/// trace read that, and of nothing else.
#[tokio::test]
async fn a_movement_without_an_address_is_asked_of_its_owners_history_only() {
    let paid = vec![native(A, B, 500)];
    let rec = recording(paid.clone());
    let read = |owner: &str| {
        let mut f = facts(&paid);
        f.unaddressed = Some(vec![UnaddressedFact {
            owner: owner.into(),
            inflow: true,
            amount: 7,
        }]);
        f
    };
    let v = verify(&rec, read(C)).await;
    assert!(agreed(&v), "{:#?}", v.findings);
    let w = wrong(&verify(&rec, read(A)).await).expect("caught");
    assert!(
        w.contains(&format!(
            "the native history of {A} read by the trace lacks"
        )),
        "{w}"
    );
}
