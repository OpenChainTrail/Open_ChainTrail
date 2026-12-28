//! A wallet that pays many people in batches at the end of a trace (ADR-0156): the app has the rule
//! on, and the UI's demo of it. Every address and payment here is made up.

use super::*;
use ct_core::{Address, ScriptType, UtxoTx};
use ct_labels::LabelIndex;
use ct_trace::testing::{MemoryBitcoin, addr, tx, with_funding};
use ct_trace::{Direction, Seed, TraceConfig, trace_bitcoin};

/// The payment the demo starts at.
const PAID: &str = "ba7c40d1968e2f35b07ac94d1e6835f2904bd7c36a1f58e0927cb4d3e6a1805f";
const INTO: &str = "e81f5a03c7492db6805e1fa3d94b276c0a57e38b9f12d46c7083eab51d92f4c6";

/// 0.4 bitcoin paid to a wallet that pays it into a deposit address, which is spent on 21 people,
/// the change of that on 17, and that change on 19.
fn chain() -> Vec<UtxoTx> {
    let (payer, wallet, deposit) = (addr(153), addr(154), addr(155));
    let id = |n: u32| format!("4e17d2{n:058x}");
    let mut txs = vec![
        tx(
            PAID,
            929_300,
            &[(&id(1), 0, &payer, 40_004_000)],
            &[(&wallet, 40_000_000)],
        ),
        tx(
            INTO,
            929_304,
            &[(PAID, 0, &wallet, 40_000_000)],
            &[(&deposit, 39_997_000)],
        ),
    ];
    let (mut from, mut left, mut who) = ((INTO.to_string(), 0), 39_997_000, 0u8);
    for (k, people) in (0u8..).zip([21u8, 17, 19]) {
        let paid: Vec<(Address, u64)> = (who..who + people)
            .map(|i| (addr(i), 150_000 + 7_919 * u64::from(i)))
            .collect();
        who += people;
        let next = left - 9_000 - paid.iter().map(|p| p.1).sum::<u64>();
        let (own, change) = (addr(155 + k), addr(156 + k));
        let mut outs: Vec<(&Address, u64)> = paid.iter().map(|(a, v)| (a, *v)).collect();
        outs.push((&change, next));
        let this = id(100 + u32::from(k));
        let mut t = tx(
            &this,
            929_306 + u64::from(k) * 2,
            &[(&from.0, from.1, &own, left)],
            &outs,
        );
        // One in three receivers has an address of another type, as people do.
        for o in t.outputs.iter_mut().take(paid.len()).step_by(3) {
            o.script_type = ScriptType::P2wpkh;
        }
        txs.push(t);
        (from, left) = ((this, u32::from(people)), next);
    }
    let mut txs = with_funding(txs);
    for t in &mut txs {
        let b = t.block.as_mut().unwrap();
        b.time = 1_797_340_811 - (929_406 - b.height) * 600;
    }
    txs
}

#[tokio::test]
async fn the_demo_trace_into_such_a_wallet_is_what_the_service_gives() {
    let index = LabelIndex::new();
    let txs = chain();
    let source = MemoryBitcoin::new(txs.clone());
    let seed = Seed::Output {
        txid: PAID.into(),
        vout: 0,
    };
    let config = TraceConfig {
        batch_runs: true,
        ..TraceConfig::default()
    };
    let report = trace_bitcoin(&source, &index, seed, config, &mut |_| {})
        .await
        .unwrap();
    assert_eq!(report.leads.len(), 1);
    assert_eq!(
        report.leads[0].title,
        "Likely a wallet that pays many people in batches"
    );
    let txs = txs.into_iter().map(|t| (t.txid.clone(), t)).collect();
    let view = TraceView {
        payout_matches: Vec::new(),
        start_payers: crate::start_payment::bitcoin_payers(&report, &txs),
        output_values: crate::start_payment::bitcoin_output_values(&report, &txs),
        graph: ct_trace::graph::build(&report),
        label_notes: crate::label_notes::bitcoin(&index, &report, []),
        report,
        generated_at: 1_797_950_000,
        data: None,
        payout_chains: Vec::new(),
        swap_vaults: Vec::new(),
        splits: Vec::new(),
        pays_into: Vec::new(),
        swaps: Vec::new(),
    };
    super::company_key::same_as_the_uis("synthetic-btc_trace_batches.json", &view);
}

#[tokio::test]
async fn the_app_has_the_rule_on() {
    let dir = temp_dir("batches");
    let service = AppService::with_provider(
        Box::new(MemoryBitcoin::new(chain())),
        ServiceConfig::in_folder(&dir),
        None,
    )
    .unwrap();
    let request = TraceRequest {
        txid: PAID.into(),
        vout: Some(0),
        to: None,
        more: Vec::new(),
        direction: Direction::Forward,
        max_hops: None,
        max_txs: None,
        min_sats: None,
        check_addresses: None,
        share_sats: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
        past_start: false,
    };
    let view = service.btc_trace(request, &mut |_| {}).await.unwrap();
    assert!(view.report.config.batch_runs);
    assert_eq!(view.report.leads.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}
