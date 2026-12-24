//! How the change card (`ct_heuristics::btc::change_card`) does beside the traces' own change
//! rule (TRACING.md §3.2) on the app's own change data (ADR-0123).
//!
//! The payments are those the card can read (exactly two outputs, to two addresses, neither an
//! input's), of two kinds:
//! - **ledger**: the payments the WBTC contract states (ADR-0096, `tests/error_rates/wbtc.json.gz`).
//!   The payment is a fact of the ledger, the other output what the sender kept.
//! - **stored**: every such transaction the short-trace sets and golden recordings hold. The
//!   change is known where exactly one output is later spent together with a coin of one of the
//!   payer's addresses (**co-spend**), or where a built-in label names exactly one of the two
//!   addresses as a service's and no payer's address has a label (**label**: the other is kept).
//!   Neither sign is one the card or the rule reads.
//!
//! `cargo run --release -p ct-verify --example card_eval` measures from
//! `tests/change_signals/card.json.gz`, offline. `… card_eval read CACHE_DIR` reads what the card
//! needs live (each output address's first page, the spends the pages do not show) from mempool.space,
//! one request a second; it resumes after a stop.

#[path = "../tests/error_rates/corpus.rs"]
mod corpus;
#[path = "../tests/short/mod.rs"]
mod short;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ct_core::{Address, Confidence, OutputSpend, TxHabits, UtxoTx};
use ct_heuristics::btc::change_card::{Facts, decide, facts, readable, with_card};
use ct_heuristics::btc::connect::joint;
use ct_heuristics::btc::{ChangeGuess, detect_change};
use ct_providers::esplora::Esplora;
use ct_providers::{BitcoinProvider, HttpClient, HttpConfig};
use ct_trace::testing::Recording;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use short::Trace;

const FILE: &str = "tests/change_signals/card.json.gz";
/// Confirmed transactions on a first page of both public hosts: fewer is a whole history.
const PAGE: usize = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Case {
    /// "mint", "burn" or "stored".
    from: String,
    /// The output known to be the change, and by what: "ledger", "co-spend" or "label".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change: Option<(u32, String)>,
    /// What the traces' rule says today.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    today: Option<(u32, Confidence)>,
    facts: [Facts; 2],
    /// The transactions that spent the two outputs, to check the facts again.
    spent_by: [Option<String>; 2],
    height: u64,
}

fn path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn read_gz(p: &Path) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(&std::fs::read(p).expect("file")[..])
        .read_to_end(&mut out)
        .expect("gzip");
    out
}

/// Every payment to judge: what it is from, the transaction, and the change the ledger states.
fn payments() -> BTreeMap<String, (String, UtxoTx, Option<u32>)> {
    let mut all = BTreeMap::new();
    let c: corpus::WbtcCorpus =
        serde_json::from_slice(&read_gz(&path("tests/error_rates/wbtc.json.gz"))).expect("corpus");
    for (word, list) in [("mint", &c.mints), ("burn", &c.burns)] {
        for r in list.iter().filter(|r| r.status == "approved") {
            let Some(id) = corpus::wbtc_txid(&r.txid) else {
                continue;
            };
            let Some(tx) = c.txs.get(&id).map(corpus::expand) else {
                continue;
            };
            if !readable(&tx) || joint(&tx).is_some() {
                continue;
            }
            let stated = r.address.trim();
            let paid: Vec<usize> = (0..2)
                .filter(|n| {
                    let a = tx.outputs[*n].address.as_ref().expect("readable");
                    a.as_str().eq_ignore_ascii_case(stated)
                })
                .collect();
            if let [n] = paid[..] {
                all.entry(id)
                    .or_insert((word.to_string(), tx, Some(1 - n as u32)));
            }
        }
    }
    let mut add = |r: Recording| {
        for (id, tx) in r.txs {
            if readable(&tx) && joint(&tx).is_none() {
                all.entry(id).or_insert(("stored".to_string(), tx, None));
            }
        }
    };
    for set in ["bitcoin", "bitcoin-scenarios"] {
        for e in &short::load_manifest(set).expect("manifest").traces {
            if let Ok(Trace::Bitcoin { recording, .. }) = short::read_trace(set, e) {
                add(recording);
            }
        }
    }
    for f in std::fs::read_dir(path("../ct-trace/tests/golden")).expect("golden") {
        let p = f.expect("file").path();
        if p.extension().is_some_and(|x| x == "json") {
            add(serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).expect("golden"));
        }
    }
    all
}

/// The one output spent together with a coin of a payer's address, and with no other output.
fn cospent(tx: &UtxoTx, spenders: &[Option<UtxoTx>; 2]) -> Option<u32> {
    let payers: BTreeSet<&Address> = tx.input_addresses().into_iter().collect();
    let ours = |i: &ct_core::TxInput| i.prev_txid.as_deref() == Some(tx.txid.as_str());
    let hits: Vec<u32> = (0..2)
        .filter(|n| {
            spenders[*n].as_ref().is_some_and(|s| {
                joint(s).is_none()
                    && !s.inputs.iter().any(|i| ours(i) && i.prev_vout != *n as u32)
                    && s.inputs
                        .iter()
                        .filter(|i| !ours(i))
                        .any(|i| i.address.as_ref().is_some_and(|a| payers.contains(a)))
            })
        })
        .map(|n| n as u32)
        .collect();
    (hits.len() == 1).then(|| hits[0])
}

/// The output a label does not name, where one names the other as a service's and no payer.
fn labelled(tx: &UtxoTx, labels: &ct_labels::LabelIndex) -> Option<u32> {
    use ct_trace::LabelLookup;
    if tx
        .input_addresses()
        .iter()
        .any(|a| labels.lookup(a).is_some())
    {
        return None;
    }
    let named = [0, 1].map(|n| labels.lookup(tx.outputs[n].address.as_ref().unwrap()));
    let service = |l: &ct_core::Label| {
        l.category.is_endpoint()
            && l.category != ct_core::EntityCategory::UnknownService
            && l.claim.confidence() >= Confidence::Medium
    };
    match &named {
        [Some(l), None] if service(l) => Some(1),
        [None, Some(l)] if service(l) => Some(0),
        _ => None,
    }
}

async fn judge(
    host: &dyn BitcoinProvider,
    from: String,
    stored: UtxoTx,
    change: Option<u32>,
    labels: &ct_labels::LabelIndex,
) -> Result<Case, String> {
    let e = |e: ct_providers::ProviderError| e.to_string();
    let mut pages: Vec<Vec<UtxoTx>> = Vec::new();
    for o in &stored.outputs {
        pages.push(
            host.address_start(o.address.as_ref().unwrap())
                .await
                .map_err(e)?
                .txs,
        );
    }
    // Read again with the kind of its signatures, which older recordings lack.
    let shown = pages.iter().flatten().find(|t| t.txid == stored.txid);
    let tx = match shown {
        Some(t) => t.clone(),
        None => host.tx(&stored.txid).await.map_err(e)?,
    };
    let height = tx.block.as_ref().ok_or("not confirmed")?.height;
    let mut spends: [Option<OutputSpend>; 2] = [0, 1].map(|n| {
        let by = pages[n as usize].iter();
        by.filter_map(|t| OutputSpend::shown_by(t, &tx.txid, n))
            .next()
    });
    if spends.iter().any(Option::is_none) {
        let list = host.outspends(&tx.txid).await.map_err(e)?;
        spends = [0, 1].map(|n: usize| list.get(n).cloned());
    }
    let mut spenders: [Option<UtxoTx>; 2] = [None, None];
    for n in 0..2 {
        let Some(id) = spends[n].as_ref().and_then(|s| s.spending_txid.clone()) else {
            continue;
        };
        spenders[n] = Some(match pages.iter().flatten().find(|t| t.txid == id) {
            Some(t) => t.clone(),
            None => host.tx(&id).await.map_err(e)?,
        });
    }
    let new = |n: usize| {
        let confirmed: Vec<_> = pages[n].iter().filter(|t| t.block.is_some()).collect();
        confirmed.len() < PAGE
            && !confirmed.iter().any(|t| {
                let h = t.block.as_ref().unwrap().height;
                let spends_it = t
                    .inputs
                    .iter()
                    .any(|i| i.prev_txid.as_ref() == Some(&tx.txid));
                t.txid != tx.txid && (h < height || h == height && !spends_it)
            })
    };
    let change = change
        .map(|n| (n, "ledger"))
        .or_else(|| cospent(&tx, &spenders).map(|n| (n, "co-spend")))
        .or_else(|| labelled(&tx, labels).map(|n| (n, "label")));
    Ok(Case {
        from,
        change: change.map(|(n, w)| (n, w.to_string())),
        today: detect_change(&tx).map(|g| (g.output, g.confidence)),
        facts: [0, 1].map(|n| {
            let spender = spenders[n].as_ref().map(TxHabits::from);
            facts(&tx, n, new(n), spender.as_ref())
        }),
        spent_by: [0, 1].map(|n: usize| spenders[n].as_ref().map(|t| t.txid.clone())),
        height,
    })
}

async fn read(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let labels = std::sync::Arc::new(ct_labels::LabelIndex::with_builtin().expect("labels"));
    let todo: Vec<_> = payments().into_iter().collect();
    eprintln!("{} payments", todo.len());
    let mut jobs = Vec::new();
    // One client for both halves, so the host is asked once a second in all. (blockstream.info
    // answered its half's first 302 on 2026-12-24, then limited the reader: left alone.)
    let http = HttpClient::new(HttpConfig {
        min_interval: Duration::from_secs(1),
        ..HttpConfig::default()
    })
    .unwrap();
    for part in 0..2usize {
        let file = dir.join(format!("part{part}.jsonl"));
        let done: BTreeSet<String> = std::fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<(String, Case)>(l).ok())
            .map(|(id, _)| id)
            .collect();
        let mine: Vec<_> = todo
            .iter()
            .enumerate()
            .filter(|(k, (id, _))| k % 2 == part && !done.contains(id))
            .map(|(_, x)| x.clone())
            .collect();
        let labels = labels.clone();
        let http = http.clone();
        jobs.push(tokio::spawn(async move {
            let host = Esplora::mempool_space(http);
            let mut out = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
                .unwrap();
            let n = mine.len();
            // Several at a time: most of a request is waiting; the client keeps the pace.
            let (host, labels) = (&host, &labels);
            let mut answers = futures_util::stream::iter(mine)
                .map(|(id, (from, tx, change))| async move {
                    (id, judge(host, from, tx, change, labels).await)
                })
                .buffer_unordered(6);
            let mut k = 0;
            while let Some((id, answer)) = answers.next().await {
                match answer {
                    Ok(c) => {
                        writeln!(out, "{}", serde_json::to_string(&(&id, &c)).unwrap()).unwrap()
                    }
                    Err(e) => eprintln!("{id}: {e}"),
                }
                k += 1;
                if k % 50 == 0 {
                    eprintln!("{}: {k} of {n}", host.name());
                }
            }
        }));
    }
    for j in jobs {
        j.await.unwrap();
    }
    let mut all: BTreeMap<String, Case> = BTreeMap::new();
    for part in 0..2 {
        let text = std::fs::read_to_string(dir.join(format!("part{part}.jsonl"))).unwrap();
        all.extend(
            text.lines()
                .filter_map(|l| serde_json::from_str::<(String, Case)>(l).ok()),
        );
    }
    eprintln!("{} of {} read", all.len(), todo.len());
    let mut gz = flate2::write::GzEncoder::new(
        std::fs::File::create(path(FILE)).unwrap(),
        flate2::Compression::best(),
    );
    gz.write_all(&serde_json::to_vec(&all).unwrap()).unwrap();
    gz.finish().unwrap();
}

#[derive(Default)]
struct Tally(usize, usize);

impl Tally {
    fn add(&mut self, right: bool) {
        *(if right { &mut self.0 } else { &mut self.1 }) += 1;
    }
}

fn measure(title: &str, cases: &[&Case]) {
    let truth = |c: &Case| c.change.as_ref().unwrap().0;
    let mut rows: BTreeMap<String, Tally> = BTreeMap::new();
    let mut speaks: BTreeMap<&str, Tally> = BTreeMap::new();
    for c in cases {
        let card = decide(c.facts).map(|n| n as u32);
        let used = c.today.filter(|t| t.1.followable());
        if let Some(n) = card {
            speaks.entry("b. the card").or_default().add(n == truth(c));
        }
        if let Some((n, _)) = used {
            speaks
                .entry("a. what a trace used: High or Medium")
                .or_default()
                .add(n == truth(c));
        }
        let alone = c.today.map(|(output, confidence)| ChangeGuess {
            output,
            score: 0.0,
            confidence,
            evidence: Vec::new(),
        });
        if let Some(g) = with_card(alone, Some(c.facts)).filter(|g| g.confidence.followable()) {
            speaks
                .entry("c. what a trace now uses: the card, or a guess it leans to")
                .or_default()
                .add(g.output == truth(c));
        }
        if let Some(n) = card.or(used.map(|t| t.0)) {
            speaks
                .entry("d. the card, else today's High or Medium")
                .or_default()
                .add(n == truth(c));
        }
        let level = c
            .today
            .map_or("no guess".to_string(), |t| format!("{:?}", t.1));
        let (how, right) = match (card, c.today) {
            (None, Some((n, _))) => ("card silent (today's answer judged)", n == truth(c)),
            (None, None) => ("card silent", false),
            (Some(n), Some((m, _))) if n != m => {
                ("card names the other (card judged)", n == truth(c))
            }
            (Some(n), Some(_)) => ("card agrees", n == truth(c)),
            (Some(n), None) => ("card alone", n == truth(c)),
        };
        rows.entry(format!("today {level}, {how}"))
            .or_default()
            .add(right);
    }
    println!("\n### {title}: {} payments\n", cases.len());
    println!("| Rule | Right | Wrong |\n|---|---|---|");
    for (k, t) in &speaks {
        println!("| {k} | {} | {} |", t.0, t.1);
    }
    for (k, t) in &rows {
        println!("| {k} | {} | {} |", t.0, t.1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("read") {
        let dir = PathBuf::from(args.get(1).expect("a folder for what was read"));
        tokio::runtime::Runtime::new().unwrap().block_on(read(&dir));
        return;
    }
    let all: BTreeMap<String, Case> =
        serde_json::from_slice(&read_gz(&path(FILE))).expect("card corpus");
    let known: Vec<&Case> = all.values().filter(|c| c.change.is_some()).collect();
    let of = |f: &dyn Fn(&Case) -> bool| -> Vec<&Case> {
        known.iter().copied().filter(|c| f(c)).collect()
    };
    let how = |c: &Case, w: &str| c.change.as_ref().unwrap().1 == w;
    println!(
        "{} payments the card can read, {} with a known change",
        all.len(),
        known.len()
    );
    measure("Mint requests (many payers)", &of(&|c| c.from == "mint"));
    measure("Burn requests (one payer)", &of(&|c| c.from == "burn"));
    measure(
        "Ledger, the payment's address new as well",
        &of(&|c| how(c, "ledger") && c.facts[1 - c.change.as_ref().unwrap().0 as usize].new),
    );
    measure("Stored, co-spend", &of(&|c| how(c, "co-spend")));
    measure("Stored, label", &of(&|c| how(c, "label")));
    let used = |c: &&Case| c.today.is_some_and(|t| t.1.followable());
    let stored: Vec<&Case> = all.values().filter(|c| c.from == "stored").collect();
    println!(
        "\nAll {} stored payments: today speaks in {}, the card in {}, both in {}",
        stored.len(),
        stored.iter().filter(|c| used(c)).count(),
        stored.iter().filter(|c| decide(c.facts).is_some()).count(),
        stored
            .iter()
            .filter(|c| used(c) && decide(c.facts).is_some())
            .count()
    );
}
