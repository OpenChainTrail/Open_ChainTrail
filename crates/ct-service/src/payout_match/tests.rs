//! On real payments of 23 December 2026: three payments into SideShift on Ethereum, and every
//! payment out of its wallets on Ethereum and Tron from 05:30 to 20:00 UTC, as this app's
//! readers gave them (`tests/fixtures/payout_match`), with the customers' addresses and every
//! transaction id made up. The Bitcoin tests are made up as a whole.

use std::sync::atomic::{AtomicU32, Ordering};

use ct_core::{AccountTx, Amount, BlockRef, Transfer, TransferKind};
use ct_providers::Prices;
use ct_trace::account::testing::MemoryAccount;
use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
use ct_trace::{NoLabels, Seed, TraceConfig, trace_bitcoin};
use serde::Deserialize;

use super::*;
use crate::views::{ListSilent, ListedPaid};

/// 0.96 ether paid in at 12:47:59, and the 1,436.55 USDT SideShift paid out on Tron.
const ETHER_IN: &str = "0x22562bfa644a259de9060763a78817b0ea33460c5618374845ba30d5c20e8784";
const ETHER_OUT: &str = "7bedb688ea7f5cfeacce01d54498f8de2880fdf4c2c191b1eba062bea30c51d2";
/// 3,665.66 USDC paid in at 12:58:11.
const USDC_IN: &str = "0x13cb266d6e60ab0a904b33243e69e69e72de81feacc47459aeb1ccd0611504d6";
/// 0.17 ether paid in at 13:10:47, paid out as 260 USDT on Ethereum.
const SMALL_IN: &str = "0x84cd7e30f2c1b0d452aeb8075d814baa6c813447461715b37ffba0eee423ac40";
/// The day after: all of the hours around the payments are past.
const LATER: u64 = 1_798_120_000;

/// Transaction, block, time, from, to, coin, base units.
type Row = (String, u64, u64, String, String, String, String);

#[derive(Deserialize)]
struct Day {
    /// Time, and what ether, bitcoin and TRX were worth.
    prices: Vec<(u64, f64, f64, f64)>,
    r#in: Vec<Row>,
    out: Vec<Row>,
}

fn day() -> Day {
    let path = "tests/fixtures/payout_match/sideshift-2026-12-23.json";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn paid(row: &Row) -> AccountTx {
    let (hash, block, time, from, to, symbol, raw) = row;
    let chain = if hash.starts_with("0x") {
        Chain::Ethereum
    } else {
        Chain::Tron
    };
    let coin = SwapCoin::ALL.into_iter().find(|c| {
        c.chain() == chain
            && match c {
                SwapCoin::UsdtTron | SwapCoin::UsdtEthereum => symbol == "USDT",
                SwapCoin::UsdcEthereum => symbol == "USDC",
                _ => !symbol.starts_with("USD"),
            }
    });
    let asset = match coin.unwrap().contract() {
        Some(c) => Asset::token(chain, Address::parse(chain, c).unwrap(), symbol, 6),
        None => Asset::native(chain),
    };
    let [from, to] = [from, to].map(|a| Address::parse(chain, a).unwrap());
    AccountTx {
        chain,
        hash: hash.clone(),
        block: Some(BlockRef {
            height: *block,
            hash: format!("{block:064x}"),
            time: *time,
        }),
        tx_index: 0,
        from: from.clone(),
        to: Some(to.clone()),
        success: true,
        fee: 0,
        method: None,
        transfers: vec![Transfer {
            tx_hash: hash.clone(),
            index: 0,
            block_height: *block,
            tx_index: 0,
            time: *time,
            from,
            to,
            amount: Amount::new(raw.parse().unwrap(), asset.decimals),
            kind: if asset.contract.is_some() {
                TransferKind::Token
            } else {
                TransferKind::Native
            },
            asset,
        }],
        bridge_deposits: None,
        internal_unlisted: false,
    }
}

/// Ethereum and Tron as they stood, and what the coins were worth at `time`.
fn chains(time: u64) -> Vec<Box<dyn AccountProvider>> {
    let day = day();
    let price = day
        .prices
        .iter()
        .min_by_key(|p| p.0.abs_diff(time))
        .unwrap();
    let txs = || day.r#in.iter().chain(&day.out).map(paid);
    // The wallet is as busy as it is: a trace ends there.
    let wallet = SwapService::SideShift.pays_from(Chain::Ethereum).unwrap();
    let wallet = Address::parse(Chain::Ethereum, wallet).unwrap();
    let mut ethereum = MemoryAccount::new(txs().filter(|t| t.chain == Chain::Ethereum))
        .with_activity(&wallet, 90_000, 90_000);
    ethereum.prices = Some(Prices {
        own: price.1,
        bitcoin: Some(price.2),
    });
    let mut tron = MemoryAccount::new(txs().filter(|t| t.chain == Chain::Tron));
    tron.chain = Some(Chain::Tron);
    tron.prices = Some(Prices {
        own: price.3,
        bitcoin: None,
    });
    vec![Box::new(ethereum), Box::new(tron)]
}

/// The payments into the service that a trace from the payment `hash` finds.
async fn found_from(hash: &str, labels: &LabelIndex) -> Vec<Deposit> {
    found_on(chains(0)[0].as_ref(), hash, labels).await
}

async fn found_on(chain: &dyn AccountProvider, hash: &str, labels: &LabelIndex) -> Vec<Deposit> {
    let paid_in = paid(day().r#in.iter().find(|r| r.0 == hash).unwrap());
    let recorder = ct_trace::account::testing::AccountRecorder::new(chain);
    let seed = AccountSeed {
        tx_hash: hash.into(),
        to: paid_in.transfers[0].to.clone(),
        token: paid_in.transfers[0].asset.contract.clone(),
        more: Vec::new(),
    };
    let config = AccountTraceConfig::default();
    let report = trace_account(&recorder, labels, seed, config, &mut |_| {})
        .await
        .unwrap();
    let read = recorder.into_recording();
    let found = account_deposits(labels, &report, &read);
    for d in &found {
        assert!(!d.leads.is_empty());
        assert!(d.leads.iter().all(|i| (*i as usize) < report.leads.len()));
    }
    found
}

async fn note(
    accounts: &[Box<dyn AccountProvider>],
    deposits: Vec<Deposit>,
    now: u64,
) -> Vec<PayoutMatchView> {
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts,
        saved: None,
        stopped: &|| false,
    };
    notes(&readers, &LabelIndex::new(), deposits, now).await
}

fn labels(entity: &str, role: &str, address: &str) -> LabelIndex {
    let text = format!(
        "[pack]\nid = \"t\"\ntitle = \"T\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"swap_service\"\nconfidence = \"medium\"\n\n[[group]]\nentity = \"{entity}\"\n\
         role = \"{role}\"\nethereum = [\"{address}\"]\n"
    );
    let mut index = LabelIndex::new();
    index.add_pack_text(&text, "t.toml", "test").unwrap();
    index
}

#[tokio::test]
async fn the_payment_out_on_another_chain_is_named_as_possible() {
    let found = found_from(ETHER_IN, &LabelIndex::new()).await;
    assert_eq!(found.len(), 1);
    let d = &found[0];
    assert_eq!((d.service, d.time), (SwapService::SideShift, 1_798_030_079));
    assert_eq!((d.whole, d.traced), (962_453_353_154_306_900, d.whole));
    let notes = note(&chains(d.time), found, LATER).await;
    let PayoutFound::Named {
        chain,
        tx,
        recipient,
        asset,
        amount,
        traced,
        after,
        percent,
        claim,
        ..
    } = &notes[0].found
    else {
        panic!("{notes:?}")
    };
    assert_eq!((*chain, tx.as_str()), (Chain::Tron, ETHER_OUT));
    assert_eq!(recipient, "TBsWPECXfY9A7aJRWuTkNJfXHcC1EQMp5r");
    assert_eq!(
        (asset.symbol.as_str(), amount.as_str()),
        ("USDT", "1436546048")
    );
    assert_eq!((traced, *after, *percent), (amount, 82, 99));
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = claim.as_ref()
    else {
        panic!("never a fact")
    };
    assert_eq!(heuristic, PAYOUT_MATCH_HEURISTIC);
    assert_eq!(*confidence, ct_core::Confidence::Medium);
    assert!(
        evidence[1].contains("% of what was paid in"),
        "{evidence:?}"
    );
    assert_eq!(notes[0].service, "SideShift");
}

#[tokio::test]
async fn a_token_and_a_payment_out_on_the_same_chain_are_matched_too() {
    for (paid_in, chain, amount, after) in [
        (USDC_IN, Chain::Tron, "3595574406", 67),
        (SMALL_IN, Chain::Ethereum, "260000000", 84),
    ] {
        let found = found_from(paid_in, &LabelIndex::new()).await;
        let accounts = chains(found[0].time);
        let notes = note(&accounts, found, LATER).await;
        match &notes[0].found {
            PayoutFound::Named {
                chain: c,
                amount: a,
                after: s,
                percent,
                ..
            } => assert_eq!((*c, a.as_str(), *s, *percent), (chain, amount, after, 99)),
            other => panic!("{other:?}"),
        }
    }
}

/// One payment out answers one payment in: where two of a trace lead to the same one, by the
/// service's list or by the arithmetic, it is named for neither.
#[tokio::test]
async fn one_payment_out_is_never_named_for_two_payments_in() {
    let mut found = found_from(ETHER_IN, &LabelIndex::new()).await;
    let mut second = found[0].clone();
    second.tx = format!("0x{}", "ab".repeat(32));
    second.time += 10;
    found.push(second);
    let accounts = chains(found[0].time);
    let row = format!("{ETHER_ROW}USDT,tron,1436.546048");
    let list = saved(&[&row], "20:00:00");
    for saved in [Some(&list), None] {
        let readers = Readers {
            bitcoin: &MemoryBitcoin::new([]),
            accounts: &accounts,
            saved,
            stopped: &|| false,
        };
        let one = notes(&readers, &LabelIndex::new(), found[..1].to_vec(), LATER).await;
        assert!(!matches!(one[0].found, PayoutFound::Nothing), "{one:?}");
        let both = notes(&readers, &LabelIndex::new(), found.clone(), LATER).await;
        assert_eq!(both.len(), 2);
        for n in &both {
            assert!(matches!(n.found, PayoutFound::Nothing), "{n:?}");
        }
    }
}

#[tokio::test]
async fn only_the_traced_part_of_the_payment_out_is_said_to_be_the_traced_money() {
    let mut found = found_from(ETHER_IN, &LabelIndex::new()).await;
    found[0].traced = found[0].whole / 4;
    let notes = note(&chains(found[0].time), found, LATER).await;
    match &notes[0].found {
        PayoutFound::Named { amount, traced, .. } => {
            assert_eq!(
                (amount.as_str(), traced.as_str()),
                ("1436546048", "359136512")
            );
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn nothing_is_named_too_soon_or_where_no_payment_fits() {
    let found = found_from(ETHER_IN, &LabelIndex::new()).await;
    let accounts = chains(found[0].time);
    let at = |now: u64| note(&accounts, found.clone(), now);
    let from = found[0].time + PAYOUT_MATCH_WAIT_SECS;
    let early = at(from - 1).await;
    assert!(matches!(early[0].found, PayoutFound::TooSoon { from: f } if f == from));
    let then = at(from).await;
    assert!(
        matches!(then[0].found, PayoutFound::Named { .. }),
        "{then:?}"
    );
    // The same payment of twice the worth: SideShift paid nothing out for it.
    let mut other = found.clone();
    other[0].whole *= 2;
    let none = note(&accounts, other, LATER).await;
    assert!(matches!(none[0].found, PayoutFound::Nothing), "{none:?}");
    // Too small to look.
    let mut small = found.clone();
    small[0].whole /= 100;
    let none = note(&accounts, small, LATER).await;
    assert!(matches!(none[0].found, PayoutFound::Nothing), "{none:?}");
}

#[tokio::test]
async fn a_chain_that_could_not_be_read_is_said() {
    let found = found_from(ETHER_IN, &LabelIndex::new()).await;
    // Without Tron the payment out is not seen, and that is said rather than "none".
    let mut only = chains(found[0].time);
    only.pop();
    let notes = note(&only, found.clone(), LATER).await;
    assert!(
        matches!(&notes[0].found, PayoutFound::NotRead { reason } if reason.contains("Tron")),
        "{notes:?}"
    );
    // Without Ethereum nobody says what the ether was worth.
    let mut only = chains(found[0].time);
    only.remove(0);
    let notes = note(&only, found, LATER).await;
    assert!(
        matches!(&notes[0].found, PayoutFound::NotRead { reason } if reason.contains("Ethereum")),
        "{notes:?}"
    );
}

#[tokio::test]
async fn a_stopped_trace_reads_no_further() {
    let found = found_from(ETHER_IN, &LabelIndex::new()).await;
    let accounts = chains(found[0].time);
    let asked = AtomicU32::new(0);
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts: &accounts,
        saved: None,
        stopped: &|| asked.fetch_add(1, Ordering::SeqCst) > 0,
    };
    assert!(
        notes(&readers, &LabelIndex::new(), found, LATER)
            .await
            .is_empty()
    );
}

/// Two payments into one deposit contract known by its code: both say so.
#[tokio::test]
async fn every_payment_into_a_contract_known_by_its_code_says_so() {
    const CODE: &str = "0x74ff3e8b2a98026d71901829f73a372f9d645b6245b573f06c0d50a451eed98b";
    let day = day();
    let first = paid(day.r#in.iter().find(|r| r.0 == ETHER_IN).unwrap());
    let mut second = first.clone();
    second.hash = format!("0x{}", "5".repeat(64));
    second.tx_index = 1;
    second.transfers[0].tx_hash = second.hash.clone();
    second.transfers[0].tx_index = 1;
    let to = first.transfers[0].to.clone();
    let seed = AccountSeed {
        tx_hash: first.hash.clone(),
        to: to.clone(),
        token: None,
        more: vec![ct_trace::account::AccountStart {
            tx_hash: second.hash.clone(),
            to: to.clone(),
            share: None,
            mixed_in: None,
        }],
    };
    let chain = MemoryAccount::new([first, second]).with_code(&to, CODE);
    let recorder = ct_trace::account::testing::AccountRecorder::new(&chain);
    let built_in = LabelIndex::with_builtin().unwrap();
    let config = AccountTraceConfig::default();
    let report = trace_account(&recorder, &built_in, seed, config, &mut |_| {})
        .await
        .unwrap();
    let found = account_deposits(&built_in, &report, &recorder.into_recording());
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|d| d.by_code), "{found:?}");
}

#[tokio::test]
async fn labels_lead_to_the_service_as_its_known_wallets_do() {
    // A deposit address by its label, though the trace saw no payment on to the service.
    let deposit = "0x6e2a305fff53e5bdbe8734b77feee88535f2c5e5";
    let only = day().r#in.iter().find(|r| r.0 == ETHER_IN).map(paid);
    let only = MemoryAccount::new(only);
    let known = labels("Sideshift", "deposit address", deposit);
    let found = found_on(&only, ETHER_IN, &known).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].service, SwapService::SideShift);
    // Another service's deposit address says nothing.
    let other = labels("Binance", "deposit address", deposit);
    assert!(found_on(&only, ETHER_IN, &other).await.is_empty());
    // A wallet known by its label alone: the payment before it is the one into the service.
    let wallet = SwapService::SideShift.pays_from(Chain::Ethereum).unwrap();
    let known = labels("sideshift.ai", "hot wallet", wallet);
    assert_eq!(found_from(ETHER_IN, &known).await.len(), 1);
}

/// SideShift gives its customers contracts of one code (ADR-0127): a trace ends at one before it
/// paid the coin on, and the payment into it is still one into SideShift.
#[tokio::test]
async fn a_deposit_contract_known_by_its_code_is_the_services() {
    const CODE: &str = "0x74ff3e8b2a98026d71901829f73a372f9d645b6245b573f06c0d50a451eed98b";
    let only = || day().r#in.iter().find(|r| r.0 == ETHER_IN).map(paid);
    let contract = only().unwrap().transfers[0].to.clone();
    let built_in = LabelIndex::with_builtin().unwrap();
    let ends_there = MemoryAccount::new(only()).with_code(&contract, CODE);
    let found = found_on(&ends_there, ETHER_IN, &built_in).await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].service, SwapService::SideShift);
    assert!(found[0].by_code);
    let said = note(&chains(found[0].time), found, LATER).await;
    let PayoutFound::Named { claim, .. } = &said[0].found else {
        panic!("{said:?}")
    };
    let Claim::Inference { evidence, .. } = claim.as_ref() else {
        panic!("never a fact")
    };
    assert!(evidence.iter().any(|e| e.contains("itself likely")));
    // A contract of any other code is no deposit into a service.
    let other = MemoryAccount::new(only()).with_code(&contract, &CODE.replace('7', "8"));
    assert!(found_on(&other, ETHER_IN, &built_in).await.is_empty());
}

/// Bitcoin paid to a deposit address, swept into FixedFloat's wallet, and what the wallet and
/// others paid out around then. Block 1,000 is a time in 2023, before the service is known at
/// these rates, so the blocks lie later.
#[tokio::test]
async fn bitcoin_in_and_bitcoin_out() {
    let wallet = SwapService::FixedFloat.pays_from(Chain::Bitcoin).unwrap();
    let wallet = Address::parse(Chain::Bitcoin, wallet).unwrap();
    let (person, deposit, other) = (addr(1), addr(2), addr(3));
    let block = 160_000;
    let paid_in = tx(
        &txid(2),
        block,
        &[(&txid(1), 0, &person, 10_001_000)],
        &[(&deposit, 10_000_000)],
    );
    let swept = tx(
        &txid(3),
        block + 1,
        &[
            (&txid(2), 0, &deposit, 10_000_000),
            (&txid(9), 0, &other, 5_000),
        ],
        &[(&wallet, 10_004_000)],
    );
    // Its payouts: one for the ether deposit below, one of another size, its own change.
    let out = tx(
        &txid(4),
        block + 1,
        &[(&txid(8), 0, &wallet, 90_000_000)],
        &[
            (&addr(7), 5_966_470),
            (&addr(8), 1_000_000),
            (&wallet, 83_000_000),
        ],
    );
    let txs = [paid_in, swept, out];
    let chain = MemoryBitcoin::new(txs.clone());
    let seed = Seed::Output {
        txid: txid(2),
        vout: 0,
    };
    let report = trace_bitcoin(&chain, &NoLabels, seed, TraceConfig::default(), &mut |_| {})
        .await
        .unwrap();
    let by_id: BTreeMap<_, _> = txs.iter().map(|t| (t.txid.clone(), t.clone())).collect();
    let none = LabelIndex::new();
    let found = bitcoin_deposits(&none, &report, &by_id);
    assert_eq!(found.len(), 1, "{:?}", report.leads);
    assert_eq!(
        (found[0].service, found[0].whole),
        (SwapService::FixedFloat, 10_000_000)
    );
    assert_eq!(
        (found[0].address.clone(), found[0].tx.clone()),
        (deposit, txid(2))
    );

    // Two ether paid in on Ethereum ten minutes before the payout: 3,000 dollars, less half a
    // per cent, at 50,000 dollars a bitcoin.
    let ether_in = Deposit {
        service: SwapService::FixedFloat,
        tx: ETHER_IN.into(),
        time: 1_700_000_000 + block * 600,
        address: Address::parse(Chain::Ethereum, &format!("0x{:040x}", 5)).unwrap(),
        asset: Asset::native(Chain::Ethereum),
        coin: Some(SwapCoin::Ether),
        whole: 2_000_000_000_000_000_000,
        traced: 2_000_000_000_000_000_000,
        leads: vec![0],
        by_code: false,
    };
    let priced = |chain, own, bitcoin| {
        let mut m = MemoryAccount::new([]);
        m.chain = Some(chain);
        m.prices = Some(Prices { own, bitcoin });
        Box::new(m) as Box<dyn AccountProvider>
    };
    let accounts = [
        priced(Chain::Ethereum, 1_500.0, Some(50_000.0)),
        priced(Chain::Tron, 0.27, None),
    ];
    let readers = Readers {
        bitcoin: &chain,
        accounts: &accounts,
        saved: None,
        stopped: &|| false,
    };
    let said = notes(&readers, &none, vec![ether_in], LATER).await;
    match &said[0].found {
        PayoutFound::Named {
            chain,
            tx,
            recipient,
            amount,
            after,
            ..
        } => {
            assert_eq!((*chain, tx), (Chain::Bitcoin, &txid(4)));
            assert_eq!(
                (recipient, amount.as_str()),
                (&addr(7).to_string(), "5966470")
            );
            assert_eq!(*after, 600);
        }
        other => panic!("{other:?}"),
    }
}

/// SideShift's saved list with these rows of 2026-12-23, held without a hole from noon to `to`.
struct List {
    rows: Vec<String>,
    to: &'static str,
}

#[async_trait::async_trait]
impl ct_providers::Transport for List {
    async fn get_text(&self, _: &str, url: &str) -> Result<String, ProviderError> {
        if url.ends_with("/periods.csv") {
            return Ok(format!(
                "from,to,readings\n2026-12-23T12:00:00Z,2026-12-23T{}Z,9\n",
                self.to
            ));
        }
        assert!(url.ends_with("/2026/2026-12-23.csv"), "{url}");
        let head = "createdAt,depositCoin,depositNetwork,depositAmount,settleCoin,settleNetwork,settleAmount";
        Ok(format!("{head}\n{}\n", self.rows.join("\n")))
    }
}

fn saved(rows: &[&str], to: &'static str) -> SavedSwaps {
    let rows = rows
        .iter()
        .map(|r| format!("2026-12-23T{r}"))
        .collect::<Vec<_>>();
    SavedSwaps::with_transport(std::sync::Arc::new(List { rows, to })).since(0)
}

/// The note for the payment `hash` where the list is saved so.
async fn with_list(hash: &str, list: &SavedSwaps, now: u64) -> PayoutFound {
    note_with_list(hash, list, now).await.found
}

async fn note_with_list(hash: &str, list: &SavedSwaps, now: u64) -> PayoutMatchView {
    let found = found_from(hash, &LabelIndex::new()).await;
    let accounts = chains(found[0].time);
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts: &accounts,
        saved: Some(list),
        stopped: &|| false,
    };
    let mut notes = notes(&readers, &LabelIndex::new(), found, now).await;
    assert_eq!(notes.len(), 1);
    notes.remove(0)
}

/// A host that never answers, and how often it was asked.
#[derive(Default)]
struct Blocked(AtomicU32);

#[async_trait::async_trait]
impl ct_providers::Transport for Blocked {
    async fn get_text(&self, _: &str, _: &str) -> Result<String, ProviderError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn a_list_that_does_not_answer_is_waited_for_once_and_said() {
    let blocked = std::sync::Arc::new(Blocked::default());
    let list = SavedSwaps::with_transport(blocked.clone()).since(0);
    let found = found_from(ETHER_IN, &LabelIndex::new()).await;
    let accounts = chains(found[0].time);
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts: &accounts,
        saved: Some(&list),
        stopped: &|| false,
    };
    let deposits = vec![found[0].clone(), found[0].clone(), found[0].clone()];
    let start = tokio::time::Instant::now();
    let said = notes(&readers, &LabelIndex::new(), deposits, LATER).await;
    assert!(start.elapsed().as_secs() <= 11, "{:?}", start.elapsed());
    assert_eq!(blocked.0.load(Ordering::Relaxed), 1);
    assert_eq!(said.len(), 3);
    for s in said {
        // One payment out fits all three: it is named for none.
        assert!(matches!(s.found, PayoutFound::Nothing), "{s:?}");
        assert_eq!(s.list_silent, Some(ListSilent::NotRead));
    }
}

/// The first payment in the list's words, with what the list says was paid out for it.
const ETHER_ROW: &str = "12:47:10.5Z,ETH,ethereum,0.9624533531543069,";

#[tokio::test]
async fn a_swap_of_exactly_the_amount_in_the_services_list_names_the_payment_out() {
    let row = format!("{ETHER_ROW}USDT,tron,1436.546048");
    let list = saved(
        &[&row, "12:47:10Z,ETH,ethereum,0.96,USDT,tron,9"],
        "20:00:00",
    );
    let PayoutFound::Listed {
        coin,
        network,
        amount,
        created,
        over,
        paid,
        claim,
    } = with_list(ETHER_IN, &list, LATER).await
    else {
        panic!("not listed")
    };
    assert_eq!(
        (coin.as_str(), network.as_str(), amount.as_str()),
        ("USDT", "tron", "1436.546048")
    );
    assert_eq!(created, 1_798_030_030);
    assert_eq!(over, None);
    let ListedPaid::Found {
        chain,
        tx,
        amount,
        traced,
        after,
        ..
    } = paid
    else {
        panic!("{paid:?}")
    };
    assert_eq!((chain, tx.as_str()), (Chain::Tron, ETHER_OUT));
    assert_eq!((amount.as_str(), after), ("1436546048", 82));
    assert_eq!(traced, amount);
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = claim.as_ref()
    else {
        panic!("never a fact")
    };
    assert_eq!(heuristic, "service.payout_listed");
    assert_eq!(*confidence, ct_core::Confidence::Medium);
    assert!(evidence.iter().any(|e| e.contains("names no address")));
}

#[tokio::test]
async fn a_payment_out_the_app_cannot_see_is_said_with_the_lists_words() {
    for (out, want) in [
        ("SOL,solana,12.5", "not looked for"),
        ("BTC,bitcoin,0.02", "not looked for"),
        ("ETH,base,1.5", "not read"),
        ("USDT,ethereum,1.5", "none"),
    ] {
        let list = saved(&[&format!("{ETHER_ROW}{out}")], "20:00:00");
        // The arithmetic names a payment in USDT on Tron here: the service's own list goes first.
        let PayoutFound::Listed { coin, paid, .. } = with_list(ETHER_IN, &list, LATER).await else {
            panic!("{out}")
        };
        assert!(out.starts_with(&coin));
        let got = match paid {
            ListedPaid::NotLookedFor => "not looked for",
            ListedPaid::NotRead { reason } if reason.contains("Base") => "not read",
            ListedPaid::Unclear { payments: 0, .. } => "none",
            other => panic!("{other:?}"),
        };
        assert_eq!(got, want, "{out}");
    }
}

#[tokio::test]
async fn where_the_list_cannot_tell_the_arithmetic_is_asked() {
    let row = format!("{ETHER_ROW}USDT,tron,1436.546048");
    let twice = format!("{ETHER_ROW}SOL,solana,12.5");
    // Two swaps of that amount, a list with a hole at that time, no such amount: the arithmetic's
    // answer says each time why it is not the list's.
    for (list, why) in [
        (saved(&[&row, &twice], "20:00:00"), ListSilent::Several),
        (saved(&[&row], "13:00:00"), ListSilent::Hole),
        (saved(&[], "20:00:00"), ListSilent::Absent),
    ] {
        let said = note_with_list(ETHER_IN, &list, LATER).await;
        assert!(matches!(said.found, PayoutFound::Named { .. }), "{said:?}");
        assert_eq!(said.list_silent, Some(why));
    }
    // The list gives the payment out the arithmetic would name another payment in.
    let other = "12:48:00Z,TRX,tron,5000,USDT,tron,1436.546048";
    let found = with_list(ETHER_IN, &saved(&[other], "20:00:00"), LATER).await;
    assert!(matches!(found, PayoutFound::Nothing), "{found:?}");
}

#[tokio::test]
async fn a_list_that_is_still_being_saved_is_worth_another_look() {
    // Twice the payment's worth, so that no payment out fits by arithmetic.
    let mut found = found_from(ETHER_IN, &LabelIndex::new()).await;
    found[0].whole *= 2;
    let accounts = chains(found[0].time);
    let list = saved(&[], "13:30:00");
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts: &accounts,
        saved: Some(&list),
        stopped: &|| false,
    };
    let none = LabelIndex::new();
    let now = found[0].time + PAYOUT_MATCH_WAIT_SECS;
    let said = notes(&readers, &none, found.clone(), now).await;
    assert!(
        matches!(said[0].found, PayoutFound::TooSoon { from } if from > now),
        "{said:?}"
    );
    // A day later the saving has stopped: nothing to wait for.
    let said = notes(&readers, &none, found, LATER).await;
    assert!(matches!(said[0].found, PayoutFound::Nothing), "{said:?}");
}

/// Ether on Base paid into the service's address there: only the list knows that coin.
#[tokio::test]
async fn a_payment_into_the_service_on_a_rollup_is_looked_up_too() {
    let wallet = SwapService::SideShift.pays_from(Chain::Base).unwrap();
    let deposit = Deposit {
        service: SwapService::SideShift,
        tx: format!("0x{:064x}", 7),
        time: 1_798_030_079,
        address: Address::parse(Chain::Base, wallet).unwrap(),
        asset: Asset::native(Chain::Base),
        coin: None,
        whole: 250_000_000_000_000_000,
        traced: 125_000_000_000_000_000,
        leads: vec![0],
        by_code: false,
    };
    let accounts = chains(deposit.time);
    let none = LabelIndex::new();
    for (row, listed) in [
        ("12:47:10Z,ETH,base,0.25,USDT,tron,1436.546048", true),
        ("12:47:10Z,ETH,ethereum,0.25,USDT,tron,1436.546048", false),
    ] {
        let list = saved(&[row], "20:00:00");
        let readers = Readers {
            bitcoin: &MemoryBitcoin::new([]),
            accounts: &accounts,
            saved: Some(&list),
            stopped: &|| false,
        };
        let said = notes(&readers, &none, vec![deposit.clone()], LATER).await;
        assert_eq!(said.len(), 1);
        if let Some(PayoutFound::Listed {
            paid: ListedPaid::Found { traced, .. },
            ..
        }) = said.first().map(|s| &s.found)
        {
            assert_eq!(traced, "718273024");
            assert_eq!(said[0].list_silent, None);
        } else {
            // The arithmetic does not know this coin: what is said is that the list has no row.
            assert!(!listed, "{said:?}");
            assert!(matches!(said[0].found, PayoutFound::NotListed), "{said:?}");
            assert_eq!(said[0].list_silent, Some(ListSilent::Absent));
        }
        // Within the hour the list is not asked yet: when to look again is said.
        let said = notes(&readers, &none, vec![deposit.clone()], deposit.time + 600).await;
        assert!(
            matches!(said[0].found, PayoutFound::TooSoon { .. }),
            "{said:?}"
        );
    }
}

/// USDT on Tron: the list counts the unit the service left at the address the last time.
#[tokio::test]
async fn a_tron_payment_a_unit_below_the_listed_amount_is_found_and_the_difference_said() {
    let usdt = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
    let wallet = SwapService::SideShift.pays_from(Chain::Tron).unwrap();
    let asset = Asset::token(Chain::Tron, usdt, "USDT", 6);
    let deposit = Deposit {
        service: SwapService::SideShift,
        tx: format!("{:064x}", 9),
        time: 1_798_030_079,
        address: Address::parse(Chain::Tron, wallet).unwrap(),
        coin: SwapCoin::of(Chain::Tron, asset.contract.as_ref()),
        asset,
        whole: 3_185_137_198,
        traced: 3_185_137_198,
        leads: vec![0],
        by_code: false,
    };
    let accounts = chains(deposit.time);
    let none = LabelIndex::new();
    for (rows, want) in [
        (
            vec!["12:47:10Z,USDT,tron,3185.137199,SOL,solana,12.5"],
            Some("1"),
        ),
        (
            vec!["12:47:10Z,USDT,tron,3185.137198,SOL,solana,12.5"],
            None,
        ),
    ] {
        let list = saved(&rows, "20:00:00");
        let readers = Readers {
            bitcoin: &MemoryBitcoin::new([]),
            accounts: &accounts,
            saved: Some(&list),
            stopped: &|| false,
        };
        let said = notes(&readers, &none, vec![deposit.clone()], LATER).await;
        let PayoutFound::Listed { over, claim, .. } = &said[0].found else {
            panic!("{said:?}")
        };
        assert_eq!(over.as_deref(), want);
        let Claim::Inference { evidence, .. } = claim.as_ref() else {
            panic!("{claim:?}")
        };
        let told = evidence
            .iter()
            .any(|e| e.contains("0.000001 USDT more than this payment"));
        assert_eq!(told, want.is_some(), "{evidence:?}");
    }
}

/// The UI's demo traces into SideShift: the first payment of the saved day, whose payment out is
/// named by arithmetic, and the last, with a made-up row of the service's list for it.
/// `CT_WRITE_UI_FIXTURES=1` writes the files; otherwise they must be what this code gives, so the
/// screen is tested on the service's own output.
#[tokio::test]
async fn the_demo_traces_into_sideshift_are_what_the_service_gives() {
    demo(ETHER_IN, None, "synthetic-eth_trace_payout_match.json").await;
    let row = "13:09:40Z,ETH,ethereum,0.17388254,USDT,ethereum,260";
    let list = saved(&[row], "20:00:00");
    demo(
        SMALL_IN,
        Some(&list),
        "synthetic-eth_trace_payout_listed.json",
    )
    .await;
}

async fn demo(hash: &str, list: Option<&SavedSwaps>, file: &str) {
    let paid_in = paid(day().r#in.iter().find(|r| r.0 == hash).unwrap());
    let accounts = chains(paid_in.transfers[0].time);
    let wallet = SwapService::SideShift.pays_from(Chain::Ethereum).unwrap();
    let labels = labels("SideShift", "hot wallet", wallet);
    let recorder = ct_trace::account::testing::AccountRecorder::new(accounts[0].as_ref());
    let seed = AccountSeed {
        tx_hash: hash.into(),
        to: paid_in.transfers[0].to.clone(),
        token: None,
        more: Vec::new(),
    };
    let config = AccountTraceConfig::default();
    let report = trace_account(&recorder, &labels, seed, config, &mut |_| {})
        .await
        .unwrap();
    let read = recorder.into_recording();
    let found = account_deposits(&labels, &report, &read);
    let readers = Readers {
        bitcoin: &MemoryBitcoin::new([]),
        accounts: &accounts,
        saved: list,
        stopped: &|| false,
    };
    let payout_matches = notes(&readers, &labels, found, LATER).await;
    assert_eq!(payout_matches.len(), 1);
    let view = crate::views::AccountTraceView {
        graph: ct_trace::account::graph::build(&report),
        report,
        generated_at: LATER,
        data: None,
        lookalike: None,
        busy_start: None,
        label_notes: None,
        swap_payees: Vec::new(),
        pays_into: Vec::new(),
        fee_payer: Vec::new(),
        swaps: Vec::new(),
        payout_matches,
        start_payers: Vec::new(),
    };
    let text = serde_json::to_string_pretty(&view).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures")
        .join(file);
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        kept, text,
        "run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo trace again"
    );
}
