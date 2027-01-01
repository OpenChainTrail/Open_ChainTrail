//! On made-up payments: the forms of the notes, the services' wallets and the coins' contracts are the real
//! ones, every other address, id and amount is invented.

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{AccountTx, Asset, ScriptType, TxOutput};
use ct_providers::{Prices, Transport};
use ct_trace::account::testing::{MemoryAccount, atx};
use ct_trace::testing::{MemoryBitcoin, addr, tx};
use ct_trace::{Seed, TraceConfig, trace_bitcoin};

use super::*;

const HEIGHT: u64 = 161_700;
/// The time of that block in the made-up chain.
const AT: u64 = 1_700_000_000 + HEIGHT * 600;
const LATER: u64 = AT + 86_400;

/// Made-up Bitcoin transaction `n`.
fn txid(n: u32) -> String {
    format!("b41d6e{n:02x}").repeat(8)
}

fn wallet(a: &str) -> Address {
    Address::parse(Chain::Bitcoin, a).unwrap()
}

fn on_tron(n: u8) -> Address {
    Address::tron_from_hex(&format!("41{}", format!("{n:02x}").repeat(20))).unwrap()
}

fn on_ethereum(n: u8) -> Address {
    let text = format!("0x{}", format!("{n:02x}").repeat(20));
    Address::parse(Chain::Ethereum, &text).unwrap()
}

fn payer(chain: Chain) -> Address {
    Address::parse(chain, bridgers_payer(chain).unwrap()).unwrap()
}

fn dollar(symbol: &str, chain: Chain, contract: &str) -> Asset {
    Asset {
        chain,
        contract: Some(Address::parse(chain, contract).unwrap()),
        symbol: symbol.into(),
        decimals: 6,
    }
}

fn usdt() -> Asset {
    dollar("USDT", Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")
}

fn with_note(mut t: UtxoTx, note: &str) -> UtxoTx {
    let hex: String = note.bytes().map(|b| format!("{b:02x}")).collect();
    let push = match note.len() {
        n @ ..=75 => format!("{n:02x}"),
        n => format!("4c{n:02x}"),
    };
    t.outputs.push(TxOutput {
        index: t.outputs.len() as u32,
        address: None,
        value: 0,
        script_type: ScriptType::OpReturn,
        script_pubkey: format!("6a{push}{hex}"),
    });
    t
}

/// 0.05 BTC paid to an address that pays 0.04 of it into Bridgers with this note.
fn paid_in(note: &str) -> Vec<UtxoTx> {
    let (a, b, change) = (addr(1), addr(2), addr(3));
    vec![
        tx(
            &txid(11),
            HEIGHT - 5,
            &[(&txid(1), 0, &a, 5_010_000)],
            &[(&b, 5_000_000)],
        ),
        with_note(
            tx(
                &txid(12),
                HEIGHT,
                &[(&txid(11), 0, &b, 5_000_000)],
                &[
                    (&wallet(BRIDGERS_PAID_AT[0]), 4_000_000),
                    (&change, 990_000),
                ],
            ),
            note,
        ),
    ]
}

/// 0.03 BTC paid out by Bridgers with this note, its change back to itself.
fn paid_out(note: &str) -> Vec<UtxoTx> {
    let its = wallet(BRIDGERS_PAYS_FROM);
    vec![
        tx(
            &txid(20),
            HEIGHT - 9,
            &[(&txid(1), 0, &addr(9), 9_010_000)],
            &[(&its, 9_000_000)],
        ),
        with_note(
            tx(
                &txid(21),
                HEIGHT,
                &[(&txid(20), 0, &its, 9_000_000)],
                &[(&addr(4), 3_000_000), (&its, 5_999_000)],
            ),
            note,
        ),
    ]
}

/// A pack that names the service's wallets, so that a trace stops there.
fn labels() -> LabelIndex {
    let text = format!(
        "[pack]\nid = \"b\"\ntitle = \"b\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"swap_service\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"Bridgers\"\n\
         bitcoin = [\"{}\", \"{}\", \"{BRIDGERS_PAYS_FROM}\"]\n",
        BRIDGERS_PAID_AT[0], BRIDGERS_PAID_AT[1]
    );
    let mut index = LabelIndex::new();
    index.add_pack_text(&text, "b.toml", "test").unwrap();
    index
}

async fn traced(
    txs: &[UtxoTx],
    start: (u32, u32),
    direction: Direction,
) -> (TraceReport, BTreeMap<String, UtxoTx>) {
    let chain = MemoryBitcoin::new(txs.to_vec());
    let seed = Seed::Output {
        txid: txid(start.0),
        vout: start.1,
    };
    let config = TraceConfig {
        direction,
        max_hops: TraceConfig::usual_hops(direction),
        max_txs: TraceConfig::usual_txs(direction, 1),
        ..TraceConfig::default()
    };
    let report = trace_bitcoin(&chain, &labels(), seed, config, &mut |_| {}).await;
    let txs = txs.iter().map(|t| (t.txid.clone(), t.clone())).collect();
    (report.unwrap(), txs)
}

/// A payment of `amount` base units, `after` seconds from the Bitcoin payment's block.
fn pays(n: u32, from: &Address, to: &Address, asset: Asset, amount: u128, after: i64) -> AccountTx {
    let mut t = atx(
        n,
        100 + u64::from(n),
        0,
        from,
        0,
        &[(from.clone(), to.clone(), asset, amount)],
    );
    t.chain = from.chain();
    let hash = format!("7c0de5{n:02x}").repeat(8);
    t.hash = match t.chain {
        Chain::Tron => hash,
        _ => format!("0x{hash}"),
    };
    t.transfers[0].tx_hash = t.hash.clone();
    let time = AT.checked_add_signed(after).unwrap();
    t.block.as_mut().unwrap().time = time;
    t.transfers[0].time = time;
    t
}

struct NoOne;

#[async_trait]
impl Transport for NoOne {
    async fn get_text(&self, _: &str, url: &str) -> ct_providers::Result<String> {
        panic!("a request this note must not make: {url}")
    }
}

/// The chains with these payments; a bitcoin is worth 100,000 dollars and an ether 4,000.
fn chains(ethereum: Vec<AccountTx>, tron: Vec<AccountTx>) -> Vec<Box<dyn AccountProvider>> {
    let mut e = MemoryAccount::new(ethereum);
    e.prices = Some(Prices {
        own: 4_000.0,
        bitcoin: Some(100_000.0),
    });
    vec![
        Box::new(e),
        Box::new(MemoryAccount::new(tron).with_chain(Chain::Tron)),
    ]
}

async fn said(
    payments: Vec<Payment>,
    accounts: Vec<Box<dyn AccountProvider>>,
    now: u64,
) -> Vec<SwapView> {
    let near = NearLedger::with_transport(Arc::new(NoOne));
    let thor = ThorNode::with_transport(Arc::new(NoOne));
    let bitcoin = MemoryBitcoin::new([]);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    notes(&readers, payments, now).await
}

fn out(v: &SwapView) -> &SwapOutView {
    match &v.record {
        SwapStatus::Recorded { outs, .. } if outs.len() == 1 => &outs[0],
        other => panic!("{other:?}"),
    }
}

fn order() -> String {
    format!("aB3:to:USDT(TRON):{}", on_tron(7))
}

/// The note of the forward payment with these payments of the service's wallet on Tron.
async fn forward(paid: &[(u128, i64)], now: u64) -> SwapOutView {
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let (from, to) = (payer(Chain::Tron), on_tron(7));
    let list = paid.iter().enumerate();
    let list = list.map(|(i, (a, s))| pays(i as u32, &from, &to, usdt(), *a, *s));
    let v = said(payments(&report, &txs), chains(vec![], list.collect()), now).await;
    assert_eq!(v.len(), 1);
    out(&v[0]).clone()
}

#[tokio::test]
async fn bitcoin_paid_in_is_followed_to_the_usdt_paid_out_on_tron() {
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let found = payments(&report, &txs);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0].paid;
    assert_eq!(
        (d.tx.clone(), d.whole, d.traced),
        (txid(12), 4_000_000, 4_000_000)
    );
    assert_eq!(d.leads.len(), 1);
    // 0.04 BTC are 4,000 dollars.
    let o = forward(&[(3_940_000_000, 95)], LATER).await;
    assert_eq!(
        (o.chain, o.recipient.as_str()),
        (Some(Chain::Tron), on_tron(7).as_str())
    );
    // The note names no amount.
    assert_eq!((o.recorded.as_str(), o.decimals), ("", None));
    let SwapSeen::Paid {
        amount,
        matched: Some(m),
        ..
    } = &o.shown
    else {
        panic!("{:?}", o.shown)
    };
    assert_eq!(
        (amount.as_str(), m.seconds, m.before),
        ("3940000000", 95, false)
    );
    assert_eq!(m.payer, payer(Chain::Tron).to_string());
    assert!(o.tx.is_some());
}

#[tokio::test]
async fn a_payment_is_named_only_when_one_fits() {
    let reason = |o: &SwapOutView| match &o.shown {
        SwapSeen::Unclear { reason } => reason.clone(),
        other => panic!("{other:?}"),
    };
    let two = forward(&[(3_940_000_000, 95), (3_950_000_000, 4_000)], LATER).await;
    assert!(reason(&two).contains("more than one payment"));
    let other = forward(&[(2_000_000_000, 95)], LATER).await;
    assert!(reason(&other).contains("no payment that fits the note in the hours after it"));
    let soon = forward(&[], AT + 60).await;
    assert!(reason(&soon).contains("yet"));
    assert!(two.tx.is_none() && other.tx.is_none() && soon.tx.is_none());
}

/// Two orders to the same address and one payment out that fits both: it is named for neither.
#[tokio::test]
async fn one_payment_out_is_never_named_for_two_payments_in() {
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let mut found = payments(&report, &txs);
    let mut second = found[0].clone();
    second.paid.tx = txid(13);
    second.at = second.at.map(|t| t + 3_000);
    found.push(second);
    let paid = |n, after| {
        let (from, to) = (payer(Chain::Tron), on_tron(7));
        pays(n, &from, &to, usdt(), 3_940_000_000, after)
    };
    let v = said(found.clone(), chains(vec![], vec![paid(1, 600)]), LATER).await;
    for note in &v {
        let SwapSeen::Unclear { reason } = &out(note).shown else {
            panic!("{note:?}")
        };
        assert!(reason.contains("another payment of this trace"), "{reason}");
        assert!(out(note).tx.is_none());
    }
}

#[tokio::test]
async fn another_senders_payment_of_the_same_amount_is_not_the_services() {
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let paid = pays(1, &on_tron(5), &on_tron(7), usdt(), 3_940_000_000, 95);
    let v = said(payments(&report, &txs), chains(vec![], vec![paid]), LATER).await;
    assert!(matches!(out(&v[0]).shown, SwapSeen::Unclear { .. }));
}

#[tokio::test]
async fn ether_is_valued_at_its_own_price() {
    let note = format!("q:to:ETH:{}", on_ethereum(7));
    let (report, txs) = traced(&paid_in(&note), (11, 0), Direction::Forward).await;
    let ether = Asset::native(Chain::Ethereum);
    // One ether is 4,000 dollars.
    let paid = pays(
        1,
        &payer(Chain::Ethereum),
        &on_ethereum(7),
        ether,
        985 * 10u128.pow(15),
        60,
    );
    let v = said(payments(&report, &txs), chains(vec![paid], vec![]), LATER).await;
    assert!(matches!(&out(&v[0]).shown, SwapSeen::Paid { asset, .. } if asset.symbol == "ETH"));
}

#[tokio::test]
async fn without_a_price_nothing_is_named_and_the_note_still_says_where() {
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let paid = pays(
        1,
        &payer(Chain::Tron),
        &on_tron(7),
        usdt(),
        3_940_000_000,
        95,
    );
    let accounts: Vec<Box<dyn AccountProvider>> = vec![
        Box::new(MemoryAccount::new([])),
        Box::new(MemoryAccount::new([paid]).with_chain(Chain::Tron)),
    ];
    let v = said(payments(&report, &txs), accounts, LATER).await;
    let o = out(&v[0]);
    assert_eq!(o.recipient, on_tron(7).to_string());
    assert!(
        matches!(&o.shown, SwapSeen::NotRead { reason } if reason.contains("bitcoin was worth")),
        "{:?}",
        o.shown
    );
}

#[tokio::test]
async fn coins_the_rule_was_not_tested_on_are_said_and_not_searched() {
    for (note, chain_name, says) in [
        (
            "q:to:SOL:So11111111111111111111111111111111",
            "Solana",
            "does not read",
        ),
        (
            "q:to:USDC(BASE):0x0707070707070707070707070707070707070707",
            "Base",
            "not tested",
        ),
    ] {
        let (report, txs) = traced(&paid_in(note), (11, 0), Direction::Forward).await;
        let v = said(payments(&report, &txs), vec![], LATER).await;
        let o = out(&v[0]);
        assert_eq!(o.chain_name, chain_name);
        assert!(matches!(&o.shown, SwapSeen::NotRead { reason } if reason.contains(says)));
    }
}

#[tokio::test]
async fn a_payment_without_the_note_or_to_another_wallet_says_nothing() {
    let (report, txs) = traced(&paid_in("hello"), (11, 0), Direction::Forward).await;
    assert_eq!(payments(&report, &txs), []);
    let mut other = paid_in(&order());
    other[1].outputs[0].address = Some(addr(8));
    let (report, txs) = traced(&other, (11, 0), Direction::Forward).await;
    assert_eq!(payments(&report, &txs), []);
}

/// A trace that starts at the payment into the service itself.
#[tokio::test]
async fn the_start_itself_may_be_the_payment_in() {
    let (report, txs) = traced(&paid_in(&order()), (12, 0), Direction::Forward).await;
    let found = payments(&report, &txs);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].paid.whole, found[0].paid.traced),
        (4_000_000, 4_000_000)
    );
}

fn origin() -> String {
    format!("from:3050.25USDT(TRON):{}", on_tron(6))
}

#[tokio::test]
async fn bitcoin_paid_out_is_followed_back_to_the_usdt_paid_in() {
    let (report, txs) = traced(&paid_out(&origin()), (21, 0), Direction::Backward).await;
    let found = payments(&report, &txs);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].paid.whole, found[0].paid.traced),
        (3_000_000, 3_000_000)
    );
    // Paid to an address made for it: the note names who paid, not where.
    let paid = pays(1, &on_tron(6), &on_tron(5), usdt(), 3_050_250_000, -400);
    let other = pays(2, &on_tron(6), &on_tron(4), usdt(), 3_000_000_000, -300);
    let v = said(found, chains(vec![], vec![paid, other]), LATER).await;
    assert!(v[0].back);
    let o = out(&v[0]);
    assert_eq!((o.recorded.as_str(), o.decimals), ("305025", Some(2)));
    let SwapSeen::Paid {
        amount,
        matched: Some(m),
        ..
    } = &o.shown
    else {
        panic!("{:?}", o.shown)
    };
    assert_eq!(
        (amount.as_str(), m.seconds, m.before),
        ("3050250000", 400, true)
    );
    assert_eq!(m.payer, on_tron(6).to_string());
    assert_eq!(m.payee, Some(on_tron(5).to_string()));
}

#[tokio::test]
async fn a_note_of_the_other_direction_is_not_read() {
    let (report, txs) = traced(&paid_out(&order()), (21, 0), Direction::Backward).await;
    assert_eq!(payments(&report, &txs), []);
    let (report, txs) = traced(&paid_in(&origin()), (11, 0), Direction::Forward).await;
    assert_eq!(payments(&report, &txs), []);
}

/// The UI's two demo traces, forward and backward.
#[tokio::test]
async fn the_demo_traces_are_what_the_service_gives() {
    let view =
        |report: TraceReport, txs: &BTreeMap<String, UtxoTx>, swaps| crate::views::TraceView {
            start_payers: crate::start_payment::bitcoin_payers(&report, txs),
            output_values: crate::start_payment::bitcoin_output_values(&report, txs),
            graph: ct_trace::graph::build(&report),
            report,
            generated_at: LATER,
            data: None,
            label_notes: None,
            payout_chains: Vec::new(),
            swap_vaults: Vec::new(),
            splits: Vec::new(),
            pays_into: Vec::new(),
            swaps,
            payout_matches: Vec::new(),
        };
    let (report, txs) = traced(&paid_in(&order()), (11, 0), Direction::Forward).await;
    let paid = pays(
        1,
        &payer(Chain::Tron),
        &on_tron(7),
        usdt(),
        3_940_000_000,
        95,
    );
    let swaps = said(payments(&report, &txs), chains(vec![], vec![paid]), LATER).await;
    super::super::tests::as_the_demo_keeps_it(
        "synthetic-btc_trace_bridgers",
        &view(report, &txs, swaps),
    );
    let (report, txs) = traced(&paid_out(&origin()), (21, 0), Direction::Backward).await;
    let paid = pays(1, &on_tron(6), &on_tron(5), usdt(), 3_050_250_000, -400);
    let swaps = said(payments(&report, &txs), chains(vec![], vec![paid]), LATER).await;
    super::super::tests::as_the_demo_keeps_it(
        "synthetic-btc_trace_bridgers_back",
        &view(report, &txs, swaps),
    );
}

// ---- Orders on Tron (ADR-0177) ----

fn contract() -> Address {
    Address::parse(Chain::Tron, ct_core::BRIDGERS_TRON).unwrap()
}

/// 5,000 USDT to a wallet that pays 4,000 of them into the service's contract.
fn paid_into_the_contract() -> Vec<AccountTx> {
    let (a, b) = (on_tron(1), on_tron(2));
    vec![
        pays(40, &a, &b, usdt(), 5_000_000_000, -600),
        pays(41, &b, &contract(), usdt(), 4_000_000_000, 0),
    ]
}

fn order_for(coin: &str, address: &Address, paid: u128, least: u128) -> ct_core::BridgersOrder {
    let note = bridgers_note(&format!("q:to:{coin}:{address}"));
    let Some(BridgersNote::To { coin: wanted, .. }) = note else {
        panic!("{coin}")
    };
    ct_core::BridgersOrder {
        token: usdt().contract,
        paid,
        coin: wanted,
        asked: format!("{coin}|app|0.01"),
        address: address.to_string(),
        least,
    }
}

async fn tron_trace(txs: Vec<AccountTx>) -> AccountTraceReport {
    let text = format!(
        "[pack]\nid = \"b\"\ntitle = \"b\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"bridge\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"Bridgers\"\ntron = [\"{}\"]\n",
        contract()
    );
    let mut labels = LabelIndex::new();
    labels.add_pack_text(&text, "b.toml", "test").unwrap();
    let seed = ct_trace::account::AccountSeed {
        tx_hash: txs[0].hash.clone(),
        to: on_tron(2),
        token: usdt().contract,
        more: Vec::new(),
    };
    let chain = MemoryAccount::new(txs).with_chain(Chain::Tron);
    let config = ct_trace::account::AccountTraceConfig::default();
    let report = ct_trace::account::trace_account(&chain, &labels, seed, config, &mut |_| {}).await;
    report.unwrap()
}

/// The notes of that trace, with these orders in the payment's transaction and these payments on the chains.
async fn ordered(
    orders: Vec<ct_core::BridgersOrder>,
    ethereum: Vec<AccountTx>,
    more_on_tron: Vec<AccountTx>,
    now: u64,
) -> Vec<SwapView> {
    let mut txs = paid_into_the_contract();
    let paid = txs[1].hash.clone();
    let report = tron_trace(txs.clone()).await;
    let found = account_payments(&report);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].paid.leads.len(), 1);
    txs.extend(more_on_tron);
    let mut tron = MemoryAccount::new(txs).with_chain(Chain::Tron);
    tron.orders.insert(paid, orders);
    let accounts: Vec<Box<dyn AccountProvider>> =
        vec![Box::new(MemoryAccount::new(ethereum)), Box::new(tron)];
    let near = NearLedger::with_transport(Arc::new(NoOne));
    let thor = ThorNode::with_transport(Arc::new(NoOne));
    let bitcoin = MemoryBitcoin::new([]);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    order_notes(&readers, found, now).await
}

fn usdt_on_ethereum() -> Asset {
    dollar(
        "USDT",
        Chain::Ethereum,
        "0xdac17f958d2ee523a2206206994597c13d831ec7",
    )
}

/// Either of the two wallets the service has paid from on Ethereum.
#[tokio::test]
async fn usdt_paid_into_the_contract_is_followed_to_ethereum() {
    let to = on_ethereum(7);
    for payer in ct_core::bridgers_order_payers(Chain::Ethereum) {
        let from = Address::parse(Chain::Ethereum, payer).unwrap();
        let paid = pays(1, &from, &to, usdt_on_ethereum(), 3_990_000_000, 101);
        let order = order_for("USDT(ERC20)", &to, 4_000_000_000, 3_990_000_000);
        let v = ordered(vec![order], vec![paid], vec![], LATER).await;
        let o = out(&v[0]);
        assert_eq!((o.recorded.as_str(), o.decimals), ("3990000000", Some(6)));
        let SwapSeen::Paid {
            amount,
            matched: Some(m),
            ..
        } = &o.shown
        else {
            panic!("{:?}", o.shown)
        };
        assert_eq!((amount.as_str(), m.seconds), ("3990000000", 101));
        assert_eq!(m.payer, *payer);
    }
}

/// On Tron the contract itself pays; what anybody else sent the address is not the service's.
#[tokio::test]
async fn on_tron_only_the_service_s_own_payment_is_named() {
    let to = on_tron(7);
    let order = || order_for("USDT(TRON)", &to, 4_000_000_000, 3_990_000_000);
    let by = |n, from: &Address| pays(n, from, &to, usdt(), 3_990_000_000, 90);
    let v = ordered(vec![order()], vec![], vec![by(1, &contract())], LATER).await;
    assert!(matches!(&out(&v[0]).shown, SwapSeen::Paid { .. }));
    let v = ordered(vec![order()], vec![], vec![by(1, &on_tron(9))], LATER).await;
    assert!(
        matches!(&out(&v[0]).shown, SwapSeen::Unclear { reason } if reason.contains("no payment"))
    );
    let v = ordered(vec![order()], vec![], vec![], AT + 60).await;
    assert!(matches!(&out(&v[0]).shown, SwapSeen::Unclear { reason } if reason.contains("yet")));
    let two = vec![by(1, &contract()), by(2, &contract())];
    let v = ordered(vec![order()], vec![], two, LATER).await;
    assert!(
        matches!(&out(&v[0]).shown, SwapSeen::Unclear { reason } if reason.contains("more than one"))
    );
    assert!(out(&v[0]).tx.is_none());
}

#[tokio::test]
async fn an_order_of_another_payment_or_twice_the_same_says_nothing() {
    let to = on_ethereum(7);
    let of = |paid| order_for("USDT(ERC20)", &to, paid, 3_990_000_000);
    for orders in [
        vec![],
        vec![of(4_000_000_001)],
        vec![of(4_000_000_000), of(4_000_000_000)],
    ] {
        let v = ordered(orders, vec![], vec![], LATER).await;
        assert!(matches!(v[0].record, SwapStatus::NoRecord));
    }
}

#[tokio::test]
async fn an_order_for_a_coin_not_tested_is_said_and_not_searched() {
    for (coin, to, says) in [
        ("TRX", on_tron(7), "not tested"),
        ("USDT(BSC)", on_ethereum(7), "does not read"),
    ] {
        let order = order_for(coin, &to, 4_000_000_000, 12_000);
        let v = ordered(vec![order], vec![], vec![], LATER).await;
        let o = out(&v[0]);
        assert_eq!((o.recorded.as_str(), o.decimals), ("", None));
        assert!(matches!(&o.shown, SwapSeen::NotRead { reason } if reason.contains(says)));
    }
}

/// The UI's demo of an order on Tron.
#[tokio::test]
async fn the_demo_of_an_order_is_what_the_service_gives() {
    let to = on_ethereum(7);
    let from = Address::parse(
        Chain::Ethereum,
        ct_core::bridgers_order_payers(Chain::Ethereum)[0],
    )
    .unwrap();
    let paid = pays(1, &from, &to, usdt_on_ethereum(), 3_990_000_000, 101);
    let order = order_for("USDT(ERC20)", &to, 4_000_000_000, 3_990_000_000);
    let swaps = ordered(vec![order], vec![paid], vec![], LATER).await;
    super::super::tests::as_the_demo_keeps_it("synthetic-swap_bridgers_order", &swaps);
}
