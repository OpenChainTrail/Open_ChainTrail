//! The most-wanted list (ADR-0106): the unnamed services the project's own test traces end at
//! (or, traced backward, come from), those a name would help most first. No request.
//!
//! ```sh
//! cargo run --release -p ct-verify --example most_wanted              # prints it
//! cargo run --release -p ct-verify --example most_wanted -- --write   # writes docs/MOST_WANTED.md
//! ```
//!
//! Read: the short-trace sets (ADR-0035), the golden cases of public documents, and the court
//! cases of the error-rate corpus. All are public payments kept in this repository for tests;
//! no trace of a user is ever read. Each is replayed from its recording with the built-in labels
//! on, as `named_ends` does.
//!
//! The even half of the sampled sets is **not** read here: `named_ends` measures naming on it, and
//! a list drawn from it would turn that check into a target.
//!
//! An address counts once per trace where it stands for `MIN_SHARE` of the traced amount or more;
//! the cases of one court filing count as one, since they are one story told many times. The order
//! is by those counts, then by the share of the money (in steps of a tenth), then by how much the
//! wallet is used. A Bitcoin address the source counted fewer than `MIN_USE` transactions at is
//! left off: a deposit address of one customer, which a name would serve once. A place on the list
//! says only that no label names the address: not who holds it, and nothing bad.

#[path = "../tests/error_rates/corpus.rs"]
mod corpus;
#[path = "../tests/short/mod.rs"]
mod short;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use ct_core::{Address, Chain, EntityCategory};
use ct_labels::LabelIndex;
use ct_trace::account::testing::{AccountRecording, AccountReplay};
use ct_trace::account::{AccountSeed, AccountTraceConfig, AllocationRule, trace_account};
use ct_trace::testing::{Recording, Replay};
use ct_trace::{Direction, LeadKind, Seed, TraceConfig, trace_bitcoin};
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// Ten-thousandths of the traced amount an end must stand for to count (1%).
const MIN_SHARE: u128 = 100;
/// Transactions a Bitcoin address must have been counted at to be listed.
const MIN_USE: u64 = 100;
/// Rows written per chain.
const ROWS: usize = 25;

#[derive(Deserialize)]
struct Note {
    note: String,
    #[serde(default)]
    skip: bool,
}

/// What the traces say of one unnamed address.
#[derive(Default)]
struct Wanted {
    /// Each trace it ends, with its share of that trace's amount in ten-thousandths.
    traces: BTreeMap<String, u128>,
    backward: bool,
    contract: bool,
    /// Movements the source counted at the address when the trace was recorded.
    movements: u64,
    /// Transactions in the recordings that pay it.
    paid_in: BTreeSet<String>,
}

type Key = (Chain, String);

#[derive(Default)]
struct List {
    wanted: BTreeMap<Key, Wanted>,
    replayed: usize,
    left_out: Vec<String>,
    /// Recipients of every recorded transaction, to count what pays a wanted address.
    paid: BTreeMap<Key, BTreeSet<String>>,
}

impl List {
    fn end(&mut self, address: &Address, trace: &str, share: u128, direction: Direction) {
        let w = self
            .wanted
            .entry((address.chain(), address.to_string()))
            .or_default();
        *w.traces.entry(trace.to_string()).or_default() += share;
        w.backward |= direction == Direction::Backward;
    }

    fn pays(&mut self, address: &Address, tx: &str) {
        self.paid
            .entry((address.chain(), address.to_string()))
            .or_default()
            .insert(tx.to_string());
    }

    async fn bitcoin(
        &mut self,
        id: &str,
        seed: Seed,
        config: TraceConfig,
        recording: Recording,
        labels: &LabelIndex,
    ) {
        let direction = config.direction;
        let p = Replay::new(recording.clone());
        let r = match trace_bitcoin(&p, labels, seed, config, &mut |_| {}).await {
            Ok(r) if p.misses().is_empty() => r,
            _ => return self.left_out.push(id.into()),
        };
        self.replayed += 1;
        for tx in recording
            .txs
            .values()
            .chain(recording.histories.values().flatten())
        {
            for a in tx.outputs.iter().filter_map(|o| o.address.as_ref()) {
                self.pays(a, &tx.txid);
            }
        }
        for l in &r.leads {
            let Some(a) = unnamed(&l.kind, l.category, l.address.as_ref()) else {
                continue;
            };
            let share = share(u128::from(l.amount), u128::from(r.seed_amount));
            self.end(a, id, share, direction);
            if let Some(s) = recording.summaries.get(&a.to_string()) {
                let w = self.wanted.get_mut(&(a.chain(), a.to_string())).unwrap();
                w.movements = w.movements.max(s.tx_count);
            }
        }
    }

    async fn account(
        &mut self,
        id: &str,
        seed: AccountSeed,
        config: AccountTraceConfig,
        mut recording: AccountRecording,
        labels: &LabelIndex,
    ) {
        let direction = config.direction;
        // The recording holds the empty label answers of a labels-off run.
        recording.labels = None;
        let p = AccountReplay::new(recording.clone());
        let answered = p.labels(labels);
        let r = match trace_account(&p, &answered, seed, config, &mut |_| {}).await {
            Ok(r) if p.misses().is_empty() => r,
            _ => return self.left_out.push(id.into()),
        };
        self.replayed += 1;
        for t in recording.history.values().flat_map(|h| &h.transfers) {
            self.pays(&t.to, &t.tx_hash);
        }
        for l in &r.leads {
            let Some(a) = unnamed(&l.kind, l.category, l.address.as_ref()) else {
                continue;
            };
            self.end(a, id, share(l.seed_equivalent, r.seed_amount), direction);
            if let Some(s) = recording.accounts.get(&a.to_string()) {
                let w = self.wanted.get_mut(&(a.chain(), a.to_string())).unwrap();
                w.contract |= s.is_contract;
                w.movements = w.movements.max(s.tx_count + s.token_transfer_count);
            }
        }
    }
}

/// The address of an end that behaves like a service and that no label names.
fn unnamed<'a>(
    kind: &LeadKind,
    category: Option<EntityCategory>,
    address: Option<&'a Address>,
) -> Option<&'a Address> {
    (*kind == LeadKind::Endpoint && category == Some(EntityCategory::UnknownService))
        .then_some(address)
        .flatten()
}

fn share(amount: u128, seed: u128) -> u128 {
    (amount * 10_000).checked_div(seed).unwrap_or(0)
}

/// What a trace is a case of: a court filing for its many cases, itself for any other.
fn story(id: &str) -> &str {
    match id.strip_prefix("court ") {
        Some(rest) => rest.split(' ').next().unwrap_or(rest),
        None => id,
    }
}

/// Whether a sampled trace belongs to the half `named_ends` keeps for its check.
fn held_out(set: &str, id: &str) -> bool {
    let sampled = matches!(set, "bitcoin" | "ethereum" | "tron");
    let number: Option<usize> = id.split('-').next().and_then(|n| n.parse().ok());
    sampled && number.is_none_or(|n| n % 2 == 0)
}

async fn short_traces(list: &mut List, labels: &LabelIndex) -> usize {
    let mut held = 0;
    for set in short::SETS {
        let m = short::load_manifest(set).expect("the set's manifest");
        for e in &m.traces {
            if held_out(set, &e.id) {
                held += 1;
                continue;
            }
            let id = format!("{set} {}", e.id);
            match short::read_trace(set, e).expect("a readable trace") {
                short::Trace::Bitcoin {
                    seed,
                    config,
                    recording,
                    ..
                } => list.bitcoin(&id, seed, config, recording, labels).await,
                short::Trace::Account {
                    seed,
                    config,
                    recording,
                    ..
                } => list.account(&id, seed, config, recording, labels).await,
            }
        }
    }
    held
}

/// A golden case's settings, Bitcoin's and the account chains' in one (`ct-trace/tests/golden`).
#[derive(Deserialize)]
struct Golden {
    case: GoldenCase,
    trace: GoldenTrace,
}

#[derive(Deserialize)]
struct GoldenCase {
    id: String,
    recording: String,
}

#[derive(Deserialize)]
struct GoldenTrace {
    direction: Direction,
    max_hops: u32,
    txid: Option<String>,
    vout: Option<u32>,
    to: Option<String>,
    max_txs: Option<u32>,
    min_amount_sats: Option<u64>,
    check_addresses: Option<bool>,
    chain: Option<Chain>,
    tx: Option<String>,
    token: Option<String>,
    max_addresses: Option<u32>,
    max_history: Option<u32>,
    min_units: Option<String>,
    rule: Option<AllocationRule>,
}

fn json<T: DeserializeOwned>(path: &Path) -> T {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

async fn golden(list: &mut List, labels: &LabelIndex) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ct-trace/tests/golden");
    for dir in [root.clone(), root.join("account")] {
        let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        cases.sort();
        for path in cases {
            let g: Golden = toml::from_str(&std::fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let id = format!("golden {}", g.case.id);
            let recording = dir.join(&g.case.recording);
            let t = g.trace;
            let at = |chain, text: &str| Address::parse(chain, text).unwrap();
            if let Some(chain) = t.chain {
                let defaults = AccountTraceConfig::default();
                let seed = AccountSeed {
                    tx_hash: t.tx.unwrap(),
                    to: at(chain, &t.to.unwrap()),
                    token: t.token.map(|a| at(chain, &a)),
                    more: Vec::new(),
                };
                let config = AccountTraceConfig {
                    direction: t.direction,
                    max_hops: t.max_hops,
                    max_addresses: t.max_addresses.unwrap(),
                    max_history: t.max_history.unwrap_or(defaults.max_history),
                    min_amount: t.min_units.map(|m| m.parse().unwrap()),
                    rule: t.rule.unwrap_or_default(),
                    check_addresses: t.check_addresses.unwrap_or(true),
                    ..defaults
                };
                list.account(&id, seed, config, json(&recording), labels)
                    .await;
            } else {
                let txid = t.txid.unwrap();
                let seed = match (t.vout, t.to) {
                    (Some(vout), _) => Seed::Output { txid, vout },
                    (None, Some(to)) => Seed::Payment {
                        txid,
                        address: at(Chain::Bitcoin, &to),
                    },
                    (None, None) => Seed::Tx { txid },
                };
                let config = TraceConfig {
                    direction: t.direction,
                    max_hops: t.max_hops,
                    max_txs: t.max_txs.unwrap(),
                    min_amount: t.min_amount_sats,
                    check_addresses: t.check_addresses.unwrap_or(false),
                    ..Default::default()
                };
                list.bitcoin(&id, seed, config, json(&recording), labels)
                    .await;
            }
        }
    }
}

async fn court(list: &mut List, labels: &LabelIndex) {
    let c: corpus::CourtCorpus = corpus::read_gz(corpus::COURT).expect("the court corpus");
    for case in &c.cases {
        let id = format!("court {}", case.key());
        let recording = case.recording(&c.pool);
        list.bitcoin(
            &id,
            case.seed.clone(),
            case.config.clone(),
            recording,
            labels,
        )
        .await;
    }
    let c: corpus::CourtAccountCorpus =
        corpus::read_gz("court-accounts.json.gz").expect("the court accounts corpus");
    for case in c.cases {
        let id = format!("court {}", case.key);
        list.account(&id, case.seed, case.config, case.recording, labels)
            .await;
    }
}

fn chain_name(chain: Chain) -> &'static str {
    match chain {
        Chain::Bitcoin => "Bitcoin",
        Chain::Ethereum => "Ethereum",
        Chain::Tron => "Tron",
        Chain::Arbitrum => "Arbitrum One",
        Chain::Optimism => "OP Mainnet",
        Chain::Base => "Base",
    }
}

/// 1,234,567.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

fn page(list: &List, held: usize, notes: &BTreeMap<String, Note>) -> String {
    let mut out = String::from(
        "# Most wanted: the unnamed wallets a name would help most\n\n\
         <!-- Written by `cargo run --release -p ct-verify --example most_wanted -- --write` \
         (ADR-0106); do not edit. What is known of an address goes in \
         crates/ct-verify/examples/most_wanted/notes.toml. -->\n\n\
         Services that ChainTrail's own test traces end at, or come from when traced backward, and that no \
         built-in label names. The first of each list is where one name helps most. A place here says only \
         that nobody is named: not who holds the address, and nothing bad about it. Know one of them? \
         [Suggest a name](LABEL_CORRECTIONS.md#suggesting-a-name), with proof the project can check.\n\n",
    );
    let _ = writeln!(
        out,
        "Read from {} public payments kept in this repository for tests, never from a user's trace. {held} \
         more are left aside to measure naming on (`named_ends`), and {} could not be replayed with today's \
         labels.\n",
        list.replayed,
        list.left_out.len()
    );
    for chain in Chain::ALL {
        let mut small = 0;
        let mut rows: Vec<(&String, &Wanted, usize, u128)> = list
            .wanted
            .iter()
            .filter(|((c, a), _)| *c == chain && !notes.get(a).is_some_and(|n| n.skip))
            .map(|((_, a), w)| {
                let counted: Vec<(&String, u128)> = w
                    .traces
                    .iter()
                    .map(|(id, s)| (id, *s))
                    .filter(|(_, s)| *s >= MIN_SHARE)
                    .collect();
                let stories: BTreeSet<&str> = counted.iter().map(|(id, _)| story(id)).collect();
                let money: u128 = counted.iter().map(|(_, s)| s).sum();
                (a, w, stories.len(), money / counted.len().max(1) as u128)
            })
            .filter(|r| r.2 > 0)
            .collect();
        if chain == Chain::Bitcoin {
            let all = rows.len();
            rows.retain(|r| r.1.movements >= MIN_USE);
            small = all - rows.len();
        }
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| {
            (b.2, b.3 / 1_000, b.1.movements, b.3, a.0).cmp(&(
                a.2,
                a.3 / 1_000,
                a.1.movements,
                a.3,
                b.0,
            ))
        });
        let _ = writeln!(out, "## {} ({})\n", chain_name(chain), rows.len());
        if rows.len() > ROWS || small > 0 {
            let _ = writeln!(
                out,
                "The first {} are shown; {small} more addresses with fewer than {MIN_USE} transactions are \
                 left off, since a name would serve them once.\n",
                rows.len().min(ROWS)
            );
        }
        out.push_str(
            "| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |\n\
             |---:|---|---:|---:|---:|---:|---|\n",
        );
        for (i, (address, w, traces, share)) in rows.iter().take(ROWS).enumerate() {
            let mut known: Vec<String> = Vec::new();
            if w.contract {
                known.push("a contract".into());
            }
            if w.backward {
                known.push("a payment traced backward came from it".into());
            }
            if let Some(n) = notes.get(*address) {
                known.push(n.note.clone());
            }
            let _ = writeln!(
                out,
                "| {} | `{address}` | {traces} | {}% | {} | {} | {} |",
                i + 1,
                share / 100,
                if w.movements >= MIN_USE {
                    grouped(w.movements)
                } else {
                    "not counted".into()
                },
                grouped(w.paid_in.len() as u64),
                known.join("; ")
            );
        }
        out.push('\n');
    }
    out.push_str(
        "**Traces**: test traces with at least 1% of their money there; the cases of one court filing count as \
         one. **Share of the money**: its average share of those traces' money. **Movements**: what the data \
         source counted at the address when the trace was recorded; some sources stop counting early, and most \
         test traces do not ask. **Payments to it seen**: transactions in the recordings that pay it, a place \
         to start grouping from.\n",
    );
    out
}

#[tokio::main]
async fn main() {
    let labels = LabelIndex::with_builtin().expect("the built-in labels");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let notes: BTreeMap<String, Note> = toml::from_str(
        &std::fs::read_to_string(here.join("examples/most_wanted/notes.toml")).unwrap(),
    )
    .expect("notes.toml");
    let mut list = List::default();
    let held = short_traces(&mut list, &labels).await;
    golden(&mut list, &labels).await;
    court(&mut list, &labels).await;
    let paid = std::mem::take(&mut list.paid);
    for (key, w) in &mut list.wanted {
        w.paid_in = paid.get(key).cloned().unwrap_or_default();
    }
    let text = page(&list, held, &notes);
    if std::env::args().any(|a| a == "--write") {
        std::fs::write(here.join("../../docs/MOST_WANTED.md"), &text).unwrap();
        println!("docs/MOST_WANTED.md written");
    } else {
        print!("{text}");
    }
    for id in &list.left_out {
        eprintln!("left out, it needs data its recording lacks: {id}");
    }
}
