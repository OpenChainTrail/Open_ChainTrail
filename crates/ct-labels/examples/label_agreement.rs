//! How often labels that other parties made agree with what the services say of their own wallets,
//! on the addresses both name (docs/LABEL_AGREEMENT.md). No request: only the built-in packs.
//!
//! `cargo run --release -p ct-labels --example label_agreement [-- --list]` (`--list`: every
//! disagreement).

use std::collections::{BTreeMap, BTreeSet};

use ct_labels::{Basis, LabelIndex};

/// The name compared: letters and digits of the entity up to a wallet number or a remark.
fn plain(entity: &str) -> String {
    let cut = entity.split(['(', ':']).next().unwrap_or(entity);
    let words: Vec<&str> = cut
        .split_whitespace()
        .take_while(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let name: String = words
        .concat()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    match name.as_str() {
        "huobi" | "huobihtx" | "htxhuobi" => "htx".into(),
        "okex" => "okx".into(),
        "cryptocomexchange" => "cryptocom".into(),
        _ => name.trim_end_matches("com").into(),
    }
}

fn main() {
    let list = std::env::args().any(|a| a == "--list");
    let index = LabelIndex::with_builtin().expect("the built-in packs load");
    let mut published = BTreeSet::new();
    for (name, text) in ct_labels::builtin_packs() {
        let pack = ct_labels::PackFile::parse(text, name).expect("the built-in packs parse");
        for l in pack.labels().expect("their labels parse") {
            if l.basis == Some(Basis::EntityPublished) {
                published.insert(l.address);
            }
        }
    }
    // Per pack: addresses both name, and those named alike.
    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut apart = Vec::new();
    for address in &published {
        let all = index.all(address);
        let own: BTreeSet<String> = all
            .iter()
            .filter(|r| r.basis == Some(Basis::EntityPublished))
            .map(|r| plain(&r.entity))
            .collect();
        for r in all
            .iter()
            .filter(|r| r.basis != Some(Basis::EntityPublished))
        {
            let same = own.contains(&plain(&r.entity));
            let c = counts.entry(r.pack_id.clone()).or_default();
            c.0 += 1;
            c.1 += usize::from(same);
            if !same {
                apart.push(format!(
                    "{address}: {} says {}, published as {own:?}",
                    r.pack_id, r.entity
                ));
            }
        }
    }
    println!(
        "{} addresses published by the services themselves",
        published.len()
    );
    for (pack, (both, same)) in &counts {
        println!("{pack}: {same} of {both}");
    }
    if list {
        apart.iter().for_each(|l| println!("{l}"));
    }
}
