//! The whole-history and activity checks of the account verifier, on a scripted source
//! (no network): what each outcome means, independent of any one source's format.

use async_trait::async_trait;
use ct_core::{AccountSummary, Address, Amount, Asset, Chain, HistoryPage, Transfer, TransferKind};
use ct_providers::{ProviderError, Result};
use ct_trace::account::testing::AccountRecording;
use ct_verify::account::{
    Activity, FactSource, HistoryFacts, Listed, Move, Sees, Span, TxFacts, verify_account_recording,
};
use ct_verify::{Severity, Verification};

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

fn transfer(n: u8, from: &str, to: &str, amount: u128, block: u64) -> Transfer {
    Transfer {
        tx_hash: h(n),
        index: n as u32,
        block_height: block,
        tx_index: 1,
        time: 1_700_000_000 + block,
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

/// A's history of TOK, read from its first movement to its end: B pays A, A pays C. Its
/// page says it was complete up to the tip when read (ADR-0088).
fn recording(tip: Option<u64>, tx_count: u64) -> AccountRecording {
    read_to(recording_old(tip, tx_count), tip)
}

/// [`recording`] with its history's page saying it was complete up to `to` when read.
fn read_to(mut rec: AccountRecording, to: Option<u64>) -> AccountRecording {
    for page in rec.history.values_mut() {
        page.complete_to = to;
    }
    rec
}

/// [`recording`] as one made before pages said how far they were read: its tip was read
/// after the trace ended.
fn recording_old(tip: Option<u64>, tx_count: u64) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Ethereum),
        tip_height: tip,
        ..Default::default()
    };
    rec.history.insert(
        format!("{A}|{TOKEN}|"),
        HistoryPage {
            unaddressed: Vec::new(),
            transfers: vec![transfer(1, B, A, 500, 100), transfer(2, A, C, 300, 110)],
            fees: Vec::new(),
            next: None,
            unlisted: Vec::new(),
            complete_to: None,
        },
    );
    rec.accounts.insert(
        A.into(),
        AccountSummary {
            address: addr(A),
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
        },
    );
    rec
}

/// A source that sees the chain as scripted: these transactions, this list of A's history,
/// these counts (`None`: it cannot list or count).
struct Scripted {
    txs: Vec<Transfer>,
    listed: Option<Vec<Transfer>>,
    activity: Option<u64>,
}

#[async_trait]
impl FactSource for Scripted {
    fn name(&self) -> &str {
        "scripted"
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    async fn tx(&self, hash: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
        let moves: Vec<Move> = self
            .txs
            .iter()
            .filter(|t| t.tx_hash == hash)
            .map(moved)
            .collect();
        let Some(t) = self.txs.iter().find(|t| t.tx_hash == hash) else {
            return Ok(None);
        };
        Ok(Some(TxFacts {
            unaddressed: None,
            block_height: t.block_height,
            time: Some(t.time),
            tx_index: Some(1),
            success: true,
            from: Some(t.from.to_string()),
            fee: None,
            moves,
            sees: Sees {
                native: true,
                internal: false,
                token: true,
            },
            deposits: None,
            delivered: Vec::new(),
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
        let Some(list) = &self.listed else {
            return Err(ProviderError::Unsupported("scripted: histories".into()));
        };
        if (address, token) != (A, Some(TOKEN)) {
            return Err(ProviderError::Unsupported(
                "scripted: only A's history".into(),
            ));
        }
        Ok(HistoryFacts {
            unaddressed: Vec::new(),
            moves: list
                .iter()
                .filter(|t| (span.from_block..=span.to_block).contains(&t.block_height))
                .map(|t| Listed {
                    tx_hash: t.tx_hash.clone(),
                    block: t.block_height,
                    time: Some(t.time),
                    m: moved(t),
                })
                .collect(),
            fees: Vec::new(),
            sees: Sees {
                native: true,
                internal: false,
                token: true,
            },
            sees_fees: false,
        })
    }
    async fn activity_at_least(&self, _: &str, kind: Activity, n: u64, _: u64) -> Result<bool> {
        match (self.activity, kind) {
            (None, _) => Err(ProviderError::Unsupported("scripted: counts".into())),
            (Some(c), Activity::Transactions) => Ok(c >= n),
            (Some(_), Activity::TokenTransfers) => Ok(2 >= n),
        }
    }
}

async fn verify(rec: &AccountRecording, s: &Scripted) -> Verification {
    let sources: [&dyn FactSource; 1] = [s];
    verify_account_recording(rec, &sources, 0, &mut |_| {}).await
}

fn chain() -> Vec<Transfer> {
    vec![transfer(1, B, A, 500, 100), transfer(2, A, C, 300, 110)]
}

#[tokio::test]
async fn a_complete_history_and_matching_counts_pass() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let v = verify(&recording(Some(200), 12), &s).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!(v.histories.agreed, 1);
    assert_eq!(v.addresses.agreed, 1);
}

#[tokio::test]
async fn a_transfer_the_history_lacks_is_wrong_when_its_transaction_confirms_it() {
    // A also received 40 TOK in a transaction the trace never saw: its replay starts short.
    let unseen = transfer(3, C, A, 40, 150);
    let mut on_chain = chain();
    on_chain.push(unseen.clone());
    let s = Scripted {
        txs: on_chain.clone(),
        listed: Some(on_chain),
        activity: Some(12),
    };
    let v = verify(&recording(Some(200), 12), &s).await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
    let f = v
        .findings
        .iter()
        .find(|f| f.severity == Severity::Mismatch)
        .unwrap();
    assert_eq!(f.subject, A);
    assert!(
        f.detail.contains("lacks") && f.detail.contains(&h(3)),
        "{}",
        f.detail
    );

    // Listed, but its transaction does not show it: not verified, not wrong.
    let s = Scripted {
        txs: chain(),
        listed: Some(vec![chain()[0].clone(), chain()[1].clone(), unseen]),
        activity: Some(12),
    };
    let v = verify(&recording(Some(200), 12), &s).await;
    assert_eq!(v.histories.unverified, 1, "{:#?}", v.findings);
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
}

/// A transfer of nothing (the address-poisoning kind): the app's reader keeps none in a
/// history, since it moves nothing, so the checker asks for none, in the list or in the
/// transaction. With one unit it is a transfer like any other.
#[tokio::test]
async fn a_transfer_of_zero_a_source_lists_is_not_asked_of_the_history() {
    let v = verify(&recording(Some(200), 12), &with(transfer(3, C, A, 0, 150))).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!(v.histories.agreed, 1);

    let v = verify(&recording(Some(200), 12), &with(transfer(3, C, A, 1, 150))).await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
}

/// A source that also lists `extra` in A's history of TOK and its transaction.
fn with(extra: Transfer) -> Scripted {
    let mut on_chain = chain();
    on_chain.push(extra);
    Scripted {
        txs: on_chain.clone(),
        listed: Some(on_chain),
        activity: Some(12),
    }
}

#[tokio::test]
async fn a_payment_after_the_history_was_read_is_a_note_not_a_wrong_fact() {
    // The trace read A's history when its source had listed up to block 120; a payment
    // reached A in block 150, while the trace ran, before the tip it recorded as it ended
    // (200). It is not in what the trace used, and it is not wrong (ADR-0088).
    let late = transfer(3, C, A, 3_000, 150);
    let v = verify(&read_to(recording(Some(200), 12), Some(120)), &with(late)).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    assert_eq!(v.count(Severity::Mismatch), 0);
    assert_eq!(v.histories.agreed, 1, "{:#?}", v.findings);
    let note = v
        .findings
        .iter()
        .find(|f| f.severity == Severity::Note && f.subject == A)
        .expect("a note on A's history");
    assert!(
        note.detail
            .contains("arrived after the trace read this address")
            && note.detail.contains("up to block 120")
            && note.detail.contains(&h(3))
            && note.detail.contains("not a wrong fact"),
        "{}",
        note.detail
    );
}

#[tokio::test]
async fn a_row_missing_below_the_height_the_history_was_read_to_is_still_wrong() {
    // Read when its source had listed up to block 160: a payment in block 150 had to be in it.
    let missing = transfer(3, C, A, 40, 150);
    let v = verify(
        &read_to(recording(Some(200), 12), Some(160)),
        &with(missing),
    )
    .await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
    assert!(!v.passed());
    let f = v
        .findings
        .iter()
        .find(|f| f.severity == Severity::Mismatch)
        .unwrap();
    assert!(
        f.detail.contains("lacks") && f.detail.contains(&h(3)),
        "{}",
        f.detail
    );
    // So is one before the last movement the history holds, whatever its page says.
    let missing = transfer(3, C, A, 40, 105);
    let v = verify(
        &read_to(recording(Some(200), 12), Some(100)),
        &with(missing),
    )
    .await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
}

#[tokio::test]
async fn an_older_recording_loads_and_cannot_tell_a_later_payment_from_a_missing_one() {
    // Saved before pages said how far they were read: it loads as it was saved.
    let json = serde_json::to_string(&recording_old(Some(200), 12)).unwrap();
    assert!(!json.contains("complete_to"), "{json}");
    let old: AccountRecording = serde_json::from_str(&json).unwrap();
    // Its tip was read after the trace ended: a payment after the last movement its history
    // holds (110) and before that tip may have arrived after the trace read it. Not counted as
    // wrong, never passed either.
    let v = verify(&old, &with(transfer(3, C, A, 3_000, 150))).await;
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
    assert_eq!(v.histories.unverified, 1, "{:#?}", v.findings);
    assert!(!v.passed());
    assert!(
        v.findings
            .iter()
            .any(|f| f.detail.contains("cannot be told") && f.detail.contains(&h(3))),
        "{:#?}",
        v.findings
    );
    // A row missing before its last movement is still wrong.
    let v = verify(&old, &with(transfer(3, C, A, 40, 105))).await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
    // And with nothing missing it still passes.
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let v = verify(&old, &s).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
}

#[tokio::test]
async fn a_history_read_to_its_end_is_checked_up_to_the_tip_only() {
    // A movement after the trace's tip is not something the trace could have seen.
    let later = transfer(4, C, A, 7, 250);
    let mut listed = chain();
    listed.push(later.clone());
    let mut txs = chain();
    txs.push(later);
    let s = Scripted {
        txs,
        listed: Some(listed),
        activity: Some(12),
    };
    let v = verify(&recording(Some(200), 12), &s).await;
    assert!(v.passed(), "{:#?}", v.findings);
}

#[tokio::test]
async fn a_busy_wallet_band_the_counts_do_not_support_is_not_verified() {
    // Recorded 1,500 transactions (busy, Medium); the second source counts fewer than 1,000
    // up to the tip.
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(900),
    };
    let v = verify(&recording(Some(200), 1_500), &s).await;
    assert_eq!(v.addresses.unverified, 1, "{:#?}", v.findings);
    assert!(
        v.findings[0].detail.contains("busy wallet, Medium"),
        "{:#?}",
        v.findings
    );
    // Both put it in the same band: confirmed.
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(2_000),
    };
    let v = verify(&recording(Some(200), 1_500), &s).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
}

#[tokio::test]
async fn kinds_no_source_can_check_stay_gaps() {
    let s = Scripted {
        txs: chain(),
        listed: None,
        activity: None,
    };
    let v = verify(&recording(Some(200), 12), &s).await;
    assert!(!v.passed());
    assert!(
        v.gaps.iter().any(|g| g.contains("whole histories")),
        "{:?}",
        v.gaps
    );
    assert!(
        v.gaps.iter().any(|g| g.contains("activity counts")),
        "{:?}",
        v.gaps
    );
    // Without a recorded tip, what was checked stops at the highest block it holds.
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let v = verify(&recording(None, 12), &s).await;
    assert!(
        v.gaps.iter().any(|g| g.contains("no chain tip")),
        "{:?}",
        v.gaps
    );
}

#[tokio::test]
async fn a_history_is_never_checked_against_the_source_it_was_read_from() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let mut rec = recording(Some(200), 12);
    rec.history_source = Some("scripted".into());
    let v = verify(&rec, &s).await;
    assert_eq!(v.histories.checked, 0, "{:#?}", v.findings);
    assert!(
        v.gaps.iter().any(|g| g.contains("whole histories")),
        "{:?}",
        v.gaps
    );
    // Read elsewhere: checked.
    rec.history_source = Some("eth-mainnet.g.alchemy.com".into());
    assert_eq!(verify(&rec, &s).await.histories.agreed, 1);
    rec.history_source = None;
    assert_eq!(verify(&rec, &s).await.histories.agreed, 1);
}

#[tokio::test]
async fn a_history_no_source_lists_is_a_gap_even_when_others_are_checked() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let mut rec = recording(Some(200), 12);
    // C's history of TOK was read too; no source here can list it.
    rec.history.insert(
        format!("{C}|{TOKEN}|"),
        HistoryPage {
            unaddressed: Vec::new(),
            transfers: vec![transfer(2, A, C, 300, 110)],
            fees: Vec::new(),
            next: None,
            unlisted: Vec::new(),
            complete_to: None,
        },
    );
    let v = verify(&rec, &s).await;
    assert_eq!(v.histories.agreed, 1);
    assert!(!v.passed());
    assert!(
        v.gaps
            .iter()
            .any(|g| g.starts_with("1 of 2 whole histories not checked") && g.contains(C)),
        "{:?}",
        v.gaps
    );
}

#[tokio::test]
async fn a_transfer_numbered_differently_by_two_sources_is_one_transfer() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let mut rec = recording(Some(200), 12);
    // B's history (another source's numbering): B pays A, position 9 instead of 1.
    let mut renumbered = transfer(1, B, A, 500, 100);
    renumbered.index = 9;
    rec.history.insert(
        format!("{B}|{TOKEN}|"),
        HistoryPage {
            unaddressed: Vec::new(),
            transfers: vec![renumbered],
            fees: Vec::new(),
            next: None,
            unlisted: Vec::new(),
            complete_to: None,
        },
    );
    let v = verify(&rec, &s).await;
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
    assert_eq!(v.transactions.agreed, 2, "{:#?}", v.findings);

    // Two identical transfers in one transaction are two: a source showing one is wrong.
    let mut rec = recording(Some(200), 12);
    let twice = rec.history.get_mut(&format!("{A}|{TOKEN}|")).unwrap();
    let mut second = transfer(2, A, C, 300, 110);
    second.index = 7;
    twice.transfers.push(second);
    let v = verify(&rec, &s).await;
    assert!(
        v.findings
            .iter()
            .any(|f| f.severity == Severity::Mismatch && f.subject == h(2)),
        "{:#?}",
        v.findings
    );
}

#[tokio::test]
async fn transactions_and_address_facts_are_never_checked_against_the_source_they_came_from() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let mut rec = recording(Some(200), 12);
    rec.tx_source = Some("scripted".into());
    let v = verify(&rec, &s).await;
    assert!(!v.passed());
    assert_eq!(v.transactions.agreed, 0, "{:#?}", v.findings);
    assert_eq!(v.addresses.agreed, 0, "{:#?}", v.findings);
    // Histories come from elsewhere here: still checked against it.
    assert_eq!(v.histories.agreed, 1);
    // Read elsewhere: checked.
    rec.tx_source = Some("eth-mainnet.g.alchemy.com".into());
    assert!(verify(&rec, &s).await.passed());
}

#[tokio::test]
async fn a_history_of_one_block_that_may_go_on_is_not_counted_as_agreed() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    // One page read from a cursor, every row in block 100, and more to follow: the block may
    // continue on the next page, so no span of it can be compared.
    let mut rec = recording(Some(200), 12);
    let mut page = rec.history.remove(&format!("{A}|{TOKEN}|")).unwrap();
    page.transfers.truncate(1);
    page.next = Some("next".into());
    rec.history.insert(format!("{A}|{TOKEN}|cursor"), page);
    let v = verify(&rec, &s).await;
    assert_eq!(
        (v.histories.checked, v.histories.agreed),
        (1, 0),
        "{:#?}",
        v.findings
    );
    let notes: Vec<_> = v
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Note && f.detail.contains("could be compared"))
        .collect();
    assert_eq!(notes.len(), 1, "{:#?}", v.findings);
    assert_eq!(v.histories.mismatched + v.histories.unverified, 0);
}

/// Audit LA-5: a transaction or an address's facts that another source answered (a fallback,
/// when the reader's first source failed) is never checked against that same source.
#[tokio::test]
async fn a_fact_is_never_checked_against_the_source_that_answered_it() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let mut rec = recording(Some(200), 12);
    rec.tx_source = Some("eth-mainnet.g.alchemy.com".into());
    rec.txs.insert(h(1), {
        let t = transfer(1, B, A, 500, 100);
        ct_core::AccountTx {
            chain: Chain::Ethereum,
            hash: h(1),
            block: Some(ct_core::BlockRef {
                height: 100,
                hash: String::new(),
                time: t.time,
            }),
            tx_index: 1,
            from: addr(B),
            to: Some(addr(A)),
            success: true,
            fee: 0,
            method: None,
            transfers: vec![t],
            bridge_deposits: None,
            internal_unlisted: false,
        }
    });
    // Every fact answered by the reader: checked by the scripted source.
    rec.tx_sources = Some([(h(1), "eth-mainnet.g.alchemy.com".to_string())].into());
    rec.account_sources = Some([(A.to_string(), "eth-mainnet.g.alchemy.com".to_string())].into());
    let v = verify(&rec, &s).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    // The transaction and the address answered by the scripted source itself: not verified.
    rec.tx_sources = Some([(h(1), "scripted".to_string())].into());
    rec.account_sources = Some([(A.to_string(), "scripted".to_string())].into());
    let v = verify(&rec, &s).await;
    assert_eq!(v.addresses.agreed, 0, "{:#?}", v.findings);
    assert_eq!(v.addresses.unverified, 1, "{:#?}", v.findings);
    let about = |subject: &str| {
        v.findings
            .iter()
            .filter(|f| f.subject == subject && f.severity == Severity::Unverified)
            .map(|f| f.detail.clone())
            .collect::<Vec<_>>()
    };
    assert!(
        about(&h(1))
            .iter()
            .any(|d| d
                .contains("no source other than scripted, which gave the trace this transaction")),
        "{:#?}",
        v.findings
    );
    let a = about(A).join("; ");
    assert!(
        a.contains("which gave the trace these facts")
            && a.contains("which gave the trace these counts"),
        "{a}"
    );
    // The other transaction, read from a history only, is still checked.
    assert_eq!(v.transactions.agreed, 1, "{:#?}", v.findings);
}

/// A transaction the trace recorded as failed, which the checking source says succeeded (or
/// the other way round), is a wrong fact: whether a transaction took effect decides whether
/// its transfers moved anything (review 4: this comparison could be removed with no test
/// failing).
#[tokio::test]
async fn a_transaction_whose_success_differs_from_the_source_is_wrong() {
    let s = Scripted {
        txs: chain(),
        listed: Some(chain()),
        activity: Some(12),
    };
    let recorded = |success: bool| {
        let mut rec = recording(Some(200), 12);
        rec.tx_source = Some("eth-mainnet.g.alchemy.com".into());
        let t = transfer(1, B, A, 500, 100);
        rec.txs.insert(
            h(1),
            ct_core::AccountTx {
                chain: Chain::Ethereum,
                hash: h(1),
                block: Some(ct_core::BlockRef {
                    height: 100,
                    hash: String::new(),
                    time: t.time,
                }),
                tx_index: 1,
                from: addr(B),
                to: Some(addr(A)),
                success,
                fee: 0,
                method: None,
                transfers: vec![t],
                bridge_deposits: None,
                internal_unlisted: false,
            },
        );
        rec
    };
    // As the source has it (the scripted source says every transaction succeeded): agreed.
    let v = verify(&recorded(true), &s).await;
    assert!(v.passed(), "{:#?} {:?}", v.findings, v.gaps);
    // Recorded as failed: wrong, and the finding says which fact.
    let v = verify(&recorded(false), &s).await;
    assert!(!v.passed());
    let wrong: Vec<_> = v
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Mismatch && f.subject == h(1))
        .collect();
    assert_eq!(wrong.len(), 1, "{:#?}", v.findings);
    assert!(
        wrong[0].detail.contains("success false (source: true)"),
        "{}",
        wrong[0].detail
    );
}
