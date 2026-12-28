//! Golden cases on account chains (Ethereum, Tron): fund flows documented in public court or
//! government documents, reproduced offline from recorded chain data
//! (`tests/golden/account/*.toml` + `*.json`, recorded with
//! `chaintrail eth|tron trace … --no-labels --record <file>`).
//!
//! Each case quotes its document and lists what the trace must find. A failure means the
//! engine no longer reproduces a documented real-world flow.

use std::path::Path;

use ct_core::{Address, Chain};
use ct_trace::account::testing::{AccountRecording, AccountReplay};
use ct_trace::account::{AccountSeed, AccountTraceConfig, AllocationRule, trace_account};
use ct_trace::{Direction, LeadKind, NoLabels, StopReason};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    case: Meta,
    trace: Spec,
    #[serde(default)]
    expect: Vec<Expect>,
    /// Reads the recording cannot answer today, each as [`AccountReplay::misses`] words it
    /// (e.g. "history of <address>"); empty in every case today. The case was recorded before
    /// the engine read these, or the read failed live; re-recording it empties the list. Any
    /// other miss, or a listed one that no longer happens, fails the test.
    #[serde(default)]
    known_misses: Vec<String>,
}

#[derive(Deserialize)]
struct Meta {
    id: String,
    #[allow(dead_code)]
    title: String,
    document: String,
    #[allow(dead_code)]
    quote: String,
    status: String,
    recording: String,
}

#[derive(Deserialize)]
struct Spec {
    chain: Chain,
    direction: Direction,
    tx: String,
    to: String,
    token: Option<String>,
    max_hops: u32,
    max_addresses: u32,
    #[serde(default)]
    max_history: Option<u32>,
    /// Minimum branch in base units (string).
    #[serde(default)]
    min_units: Option<String>,
    #[serde(default)]
    rule: Option<AllocationRule>,
    /// Address checks (activity counts), on unless the case says otherwise: the cases are
    /// recorded with the CLI's default, which has them on, so a replay without them reads
    /// histories of busy wallets the recording never needed.
    #[serde(default = "yes")]
    check_addresses: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
struct Expect {
    /// The traced funds must flow into (forward) or out of (backward) this address…
    address: String,
    /// …with at least this much of the seed amount (base units, string).
    min_units: String,
    why: String,
    /// The part of the address the document prints (documents often redact the start).
    document_suffix: Option<String>,
    /// …of which at least this much is traced funds whatever the allocation rule (the
    /// rule-independent lower bound, base units, string).
    #[serde(default)]
    min_certain_units: Option<String>,
}

#[tokio::test]
async fn golden_account_cases() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/account");
    let entries = std::fs::read_dir(&dir).expect("tests/golden/account");
    let mut cases: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    cases.sort();
    assert!(
        cases.len() >= 4,
        "expected at least 4 account golden cases, found {}",
        cases.len()
    );
    let mut failures = Vec::new();
    for path in &cases {
        let case: Case = toml::from_str(&std::fs::read_to_string(path).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let rec: AccountRecording =
            serde_json::from_str(&std::fs::read_to_string(dir.join(&case.case.recording)).unwrap())
                .unwrap();
        let t = &case.trace;
        let seed_to = Address::parse(t.chain, &t.to).unwrap();
        let seed = AccountSeed {
            tx_hash: t.tx.clone(),
            to: seed_to.clone(),
            token: t
                .token
                .as_deref()
                .map(|a| Address::parse(t.chain, a).unwrap()),
            more: Vec::new(),
        };
        let defaults = AccountTraceConfig::default();
        let config = AccountTraceConfig {
            direction: t.direction,
            max_hops: t.max_hops,
            max_addresses: t.max_addresses,
            max_history: t.max_history.unwrap_or(defaults.max_history),
            min_amount: t.min_units.as_deref().map(|m| m.parse().unwrap()),
            rule: t.rule.unwrap_or_default(),
            check_addresses: t.check_addresses,
            ..defaults
        };
        let replay = AccountReplay::new(rec);
        let report = trace_account(
            &replay,
            &replay.labels(&NoLabels),
            seed.clone(),
            config.clone(),
            &mut |_| {},
        )
        .await
        .unwrap_or_else(|e| panic!("{}: {e}", case.case.id));
        // Every read must come from the recording, apart from the case's listed known misses
        // (the engine turns some failed reads into a quieter result).
        let mut misses = replay.misses();
        misses.sort();
        misses.dedup();
        // The same trace with reading ahead, which may ask for more, says the same.
        let ahead = ct_providers::account_ahead::AccountReadAhead::new(&replay);
        let labels = replay.labels(&NoLabels);
        let again = trace_account(&ahead, &labels, seed, config, &mut |_| {}).await;
        assert_eq!(
            format!("{:?}", again.expect("traced once")),
            format!("{report:?}"),
            "{}",
            case.case.id
        );
        for m in &misses {
            if !case.known_misses.contains(m) {
                failures.push(format!(
                    "{}: reads the recording cannot answer: {m}",
                    case.case.id
                ));
            }
        }
        for k in &case.known_misses {
            if !misses.contains(k) {
                failures.push(format!(
                    "{}: known miss no longer happens, remove it from the case: {k}",
                    case.case.id
                ));
            }
        }
        for l in &report.leads {
            if let LeadKind::Unexplored {
                stop: StopReason::Error(e),
            } = &l.kind
                && !case.known_misses.iter().any(|k| e.contains(k.as_str()))
            {
                failures.push(format!(
                    "{}: a lead ends in a data error not listed as a known miss ({e})",
                    case.case.id
                ));
            }
        }
        assert_eq!(
            report.accounted(),
            report.seed_amount + report.stats.over_allocated,
            "{}: accounting",
            case.case.id
        );
        let graph = ct_trace::account::graph::build(&report);
        assert_eq!(
            ct_trace::sums::account_fault(&report, &graph),
            None,
            "{}: sums",
            case.case.id
        );
        for e in &case.expect {
            if let Some(sfx) = &e.document_suffix {
                assert!(
                    e.address.ends_with(sfx.as_str()),
                    "{}: {} does not match the document's {sfx}",
                    case.case.id,
                    e.address
                );
            }
            let target = Address::parse(t.chain, &e.address).unwrap();
            let forward = report.direction == Direction::Forward;
            // Forward, the seed's recipient holds the whole seed amount (the seed transfer is
            // not a flow of the report): checks the seed is the documented transfer.
            let seed_share = if forward && target == seed_to {
                report.seed_amount
            } else {
                0
            };
            let reached: u128 = seed_share
                + report
                    .flows
                    .iter()
                    .filter(|f| {
                        if forward {
                            f.to == target
                        } else {
                            f.from == target
                        }
                    })
                    .map(|f| f.seed_equivalent)
                    .sum::<u128>();
            let certain: u128 = report
                .flows
                .iter()
                .filter(|f| {
                    if forward {
                        f.to == target
                    } else {
                        f.from == target
                    }
                })
                .map(|f| f.certain)
                .sum();
            if let Some(m) = &e.min_certain_units {
                let m: u128 = m.parse().unwrap();
                if certain < m {
                    failures.push(format!(
                        "{}: expected ≥ {m} certain at {}, found {certain}",
                        case.case.id, e.address
                    ));
                }
            }
            let min: u128 = e.min_units.parse().unwrap();
            if reached < min {
                failures.push(format!(
                    "{}: expected ≥ {min} at {} ({}), found {reached} (document: {}; status: {})",
                    case.case.id, e.address, e.why, case.case.document, case.case.status
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
