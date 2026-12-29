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
//! `--pages FILE` asks a second rule (ADR-0139, "the wallet that spent the coin") of whole
//! transactions: a line per address, `{"address", "txs": [{"txid", "ins": [[address, sats]],
//! "outs": [[address, sats]]}]}`. One input address is hidden and named by another one the same
//! transaction pays back to; beside it, the same count for one or two labelled addresses that
//! are not paid back, which the rule does not use. The paid-back cases are given apart by the
//! signs that several people built the transaction (ADR-0115): what each would cost the rule.
//!
//! `cargo run --release -p ct-verify --example same_wallet_eval [-- --spends FILE] [--pages FILE]`

#[path = "../tests/short/mod.rs"]
mod short;

use ct_core::{Address, Chain, Confidence};
use ct_heuristics::btc::connect::{joint, joint_but_for_price};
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

/// Per group of cases: right, wrong, listed persons, the addresses hidden, and the wrong ones.
type Tally<'a> = (u32, u32, u32, BTreeSet<&'a String>, Vec<String>);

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
    if let Some(i) = args.iter().position(|a| a == "--pages") {
        paid_back(&labels, &args[i + 1]);
    }
}

/// One transaction of `--pages`: its input addresses, and those among them it also pays.
struct Spend {
    ins: BTreeSet<String>,
    back: BTreeSet<String>,
    /// Why several people may have built it, and by which sign of ADR-0115.
    joint: &'static str,
}

/// The signs of several parties a page's rows can show. The pages keep no signatures, so an
/// input signed for its own part only is not seen here.
fn joint_sign(txid: &str, h: u64, ins: &[(String, u64)], outs: &[(String, u64)]) -> &'static str {
    let read = |rows: &[(String, u64)]| -> Vec<(Address, u64)> {
        let parsed = rows
            .iter()
            .filter_map(|(a, v)| Some((Address::parse(Chain::Bitcoin, a).ok()?, *v)));
        parsed.collect()
    };
    let (ins, outs) = (read(ins), read(outs));
    let ins: Vec<_> = ins.iter().map(|(a, v)| ("", 0, a, *v)).collect();
    let outs: Vec<_> = outs.iter().map(|(a, v)| (a, *v)).collect();
    let tx = ct_trace::testing::tx(txid, h, &ins, &outs);
    if joint_but_for_price(&tx).is_some() {
        "several parties by another sign"
    } else if joint(&tx).is_some() {
        "an input address paid more than it put in"
    } else {
        "no sign of several parties"
    }
}

fn read_pages(path: &str) -> BTreeMap<String, Spend> {
    let addresses = |v: &serde_json::Value| -> Vec<(String, u64)> {
        let rows = v.as_array().into_iter().flatten();
        rows.filter_map(|r| Some((r[0].as_str()?.to_string(), r[1].as_u64().unwrap_or(0))))
            .collect()
    };
    let mut spends = BTreeMap::new();
    let file = std::fs::File::open(path).expect("the pages file");
    for line in std::io::BufRead::lines(std::io::BufReader::new(file)) {
        let v: serde_json::Value =
            serde_json::from_str(&line.expect("a line")).expect("a line of JSON");
        for t in v["txs"].as_array().into_iter().flatten() {
            let (ins, outs) = (addresses(&t["ins"]), addresses(&t["outs"]));
            let same = |v: u64| outs.iter().filter(|(_, o)| *o == v).count();
            let most = outs.iter().map(|(_, v)| same(*v)).max().unwrap_or(0);
            if most >= 3 && most * 3 >= outs.len() {
                continue; // a CoinJoin, by ADR-0102's test
            }
            let txid = t["txid"].as_str().unwrap_or_default().to_string();
            let joint = joint_sign(&txid, t["h"].as_u64().unwrap_or(0), &ins, &outs);
            let ins: BTreeSet<String> = ins.into_iter().map(|(a, _)| a).collect();
            if ins.len() < 2 {
                continue;
            }
            let outs: BTreeSet<String> = outs.into_iter().map(|(a, _)| a).collect();
            let back = ins.intersection(&outs).cloned().collect();
            spends.insert(txid, Spend { ins, back, joint });
        }
    }
    spends
}

/// The list a pack rests on: two copies of one list are one source.
fn source(pack: &str) -> &str {
    if ["list-094", "list-149", "list-150"].contains(&pack) {
        "list-094"
    } else {
        pack
    }
}

/// A pack that rests on shared spends, whoever made it: it cannot confirm a shared spend.
fn from_shared_spends(r: &LabelRecord) -> bool {
    r.basis == Some(Basis::Derived) || ["list-101", "list-102"].contains(&r.pack_id.as_str())
}

/// The second rule: whose is an address spent together with one the transaction pays back to?
fn paid_back(labels: &LabelIndex, path: &str) {
    let spends = read_pages(path);
    println!(
        "\n{} transactions of two or more addresses in the pages",
        spends.len()
    );
    for no_derived in [false, true] {
        let mut cache: BTreeMap<&String, Vec<(String, String)>> = BTreeMap::new();
        for a in spends.values().flat_map(|s| &s.ins) {
            cache.entry(a).or_insert_with(|| {
                let Ok(address) = Address::parse(Chain::Bitcoin, a) else {
                    return Vec::new();
                };
                let records = labels.all(&address);
                let kept = records
                    .iter()
                    .filter(|r| stops(r) && !(no_derived && from_shared_spends(r)));
                kept.map(|r| (name(&r.entity), source(&r.pack_id).to_string()))
                    .collect()
            });
        }
        let mut groups: BTreeMap<String, Tally> = BTreeMap::new();
        for (txid, s) in &spends {
            for hidden in &s.ins {
                let own = &cache[hidden];
                if own.is_empty() {
                    continue;
                }
                let others = |of: &'_ BTreeSet<String>| -> Vec<&Vec<(String, String)>> {
                    let rows = of.iter().filter(|a| *a != hidden).map(|a| &cache[a]);
                    rows.filter(|l| !l.is_empty()).collect()
                };
                let (all, back) = (others(&s.ins), others(&s.back));
                let group = match (back.is_empty(), all.len()) {
                    (_, 0) => continue,
                    (false, _) => format!("paid back to a labelled address, {}", s.joint),
                    (true, 1) => "one labelled, not paid back".into(),
                    (true, 2) => "two labelled, not paid back".into(),
                    (true, _) => "three or more labelled, not paid back".into(),
                };
                let named: BTreeSet<&String> =
                    all.iter().flat_map(|l| l.iter().map(|(e, _)| e)).collect();
                if named.len() != 1 {
                    continue; // labels of two services: nothing is named
                }
                if all
                    .iter()
                    .any(|l| l.iter().any(|(_, p)| own.iter().any(|(_, q)| p == q)))
                {
                    continue; // one pack names both sides
                }
                let said = *named.iter().next().expect("one name");
                let g = groups.entry(group).or_default();
                g.3.insert(hidden);
                if own.iter().any(|(e, _)| e == said) {
                    g.0 += 1;
                } else if own.iter().all(|(_, p)| PERSONS.contains(&p.as_str())) {
                    g.2 += 1;
                } else {
                    g.1 += 1;
                    g.4.push(format!("{hidden} in {txid}: {said}, its own label {own:?}"));
                }
            }
        }
        println!(
            "{}",
            if no_derived {
                "\nWithout derived packs:"
            } else {
                "\nEvery pack:"
            }
        );
        for (group, (right, wrong, persons, addresses, list)) in &groups {
            println!(
                "{group}: same service {right}, another {wrong}, a listed person {persons} ({} addresses)",
                addresses.len()
            );
            for w in list.iter().take(5) {
                println!("  {w}");
            }
        }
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
