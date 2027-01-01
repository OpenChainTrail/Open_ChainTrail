//! On real payments of 22 December 2026 (Bitcoin block 981,172 and the payments out for
//! them): the THORChain node's answers saved under `ct-providers/tests/fixtures/thornode`, the
//! Bitcoin transactions as mempool.space gave them and the Ethereum and Tron transactions as
//! this app's readers gave them, under `tests/fixtures/swaps`.

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{AccountTx, EntityCategory};
use ct_providers::Transport;
use ct_providers::esplora::parse_tx_json;
use ct_trace::account::testing::MemoryAccount;
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
use ct_trace::{Seed, TraceConfig, trace_bitcoin};

use super::*;

/// Bitcoin paid into the network's vault and paid out as ether.
const BTC_TO_ETH: &str = "2cc9b437e2d4a82f81834641577167d1cd86c674077d701e6a1204403e6357b5";
/// Bitcoin paid in without a memo of its own, part swapped to Zcash and part given back.
const BTC_PART_BACK: &str = "795978a4e51e18b1b4d3e1b92e4203a4f6ffb53142a22ed48671fbc48a340c89";
/// USDC on Ethereum paid in and paid out as bitcoin.
const ETH_TO_BTC: &str = "0xcf6d94523dbe783f3dd85efe535931a2792164b520edc14d329a1a84f41fed0b";
const VAULT: &str = "bc1q62jdkwdwxhuxrtdz85e2gftc50fshnf3u7ze8w";
const ROUTER: &str = "0xd37bbe5744d730a1d98d8dc97c42f0ca46ad7146";
const USDC: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/swaps/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub(super) fn btc(name: &str) -> UtxoTx {
    parse_tx_json(&fixture(name)).unwrap()
}

pub(super) fn account_tx(name: &str) -> AccountTx {
    serde_json::from_str(&fixture(name)).unwrap()
}

/// The node's saved answers, by the transaction id a request ends in; any other request
/// fails the test.
struct SavedNode;

#[async_trait]
impl Transport for SavedNode {
    async fn get_text(&self, _source: &str, url: &str) -> ct_providers::Result<String> {
        let dir = format!(
            "{}/../ct-providers/tests/fixtures/thornode",
            env!("CARGO_MANIFEST_DIR")
        );
        let index: BTreeMap<String, String> = serde_json::from_str(
            &std::fs::read_to_string(format!("{dir}/status.index.json")).unwrap(),
        )
        .unwrap();
        match index.get(url) {
            Some(file) => Ok(std::fs::read_to_string(format!("{dir}/{file}")).unwrap()),
            // As the node answers for a payment it never observed.
            None if url.contains("/thorchain/tx/status/") => Ok(
                r#"{"stages":{"inbound_observed":{"started":false,"final_count":0,"completed":false}}}"#
                    .into(),
            ),
            None => panic!("a request the swap note must not make: {url}"),
        }
    }
}

pub(super) fn node() -> ThorNode {
    ThorNode::with_transport(Arc::new(SavedNode))
}

/// A NEAR ledger no test here may ask.
struct NoLedger;

#[async_trait]
impl Transport for NoLedger {
    async fn get_text(&self, _source: &str, url: &str) -> ct_providers::Result<String> {
        panic!("a request this note must not make: {url}")
    }
}

fn no_ledger() -> NearLedger {
    NearLedger::with_transport(Arc::new(NoLedger))
}

/// A pack that labels the addresses as THORChain's, as the built-in pack does.
fn labels(chain: &str, addresses: &[&str]) -> LabelIndex {
    let list: Vec<String> = addresses.iter().map(|a| format!("\"{a}\"")).collect();
    let text = format!(
        "[pack]\nid = \"synthetic-demo\"\ntitle = \"THORChain\"\nsource = \"https://example.org\"\nlicence = \"test\"\n\
         category = \"bridge\"\nconfidence = \"high\"\n\n[[group]]\nentity = \"THORChain\"\n\
         role = \"vault address\"\n{chain} = [{}]\n",
        list.join(", ")
    );
    let mut index = LabelIndex::new();
    index
        .add_pack_text(&text, "synthetic-demo.toml", "test")
        .unwrap();
    index
}

/// A real transaction with made-up transactions that pay for its inputs, so a trace can
/// start one step before it.
fn with_payers(real: &UtxoTx) -> Vec<UtxoTx> {
    let mut txs = vec![real.clone()];
    for i in &real.inputs {
        let (prev, to) = (i.prev_txid.as_ref().unwrap(), i.address.as_ref().unwrap());
        let filler = addr(200);
        let mut outputs: Vec<(&Address, u64)> =
            (0..i.prev_vout).map(|_| (&filler, 1_000)).collect();
        outputs.push((to, i.value));
        let total: u64 = outputs.iter().map(|o| o.1).sum();
        let mut payer = tx(
            prev,
            real.block.as_ref().map_or(900_000, |b| b.height) - 1,
            &[(&txid(1), 0, &addr(201), total + 500)],
            &outputs,
        );
        // One block before the real payment, by the clock too.
        if let (Some(b), Some(at)) = (payer.block.as_mut(), real.block.as_ref()) {
            b.time = at.time - 600;
        }
        txs.push(payer);
    }
    txs
}

/// A forward trace from the coin that pays the real transaction's first input.
async fn traced(real: &UtxoTx, labels: &LabelIndex) -> (TraceReport, BTreeMap<String, UtxoTx>) {
    let txs = with_payers(real);
    let chain = MemoryBitcoin::new(txs.clone());
    let first = &real.inputs[0];
    let seed = Seed::Output {
        txid: first.prev_txid.clone().unwrap(),
        vout: first.prev_vout,
    };
    let report = trace_bitcoin(&chain, labels, seed, TraceConfig::default(), &mut |_| {})
        .await
        .unwrap();
    (
        report,
        txs.into_iter().map(|t| (t.txid.clone(), t)).collect(),
    )
}

fn recorded(v: &SwapView) -> (&str, bool, &[SwapOutView]) {
    match &v.record {
        SwapStatus::Recorded {
            memo,
            pending,
            outs,
            ..
        } => (memo, *pending, outs),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn bitcoin_paid_into_a_labelled_vault_is_followed_to_the_ether_paid_out() {
    let real = btc("btc-2cc9b437");
    let labels = labels("bitcoin", &[VAULT]);
    let (report, txs) = traced(&real, &labels).await;
    // The trace itself ends at the vault, by its label, as before.
    let at_vault: Vec<_> = report
        .leads
        .iter()
        .filter(|l| l.address.as_ref().is_some_and(|a| a.as_str() == VAULT))
        .collect();
    assert_eq!(at_vault.len(), 1);
    assert_eq!(at_vault[0].category, Some(EntityCategory::Bridge));

    let found = bitcoin_deposits(&labels, &report, &txs);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(d.tx, BTC_TO_ETH);
    assert_eq!(d.whole, 191_800_000);
    assert!(d.labelled);
    // The traced coin is one of the two the payment spent: a part of the payment.
    assert!(d.traced > 0 && d.traced < d.whole, "{}", d.traced);

    let ethereum: Vec<Box<dyn AccountProvider>> =
        vec![Box::new(MemoryAccount::new([account_tx("eth-220e5041")]))];
    let bitcoin = MemoryBitcoin::new([]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &ethereum,
        further: &[],
    };
    let notes = notes(&readers, found.clone()).await;
    assert_eq!(notes.len(), 1);
    let v = &notes[0];
    assert_eq!(v.service, "THORChain");
    assert_eq!(v.address, VAULT);
    assert_eq!(v.amount, "191800000");
    let (memo, pending, outs) = recorded(v);
    assert!(memo.starts_with("=:e:0x445eED1Ac16c0669c182fF2174E37cea7A069e65:"));
    assert!(!pending);
    assert_eq!(outs.len(), 1);
    let o = &outs[0];
    assert_eq!(o.chain, Some(Chain::Ethereum));
    assert_eq!(o.recipient, "0x445eED1Ac16c0669c182fF2174E37cea7A069e65");
    assert_eq!(
        o.tx.as_deref(),
        Some("0x220e5041b3dc804d30e004490cc835147da761deec197a4467565b5ec0963ba7")
    );
    assert!(!o.refund);
    assert_eq!(o.symbol, "ETH");
    assert_eq!(o.recorded, "5893605699");
    match &o.shown {
        SwapSeen::Paid {
            asset,
            amount,
            traced,
            time,
            confirmed,
            names_deposit,
            matched,
        } => {
            assert!(matched.is_none(), "the record names the transaction");
            assert_eq!(asset.symbol, "ETH");
            assert_eq!(amount, "58936056990000000000");
            // The traced part of the payment in, as the same part of what was paid out.
            let expected = 58_936_056_990_000_000_000u128 * d.traced / d.whole;
            assert_eq!(traced, &expected.to_string());
            assert_eq!(*time, Some(1_797_944_363));
            assert!(confirmed);
            assert_eq!(*names_deposit, None);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_vault_no_label_names_is_found_by_the_payments_own_memo() {
    let real = btc("btc-2182d856");
    let none = LabelIndex::new();
    let (report, txs) = traced(&real, &none).await;
    let found = bitcoin_deposits(&none, &report, &txs);
    // Only the payment to the vault; the transaction's change carries the same memo, and the
    // network's record is not of it (checked below).
    let vault: Vec<_> = found
        .iter()
        .filter(|d| d.address.as_str() == VAULT)
        .collect();
    assert_eq!(vault.len(), 1, "{found:?}");
    assert!(!vault[0].labelled);
    assert_eq!(vault[0].whole, 299_990_000);
    assert_eq!(vault[0].traced, 299_990_000, "the one coin spent, whole");

    let tron: Vec<Box<dyn AccountProvider>> = vec![Box::new(
        MemoryAccount::new([account_tx("tron-1866ba56")]).with_chain(Chain::Tron),
    )];
    let bitcoin = MemoryBitcoin::new([]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &tron,
        further: &[],
    };
    let notes = notes(&readers, found).await;
    assert_eq!(notes.len(), 1, "nothing is said of the change: {notes:?}");
    let (_, _, outs) = recorded(&notes[0]);
    // The affiliate's fee on the network's own ledger is not where the payment went.
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].chain, Some(Chain::Tron));
    assert_eq!(outs[0].recipient, "TEjCXUqZbTugaf94aRwwDRRa7wETfCWzxk");
    assert_eq!(outs[0].symbol, "USDT");
    match &outs[0].shown {
        SwapSeen::Paid {
            asset,
            amount,
            traced,
            ..
        } => {
            assert_eq!(
                asset.contract.as_deref(),
                Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")
            );
            assert_eq!(amount, "134957070514");
            assert_eq!(traced, amount);
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_memo_anyone_can_write_says_nothing_without_the_networks_record() {
    // The real swap transaction under another id: the network never observed it.
    let mut fake = btc("btc-2182d856");
    fake.txid = txid(77);
    let none = LabelIndex::new();
    let (report, txs) = traced(&fake, &none).await;
    let found = bitcoin_deposits(&none, &report, &txs);
    assert!(!found.is_empty());
    let (bitcoin, node, near) = (MemoryBitcoin::new([]), node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &[],
        further: &[],
    };
    assert!(notes(&readers, found.clone()).await.is_empty());
    // At a labelled vault the missing record is said.
    let labelled: Vec<Deposit> = found
        .into_iter()
        .map(|d| Deposit {
            labelled: true,
            ..d
        })
        .collect();
    let said = notes(&readers, labelled).await;
    assert!(!said.is_empty());
    assert!(
        said.iter()
            .all(|v| matches!(v.record, SwapStatus::NoRecord))
    );
}

#[tokio::test]
async fn a_part_given_back_is_said_as_given_back_and_a_chain_not_read_is_named() {
    let real = btc("btc-795978a4");
    let labels = labels("bitcoin", &[VAULT]);
    let (report, txs) = traced(&real, &labels).await;
    let found = bitcoin_deposits(&labels, &report, &txs);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].tx, BTC_PART_BACK);
    let bitcoin = MemoryBitcoin::new([btc("btc-806aa161")]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &[],
        further: &[],
    };
    let notes = notes(&readers, found).await;
    let (_, _, outs) = recorded(&notes[0]);
    assert_eq!(outs.len(), 2);
    let zcash = outs.iter().find(|o| !o.refund).unwrap();
    assert_eq!(zcash.chain, None);
    assert_eq!(zcash.chain_name, "Zcash");
    assert_eq!(zcash.symbol, "ZEC");
    assert!(
        matches!(&zcash.shown, SwapSeen::NotRead { reason } if reason == "OpenChainTrail does not read Zcash")
    );
    let back = outs.iter().find(|o| o.refund).unwrap();
    assert_eq!(back.chain, Some(Chain::Bitcoin));
    match &back.shown {
        SwapSeen::Paid {
            amount,
            confirmed,
            names_deposit,
            ..
        } => {
            assert_eq!(amount, "34760553");
            // Read while it waited for a block.
            assert!(!confirmed);
            // Its own memo: REFUND:<the payment's id>.
            assert_eq!(*names_deposit, Some(true));
        }
        other => panic!("{other:?}"),
    }
}

fn usdc_into_the_router() -> (LabelIndex, Deposit) {
    let labels = labels("ethereum", &[ROUTER]);
    let asset = Asset {
        chain: Chain::Ethereum,
        symbol: "USDC".into(),
        decimals: 6,
        contract: Some(Address::parse(Chain::Ethereum, USDC).unwrap()),
    };
    let d = Deposit {
        tx: ETH_TO_BTC.into(),
        address: Address::parse(Chain::Ethereum, ROUTER).unwrap(),
        asset,
        // 4,530 USDC, of which a quarter is traced funds.
        whole: 4_530_000_000,
        traced: 1_132_500_000,
        leads: vec![0],
        labelled: true,
    };
    (labels, d)
}

#[tokio::test]
async fn a_token_paid_into_the_router_is_followed_to_the_bitcoin_paid_out() {
    let (_, d) = usdc_into_the_router();
    let bitcoin = MemoryBitcoin::new([btc("btc-3a2047bf")]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &[],
        further: &[],
    };
    let notes = notes(&readers, vec![d]).await;
    let (memo, _, outs) = recorded(&notes[0]);
    assert!(memo.starts_with("=:b:bc1qdxdmm5cv8pjs2rt8qh9v7arwu9etef466fss8p:"));
    assert_eq!(outs.len(), 1);
    assert_eq!(outs[0].chain, Some(Chain::Bitcoin));
    assert_eq!(
        outs[0].tx.as_deref(),
        Some("3a2047bf1fc1acc46f080407d0006334ba893b84ee09c8f03dfd01c925822402")
    );
    match &outs[0].shown {
        SwapSeen::Paid {
            amount,
            traced,
            names_deposit,
            ..
        } => {
            assert_eq!(amount, "9990793");
            assert_eq!(traced, &(9_990_793u128 / 4).to_string());
            // OUT:<the Ethereum transaction's id>, in the Bitcoin transaction itself.
            assert_eq!(*names_deposit, Some(true));
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_record_of_another_amount_or_coin_is_not_this_payments() {
    let (_, d) = usdc_into_the_router();
    let bitcoin = MemoryBitcoin::new([btc("btc-3a2047bf")]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &[],
        further: &[],
    };
    // One base unit less than the network recorded; ether instead of USDC.
    let less = Deposit {
        whole: d.whole - 1,
        ..d.clone()
    };
    let ether = Deposit {
        asset: Asset::native(Chain::Ethereum),
        ..d.clone()
    };
    for other in [less, ether] {
        let said = notes(&readers, vec![other]).await;
        assert!(matches!(said[0].record, SwapStatus::NoRecord), "{said:?}");
    }
}

#[test]
fn what_the_other_chain_shows_must_be_what_the_record_says() {
    let (_, d) = usdc_into_the_router();
    let paid = btc("btc-3a2047bf");
    let id = "CF6D94523DBE783F3DD85EFE535931A2792164B520EDC14D329A1A84F41FED0B";
    let out = SwapOut {
        chain: "BTC".into(),
        tx: Some(paid.txid.to_uppercase()),
        to: "bc1qdxdmm5cv8pjs2rt8qh9v7arwu9etef466fss8p".into(),
        asset: "BTC.BTC".into(),
        amount: 9_990_793,
        refund: false,
    };
    assert!(matches!(
        seen_on_bitcoin(&paid, &out, id, &d),
        SwapSeen::Paid {
            names_deposit: Some(true),
            ..
        }
    ));
    // Another amount, another recipient: the transaction does not show the record.
    let more = SwapOut {
        amount: out.amount + 1,
        ..out.clone()
    };
    assert!(matches!(
        seen_on_bitcoin(&paid, &more, id, &d),
        SwapSeen::Differs { .. }
    ));
    let other = SwapOut {
        to: VAULT.into(),
        ..out.clone()
    };
    assert!(matches!(
        seen_on_bitcoin(&paid, &other, id, &d),
        SwapSeen::Differs { .. }
    ));
    // The memo names another payment, or says "refund" where the record says "out": the
    // payment is there, and its memo does not name this payment.
    for (deposit, refund) in [(&id.replace('C', "D")[..], false), (id, true)] {
        let o = SwapOut {
            refund,
            ..out.clone()
        };
        assert!(matches!(
            seen_on_bitcoin(&paid, &o, deposit, &d),
            SwapSeen::Paid {
                names_deposit: Some(false),
                ..
            }
        ));
    }

    // Ethereum: the ether the router paid on, and Tron: USDT, each to the recorded recipient.
    let ether = account_tx("eth-220e5041");
    let out = SwapOut {
        chain: "ETH".into(),
        tx: Some("220E5041".into()),
        to: "0x445eED1Ac16c0669c182fF2174E37cea7A069e65".into(),
        asset: "ETH.ETH".into(),
        amount: 5_893_605_699,
        refund: false,
    };
    assert!(matches!(
        seen_on_account(&ether, &out, &d),
        SwapSeen::Paid { .. }
    ));
    let usdc = SwapOut {
        asset: "ETH.USDC-0XA0B86991C6218B36C1D19D4A2E9EB0CE3606EB48".into(),
        ..out.clone()
    };
    assert!(matches!(
        seen_on_account(&ether, &usdc, &d),
        SwapSeen::Differs { .. }
    ));
    let less = SwapOut {
        amount: out.amount - 1,
        ..out.clone()
    };
    assert!(matches!(
        seen_on_account(&ether, &less, &d),
        SwapSeen::Differs { .. }
    ));
    let mut failed = ether.clone();
    failed.success = false;
    assert!(matches!(
        seen_on_account(&failed, &out, &d),
        SwapSeen::Differs { .. }
    ));

    let tron = account_tx("tron-1866ba56");
    let out = SwapOut {
        chain: "TRON".into(),
        tx: Some("1866BA56".into()),
        to: "TEjCXUqZbTugaf94aRwwDRRa7wETfCWzxk".into(),
        asset: "TRON.USDT-TR7NHQJEKQXGTCI8Q8ZY4PL8OTSZGJLJ6T".into(),
        amount: 13_495_707_051_400,
        refund: false,
    };
    assert!(matches!(
        seen_on_account(&tron, &out, &d),
        SwapSeen::Paid { .. }
    ));
    // A Tron address is read letter for letter.
    let lower = SwapOut {
        to: out.to.to_lowercase(),
        ..out.clone()
    };
    assert!(matches!(
        seen_on_account(&tron, &lower, &d),
        SwapSeen::Differs { .. }
    ));
}

#[tokio::test]
async fn account_payments_into_a_labelled_router_are_found_with_their_traced_part() {
    use ct_trace::account::testing::{atx, eth, hash, token};
    use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};
    let router = eth(50);
    let labels = labels("ethereum", &[router.as_str()]);
    let tok = token(500);
    // 100 paid to wallet 2, which also holds 100 from elsewhere, pays 80 into the router and
    // 20 to wallet 3.
    let chain = MemoryAccount::new([
        atx(9, 90, 0, &eth(8), 0, &[(eth(8), eth(2), tok.clone(), 100)]),
        atx(1, 100, 0, &eth(1), 0, &[(eth(1), eth(2), tok.clone(), 100)]),
        atx(
            2,
            110,
            0,
            &eth(2),
            0,
            &[(eth(2), router.clone(), tok.clone(), 80)],
        ),
        atx(3, 120, 0, &eth(2), 0, &[(eth(2), eth(3), tok.clone(), 20)]),
    ]);
    let seed = AccountSeed {
        tx_hash: hash(1),
        to: eth(2),
        token: tok.contract.clone(),
        more: Vec::new(),
    };
    let report = trace_account(
        &chain,
        &labels,
        seed,
        AccountTraceConfig::default(),
        &mut |_| {},
    )
    .await
    .unwrap();
    let found = account_deposits(&labels, &report);
    assert_eq!(found.len(), 1, "{found:?}");
    let d = &found[0];
    assert_eq!(d.tx, hash(2));
    assert_eq!(d.address, router);
    assert_eq!(d.whole, 80);
    // The traced part of the 80 under the trace's rule: a part, never more than the transfer.
    assert!(d.traced > 0 && d.traced < 80, "{}", d.traced);
    assert_eq!(d.leads.len(), 1);
    assert_eq!(
        report.leads[d.leads[0] as usize].address.as_ref(),
        Some(&router)
    );
    // Followed in two parts, it is still one transfer of 80; a second transfer beside it is added.
    let mut parts = report.clone();
    let at = parts.flows.iter().position(|f| f.to == router).unwrap();
    parts.flows[at].amount = 30;
    let mut rest = parts.flows[at].clone();
    rest.amount = 50;
    parts.flows.push(rest.clone());
    let d = &account_deposits(&labels, &parts)[0];
    assert_eq!((d.whole, d.traced), (80, 80));
    (rest.transfer_amount, rest.amount) = (7, 5);
    parts.flows.push(rest);
    let d = &account_deposits(&labels, &parts)[0];
    assert_eq!((d.whole, d.traced), (87, 85));
    // Backward, nothing is looked for.
    let mut back = report.clone();
    back.direction = Direction::Backward;
    assert!(account_deposits(&labels, &back).is_empty());
}

/// The traced part of what a swap paid, with two coins of 18 decimals each.
#[test]
fn the_traced_part_of_a_payout_holds_for_amounts_of_any_size() {
    let coin = 10u128.pow(18);
    let d = Deposit {
        tx: String::new(),
        address: ct_trace::account::testing::eth(1),
        asset: Asset::native(Chain::Ethereum),
        whole: 40 * coin,
        traced: 20 * coin,
        leads: Vec::new(),
        labelled: true,
    };
    assert_eq!(traced_part(60_000 * coin, &d), 30_000 * coin);
}

/// The UI's demo trace of a swap (`app/ui/fixtures/synthetic-btc_trace_swap.json`): the real
/// payment into the vault with a made-up payment before it, and the note this module gives for
/// it from the saved answers. `CT_WRITE_UI_FIXTURES=1` writes the file; otherwise it must be
/// what this code gives, so the screen is tested on the service's own output.
#[tokio::test]
async fn the_demo_trace_of_a_swap_is_what_the_service_gives() {
    let real = btc("btc-2cc9b437");
    let labels = labels("bitcoin", &[VAULT]);
    let (report, txs) = traced(&real, &labels).await;
    let ethereum: Vec<Box<dyn AccountProvider>> =
        vec![Box::new(MemoryAccount::new([account_tx("eth-220e5041")]))];
    let bitcoin = MemoryBitcoin::new([]);
    let (node, near) = (node(), no_ledger());
    let readers = Readers {
        thor: &node,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &ethereum,
        further: &[],
    };
    let swaps = notes(&readers, bitcoin_deposits(&labels, &report, &txs)).await;
    assert_eq!(swaps.len(), 1);
    let view = crate::views::TraceView {
        start_payers: crate::start_payment::bitcoin_payers(&report, &txs),
        output_values: crate::start_payment::bitcoin_output_values(&report, &txs),
        graph: ct_trace::graph::build(&report),
        report,
        generated_at: 1_797_950_000,
        data: None,
        label_notes: None,
        payout_chains: Vec::new(),
        swap_vaults: Vec::new(),
        splits: Vec::new(),
        pays_into: Vec::new(),
        swaps,
        payout_matches: Vec::new(),
    };
    as_the_demo_keeps_it("synthetic-btc_trace_swap", &view);
}

/// Writes one of the UI's demo traces with `CT_WRITE_UI_FIXTURES=1`, and holds that the file is
/// what this code gives.
pub(super) fn as_the_demo_keeps_it(name: &str, view: &impl serde::Serialize) {
    let text = serde_json::to_string_pretty(view).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../app/ui/fixtures/{name}.json"));
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        kept == text,
        "{name}: run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo trace again"
    );
}
