//! Every stored Bitcoin trace (short traces, scenarios, golden cases) with the traces' change
//! rule as it is and with the change card (ADR-0123), on the same facts: each request is
//! answered from the trace's recording, and what only the card needs is read live into a cache.
//!
//! `cargo run --release -p ct-verify --example card_traces -- CACHE.sqlite OUT_DIR [--full] [--batches|--home] [ID…]`
//! `--full` runs them at the app's own limits instead of the stored ones, which reads the most
//! live: one request a second, the traces most likely to change first, then every seventh.
//! `--batches` compares the rule on batch after batch (ADR-0156) instead of the card, `--home` the one on
//! where the change went (ADR-0181) with the rest as the app has it; forward traces only.

#[path = "../tests/short/mod.rs"]
mod short;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, Chain, OutputSpend, UtxoTx};
use ct_labels::LabelIndex;
use ct_providers::esplora::Esplora;
use ct_providers::{BitcoinProvider, HttpClient, HttpConfig, ProviderError};
use ct_store::{CachePolicy, CachedBitcoin, Store};
use ct_trace::testing::{Recording, Replay};
use ct_trace::{Direction, FlowRole, Seed, TraceConfig, TraceReport, trace_bitcoin};
use futures_util::StreamExt;
use short::Trace;

/// The rule compared.
#[derive(Clone, Copy, PartialEq)]
enum Rule {
    Card,
    Batches,
    Home,
}

struct Both<'a> {
    stored: Replay,
    live: &'a dyn BitcoinProvider,
    asked: std::sync::Mutex<u32>,
}

impl Both<'_> {
    fn count(&self) {
        *self.asked.lock().unwrap() += 1;
    }
}

#[async_trait]
impl BitcoinProvider for Both<'_> {
    fn name(&self) -> &str {
        "recording, then live"
    }
    async fn tip_height(&self) -> Result<u64, ProviderError> {
        match self.stored.tip_height().await {
            Ok(h) if h > 0 => Ok(h),
            _ => self.live.tip_height().await,
        }
    }
    async fn address_summary(&self, a: &Address) -> Result<AddressSummary, ProviderError> {
        match self.stored.address_summary(a).await {
            Ok(x) => Ok(x),
            Err(_) => {
                self.count();
                self.live.address_summary(a).await
            }
        }
    }
    async fn address_txs(
        &self,
        a: &Address,
        after: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        match self.stored.address_txs(a, after).await {
            Ok(x) => Ok(x),
            Err(_) => {
                self.count();
                self.live.address_txs(a, after).await
            }
        }
    }
    async fn tx(&self, id: &str) -> Result<UtxoTx, ProviderError> {
        match self.stored.tx(id).await {
            Ok(x) => Ok(x),
            Err(_) => {
                self.count();
                self.live.tx(id).await
            }
        }
    }
    async fn outspends(&self, id: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        match self.stored.outspends(id).await {
            Ok(x) => Ok(x),
            Err(_) => {
                self.count();
                self.live.outspends(id).await
            }
        }
    }
    async fn known_spend(&self, id: &str, vout: u32) -> Option<OutputSpend> {
        self.stored.known_spend(id, vout).await
    }
}

fn golden() -> Vec<(String, Seed, TraceConfig, Recording)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ct-trace/tests/golden");
    let mut out = Vec::new();
    for f in std::fs::read_dir(&dir).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_none_or(|x| x != "toml") {
            continue;
        }
        let v: toml::Value = toml::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let t = &v["trace"];
        let txid = t["txid"].as_str().unwrap().to_string();
        let seed = match (t.get("vout"), t.get("to")) {
            (Some(n), _) => Seed::Output {
                txid,
                vout: n.as_integer().unwrap() as u32,
            },
            (None, Some(a)) => Seed::Payment {
                txid,
                address: Address::parse(Chain::Bitcoin, a.as_str().unwrap()).unwrap(),
            },
            _ => Seed::Tx { txid },
        };
        let number = |k: &str| t.get(k).and_then(|x| x.as_integer());
        let config = TraceConfig {
            direction: if t["direction"].as_str() == Some("backward") {
                Direction::Backward
            } else {
                Direction::Forward
            },
            max_hops: number("max_hops").unwrap() as u32,
            max_txs: number("max_txs").unwrap() as u32,
            min_amount: number("min_amount_sats").map(|x| x as u64),
            check_addresses: t
                .get("check_addresses")
                .and_then(|x| x.as_bool())
                .unwrap_or(false),
            ..Default::default()
        };
        let rec = dir.join(v["case"]["recording"].as_str().unwrap());
        out.push((
            format!("golden/{}", v["case"]["id"].as_str().unwrap()),
            seed,
            config,
            serde_json::from_str(&std::fs::read_to_string(rec).unwrap()).unwrap(),
        ));
    }
    out
}

/// What of a report the change rule can move.
fn line(r: &TraceReport) -> String {
    let marks: BTreeMap<String, String> = r
        .flows
        .iter()
        .filter_map(|f| match &f.role {
            FlowRole::Change { confidence, .. } => {
                Some((f.to_coin.clone()?, format!("{confidence:?}")))
            }
            _ => None,
        })
        .collect();
    let of = |l: &str| marks.values().filter(|x| *x == l).count();
    format!(
        "change marks {} High {} Medium, peel steps {}, leads {}, transactions {}, farthest {}",
        of("High"),
        of("Medium"),
        r.stats.peel_steps,
        r.leads.len(),
        r.stats.txs_examined,
        r.leads.iter().map(|l| l.hops).max().unwrap_or(0)
    )
}

fn ends(r: &TraceReport) -> BTreeMap<(String, String), u64> {
    let mut out = BTreeMap::new();
    for l in &r.leads {
        let at = l
            .address
            .as_ref()
            .map_or(String::new(), |a| a.as_str().to_string());
        *out.entry((l.title.clone(), at)).or_default() += l.amount;
    }
    out
}

#[tokio::main]
async fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let full = args.iter().any(|a| a == "--full");
    let rule = match &args {
        a if a.iter().any(|a| a == "--batches") => Rule::Batches,
        a if a.iter().any(|a| a == "--home") => Rule::Home,
        _ => Rule::Card,
    };
    args.retain(|a| !["--full", "--batches", "--home"].contains(&a.as_str()));
    let (cache, dir) = (Path::new(&args[0]), Path::new(&args[1]));
    std::fs::create_dir_all(dir).unwrap();
    let http = HttpClient::new(HttpConfig {
        min_interval: Duration::from_millis(if full { 1000 } else { 700 }),
        ..HttpConfig::default()
    })
    .unwrap();
    let live = CachedBitcoin::new(
        Esplora::mempool_space(http),
        Store::open(cache).unwrap(),
        CachePolicy::default(),
    );
    let mut all = golden();
    for set in ["bitcoin-scenarios", "bitcoin"] {
        for e in &short::load_manifest(set).unwrap().traces {
            if let Trace::Bitcoin {
                seed,
                config,
                recording,
                ..
            } = short::read_trace(set, e).unwrap()
            {
                all.push((format!("{set}/{}", e.id), seed, config, recording));
            }
        }
    }
    let labels = LabelIndex::with_builtin().unwrap();
    if full {
        // All read as it is now: older recordings lack the kind of each signature.
        for (_, _, config, rec) in &mut all {
            *config = TraceConfig {
                direction: config.direction,
                ..TraceConfig::default()
            };
            *rec = Recording::default();
        }
        order(&mut all);
    }
    all.retain(|t| args.len() <= 2 || args[2..].iter().any(|a| t.0.contains(a.as_str())));
    all.retain(|t| rule == Rule::Card || t.2.direction == Direction::Forward);
    let compared = futures_util::stream::iter(all)
        .map(|t| compare(t, &live, &labels, dir, rule))
        .buffer_unordered(if full { 4 } else { 1 });
    let mut compared = std::pin::pin!(compared);
    let (mut changed, mut n) = (0, 0);
    while let Some(moved) = compared.next().await {
        let Some(moved) = moved else { continue };
        n += 1;
        changed += usize::from(moved);
    }
    println!("{n} traces, {changed} end differently");
}

/// The traces whose stored form changed or once lost steps, the golden cases, the scenarios,
/// then the rest by every seventh: fixed before any full-length trace was read.
fn order(all: &mut Vec<(String, Seed, TraceConfig, Recording)>) {
    const FIRST: [&str; 9] = [
        "/096-", "/116-", "/053-", "/054-", "/043-", "/026-", "/037-", "/081-", "colonial",
    ];
    let rank = |k: usize, id: &str| {
        if let Some(n) = FIRST.iter().position(|f| id.contains(f)) {
            (0, n)
        } else if id.starts_with("golden/") {
            (1, k)
        } else if id.starts_with("bitcoin-scenarios/") {
            (2, k)
        } else {
            (3 + k % 7, k)
        }
    };
    let mut keyed: Vec<_> = std::mem::take(all).into_iter().enumerate().collect();
    keyed.sort_by_key(|(k, t)| rank(*k, &t.0));
    all.extend(keyed.into_iter().map(|(_, t)| t));
}

/// One trace without and with the rule compared, printed; whether its ends differ, `None` where it
/// could not be read.
async fn compare(
    (id, seed, config, rec): (String, Seed, TraceConfig, Recording),
    live: &dyn BitcoinProvider,
    labels: &LabelIndex,
    dir: &Path,
    rule: Rule,
) -> Option<bool> {
    let mut both = Vec::new();
    let mut asked = Vec::new();
    for on in [false, true] {
        let p = Both {
            stored: Replay::new(rec.clone()),
            live,
            asked: Default::default(),
        };
        let config = TraceConfig {
            change_card: match rule {
                Rule::Card => on,
                Rule::Batches => config.change_card,
                Rule::Home => true,
            },
            batch_runs: rule == Rule::Home || (rule == Rule::Batches && on),
            change_home: rule == Rule::Home && on,
            ..config.clone()
        };
        match trace_bitcoin(&p, labels, seed.clone(), config, &mut |_| {}).await {
            Ok(r) => both.push(r),
            Err(e) => {
                eprintln!("{id}: {e}");
                return None;
            }
        }
        asked.push(*p.asked.lock().unwrap());
    }
    let (old, new) = (&both[0], &both[1]);
    let (a, b) = (ends(old), ends(new));
    let mut out = format!(
        "{id} (extra reads {}, before {})\n  before: {}\n  after:  {}\n",
        asked[1] - asked[0].min(asked[1]),
        asked[0],
        line(old),
        line(new)
    );
    if a != b {
        let seed = old.seed_amount.max(1);
        let pc = |v: u64| format!("{:.1}%", v as f64 * 100.0 / seed as f64);
        for (k, v) in a.iter().filter(|(k, v)| b.get(*k) != Some(*v)) {
            let now = b.get(k).copied().unwrap_or(0);
            out += &format!("    {} {}: {} -> {}\n", k.0, k.1, pc(*v), pc(now));
        }
        for (k, v) in b.iter().filter(|(k, _)| !a.contains_key(*k)) {
            out += &format!("    {} {}: 0% -> {}\n", k.0, k.1, pc(*v));
        }
    }
    print!("{out}");
    std::fs::write(
        dir.join(format!("{}.json", id.replace('/', "_"))),
        serde_json::to_vec(&both).unwrap(),
    )
    .unwrap();
    Some(a != b)
}
