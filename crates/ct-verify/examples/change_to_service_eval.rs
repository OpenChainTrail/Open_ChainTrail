//! Whose wallet made a payment whose change went to a labelled address? (ADR-0149,
//! TRACING.md §3.3c), counted on whole days of the Bitcoin ledger, with no request.
//!
//! Each file holds one transaction a line, `{"txid", "h", "ins": [[address, sats]], "outs":
//! [[address, sats]]}`: those of two or more input addresses and two outputs. A case is an
//! output at an address a label names as a service, none of the input addresses being paid back.
//! It is counted by whether its value is below every coin spent (then no sensible payment of it
//! would have gathered that many coins: it is change) and by what is known of the other output.
//! The truth is the input addresses' own labels, and only where no list names both sides.
//!
//! The last lines ask the same of payments whose change is known, because the other output went
//! back to an input address: how often a real payment to a service is below every coin spent.
//!
//! `cargo run --release -p ct-verify --example change_to_service_eval -- FILE...`

use ct_core::{Address, Chain, Confidence, EntityCategory};
use ct_heuristics::btc::connect::joint_but_for_price;
use ct_labels::{Basis, LabelIndex, LabelRecord};
use std::collections::{BTreeMap, BTreeSet};

fn stops(r: &LabelRecord) -> bool {
    r.category.is_endpoint()
        && !matches!(
            r.category,
            EntityCategory::UnknownService | EntityCategory::Sanctioned
        )
        && r.confidence >= Confidence::Medium
}

/// A service's name without what a pack adds to it.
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

/// The list a pack rests on: two copies of one list are one source.
fn source(pack: &str) -> String {
    for one in [
        &["list-094", "list-149", "list-150"][..],
        &["list-101", "list-102"],
    ] {
        if one.contains(&pack) {
            return one[0].into();
        }
    }
    pack.into()
}

type Names = Vec<(String, String, bool)>;

#[derive(Default)]
struct Tally {
    all: u32,
    right: u32,
    wrong: u32,
    right_no_derived: u32,
    wrong_no_derived: u32,
    services: BTreeSet<String>,
    list: Vec<String>,
}

fn rows(v: &serde_json::Value) -> Vec<(String, u64)> {
    let rows = v.as_array().into_iter().flatten();
    rows.filter_map(|r| Some((r[0].as_str()?.to_string(), r[1].as_u64()?)))
        .collect()
}

fn names(labels: &LabelIndex, a: &str) -> Names {
    let Ok(address) = Address::parse(Chain::Bitcoin, a) else {
        return Vec::new();
    };
    let records = labels.all(&address);
    let kept = records.iter().filter(|r| stops(r));
    kept.map(|r| {
        let derived = r.basis == Some(Basis::Derived) || r.pack_id.starts_with("list-102");
        (name(&r.entity), source(&r.pack_id), derived)
    })
    .collect()
}

fn read(labels: &LabelIndex, path: &str) -> BTreeMap<String, Tally> {
    let mut out: BTreeMap<String, Tally> = BTreeMap::new();
    let file = std::fs::File::open(path).expect("a file of transactions");
    for line in std::io::BufRead::lines(std::io::BufReader::new(file)) {
        let v: serde_json::Value =
            serde_json::from_str(&line.expect("a line")).expect("a line of JSON");
        let (ins, outs) = (rows(&v["ins"]), rows(&v["outs"]));
        let [first, second] = outs.as_slice() else {
            continue;
        };
        let spent: BTreeSet<&String> = ins.iter().map(|(a, _)| a).collect();
        let smallest = ins.iter().map(|(_, v)| *v).min().unwrap_or(0);
        for (to, other) in [(first, second), (second, first)] {
            if spent.contains(&to.0) || to.0 == other.0 {
                continue;
            }
            let label = names(labels, &to.0);
            if label.is_empty() {
                continue;
            }
            let parse = |a: &String| Address::parse(Chain::Bitcoin, a);
            let parsed: Option<Vec<_>> = ins
                .iter()
                .map(|(a, v)| Some((parse(a).ok()?, *v)))
                .collect();
            let (Some(parsed), Ok(a), Ok(b)) = (parsed, parse(&first.0), parse(&second.0)) else {
                continue;
            };
            let txid = v["txid"].as_str().unwrap_or_default();
            let parsed: Vec<_> = parsed.iter().map(|(a, v)| ("", 0, a, *v)).collect();
            let tx = ct_trace::testing::tx(
                txid,
                v["h"].as_u64().unwrap_or(0),
                &parsed,
                &[(&a, first.1), (&b, second.1)],
            );
            if joint_but_for_price(&tx).is_some() {
                continue;
            }
            let of_other = names(labels, &other.0);
            let same = of_other
                .iter()
                .any(|(n, _, _)| label.iter().any(|(m, _, _)| m == n));
            let group = match (spent.contains(&other.0), of_other.is_empty(), same) {
                (true, _, _) => "the other output is change",
                (_, true, _) => "the other output is unlabelled",
                (_, _, true) => "the other output is the same service's",
                _ => "the other output is another service's",
            };
            let below = if to.1 < smallest {
                "below"
            } else {
                "not below"
            };
            let coins = if ins.len() >= 3 {
                "3+ coins"
            } else {
                "2 coins"
            };
            let t = out.entry(format!("{group}, {below}, {coins}")).or_default();
            t.all += 1;
            for no_derived in [false, true] {
                let known: Vec<(String, String, bool)> = spent
                    .iter()
                    .flat_map(|a| names(labels, a))
                    .filter(|(_, s, d)| {
                        !(no_derived && *d) && !label.iter().any(|(_, t, _)| s == t)
                    })
                    .collect();
                if known.is_empty() || (no_derived && label.iter().all(|(_, _, d)| *d)) {
                    continue;
                }
                let right = known
                    .iter()
                    .any(|(n, _, _)| label.iter().any(|(m, _, _)| m == n));
                match (right, no_derived) {
                    (true, false) => {
                        t.right += 1;
                        t.services.insert(label[0].0.clone());
                    }
                    (false, false) => {
                        t.wrong += 1;
                        t.list.push(format!(
                            "{txid}: {} at {}, spent by {}",
                            label[0].0, to.0, known[0].0
                        ));
                    }
                    (true, true) => t.right_no_derived += 1,
                    (false, true) => t.wrong_no_derived += 1,
                }
            }
        }
    }
    out
}

fn main() {
    let labels = LabelIndex::with_builtin().expect("the built-in labels");
    let files: Vec<String> = std::env::args().skip(1).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let all = std::sync::Mutex::new(BTreeMap::<String, Tally>::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(f) =
                    files.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    for (group, t) in read(&labels, f) {
                        let mut all = all.lock().expect("no panic");
                        let sum = all.entry(group).or_default();
                        sum.all += t.all;
                        sum.right += t.right;
                        sum.wrong += t.wrong;
                        sum.right_no_derived += t.right_no_derived;
                        sum.wrong_no_derived += t.wrong_no_derived;
                        sum.services.extend(t.services);
                        sum.list.extend(t.list);
                    }
                }
            });
        }
    });
    let shown: usize = std::env::var("CT_SHOW").map_or(5, |n| n.parse().expect("a number"));
    for (group, t) in &*all.lock().expect("no panic") {
        println!(
            "{group}: {} cases; the payer known: same service {}, another {} ({} services); without derived packs {} and {}",
            t.all,
            t.right,
            t.wrong,
            t.services.len(),
            t.right_no_derived,
            t.wrong_no_derived
        );
        for w in t.list.iter().take(shown) {
            println!("  {w}");
        }
    }
}
