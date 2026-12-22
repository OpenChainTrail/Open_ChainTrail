//! How often "spent together with three or more addresses one service's labels name" gives the
//! right service, with no request (ADR-0105, TRACING.md §2, the start's own sweep).
//!
//! Leave one out: for every stored transaction that is no CoinJoin and every input address a
//! label names, that address's own labels are hidden and the rule is asked of the *other*
//! input addresses, as the engine asks it of a trace's start address. The answer counts only
//! where no pack that names the hidden address also names one of the others, so a list is
//! never checked against itself. The count is given twice: with every pack, and without the
//! packs this project itself made from shared spends (ADR-0052, ADR-0102), which would
//! otherwise confirm a shared spend by a shared spend.
//!
//! Transactions: every one the Bitcoin short-trace recordings hold, and with `--spends FILE`
//! the spends of exchanges' published addresses read for ADR-0102
//! (`cospend-published-txs-2026-12-22.jsonl`: `{"anchor", "spends": [{"txid", "ins", "outs"}]}` a
//! line; `--spends` may be given a file made by joining several such files).
//!
//! `cargo run --release -p ct-verify --example same_wallet_eval [-- --spends FILE]`

#[path = "../tests/short/mod.rs"]
mod short;

use ct_core::{Address, Chain, Confidence};
use ct_heuristics::btc::detect_coinjoin;
use ct_labels::{Basis, LabelIndex, LabelRecord};
use ct_trace::btc::START_WALLET_LABELLED_MIN;
use short::Trace;
use std::collections::{BTreeMap, BTreeSet};

/// A label the trace stops at with the app's settings: a service, Medium or above.
fn stops(r: &LabelRecord) -> bool {
    r.category.is_endpoint()
        && r.category != ct_core::EntityCategory::UnknownService
        && r.confidence >= Confidence::Medium
}

/// A service's name without what a pack adds to it: "Huobi (HTX)" and "Huobi" are one, and
/// so are "AntPool.com" and "AntPool".
fn name(entity: &str) -> String {
    let e = entity.split(" (").next().unwrap_or(entity).to_lowercase();
    let e = [".com", ".net", ".org", ".io", ".eu"]
        .iter()
        .find_map(|end| e.strip_suffix(end))
        .unwrap_or(&e)
        .to_string();
    let e = e.replace("htx", "huobi").replace("okex", "okx");
    e.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Packs that list persons and organisations under sanctions, whatever the address is.
const PERSONS: [&str; 3] = ["ofac-sdn", "uk-sanctions", "eu-sanctions"];

#[derive(Default)]
struct Count {
    right: u32,
    wrong: Vec<String>,
    services: BTreeSet<String>,
    transactions: BTreeSet<String>,
}

fn main() {
    let labels = LabelIndex::with_builtin().expect("the built-in labels");
    // txid -> distinct input addresses.
    let mut txs: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for chain in ["bitcoin", "bitcoin-scenarios"] {
        let Some(m) = short::load_manifest(chain) else {
            continue;
        };
        for e in &m.traces {
            let Ok(Trace::Bitcoin { recording, .. }) = short::read_trace(chain, e) else {
                continue;
            };
            let all = recording
                .txs
                .values()
                .chain(recording.histories.values().flatten());
            for t in all {
                if t.is_coinbase() || detect_coinjoin(t).is_some() {
                    continue;
                }
                let ins = t.input_addresses().iter().map(|a| a.to_string()).collect();
                txs.insert(t.txid.clone(), ins);
            }
        }
    }
    let recorded = txs.len();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--spends") {
        let text = std::fs::read_to_string(&args[i + 1]).expect("the spends file");
        for line in text.lines() {
            let v: serde_json::Value = serde_json::from_str(line).expect("a line of JSON");
            for s in v["spends"].as_array().into_iter().flatten() {
                // No CoinJoin, by ADR-0102's test on the output values the file keeps: one
                // value three times or more and across a third of the outputs.
                let outs: Vec<u64> = s["outs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(serde_json::Value::as_u64)
                    .collect();
                let most = outs
                    .iter()
                    .map(|v| outs.iter().filter(|o| *o == v).count())
                    .max()
                    .unwrap_or(0);
                if most >= 3 && most * 3 >= outs.len() {
                    continue;
                }
                let ins = s["ins"].as_array().into_iter().flatten();
                let ins = ins.filter_map(|a| a.as_str().map(str::to_string)).collect();
                txs.insert(s["txid"].as_str().unwrap_or_default().to_string(), ins);
            }
        }
    }
    println!(
        "{} transactions ({recorded} from the recordings)",
        txs.len()
    );

    for no_derived in [false, true] {
        println!(
            "\n{}",
            if no_derived {
                "Without the packs this project made from shared spends (basis: derived), on either side:"
            } else {
                "With every pack:"
            }
        );
        measure(&labels, &txs, no_derived);
    }
}

fn measure(labels: &LabelIndex, txs: &BTreeMap<String, BTreeSet<String>>, no_derived: bool) {
    let mut count = Count::default();
    let mut per_service: BTreeMap<String, u32> = BTreeMap::new();
    let mut same_pack_only = 0u32;
    let mut persons: Vec<String> = Vec::new();
    for (txid, ins) in txs {
        // Each input address's stopping labels: (service, pack).
        let named: Vec<(&String, Vec<(String, String)>)> = ins
            .iter()
            .filter_map(|a| {
                let address = Address::parse(Chain::Bitcoin, a).ok()?;
                let l: Vec<(String, String)> = labels
                    .all(&address)
                    .iter()
                    .filter(|r| stops(r) && !(no_derived && r.basis == Some(Basis::Derived)))
                    .map(|r| (name(&r.entity), r.pack_id.clone()))
                    .collect();
                (!l.is_empty()).then_some((a, l))
            })
            .collect();
        if named.len() <= START_WALLET_LABELLED_MIN {
            continue;
        }
        for (hidden, own) in &named {
            let own_packs: BTreeSet<&String> = own.iter().map(|(_, p)| p).collect();
            let others: Vec<_> = named.iter().filter(|(a, _)| a != hidden).collect();
            let services: BTreeSet<&String> = others
                .iter()
                .flat_map(|(_, l)| l.iter().map(|(e, _)| e))
                .collect();
            // The rule: three or more others, every label one service's.
            if others.len() < START_WALLET_LABELLED_MIN || services.len() != 1 {
                continue;
            }
            let said = *services.iter().next().expect("one service");
            // Held out: no pack names both the hidden address and one of the others.
            if others
                .iter()
                .any(|(_, l)| l.iter().any(|(_, p)| own_packs.contains(p)))
            {
                same_pack_only += 1;
                continue;
            }
            count.transactions.insert(txid.clone());
            count.services.insert(said.clone());
            if own.iter().any(|(e, _)| e == said) {
                count.right += 1;
                *per_service.entry(said.clone()).or_default() += 1;
            } else if own.iter().all(|(_, p)| PERSONS.contains(&p.as_str())) {
                // A sanctions list names a person there, not a service: the engine follows
                // such an address and never takes it for a service's name. The others say
                // where that person held the address.
                persons.push(format!("{hidden} in {txid}: the others say {said}"));
            } else {
                count.wrong.push(format!(
                    "{hidden} in {txid}: the others say {said}, its own label {own:?}"
                ));
            }
        }
    }
    println!(
        "held-out addresses asked: {} in {} transactions, {} services",
        count.right + count.wrong.len() as u32 + persons.len() as u32,
        count.transactions.len(),
        count.services.len()
    );
    println!(
        "same service: {}, another: {}",
        count.right,
        count.wrong.len()
    );
    println!("left out because one pack names both sides: {same_pack_only}");
    println!(
        "a sanctions list's person at the address, a service by the others: {}",
        persons.len()
    );
    for w in &count.wrong {
        println!("  {w}");
    }
    println!("the same service, by service: {per_service:?}");
}
