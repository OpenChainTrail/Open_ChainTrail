//! A performance guard on every push (review 5, engineering F5): the largest recorded traces
//! replay offline from their recordings within a generous time bound, so a change that makes
//! a trace engine many times slower fails CI instead of reaching a user as a trace that never
//! seems to end. A plain `cargo test`, no benchmark tool.
//!
//! The traces are the [`LARGEST`] largest recordings of each engine, by their size as
//! uncompressed JSON, each replayed [`ROUNDS`] times: for Bitcoin from the short-trace sets
//! (the largest Bitcoin recordings there are); for the account chains from the short-trace
//! sets and the golden cases of `ct-trace` together (the golden ones are the largest account
//! recordings). A replay reads nothing from the network: every request is answered by its
//! recording.
//!
//! Measured on the development machine (4 cores, the debug build `cargo test` makes,
//! 2026-12-19, three runs), [`ROUNDS`] rounds of the five: Bitcoin 0.43–0.45 s (the largest,
//! bitcoin/039-consolidation-backward, about 17 ms a replay), accounts 0.21–0.23 s (the
//! largest, the golden sdny-2025-tron-backward, about 17 ms a replay). The bound, [`BOUND`] for
//! each engine's five, is eleven times the slower of the two, so a slow CI runner (Windows,
//! macOS, a busy shared machine) passes, while a change that makes replays an order of
//! magnitude slower (a lookup that turned quadratic, a cache that stopped working) fails. When
//! the engines get slower for a good reason, measure again and change the numbers here with
//! the bound. Run it alone with `cargo test -p ct-verify --test replay_time -- --nocapture` to
//! see each replay's time.

mod short;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ct_core::{Address, Chain};
use ct_trace::account::testing::{AccountRecording, AccountReplay};
use ct_trace::account::{AccountSeed, AccountTraceConfig, AllocationRule, trace_account};
use ct_trace::{Direction, NoLabels};
use serde::Deserialize;

/// Each trace is replayed this many times (one replay is too short to time reliably).
const ROUNDS: u32 = 10;
/// The longest one engine's five largest traces may take, all rounds together.
const BOUND: Duration = Duration::from_secs(5);
/// Traces per engine.
const LARGEST: usize = 5;

/// A recorded trace to replay.
enum Recorded {
    Short(Box<short::Trace>),
    Golden(Box<Golden>),
}

/// A golden account case: its seed, settings and recording.
struct Golden {
    seed: AccountSeed,
    config: AccountTraceConfig,
    recording: AccountRecording,
}

impl Recorded {
    async fn replay(&self) -> Result<(), String> {
        match self {
            Recorded::Short(t) => short::replayed(t).await.map(|_| ()),
            Recorded::Golden(g) => {
                let p = AccountReplay::new(g.recording.clone());
                trace_account(
                    &p,
                    &p.labels(&NoLabels),
                    g.seed.clone(),
                    g.config.clone(),
                    &mut |_| {},
                )
                .await
                .map(|_| ())
                .map_err(|e| format!("the replay failed: {e}"))
            }
        }
    }
}

/// The golden account case's settings, as `ct-trace/tests/golden_account.rs` reads them.
#[derive(Deserialize)]
struct GoldenCase {
    case: GoldenMeta,
    trace: GoldenSpec,
}

#[derive(Deserialize)]
struct GoldenMeta {
    recording: String,
}

#[derive(Deserialize)]
struct GoldenSpec {
    chain: Chain,
    direction: Direction,
    tx: String,
    to: String,
    token: Option<String>,
    max_hops: u32,
    max_addresses: u32,
    #[serde(default)]
    max_history: Option<u32>,
    #[serde(default)]
    min_units: Option<String>,
    #[serde(default)]
    rule: Option<AllocationRule>,
    #[serde(default = "yes")]
    check_addresses: bool,
}

fn yes() -> bool {
    true
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ct-trace/tests/golden/account")
}

/// Every candidate of one engine: (uncompressed size, name, how to read it).
fn candidates(bitcoin: bool) -> Vec<(usize, String, Source)> {
    let mut all = Vec::new();
    for chain in short::SETS {
        if chain.starts_with("bitcoin") != bitcoin {
            continue;
        }
        let m = short::load_manifest(chain).expect("a manifest");
        for e in m.traces {
            let path = short::trace_path(chain, &e.id);
            let bytes = std::fs::read(&path).unwrap_or_else(|err| panic!("{path:?}: {err}"));
            let mut json = Vec::new();
            flate2::read::GzDecoder::new(&bytes[..])
                .read_to_end(&mut json)
                .unwrap_or_else(|err| panic!("{path:?}: {err}"));
            all.push((
                json.len(),
                format!("{chain}/{}", e.id),
                Source::Short(chain.to_string(), e),
            ));
        }
    }
    if !bitcoin {
        for entry in std::fs::read_dir(golden_dir()).expect("the golden account cases") {
            let path = entry.expect("a directory entry").path();
            if path.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            let case: GoldenCase =
                toml::from_str(&std::fs::read_to_string(&path).expect("a case file"))
                    .unwrap_or_else(|err| panic!("{path:?}: {err}"));
            let recording = golden_dir().join(&case.case.recording);
            let size = std::fs::metadata(&recording)
                .unwrap_or_else(|err| panic!("{recording:?}: {err}"))
                .len() as usize;
            let name = format!(
                "golden/{}",
                path.file_stem().unwrap_or_default().to_string_lossy()
            );
            all.push((size, name, Source::Golden(Box::new(case), recording)));
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    all
}

enum Source {
    Short(String, short::Entry),
    Golden(Box<GoldenCase>, PathBuf),
}

fn load(source: Source) -> Recorded {
    match source {
        Source::Short(chain, e) => Recorded::Short(Box::new(
            short::read_trace(&chain, &e).unwrap_or_else(|err| panic!("{err}")),
        )),
        Source::Golden(case, path) => {
            let t = &case.trace;
            let recording: AccountRecording =
                serde_json::from_str(&std::fs::read_to_string(&path).expect("a recording"))
                    .unwrap_or_else(|err| panic!("{path:?}: {err}"));
            let defaults = AccountTraceConfig::default();
            Recorded::Golden(Box::new(Golden {
                seed: AccountSeed {
                    tx_hash: t.tx.clone(),
                    to: Address::parse(t.chain, &t.to).expect("the case's address"),
                    token: t
                        .token
                        .as_deref()
                        .map(|a| Address::parse(t.chain, a).expect("the case's token")),
                    more: Vec::new(),
                },
                config: AccountTraceConfig {
                    direction: t.direction,
                    max_hops: t.max_hops,
                    max_addresses: t.max_addresses,
                    max_history: t.max_history.unwrap_or(defaults.max_history),
                    min_amount: t
                        .min_units
                        .as_deref()
                        .map(|m| m.parse().expect("the case's minimum")),
                    rule: t.rule.unwrap_or_default(),
                    check_addresses: t.check_addresses,
                    ..defaults
                },
                recording,
            }))
        }
    }
}

async fn time_replays(bitcoin: bool) -> Duration {
    let picked: Vec<(String, Recorded)> = candidates(bitcoin)
        .into_iter()
        .take(LARGEST)
        .map(|(_, name, source)| (name, load(source)))
        .collect();
    assert_eq!(picked.len(), LARGEST, "fewer recordings than {LARGEST}");
    let mut total = Duration::ZERO;
    for (name, t) in &picked {
        let start = Instant::now();
        for _ in 0..ROUNDS {
            t.replay()
                .await
                .unwrap_or_else(|err| panic!("{name}: {err}"));
        }
        let spent = start.elapsed();
        println!("{name}: {ROUNDS} replays in {spent:?}");
        total += spent;
    }
    total
}

/// One test, the engines one after the other: two timings running side by side on a small
/// runner would slow each other down.
#[tokio::test]
async fn the_largest_recorded_traces_replay_in_time() {
    for (bitcoin, engine) in [(true, "Bitcoin"), (false, "account")] {
        let spent = time_replays(bitcoin).await;
        println!("{engine}: {spent:?} in all (bound {BOUND:?})");
        assert!(
            spent <= BOUND,
            "the five largest {engine} recordings took {spent:?} for {ROUNDS} replays each, \
             more than {BOUND:?}: the engine has become many times slower (see this file for \
             the numbers measured)"
        );
    }
}
