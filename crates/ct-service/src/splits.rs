//! Payments of a Bitcoin trace that divide a labelled crime's money by a round share (ADR-0144,
//! `ct_heuristics::btc::split`): the change rule reads one part as going back to the sender, and
//! beside a ransom divided 85% to 15% that reading is no more likely than two parties being paid.
//! Said in the words of that step; no lead, amount or end changes.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{EntityCategory, LabelLookup, UtxoTx};
use ct_heuristics::btc::round_split;
use ct_trace::{FlowRole, TraceReport};

use crate::views::SplitView;

fn is_crime(c: EntityCategory) -> bool {
    matches!(
        c,
        EntityCategory::Scam
            | EntityCategory::Ransomware
            | EntityCategory::Hack
            | EntityCategory::Darknet
            | EntityCategory::TerroristFinancing
    )
}

pub(crate) fn found(
    labels: &dyn LabelLookup,
    report: &TraceReport,
    txs: &BTreeMap<String, UtxoTx>,
) -> Vec<SplitView> {
    let changed: BTreeSet<&str> = report
        .flows
        .iter()
        .filter(|f| matches!(f.role, FlowRole::Change { .. }))
        .map(|f| f.txid.as_str())
        .collect();
    changed
        .into_iter()
        .filter_map(|id| {
            let tx = txs.get(id)?;
            let percent = round_split(tx)?;
            tx.inputs
                .iter()
                .filter_map(|i| labels.lookup(i.address.as_ref()?))
                .any(|l| is_crime(l.category))
                .then(|| SplitView {
                    txid: id.to_string(),
                    percent,
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_labels::LabelIndex;

    const SPLIT: &str = "0677781a5079eae8e5cbd5e6d9dcc5c02da45351a3638b85c88e5e3ecdc105a7";

    /// The demo's recorded trace of the Colonial Pipeline ransom, with its transactions.
    fn colonial() -> (TraceReport, BTreeMap<String, UtxoTx>) {
        let read = |path: &str| -> serde_json::Value {
            let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
        };
        let trace = read("../../app/ui/fixtures/btc_trace_colonial.json");
        let golden = read("../ct-trace/tests/golden/colonial-pipeline-2021.json");
        (
            serde_json::from_value(trace["report"].clone()).unwrap(),
            serde_json::from_value(golden["txs"].clone()).unwrap(),
        )
    }

    #[test]
    fn the_ransom_divided_85_to_15_is_said_and_only_because_a_label_names_the_crime() {
        let (report, txs) = colonial();
        let labels = LabelIndex::with_builtin().unwrap();
        let said = found(&labels, &report, &txs);
        assert_eq!(said.len(), 1);
        assert_eq!((said[0].txid.as_str(), said[0].percent), (SPLIT, [85, 15]));
        assert!(found(&LabelIndex::new(), &report, &txs).is_empty());
    }
}
