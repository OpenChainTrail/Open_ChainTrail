//! Whole histories (by what wallets hold, ADR-0179) and activity counts (TronGrid's lists) on the 2025
//! Hamas donations golden case, against real responses: the recorded histories are whole, a
//! transfer a history lacks is caught, and the counts match what the chain holds.
//!
//! Record missing responses once (live, one test at a time):
//! `CT_RECORD_FIXTURES=1 CT_TRONGRID_KEY=… CT_ALCHEMY_KEY=… cargo test -p ct-verify --test tron_history -- --test-threads=1`
//!
//! Answers the transaction checks need are read from `tron_hamas` (account_verify's set);
//! the lists and counts are saved in `tron_hist_*`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{AccountSummary, Address, Chain, TransferKind};
use ct_providers::Transport;
use ct_trace::account::testing::AccountRecording;
use ct_verify::account::tron::TronNode;
use ct_verify::account::{Activity, FactSource, Move, verify_account_recording};
use ct_verify::{Severity, Verification};

mod common;
use common::Fixtures;

const TO_DEPOSIT: &str = "df052f6057d42ee4bae5a8ef1020e5e492da1a9f8efed22bf1c13e235fbd1582";
const SENDER: &str = "TL192dbA29m2pyaug7m7gHCurzGbzFnLEx";
const USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
/// The highest block the recording holds (it has no tip): the checks stop there.
const TOP: u64 = 71_413_650;
/// Busy wallets of the recording (an exchange's hot wallet and a contract): their counts
/// take 10,000 rows of each list (about 100 requests, tens of megabytes), too much to save;
/// `ct-cli tron verify` checks them live.
const BUSY: [&str; 2] = [
    "TDqSquXBgUCLYvYC4XZgrprLK589dkhSCf",
    "TPwezUWpEGmFBENNWJHwXHRG1D2NCEEt5s",
];

fn hamas() -> AccountRecording {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/recording_hamas_trongrid.json");
    let mut rec: AccountRecording =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for b in BUSY {
        assert!(rec.accounts.remove(b).is_some());
    }
    rec
}

/// Saved answers of another set first (read only), then this one's.
struct Layered {
    first: BTreeMap<String, String>,
    then: Arc<Fixtures>,
}

impl Layered {
    fn open(first: &str, then: &str) -> Arc<Self> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(format!("{first}.json"));
        Arc::new(Layered {
            first: serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap(),
            then: Fixtures::open(then),
        })
    }
}

#[async_trait]
impl Transport for Layered {
    async fn get_text(&self, source_name: &str, url: &str) -> ct_providers::Result<String> {
        match self.first.get(url) {
            Some(b) if b != "NOT FOUND" => Ok(b.clone()),
            _ => self.then.get_text(source_name, url).await,
        }
    }

    async fn post_json_text(
        &self,
        source_name: &str,
        url: &str,
        body: &str,
    ) -> ct_providers::Result<String> {
        self.then.post_json_text(source_name, url, body).await
    }
}

fn node(t: Arc<dyn Transport>) -> TronNode {
    TronNode::new("api.trongrid.io (node API)", "https://api.trongrid.io", t).with_lists()
}

async fn verify(rec: &AccountRecording) -> Verification {
    let t = Layered::open("tron_hamas", "tron_hist_hamas");
    let (a, b) = (node(t.clone()), TronNode::alchemy(t));
    let s: [&dyn FactSource; 2] = [&a, &b];
    verify_account_recording(rec, &s, 0, &mut |_| {}).await
}

#[tokio::test]
async fn the_recorded_histories_are_whole_and_the_counts_agree() {
    let rec = hamas();
    let v = verify(&rec).await;
    assert_eq!(v.count(Severity::Mismatch), 0, "{:#?}", v.findings);
    assert_eq!(v.count(Severity::Unverified), 0, "{:#?}", v.findings);
    // Three USDT histories by the wallets' whole lives, two TRX ones by the balances at both ends.
    assert_eq!(v.histories.checked, 5);
    assert_eq!(v.histories.agreed, 5);
    assert_eq!(v.addresses.checked, 3);
    assert_eq!(v.addresses.agreed, 3);
    assert_eq!(v.transactions.agreed, 16);
    let said = |words: &str| {
        v.findings
            .iter()
            .filter(|f| f.detail.contains(words))
            .count()
    };
    assert_eq!(said("whole life"), 3, "{:#?}", v.findings);
    assert_eq!(said("checked by the balance at both ends"), 2);
    // Only the missing tip is left, and (a recording made before they were kept) that it
    // does not say which source answered each fact.
    assert_eq!(v.gaps.len(), 2, "{:?}", v.gaps);
    assert!(v.gaps[0].contains("no chain tip"), "{:?}", v.gaps);
    assert!(
        v.gaps[1].contains("does not say which source answered"),
        "{:?}",
        v.gaps
    );
}

#[tokio::test]
async fn a_transfer_a_history_lacks_is_wrong() {
    // The sender's USDT history loses its payment to the deposit address; the deposit
    // address's history still holds it, so the transaction is still checked.
    let mut rec = hamas();
    let page = rec.history.get_mut(&format!("{SENDER}|{USDT}|")).unwrap();
    let before = page.transfers.len();
    page.transfers.retain(|t| t.tx_hash != TO_DEPOSIT);
    assert_eq!(page.transfers.len(), before - 1);
    let v = verify(&rec).await;
    assert_eq!(v.histories.mismatched, 1, "{:#?}", v.findings);
    // (The transaction's own check also finds that history short of it.)
    let f: Vec<_> = v
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Mismatch && f.subject == SENDER)
        .collect();
    assert_eq!(f.len(), 1, "{:#?}", v.findings);
    assert!(
        f[0].detail.contains("lacks") && f[0].detail.contains(TO_DEPOSIT),
        "{}",
        f[0].detail
    );
}

#[tokio::test]
async fn counts_match_at_the_boundary() {
    // Up to block 71,413,650 the sender took part in 17 transactions (14 in TronGrid's
    // transaction list, 3 more where it only received USDT) and 6 TRC-20 transfers: the
    // same numbers another index's lists gave for that time. Small
    // pages, so the lists are read over several.
    let n = node(Fixtures::open("tron_hist_counts")).with_page_size(5);
    let at_least = |kind, k| n.activity_at_least(SENDER, kind, k, TOP);
    assert!(at_least(Activity::Transactions, 17).await.unwrap());
    assert!(!at_least(Activity::Transactions, 18).await.unwrap());
    assert!(at_least(Activity::TokenTransfers, 6).await.unwrap());
    assert!(!at_least(Activity::TokenTransfers, 7).await.unwrap());
}

fn one_account(tx_count: u64, token_transfer_count: u64) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Tron),
        tip_height: Some(TOP),
        ..Default::default()
    };
    rec.accounts.insert(
        SENDER.into(),
        AccountSummary {
            address: Address::parse(Chain::Tron, SENDER).unwrap(),
            is_contract: false,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count,
            token_transfer_count,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        },
    );
    rec
}

/// A recording whose trace did not read `SENDER`'s USDT history: A source listed a transfer
/// after the `listed` newest.
fn too_long(listed: u32, source: &str) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Tron),
        tip_height: Some(TOP),
        ..Default::default()
    };
    rec.long_histories.insert(
        format!("{SENDER}|{USDT}"),
        ct_providers::TransfersPast {
            listed,
            tx_hash: TO_DEPOSIT.into(),
            block_height: TOP,
            before: None,
            source: source.into(),
        },
    );
    rec
}

#[tokio::test]
async fn a_history_said_to_be_too_long_is_counted_at_another_source() {
    // The sender has 6 USDT transfers up to the block, read here three a page.
    let a = node(Fixtures::open("tron_hist_long")).with_page_size(3);
    let s: [&dyn FactSource; 1] = [&a];
    let other = "apilist.tronscanapi.com";
    // "More than 5" (105 listed, 100 of them left for transfers to itself): true.
    let v = verify_account_recording(&too_long(105, other), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    assert!(v.passed(), "{:#?}", v.gaps);
    // "More than 6" is not.
    let v = verify_account_recording(&too_long(106, other), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.unverified, 1);
    let said = &v.findings[0].detail;
    assert!(
        said.contains("more than 6 transfers") && said.contains("lists fewer"),
        "{said}"
    );
    // Said of the time before a payment: counted up to the block before it, where there are fewer.
    let mut early = too_long(105, other);
    early.long_histories.values_mut().next().unwrap().before = Some(TOP + 1);
    let v = verify_account_recording(&early, &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    // What the busy-wallet check counted already is not asked for again: the lists of
    // `tron_hist_counts` hold every token, and its set has no list of this one alone.
    let a = node(Fixtures::open("tron_hist_counts")).with_page_size(5);
    assert!(
        a.activity_at_least(SENDER, Activity::TokenTransfers, 6, TOP)
            .await
            .unwrap()
    );
    assert!(a.transfers_at_least(SENDER, USDT, 5, TOP).await.unwrap());
    // TronGrid's own word is not checked with TronGrid's lists.
    let v = verify_account_recording(&too_long(105, "api.trongrid.io"), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.unverified, 1);
    assert!(v.findings[0].detail.contains("no other source"));
}

#[tokio::test]
async fn a_busy_wallet_band_the_counts_do_not_support_is_not_verified() {
    let t = Fixtures::open("tron_hist_counts");
    let a = node(t);
    let s: [&dyn FactSource; 1] = [&a];
    // As recorded (counted later): not busy, as TronGrid counts too.
    let v = verify_account_recording(&one_account(24, 8), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    // Recorded as busy: TronGrid lists far fewer.
    let v = verify_account_recording(&one_account(1_500, 8), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.unverified, 1, "{:#?}", v.findings);
    assert!(
        v.findings[0].detail.contains("busy wallet, Medium"),
        "{:#?}",
        v.findings
    );
}

#[tokio::test]
async fn transfers_from_before_contract_results_executed() {
    // June 2018: the node's result holds only the fee, no contract result. A TRX transfer in
    // a block executed (an index that records the result says so too).
    const EARLY: &str = "00b43c3a766b35c2e72fd5c695b46fb8de3f6b271b090cb61ba6ca5b585cb9ec";
    let n = node(Fixtures::open("tron_early"));
    let t = n.tx(EARLY, None).await.unwrap().unwrap();
    assert!(t.success);
    assert_eq!(t.block_height, 40_529);
    assert_eq!(
        t.moves,
        vec![Move {
            kind: TransferKind::Native,
            from: "TBA6CypYJizwA9XdC7Ubgc5F1bxrQ7SqPt".into(),
            to: "TJZA9568grrnpu3JRb2FCtcboHCYhDHkhq".into(),
            token: None,
            amount: 23_648_900_000,
        }]
    );
}

#[tokio::test]
async fn transfers_in_blocks_without_results_executed() {
    // June 2019: two block producers wrote no results: the node gives `ret: [{}]`.
    const JUNE: &str = "c8191d350a6a4e2795803042bc9439dce759c84db87f0be1159241ab06e168f8";
    let t = Fixtures::open("tron_june2019");
    let n = node(t);
    let tx = n.tx(JUNE, None).await.unwrap().unwrap();
    assert!(tx.success);
    assert_eq!(tx.moves.len(), 1);
    assert_eq!(tx.moves[0].amount, 93_000_000);
}

/// Whose key signed a transaction (ADR-0133), worked out from the signature: here the key of
/// Gate's wallet, whose Ethereum address has the same digits (0x0d07…92fe).
#[tokio::test]
async fn a_signature_gives_the_account_of_its_key() {
    const TX: &str = "00b43c3a766b35c2e72fd5c695b46fb8de3f6b271b090cb61ba6ca5b585cb9ec";
    let by = node(Fixtures::open("tron_early")).signer(TX).await.unwrap();
    assert_eq!(by.as_deref(), Some("TBA6CypYJizwA9XdC7Ubgc5F1bxrQ7SqPt"));
}

/// A busy wallet the trace counted from TronGrid's own lists: counted again there, and some of what
/// was counted found at another company's node (ADR-0179). Busy here is what the test says it is: the
/// address has 17 transactions, so a count of 1,000 is not supported, and one below it is.
#[tokio::test]
async fn what_trongrid_counted_is_counted_again_and_said() {
    let t = Fixtures::open("tron_hist_counts");
    let (a, b) = (node(t.clone()), TronNode::zan(t));
    let s: [&dyn FactSource; 2] = [&a, &b];
    let grid = |tx, tokens| {
        let mut rec = one_account(tx, tokens);
        rec.account_sources = Some([(SENDER.to_string(), "api.trongrid.io".to_string())].into());
        rec
    };
    let v = verify_account_recording(&grid(17, 6), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.agreed, 1, "{:#?}", v.findings);
    let note = "counted again from TronGrid's lists";
    assert!(v.notes.iter().any(|n| n.contains(note)), "{:?}", v.notes);
    let v = verify_account_recording(&grid(1_500, 6), &s, 0, &mut |_| {}).await;
    assert_eq!(v.addresses.unverified, 1, "{:#?}", v.findings);
}
