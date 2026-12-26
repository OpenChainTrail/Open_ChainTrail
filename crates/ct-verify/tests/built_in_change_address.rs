//! The built-in labels and the Bitcoin engine's rule for a service's change address together
//! (ADR-0125): the rule reads the words of a label's note, and those words are written in a
//! pack, by hand. Each alone passed its tests while a full stop kept them apart.

use ct_core::{Address, Chain, Confidence, UtxoTx};
use ct_labels::LabelIndex;
use ct_trace::testing::MemoryBitcoin;
use ct_trace::{Seed, TraceConfig, trace_bitcoin};

fn real(name: &str) -> UtxoTx {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ct-providers/tests/fixtures/esplora/"
    );
    let json = std::fs::read_to_string(format!("{dir}{name}")).unwrap();
    ct_providers::esplora::parse_tx_json(&json).unwrap()
}

/// The payment of 2026-12-16 into NEAR Intents whose coin the service spent four blocks later
/// in another customer's payout, with the labels every user has.
#[tokio::test]
async fn a_real_payment_into_near_intents_ends_there_with_the_built_in_labels() {
    let labels = LabelIndex::with_builtin().unwrap();
    let change =
        Address::parse(Chain::Bitcoin, "bc1qp42j7hn3lup7gck6y6eks6x2lmnp800t6gy7sk").unwrap();
    let paid = real("tx_swap_deposit_0e81a89e.json");
    let seed = Seed::Output {
        txid: paid.txid.clone(),
        vout: 0,
    };
    let made_for_it = paid.outputs[0].address.clone();
    let p = MemoryBitcoin::new([paid, real("tx_swap_payout_1da01c33.json")])
        .with_summary(&change, 216_323, 230_757);
    let r = trace_bitcoin(&p, &labels, seed, TraceConfig::default(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(
        lead.title,
        "Likely NEAR Intents (swap service): deposit spent in one of its own payouts"
    );
    assert_eq!(
        (lead.amount, lead.confidence, &lead.address),
        (220_000, Confidence::High, &made_for_it)
    );
}

/// The WannaCry payment of 3 August 2017 (ADR-0149): a wallet spent the coin beside other
/// deposits, paid HitBTC for somebody and left 0.41 BTC at an address labelled as Changelly's.
/// The money was deposited at Changelly; what HitBTC got was somebody else's.
#[tokio::test]
async fn the_wannacry_payment_ends_at_the_service_whose_change_comes_back() {
    #[derive(serde::Deserialize)]
    struct Saved {
        txs: std::collections::BTreeMap<String, UtxoTx>,
    }
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ct-service/tests/fixtures/payout_chain/wannacry-2017.json"
    );
    let saved: Saved = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let paid = saved
        .txs
        .values()
        .find(|t| t.txid.starts_with("409803bb"))
        .unwrap()
        .clone();
    let seed = Seed::Tx {
        txid: paid.txid.clone(),
    };
    let p = MemoryBitcoin::new(saved.txs.into_values());
    let labels = LabelIndex::with_builtin().unwrap();
    let r = trace_bitcoin(&p, &labels, seed, TraceConfig::default(), &mut |_| {})
        .await
        .unwrap();
    let largest = r.leads.iter().max_by_key(|l| l.amount).unwrap();
    assert_eq!(
        largest.title,
        "Likely Changelly (swap service): deposit spent in one of its own payouts"
    );
    assert_eq!(largest.confidence, Confidence::Medium);
    assert!(largest.amount * 2 > r.seed_amount, "{largest:?}");
    let hitbtc = "1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe";
    assert!(
        r.leads
            .iter()
            .all(|l| l.address.as_ref().is_none_or(|a| a.as_str() != hitbtc)),
        "{:?}",
        r.leads
    );
}
