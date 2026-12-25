//! What a trace's start and its transfers are on chain, beside the report: the addresses that
//! paid the start, and the whole amount of each Bitcoin transfer. A report handed over opens
//! with the payment it traces and says a transfer's own amount beside the traced part of it, so
//! that a reader finds the same numbers on any explorer. Read from the trace's own record:
//! facts, never part of the result the engine made.

use std::collections::BTreeMap;

use ct_core::{AccountTx, Address, UtxoTx};
use ct_trace::account::AccountTraceReport;
use ct_trace::report::TraceReport;

use crate::views::StartPayersView;

/// Payer addresses kept by name; `count` says how many there were.
const PAYERS_KEPT: usize = 20;

/// The addresses each start transaction of a Bitcoin trace spent from, one entry a transaction.
/// A transaction the record does not hold has none.
pub(crate) fn bitcoin_payers(
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
) -> Vec<StartPayersView> {
    let mut out: Vec<StartPayersView> = Vec::new();
    for o in &report.seed_outputs {
        if out.iter().any(|p| p.tx == o.txid) {
            continue;
        }
        let Some(tx) = txs.get(&o.txid) else {
            continue;
        };
        let named = distinct(tx.inputs.iter().filter_map(|i| i.address.as_ref()));
        out.push(StartPayersView {
            tx: o.txid.clone(),
            count: named.len() as u32,
            addresses: named.into_iter().take(PAYERS_KEPT).collect(),
            unnamed_inputs: tx
                .inputs
                .iter()
                .filter(|i| i.address.is_none() && !i.is_coinbase)
                .count() as u32,
            newly_mined: tx.is_coinbase(),
        });
    }
    out
}

/// As [`bitcoin_payers`] for an account trace, only where a start was paid by more than the one
/// address its report names (several transfers of one transaction, from different senders).
pub(crate) fn account_payers(
    report: &AccountTraceReport,
    txs: &BTreeMap<String, AccountTx>,
) -> Vec<StartPayersView> {
    let starts: Vec<(&str, &Address)> = if report.starts.is_empty() {
        vec![(report.seed_tx.as_str(), &report.seed_to)]
    } else {
        report
            .starts
            .iter()
            .map(|s| (s.tx.as_str(), &s.to))
            .collect()
    };
    let mut out: Vec<StartPayersView> = Vec::new();
    for (tx, to) in starts {
        let Some(read) = txs.get(tx) else {
            continue;
        };
        let paid = read.transfers.iter().filter(|t| {
            t.to == *to && t.from != t.to && t.asset == report.seed_asset && t.amount.raw > 0
        });
        let named = distinct(paid.map(|t| &t.from));
        if named.len() < 2 || out.iter().any(|p| p.tx == tx) {
            continue;
        }
        out.push(StartPayersView {
            tx: tx.to_string(),
            count: named.len() as u32,
            addresses: named.into_iter().take(PAYERS_KEPT).collect(),
            unnamed_inputs: 0,
            newly_mined: false,
        });
    }
    out
}

/// The whole on-chain value (sats) of the output each of the report's flows paid, in the flows'
/// order; `None` where a flow names no single output, or the record does not hold its
/// transaction. Empty where no flow has one.
pub(crate) fn bitcoin_output_values(
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
) -> Vec<Option<u64>> {
    let values: Vec<Option<u64>> = report
        .flows
        .iter()
        .map(|f| {
            let (txid, vout) = f.to_coin.as_deref()?.split_once(':')?;
            let vout: u32 = vout.parse().ok()?;
            txs.get(txid)?
                .outputs
                .iter()
                .find(|o| o.index == vout)
                .map(|o| o.value)
        })
        .collect();
    if values.iter().all(Option::is_none) {
        Vec::new()
    } else {
        values
    }
}

fn distinct<'a>(all: impl Iterator<Item = &'a Address>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for a in all {
        if seen.insert(a.as_str()) {
            out.push(a.as_str().to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::TraceView;

    fn read(rel: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }

    /// The recorded traces the UI's demo and its reports are tested on say who paid and what
    /// each output was worth as their recordings have it.
    #[test]
    fn the_demo_traces_state_their_start_as_recorded() {
        // The demo's own recordings may read transactions the golden one lacks: those are not compared.
        for (view, recording, whole) in [
            ("earlier/btc_trace_colonial", "colonial-pipeline-2021", true),
            ("earlier/btc_trace_silkroad", "silk-road-individual-x", true),
            ("btc_trace_colonial", "colonial-pipeline-2021", false),
            ("btc_trace_silkroad", "silk-road-individual-x", false),
        ] {
            let view: TraceView =
                serde_json::from_str(&read(&format!("app/ui/fixtures/{view}.json"))).unwrap();
            let recording: ct_trace::testing::Recording = serde_json::from_str(&read(&format!(
                "crates/ct-trace/tests/golden/{recording}.json"
            )))
            .unwrap();
            assert_eq!(
                view.start_payers,
                bitcoin_payers(&view.report, &recording.txs)
            );
            let known = bitcoin_output_values(&view.report, &recording.txs);
            assert_eq!(view.output_values.len(), known.len());
            for (stated, known) in view.output_values.iter().zip(&known) {
                assert!(stated == known || (!whole && known.is_none()));
            }
            assert!(!view.start_payers.is_empty() && !view.output_values.is_empty());
            // A flow is never more than the output it paid.
            for (f, whole) in view.report.flows.iter().zip(&view.output_values) {
                assert!(whole.is_none_or(|w| w >= f.amount), "{}", f.txid);
            }
        }
    }

    #[test]
    fn a_start_with_many_inputs_names_its_first_payers_and_counts_them_all() {
        let recording: ct_trace::testing::Recording = serde_json::from_str(&read(
            "crates/ct-trace/tests/golden/silk-road-individual-x.json",
        ))
        .unwrap();
        let view: TraceView =
            serde_json::from_str(&read("app/ui/fixtures/btc_trace_silkroad.json")).unwrap();
        let mut txs = recording.txs.clone();
        let tx = txs.get_mut(&view.report.seed_outputs[0].txid).unwrap();
        let first = tx.inputs[0].clone();
        tx.inputs = vec![first.clone(), first.clone()];
        // The same address twice is one payer.
        assert_eq!(bitcoin_payers(&view.report, &txs)[0].count, 1);
        let tx = txs.get_mut(&view.report.seed_outputs[0].txid).unwrap();
        tx.inputs[1].address = None;
        let p = &bitcoin_payers(&view.report, &txs)[0];
        assert_eq!((p.count, p.unnamed_inputs, p.newly_mined), (1, 1, false));
        txs.clear();
        assert!(bitcoin_payers(&view.report, &txs).is_empty());
        assert!(bitcoin_output_values(&view.report, &txs).is_empty());
    }
}
