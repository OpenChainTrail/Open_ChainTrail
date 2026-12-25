//! The short-trace set offline (ADR-0035 A.7), on every push: each recording replays through
//! the engine from its recording alone (every request served from it) to the report it gave
//! live, its accounting balances, and the manifest accounts for every candidate considered.
//! The live check of its facts is `short_traces_live.rs`.

mod short;

use std::collections::BTreeSet;

use short::Trace;

#[tokio::test]
async fn every_short_trace_replays_to_its_live_report() {
    let mut failures = Vec::new();
    let mut traces = 0;
    for chain in short::SETS {
        let Some(m) = short::load_manifest(chain) else {
            failures.push(format!("{chain}: no manifest"));
            continue;
        };
        assert_eq!(m.chain, chain);
        for e in &m.traces {
            traces += 1;
            let t = match short::read_trace(chain, e) {
                Ok(t) => t,
                Err(err) => {
                    failures.push(err);
                    continue;
                }
            };
            if let Err(err) = short::replay(&t).await {
                failures.push(format!("{chain} {}: {err}", e.id));
            }
            if !short::balances(&t) {
                failures.push(format!("{chain} {}: the accounting does not balance", e.id));
            }
            if let Some(fault) = short::sums_fault(&t) {
                failures.push(format!("{chain} {}: a sum does not hold: {fault}", e.id));
            }
            if let Some(err) = short::data_errors(&t).first() {
                failures.push(format!(
                    "{chain} {}: a lead stopped on a data error: {err}",
                    e.id
                ));
            }
            let as_of = match &t {
                short::Trace::Bitcoin {
                    config, recording, ..
                } => (config.as_of_height, recording.tip_height),
                short::Trace::Account {
                    config, recording, ..
                } => (config.as_of_height, recording.tip_height),
            };
            if as_of != (Some(e.as_of), Some(e.as_of)) || e.as_of != e.block + m.window {
                failures.push(format!(
                    "{chain} {}: not frozen at its block + window",
                    e.id
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(traces > 0);
}

/// Every trace in the set was admitted from a listed candidate, every admitted candidate is
/// in the set, every other candidate says why it was left out, and no candidate was
/// considered twice (A.5: the selection can be audited).
#[test]
fn the_manifests_account_for_every_candidate() {
    for chain in short::SETS {
        let Some(m) = short::load_manifest(chain) else {
            continue;
        };
        let ids: BTreeSet<&str> = m.traces.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids.len(), m.traces.len(), "{chain}: an id twice");
        let admitted: BTreeSet<&str> = m
            .candidates
            .iter()
            .filter_map(|c| c.admitted.as_deref())
            .collect();
        assert_eq!(
            ids, admitted,
            "{chain}: traces and admitted candidates differ"
        );
        let mut seen = BTreeSet::new();
        for c in &m.candidates {
            assert!(
                c.admitted.is_some() != c.reason.is_some(),
                "{chain} {}: admitted, or a reason, exactly one",
                c.tx
            );
            assert!(
                !c.reason
                    .as_deref()
                    .unwrap_or("")
                    .starts_with("stopped the sampler"),
                "{chain} {}: a candidate stopped the sampler; investigate it before the set is used",
                c.tx
            );
            assert!(
                seen.insert((&c.tx, &c.stratum, &c.direction)),
                "{chain} {}: considered twice",
                c.tx
            );
            assert!(
                (m.heights[0]..=m.heights[1]).contains(&c.block),
                "{chain} {}: outside the sampled range",
                c.tx
            );
        }
        for r in &m.refreshed {
            assert!(
                ids.contains(r.id.as_str()),
                "{chain} {}: a replaced report of no trace in the set",
                r.id
            );
            assert!(
                !r.why.trim().is_empty() && !r.commit.is_empty(),
                "{chain} {}: a replaced report must name its commit and the engine change",
                r.id
            );
        }
        // The change card (A.15): every Bitcoin trace runs with it, or says why it does not.
        for c in &m.carded {
            assert!(ids.contains(c.id.as_str()), "{chain}: no trace {}", c.id);
        }
        for e in m.traces.iter().filter(|_| chain.starts_with("bitcoin")) {
            let Trace::Bitcoin { config, .. } = short::read_trace(chain, e).unwrap() else {
                panic!("{chain} {}: not a Bitcoin trace", e.id);
            };
            let left = m.carded.iter().find(|c| c.id == e.id);
            let left = left.and_then(|c| c.left.as_deref());
            assert_eq!(
                config.change_card,
                left.is_none(),
                "{chain} {}: the change card, or the reason without it",
                e.id
            );
            assert!(left.is_none_or(|r| !r.trim().is_empty()), "{}", e.id);
        }
    }
}

/// The set stays small enough to keep in the repository (A.12).
#[test]
fn the_set_fits_its_size_budget() {
    let mut bytes = 0;
    for chain in short::SETS {
        let Ok(dir) = std::fs::read_dir(short::root().join(chain)) else {
            continue;
        };
        for f in dir.flatten() {
            bytes += f.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    assert!(
        bytes <= short::MAX_BYTES,
        "the short-trace set is {bytes} bytes, over {}",
        short::MAX_BYTES
    );
}

/// The app's copy of the set's size (`app/ui/src/lib/factChecks.json`, ADR-0040): what the
/// Accuracy page and reports say about the facts checked comes from the manifests, and this
/// fails when the copy is out of date (`CT_WRITE_FACT_CHECKS=1` writes it).
#[test]
fn the_apps_copy_of_the_set_is_current() {
    let sets: Vec<serde_json::Value> = short::SETS
        .iter()
        .filter_map(|set| {
            let m = short::load_manifest(set)?;
            let forward = m.traces.iter().filter(|t| t.direction == "forward").count();
            let chain = set.split('-').next().unwrap_or(set);
            Some(serde_json::json!({
                "set": set,
                "chain": chain,
                // A scenario set's seeds were picked for a pattern; the others were sampled (A.2).
                "sampled": !set.ends_with("-scenarios"),
                "traces": m.traces.len(),
                "forward": forward,
                "backward": m.traces.len() - forward,
                "candidates": m.candidates.len(),
                // What the gate states when none of them reads a wrong fact (rule of three, as
                // short_traces_live.rs prints it); a chosen scenario set supports no such bound.
                "wrong_fact_bound_pct": (!set.ends_with("-scenarios") && !m.traces.is_empty())
                    .then(|| format!("{:.1}", 300.0 / m.traces.len() as f64)),
            }))
        })
        .collect();
    let want = serde_json::json!({
        "note": "Generated by cargo test -p ct-verify --test short_traces from the manifests in crates/ct-verify/tests/short_traces/; do not edit. Regenerate with CT_WRITE_FACT_CHECKS=1 cargo test -p ct-verify --test short_traces",
        "sets": sets,
    });
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/src/lib/factChecks.json");
    let have: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if have == want {
        return;
    }
    if std::env::var("CT_WRITE_FACT_CHECKS").is_ok_and(|v| v == "1") {
        let text = serde_json::to_string_pretty(&want).expect("JSON") + "\n";
        std::fs::write(&path, text).expect("write app/ui/src/lib/factChecks.json");
        return;
    }
    panic!(
        "app/ui/src/lib/factChecks.json is out of date: run CT_WRITE_FACT_CHECKS=1 cargo test -p ct-verify --test short_traces"
    );
}

/// Stored payments with the built-in labels on (the set itself runs with labels off): what the
/// wallet that spent the coin is called, and that a sweep is not called after one of its
/// payees (TRACING.md §2, §3.3b).
#[tokio::test]
async fn stored_payments_with_labels_on_name_the_wallet_and_not_a_payee() {
    let labels = ct_labels::LabelIndex::with_builtin().unwrap();
    let m = short::load_manifest("bitcoin").unwrap();
    let mut said = Vec::new();
    for id in [
        "019-peel-forward",
        "045-consolidation-forward",
        "115-peel-forward",
        "118-consolidation-forward",
    ] {
        let e = m.traces.iter().find(|e| e.id == id).unwrap();
        let Ok(Trace::Bitcoin {
            seed,
            config,
            recording,
            ..
        }) = short::read_trace("bitcoin", e)
        else {
            panic!("{id}");
        };
        let p = ct_trace::testing::Replay::new(recording);
        let r = ct_trace::trace_bitcoin(&p, &labels, seed, config, &mut |_| {})
            .await
            .unwrap();
        for l in r.leads {
            if let ct_core::Claim::Inference { heuristic, .. } = &l.claim
                && heuristic == "label.same_wallet"
            {
                said.push(format!("{id} {}", l.title));
            }
        }
    }
    said.sort();
    said.dedup();
    // The sweeps of 019 (six recipients, two at Binance, one at Bitso) and 115 name nobody.
    assert_eq!(
        said,
        [
            "045-consolidation-forward Likely Bitstamp (exchange): wallet paid out in a batch payout to 52 addresses"
        ]
    );
}
