//! On real payments of 16 and 24 December 2026: the answers of NEAR's ledger saved under
//! `ct-providers/tests/fixtures/near`, the Ethereum and Tron transactions as this app's readers
//! gave them and the Bitcoin transactions as mempool.space gave them, under
//! `tests/fixtures/swaps`.

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{Amount, EntityCategory};
use ct_providers::Transport;
use ct_trace::account::testing::MemoryAccount;
use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
use ct_trace::{Seed, TraceConfig, trace_bitcoin};

use super::super::tests::{account_tx, as_the_demo_keeps_it, btc, node};
use super::*;

const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
/// 720.183388 USDT paid to an address made for the payment, and what that address passed on.
const PAID_IN: &str = "0xe82da1bd1b72ad1ff21ad61baa417db2606bf3e28b10059d149d2236adf24875";
const MADE_FOR_IT: &str = "0x8c7c9118dd197d97e4eb33f783e899330a7f1285";
/// What the service's wallet paid for it on Tron, and to whom.
const PAID_OUT: &str = "99c04b742ec84ea54ec2c951501e291ce996d89404364c6bb0b304cd9b544ef0";
const RECIPIENT: &str = "TPngVF5XQuUYRgKe2pSwK4mkvWAbuEywt3";
/// 0.01399 BTC paid in on 24 December and unspent hours later.
const RESTING: &str = "f0ba067b81886d4c27976aa1ca4e95785b5f7a2886bf91c605bfebd32218c1e8";
const RESTING_AT: &str = "bc1q0cu6cqp5ss8ulqr5kw8pgpacfpw36g3yshwszs";

/// The saved answers of one set; any other request fails the test.
struct Saved(&'static str);

#[async_trait]
impl Transport for Saved {
    async fn get_text(&self, _: &str, url: &str) -> ct_providers::Result<String> {
        panic!("a request the note must not make: {url}")
    }

    async fn post_json_text(&self, _: &str, url: &str, body: &str) -> ct_providers::Result<String> {
        let dir = format!(
            "{}/../ct-providers/tests/fixtures/near",
            env!("CARGO_MANIFEST_DIR")
        );
        let index = std::fs::read_to_string(format!("{dir}/{}.index.json", self.0)).unwrap();
        let index: BTreeMap<String, String> = serde_json::from_str(&index).unwrap();
        let file = index
            .get(&format!("POST {url} {body}"))
            .unwrap_or_else(|| panic!("a request the note must not make: {url} {body}"));
        Ok(std::fs::read_to_string(format!("{dir}/{file}")).unwrap())
    }
}

/// A ledger that answers every request with the same text.
struct Always(&'static str);

#[async_trait]
impl Transport for Always {
    async fn get_text(&self, _: &str, _: &str) -> ct_providers::Result<String> {
        unreachable!()
    }
    async fn post_json_text(&self, _: &str, _: &str, _: &str) -> ct_providers::Result<String> {
        Ok(self.0.into())
    }
}

/// A ledger that never answers.
struct Silent;

#[async_trait]
impl Transport for Silent {
    async fn get_text(&self, _: &str, _: &str) -> ct_providers::Result<String> {
        unreachable!()
    }
    async fn post_json_text(&self, _: &str, _: &str, _: &str) -> ct_providers::Result<String> {
        std::future::pending().await
    }
}

fn eth(a: &str) -> Address {
    Address::parse(Chain::Ethereum, a).unwrap()
}

fn usdt() -> Asset {
    Asset::token(Chain::Ethereum, eth(USDT), "USDT", 6)
}

/// A pack that names an address as the service's, as the label data does.
fn labels(address: &str) -> LabelIndex {
    let text = format!(
        "[pack]\nid = \"n\"\ntitle = \"n\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"swap_service\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"NEAR Intents\"\n\
         ethereum = [\"{address}\"]\n"
    );
    let mut index = LabelIndex::new();
    index.add_pack_text(&text, "n.toml", "test").unwrap();
    index
}

/// The notes with the ledger's answers from `ledger` and the given transactions on the chains.
async fn said(
    ledger: impl Transport + 'static,
    payments: Vec<Payment>,
    bitcoin: &[UtxoTx],
    accounts: Vec<Box<dyn AccountProvider>>,
) -> Vec<SwapView> {
    let near = NearLedger::with_transport(Arc::new(ledger));
    let (thor, bitcoin) = (node(), MemoryBitcoin::new(bitcoin.to_vec()));
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    notes(&readers, payments).await
}

fn tron(txs: impl IntoIterator<Item = ct_core::AccountTx>) -> Vec<Box<dyn AccountProvider>> {
    vec![Box::new(MemoryAccount::new(txs).with_chain(Chain::Tron))]
}

/// A payment into the service as a trace gives it.
fn payment(id: &str, asset: Asset, whole: u128, at: u64) -> Payment {
    let address = match asset.chain {
        Chain::Bitcoin => Address::parse(Chain::Bitcoin, RESTING_AT).unwrap(),
        _ => eth(MADE_FOR_IT),
    };
    Payment {
        id: id.into(),
        at,
        from: vec![eth(&format!("0x{:040x}", 7))],
        rests: false,
        paid: Deposit {
            tx: id.split('@').next().unwrap().into(),
            address,
            asset,
            whole,
            traced: whole,
            leads: vec![0],
            labelled: true,
        },
    }
}

fn paid_in_usdt() -> Payment {
    payment(PAID_IN, usdt(), 720_183_388, 1_797_422_531)
}

/// The payments out of a note that has a record.
fn outs(v: &SwapView) -> &[SwapOutView] {
    match &v.record {
        SwapStatus::Recorded { outs, .. } => outs,
        other => panic!("{other:?}"),
    }
}

/// A chain whose list of payments takes longer than the ledger is given.
struct Slow(MemoryAccount);

#[async_trait]
impl AccountProvider for Slow {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn chain(&self) -> Chain {
        self.0.chain()
    }
    async fn tip_height(&self) -> ct_providers::Result<u64> {
        self.0.tip_height().await
    }
    async fn account(&self, a: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
        self.0.account(a).await
    }
    async fn history(
        &self,
        a: &Address,
        t: Option<&Address>,
        c: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.history(a, t, c).await
    }
    async fn tx(&self, h: &str) -> ct_providers::Result<ct_core::AccountTx> {
        self.0.tx(h).await
    }
    async fn recent(
        &self,
        a: &Address,
        c: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.recent(a, c).await
    }
    async fn payments_between(
        &self,
        asked: &PaymentsAsked,
    ) -> ct_providers::Result<ct_providers::Payments> {
        tokio::time::sleep(LEDGER_TIME + Duration::from_secs(1)).await;
        self.0.payments_between(asked).await
    }
}

/// The saved answers, each after a moment.
struct Soon(Saved);

#[async_trait]
impl Transport for Soon {
    async fn get_text(&self, n: &str, url: &str) -> ct_providers::Result<String> {
        self.0.get_text(n, url).await
    }
    async fn post_json_text(&self, n: &str, url: &str, b: &str) -> ct_providers::Result<String> {
        tokio::time::sleep(Duration::from_millis(50)).await;
        self.0.post_json_text(n, url, b).await
    }
}

/// What one payment's chain takes is not the ledger's time: the next payment is still read.
#[tokio::test(start_paused = true)]
async fn a_slow_chain_leaves_the_ledger_its_time_for_the_next_payment() {
    let slow = MemoryAccount::new([account_tx("tron-99c04b74")]).with_chain(Chain::Tron);
    let two = vec![paid_in_usdt(), paid_in_usdt()];
    let notes = said(Soon(Saved("to_tron")), two, &[], vec![Box::new(Slow(slow))]).await;
    assert!(matches!(outs(&notes[0])[0].shown, SwapSeen::Paid { .. }));
    // The second is on record too; its chain had no time left, and that is what is said.
    let SwapSeen::NotRead { reason } = &outs(&notes[1])[0].shown else {
        panic!("{notes:?}")
    };
    assert_eq!(reason, "Tron did not answer in time");
}

#[tokio::test]
async fn usdt_gathered_by_the_service_is_followed_to_its_payment_on_tron() {
    let chain = MemoryAccount::new([account_tx("eth-e82da1bd"), account_tx("eth-7ddde843")]);
    let seed = AccountSeed {
        tx_hash: PAID_IN.into(),
        to: eth(MADE_FOR_IT),
        token: Some(eth(USDT)),
        more: Vec::new(),
    };
    let none = LabelIndex::new();
    let config = AccountTraceConfig::default();
    let report = trace_account(&chain, &none, seed, config, &mut |_| {}).await;
    let report = report.unwrap();
    // The trace ends at the service's wallet, which this test's empty label data does not name.
    assert_eq!(report.leads.len(), 1);
    let end = report.leads[0].address.as_ref().unwrap();
    assert_eq!(end.as_str(), INTENTS_TREASURY_EVM);

    let found = account_payments(&none, &report);
    assert_eq!(found.len(), 1, "{found:?}");
    let p = &found[0];
    assert_eq!((p.id.as_str(), p.at), (PAID_IN, 1_797_422_531));
    assert_eq!(p.paid.address, eth(MADE_FOR_IT));
    assert_eq!((p.paid.whole, p.paid.traced), (720_183_388, 720_183_388));
    assert_eq!(p.paid.leads, [0]);

    let tron = tron([account_tx("tron-99c04b74")]);
    let notes = said(Saved("to_tron"), found, &[], tron).await;
    assert_eq!(notes.len(), 1);
    let v = &notes[0];
    assert_eq!((v.service.as_str(), v.unspent), ("NEAR Intents", false));
    let SwapStatus::Recorded {
        pending, outs, tx, ..
    } = &v.record
    else {
        panic!("{v:?}")
    };
    assert!(!pending);
    assert_eq!(
        tx.as_deref(),
        Some("HrcHv8Exhc6AkDpM67hFNJJFrjt37WmwYKTyiSUne5jz")
    );
    assert_eq!(outs.len(), 1);
    let o = &outs[0];
    assert_eq!(
        (o.chain, o.recipient.as_str()),
        (Some(Chain::Tron), RECIPIENT)
    );
    assert_eq!((o.symbol.as_str(), o.decimals), ("USDT", Some(6)));
    assert_eq!(o.recorded, "719348028");
    assert_eq!((o.tx.as_deref(), o.refund), (Some(PAID_OUT), false));
    let SwapSeen::Paid {
        amount,
        traced,
        confirmed,
        matched: Some(m),
        ..
    } = &o.shown
    else {
        panic!("{o:?}")
    };
    // 0.482371 USDT less than the ledger states, 18 seconds after it.
    assert_eq!((amount.as_str(), traced), ("718865657", amount));
    assert!(confirmed);
    assert_eq!((m.payer.as_str(), m.seconds), (INTENTS_TREASURY_TRON, 18));
}

#[tokio::test]
async fn a_trace_that_stops_at_the_address_made_for_the_payment_asks_about_that_payment() {
    // A made-up payment before the real one, so that the made address is not where it starts.
    let before = {
        let mut tx = account_tx("eth-7ddde843");
        let real = account_tx("eth-e82da1bd");
        let sender = real.transfers.last().unwrap().from.clone();
        tx.hash = format!("0x{:064x}", 1);
        let block = tx.block.as_mut().unwrap();
        (block.height, block.time) = (26_642_000, 1_797_413_000);
        let t = &mut tx.transfers[0];
        t.tx_hash.clone_from(&tx.hash);
        (t.from, t.to) = (eth(&format!("0x{:040x}", 7)), sender);
        (t.block_height, t.time) = (26_642_000, 1_797_413_000);
        t.amount = Amount::new(720_183_388, 6);
        tx
    };
    let mut real = account_tx("eth-e82da1bd");
    real.transfers.retain(|t| t.to == eth(MADE_FOR_IT));
    let sender = real.transfers[0].from.clone();
    let chain = MemoryAccount::new([before, real, account_tx("eth-7ddde843")]);
    let seed = AccountSeed {
        tx_hash: format!("0x{:064x}", 1),
        to: sender.clone(),
        token: Some(eth(USDT)),
        more: Vec::new(),
    };
    let labels = labels(INTENTS_TREASURY_EVM);
    let config = AccountTraceConfig::default();
    let report = trace_account(&chain, &labels, seed, config, &mut |_| {}).await;
    let report = report.unwrap();
    // One deposit is no pattern by itself; the label of the wallet it is passed on to is.
    let end = &report.leads[0];
    assert_eq!(end.category, Some(EntityCategory::SwapService), "{end:?}");
    let found = account_payments(&labels, &report);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].id, PAID_IN);
    assert_eq!(found[0].paid.address, eth(MADE_FOR_IT));
    assert_eq!(found[0].from, [sender]);
    // Another transfer of the same transaction to it is a payment of its own; the same one followed in two
    // parts is one.
    let mut two = report.clone();
    let mut other = two.flows[0].clone();
    other.tx_hash = PAID_IN.into();
    other.from = found[0].from[0].clone();
    other.to = eth(MADE_FOR_IT);
    (other.transfer_amount, other.amount) = (50, 20);
    two.flows.push(other.clone());
    other.amount = 30;
    two.flows.push(other);
    let all = account_payments(&labels, &two);
    let mut amounts: Vec<_> = all.iter().map(|p| (p.paid.whole, p.paid.traced)).collect();
    amounts.sort_unstable();
    assert_eq!(
        amounts,
        [(50, 50), (found[0].paid.whole, found[0].paid.traced)]
    );
    // Backward, nothing is looked for.
    let mut back = report.clone();
    back.direction = Direction::Backward;
    assert!(account_payments(&labels, &back).is_empty());
}

/// The UI's two demo traces into NEAR Intents, on the real payments alone: USDT on Ethereum the
/// service gathered and paid out on Tron, and a coin on Bitcoin still unspent when it had paid.
#[tokio::test]
async fn the_demo_traces_are_what_the_service_gives() {
    let chain = MemoryAccount::new([account_tx("eth-e82da1bd"), account_tx("eth-7ddde843")]);
    let seed = AccountSeed {
        tx_hash: PAID_IN.into(),
        to: eth(MADE_FOR_IT),
        token: Some(eth(USDT)),
        more: Vec::new(),
    };
    let labels = labels(INTENTS_TREASURY_EVM);
    let config = AccountTraceConfig::default();
    let report = trace_account(&chain, &labels, seed, config, &mut |_| {}).await;
    let report = report.unwrap();
    let found = account_payments(&labels, &report);
    let out = tron([account_tx("tron-99c04b74")]);
    let swaps = said(Saved("to_tron"), found, &[], out).await;
    assert!(matches!(outs(&swaps[0])[0].shown, SwapSeen::Paid { .. }));
    let view = crate::views::AccountTraceView {
        graph: ct_trace::account::graph::build(&report),
        report,
        generated_at: 1_797_450_000,
        data: None,
        lookalike: None,
        busy_start: None,
        label_notes: None,
        swap_payees: Vec::new(),
        pays_into: Vec::new(),
        fee_payer: Vec::new(),
        payout_matches: Vec::new(),
        swaps,
        start_payers: Vec::new(),
    };
    as_the_demo_keeps_it("synthetic-eth_trace_near_intents", &view);

    let (report, txs) = resting().await;
    let now = 1_798_160_000;
    let found = bitcoin_payments(&LabelIndex::new(), &report, &txs, now);
    let out = tron([account_tx("tron-b680116f")]);
    let swaps = said(Saved("waiting"), found, &[], out).await;
    assert!(swaps[0].unspent);
    let view = crate::views::TraceView {
        start_payers: crate::start_payment::bitcoin_payers(&report, &txs),
        output_values: crate::start_payment::bitcoin_output_values(&report, &txs),
        graph: ct_trace::graph::build(&report),
        report,
        generated_at: now,
        data: None,
        label_notes: None,
        payout_chains: Vec::new(),
        swap_vaults: Vec::new(),
        splits: Vec::new(),
        pays_into: Vec::new(),
        payout_matches: Vec::new(),
        swaps,
    };
    as_the_demo_keeps_it("synthetic-btc_trace_near_intents", &view);
}

/// A forward trace from the real coin that lies unspent at the bridge.
async fn resting() -> (TraceReport, BTreeMap<String, UtxoTx>) {
    let coin = btc("btc-f0ba067b");
    let chain = MemoryBitcoin::new([coin.clone()]);
    let seed = Seed::Output {
        txid: RESTING.into(),
        vout: 0,
    };
    let (none, config) = (LabelIndex::new(), TraceConfig::default());
    let report = trace_bitcoin(&chain, &none, seed, config, &mut |_| {}).await;
    (report.unwrap(), BTreeMap::from([(RESTING.into(), coin)]))
}

#[tokio::test]
async fn an_unspent_coin_the_bridge_holds_was_paid_out_long_ago() {
    let (report, txs) = resting().await;
    assert_eq!(report.leads[0].kind, LeadKind::AtRest);
    let paid = txs[RESTING].block.as_ref().unwrap().time;
    let found = bitcoin_payments(&LabelIndex::new(), &report, &txs, paid + 9 * 3_600);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].rests);
    assert_eq!(found[0].id, format!("{RESTING}@0"));

    let tron = tron([account_tx("tron-b680116f")]);
    let notes = said(Saved("waiting"), found, &[], tron).await;
    assert_eq!(notes.len(), 1);
    assert!(notes[0].unspent);
    assert_eq!(notes[0].address, RESTING_AT);
    assert_eq!(notes[0].leads, [0]);
    let o = &outs(&notes[0])[0];
    assert_eq!(o.recipient, "TTDhEs5EzJQANFj5hixt6KYbnyN2YvRoxL");
    assert!(matches!(&o.shown, SwapSeen::Paid { amount, .. } if amount == "682294831"));

    // After two weeks at rest it is not one the service still has to use, and nothing is asked.
    let later = bitcoin_payments(&LabelIndex::new(), &report, &txs, paid + 15 * 86_400);
    assert!(later.is_empty());
}

#[tokio::test]
async fn an_unspent_coin_the_bridge_does_not_hold_stays_at_rest() {
    let (report, txs) = resting().await;
    let now = report.leads[0].first_time.unwrap() + 3_600;
    let found = bitcoin_payments(&LabelIndex::new(), &report, &txs, now);
    // `{"f0ba…@0":null}`, as the contract answers for a coin that is not its own.
    let text = format!("{{\"{RESTING}@0\":null}}");
    let answer = format!("{{\"result\":{{\"result\":{:?}}}}}", text.as_bytes());
    let notes = said(Always(answer.leak()), found.clone(), &[], vec![]).await;
    assert!(notes.is_empty(), "{notes:?}");
    // A bridge that could not be asked: nothing is known against "at rest".
    let failed = said(Always("no answer"), found.clone(), &[], vec![]).await;
    assert!(failed.is_empty(), "{failed:?}");
    // An address of another form is none of the bridge's.
    let mut other = report.clone();
    other.leads[0].address =
        Address::parse(Chain::Bitcoin, "1C6XJtNXiuXvk4oUAVMkKF57CRpaTrN5Ra").ok();
    other.leads[0].category = None;
    assert!(bitcoin_payments(&LabelIndex::new(), &other, &txs, now).is_empty());
}

#[tokio::test]
async fn a_payment_out_on_bitcoin_is_the_transaction_the_ledger_names() {
    let id = "0xd983b3c8ee6a5a258937f9593e6894879594a3b1d8d4b72562047513ed025328";
    let p = payment(id, usdt(), 90_000_000, 1_797_422_495);
    let real = btc("btc-2a85569f");
    let notes = said(
        Saved("to_bitcoin"),
        vec![p.clone()],
        std::slice::from_ref(&real),
        vec![],
    )
    .await;
    let o = &outs(&notes[0])[0];
    assert_eq!(o.tx.as_ref(), Some(&real.txid));
    assert_eq!((o.symbol.as_str(), o.recorded.as_str()), ("BTC", "203367"));
    let SwapSeen::Paid {
        amount,
        matched: None,
        ..
    } = &o.shown
    else {
        panic!("{o:?}")
    };
    assert_eq!(amount, "202473", "less the cost of the Bitcoin transaction");
    // A transaction that does not pay the stated address is said as that.
    let mut other = real;
    other.outputs.remove(0);
    let notes = said(Saved("to_bitcoin"), vec![p], &[other], vec![]).await;
    let o = &outs(&notes[0])[0];
    assert!(matches!(o.shown, SwapSeen::Differs { .. }), "{o:?}");
}

/// What the note finds on Bitcoin for a withdrawal of 100,000 sats an hour ago through the
/// service's first bridge, whose transaction the ledger does not name. `after`: how many
/// strangers' payments the address got after the wallet's.
async fn by_its_first_bridge(after: usize) -> (Option<String>, SwapSeen) {
    let (wallet, to) = (
        Address::parse(Chain::Bitcoin, INTENTS_OLD_TREASURY_BTC).unwrap(),
        addr(9),
    );
    let mut txs = vec![tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &wallet, 200_000)],
        &[(&to, 99_000), (&wallet, 100_000)],
    )];
    for i in 0..after {
        let id = txid(i as u32 + 2);
        let from = [(txid(901), i as u32, addr(8), 99_500)];
        let from = from.each_ref().map(|(t, v, a, n)| (t.as_str(), *v, a, *n));
        txs.push(tx(&id, 101 + i as u64, &from, &[(&to, 99_400)]));
    }
    let at = txs[0].block.as_ref().unwrap().time - 60;
    let o = IntentsOut {
        tx: "t".into(),
        at,
        token: "nep141:btc.omft.near".into(),
        amount: 100_000,
        decimals: Some(8),
        to: IntentsTo::Unread,
        paid_by: None,
    };
    let (thor, near) = (node(), NearLedger::with_transport(Arc::new(Silent)));
    let bitcoin = MemoryBitcoin::new(txs);
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &[],
        further: &[],
    };
    on_bitcoin(&readers, &o, to.as_str(), &paid_in_usdt().paid).await
}

#[tokio::test]
async fn an_unnamed_payment_on_bitcoin_is_the_wallets_own_on_a_page_that_reaches_back() {
    for after in [0, 23] {
        let (found, seen) = by_its_first_bridge(after).await;
        assert_eq!(found, Some(txid(1)), "{after}: {seen:?}");
        assert!(
            matches!(&seen, SwapSeen::Paid { amount, matched: Some(m), .. }
                if amount == "99000" && m.seconds == 60),
            "{seen:?}"
        );
    }
    // A full page that ends after the withdrawal: what is not on it may be the payment.
    for after in [24, 25, 40] {
        let (found, seen) = by_its_first_bridge(after).await;
        assert_eq!(found, None);
        assert!(
            matches!(&seen, SwapSeen::Unclear { reason } if reason.contains("too often")),
            "{after}: {seen:?}"
        );
    }
}

/// The real payment out with other payments of the same wallet to the same address: amount and
/// seconds after the real one.
async fn seen_with(others: &[(u128, u64)]) -> SwapOutView {
    let real = account_tx("tron-99c04b74");
    let more = others.iter().enumerate().map(|(i, (amount, later))| {
        let mut tx = real.clone();
        tx.hash = format!("{:064x}", i + 1);
        let block = tx.block.as_mut().unwrap();
        (block.height, block.time) = (block.height + later / 3, block.time + later);
        let t = &mut tx.transfers[0];
        t.tx_hash.clone_from(&tx.hash);
        (t.block_height, t.time) = (t.block_height + later / 3, t.time + later);
        t.amount = Amount::new(*amount, 6);
        tx
    });
    let chain = tron(std::iter::once(real.clone()).chain(more.collect::<Vec<_>>()));
    let notes = said(Saved("to_tron"), vec![paid_in_usdt()], &[], chain).await;
    outs(&notes[0])[0].clone()
}

#[tokio::test]
async fn which_payment_is_meant_is_said_only_when_one_fits() {
    // Beside a larger one, a much smaller one, a later one that fits less well, and one after
    // the two hours: the real one.
    let o = seen_with(&[
        (900_000_000, 30),
        (100_000_000, 60),
        (717_000_000, 1_200),
        (719_000_000, 8_000),
    ])
    .await;
    assert_eq!(o.tx.as_deref(), Some(PAID_OUT));
    // A later one as near as the first, or nearer: either could be it.
    for amount in [718_865_657, 719_000_000] {
        let o = seen_with(&[(amount, 600)]).await;
        assert_eq!(o.tx, None);
        assert!(
            matches!(&o.shown, SwapSeen::Unclear { reason } if reason.contains("more than one")),
            "{o:?}"
        );
    }
    // Nothing the wallet paid to that address.
    let notes = said(Saved("to_tron"), vec![paid_in_usdt()], &[], tron([])).await;
    let o = &outs(&notes[0])[0];
    assert!(
        matches!(&o.shown, SwapSeen::Unclear { reason } if reason.contains("no payment")),
        "{o:?}"
    );
    // A list that is not whole decides nothing; one that fails is said as not read.
    assert!(choose(Chain::Tron, 100, &[(100, 1)], false).is_err());
    let failing = MemoryAccount::new([account_tx("tron-99c04b74")])
        .with_chain(Chain::Tron)
        .with_failing(&Address::parse(Chain::Tron, RECIPIENT).unwrap());
    let notes = said(
        Saved("to_tron"),
        vec![paid_in_usdt()],
        &[],
        vec![Box::new(failing)],
    )
    .await;
    let o = &outs(&notes[0])[0];
    assert!(matches!(o.shown, SwapSeen::NotRead { .. }), "{o:?}");
}

#[test]
fn a_payment_out_is_the_first_that_fits_and_never_above_what_was_withdrawn() {
    let later = 2 * TOGETHER_SECS;
    let among = |paid: &[(u128, u64)]| payout_of(1_000, paid);
    assert_eq!(among(&[]), Ok(None));
    assert_eq!(among(&[(1_001, 1), (899, 2)]), Ok(None));
    assert_eq!(among(&[(1_001, 1), (900, 2), (899, 3)]), Ok(Some(1)));
    assert_eq!(among(&[(999, 10), (950, later)]), Ok(Some(0)));
    assert_eq!(among(&[(999, 10), (999, later)]), Err(()));
    assert_eq!(among(&[(950, 10), (999, later)]), Err(()));
    // An earlier withdrawal of a little more, paid out after this one was made: its payment
    // comes first and nearest, and this one's right after it.
    assert_eq!(among(&[(999, 10), (995, 25)]), Err(()));
    assert_eq!(among(&[(999, 10), (995, 10 + TOGETHER_SECS)]), Err(()));
    assert_eq!(among(&[(999, 10), (995, 11 + TOGETHER_SECS)]), Ok(Some(0)));
}

#[tokio::test]
async fn what_the_ledger_does_not_settle_is_said_as_that() {
    // An account that held other money of the same coin.
    let id = "0x9e30b118d5fca2cd3cb2240dd6309c4299f5ab7ae3d5784912352f15456b5c9e";
    let ether = Asset::native(Chain::Ethereum);
    let p = payment(id, ether.clone(), 15_000_000_000_000_000, 1_738_481_915);
    let notes = said(Saved("own_account"), vec![p.clone()], &[], vec![]).await;
    let SwapStatus::Mixed { account, .. } = &notes[0].record else {
        panic!("{notes:?}")
    };
    assert_eq!(account, "hoangvietanh.near");
    // No credit of the payment, an answer that cannot be read, and none at all.
    let empty = said(Always(r#"{"transfers":[]}"#), vec![p.clone()], &[], vec![]).await;
    assert!(matches!(empty[0].record, SwapStatus::NoRecord));
    let bad = said(Always("{"), vec![p.clone()], &[], vec![]).await;
    assert!(matches!(bad[0].record, SwapStatus::NotRead { .. }));
}

#[tokio::test(start_paused = true)]
async fn a_ledger_that_never_answers_does_not_hold_the_trace() {
    let start = Instant::now();
    let many: Vec<Payment> = (0..3).map(|_| paid_in_usdt()).collect();
    let notes = said(Silent, many, &[], vec![]).await;
    assert_eq!(notes.len(), 3);
    for v in &notes {
        assert!(
            matches!(&v.record, SwapStatus::NotRead { reason } if reason.contains("in time")),
            "{v:?}"
        );
    }
    assert!(start.elapsed() <= CHAINS_TIME, "{:?}", start.elapsed());
}

#[test]
fn only_a_coin_that_returns_to_who_paid_it_was_given_back() {
    let me = format!("0x{:040x}", 7);
    let mut p = paid_in_usdt();
    let out = |token: &str| IntentsOut {
        tx: "t".into(),
        at: 0,
        token: token.into(),
        amount: 1,
        decimals: None,
        to: IntentsTo::Unread,
        paid_by: None,
    };
    let same = out(&format!("nep141:eth-{USDT}.omft.near"));
    let (eth_chain, base) = (Some(Chain::Ethereum), Some(Chain::Base));
    assert!(given_back(
        &p,
        &same,
        eth_chain,
        &me.to_uppercase().replace('X', "x")
    ));
    assert!(
        !given_back(&p, &same, eth_chain, MADE_FOR_IT),
        "someone else"
    );
    assert!(!given_back(
        &p,
        &out("nep141:eth.omft.near"),
        eth_chain,
        &me
    ));
    assert!(!given_back(&p, &same, base, &me), "on another chain");
    p.from.clear();
    assert!(!given_back(&p, &same, eth_chain, &me));
}

#[test]
fn a_coin_without_a_known_symbol_is_named_by_its_contract() {
    assert_eq!(symbol("nep141:tron.omft.near"), "TRX");
    let long = symbol("nep141:eth-0x6982508145454ce325ddbe47a25d4ec3d2311933.omft.near");
    assert_eq!(long, "token 0x698250…1933");
    assert_eq!(symbol("nep141:x.near"), "token x.near");
}
