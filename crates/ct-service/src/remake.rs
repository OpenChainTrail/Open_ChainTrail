//! A saved trace's result made again from the facts kept with it (ADR-0088 part B), as the
//! short-trace set replays its recordings (ADR-0035): the engine of this version, every read
//! answered from the record, every label as the trace saw it. "Verify facts" checks the facts
//! against independent sources; this checks that the result the file shows is the one those
//! facts give, so that a case file changed by hand (its amounts made to add up again) is said
//! to be another result, never shown as checked.
//!
//! It is made again only where it can be the same: by the version that made it, from a record
//! that holds every answer the trace read, of a trace that ran to its end. Otherwise it says
//! why not, and the result shown stays the file's.

use ct_core::{Address, ArrivalOutcome};
use ct_labels::LabelIndex;
use ct_trace::account::testing::AccountReplay;
use ct_trace::account::{AccountSeed, read_passed_on, trace_account};
use ct_trace::testing::Replay;
use ct_trace::{LeadKind, Seed, StopReason, trace_bitcoin};
use ct_verify::Remade;
use serde::Deserialize;
use serde_json::Value;

use crate::cases::{CaseTraceView, TraceKind};
use crate::evidence::Evidence;
use crate::start_payment;
use crate::views::{AccountTraceRequest, AccountTraceView, TraceRequest, TraceView};

/// The saved trace's result made again from `evidence`, compared with the one it holds.
pub(crate) async fn remake(
    evidence: &Evidence,
    saved: &CaseTraceView,
    labels: &LabelIndex,
) -> Remade {
    let not = |why: &str| Remade::NotRemade { why: why.into() };
    let made_by = saved
        .view
        .pointer("/data/app_version")
        .and_then(Value::as_str);
    match made_by {
        None => return not("it was saved before OpenChainTrail kept which version made a result"),
        Some(v) if v != crate::app_version() => {
            return Remade::NotRemade {
                why: format!(
                    "it was made by OpenChainTrail {v}, whose rules may differ from this version's \
                     ({})",
                    crate::app_version()
                ),
            };
        }
        Some(_) => {}
    }
    // A record that kept no labels replays with the packs here only if they are the ones the
    // trace used.
    let same_labels = saved
        .view
        .pointer("/data/labels/digest")
        .and_then(Value::as_str)
        .is_some_and(|d| d == labels.digest());
    let labels_kept = match evidence {
        Evidence::Bitcoin { recording } => recording.labels.is_some(),
        Evidence::Account { recording } => recording.labels.is_some(),
    };
    if !labels_kept && !same_labels {
        return not(
            "its record does not keep the labels the trace looked up, and the label data here is \
             not the label data it used",
        );
    }
    match (saved.entry.kind, evidence) {
        (TraceKind::Bitcoin, Evidence::Bitcoin { recording }) => {
            let (Ok(req), Ok(view)) = (
                TraceRequest::deserialize(&saved.request),
                TraceView::deserialize(&saved.view),
            ) else {
                return not("its result cannot be read as a Bitcoin trace's");
            };
            if stopped(view.report.leads.iter().map(|l| &l.kind)) {
                return not("it was stopped before it finished");
            }
            let Ok(seed) = bitcoin_seed(&req) else {
                return not("its request does not name a start this version can trace");
            };
            // What it says of its start and of its transfers' own amounts comes from the same
            // facts, beside the report (absent in a trace made before it was kept).
            if !view.start_payers.is_empty()
                && view.start_payers != start_payment::bitcoin_payers(&view.report, &recording.txs)
            {
                return Remade::Differs {
                    at: "who paid the transactions it starts from".into(),
                };
            }
            if !view.output_values.is_empty()
                && view.output_values
                    != start_payment::bitcoin_output_values(&view.report, &recording.txs)
            {
                return Remade::Differs {
                    at: "the on-chain amounts of its transfers".into(),
                };
            }
            let replay = Replay::new(recording.clone());
            let replay_labels = replay.labels(labels);
            let made = trace_bitcoin(
                &replay,
                &replay_labels,
                seed,
                view.report.config.clone(),
                &mut |_| {},
            )
            .await;
            judged(made, replay.misses(), &view.report, |_| {})
        }
        (TraceKind::Account, Evidence::Account { recording }) => {
            let (Ok(req), Ok(view)) = (
                AccountTraceRequest::deserialize(&saved.request),
                AccountTraceView::deserialize(&saved.view),
            ) else {
                return not("its result cannot be read as an account trace's");
            };
            if stopped(view.report.leads.iter().map(|l| &l.kind)) {
                return not("it was stopped before it finished");
            }
            let Ok(seed) = account_seed(&req) else {
                return not("its request does not name a start this version can trace");
            };
            // Where bridged funds arrived is read after the trace, on the chain they went to;
            // "Verify facts" checks each arrival there. Every arrival the result names must be
            // one the record keeps.
            let arrived = view
                .report
                .leads
                .iter()
                .flat_map(|l| &l.bridge_exits)
                .all(|e| match &e.arrival {
                    Some(ArrivalOutcome::Arrived(a)) => recording.arrivals.contains(a),
                    _ => true,
                });
            if !arrived {
                return Remade::Differs {
                    at:
                        "where its bridged funds arrived: an arrival it shows is not one its facts \
                         hold"
                            .into(),
                };
            }
            if view.start_payers != start_payment::account_payers(&view.report, &recording.txs)
                && !view.start_payers.is_empty()
            {
                return Remade::Differs {
                    at: "who paid the transfer it starts from".into(),
                };
            }
            let replay = AccountReplay::new(recording.clone());
            let replay_labels = replay.labels(labels);
            let mut made = trace_account(
                &replay,
                &replay_labels,
                seed,
                view.report.config.clone(),
                &mut |_| {},
            )
            .await;
            if let Ok(r) = &mut made {
                read_passed_on(r, &replay, &replay_labels).await;
            }
            judged(made, replay.misses(), &view.report, without_arrivals)
        }
        _ => not("its kept facts are of another kind of trace"),
    }
}

/// A trace the person stopped ends where it was stopped; made again it would run on.
fn stopped<'a>(mut kinds: impl Iterator<Item = &'a LeadKind>) -> bool {
    kinds.any(|k| {
        matches!(
            k,
            LeadKind::Unexplored {
                stop: StopReason::Stopped
            }
        )
    })
}

/// The replay's result against the saved one. `prepare` takes out of both what the engine
/// does not make (where bridged funds arrived).
fn judged<R: serde::Serialize, E: std::fmt::Display>(
    made: Result<R, E>,
    misses: Vec<String>,
    saved: &R,
    prepare: impl Fn(&mut Value),
) -> Remade {
    if !misses.is_empty() {
        // A read that failed while the trace ran is not kept: made again, the trace would meet
        // another failure there.
        return Remade::NotRemade {
            why: "its record does not hold every answer the trace read (a read that failed while \
                  it ran is not kept)"
                .into(),
        };
    }
    let made = match made {
        Ok(r) => r,
        Err(e) => {
            return Remade::NotRemade {
                why: format!(
                    "made again from its facts, the trace stops with an error ({})",
                    crate::error::short_reason(e)
                ),
            };
        }
    };
    let (Ok(mut a), Ok(mut b)) = (serde_json::to_value(saved), serde_json::to_value(&made)) else {
        return Remade::NotRemade {
            why: "the two results cannot be compared".into(),
        };
    };
    prepare(&mut a);
    prepare(&mut b);
    match first_difference(&a, &b, &mut Vec::new()) {
        None => Remade::Same,
        Some(path) => Remade::Differs {
            at: where_words(&path),
        },
    }
}

/// An account report without the arrivals of its bridge exits.
fn without_arrivals(report: &mut Value) {
    if let Some(leads) = report.get_mut("leads").and_then(Value::as_array_mut) {
        for lead in leads {
            if let Some(exits) = lead.get_mut("bridge_exits").and_then(Value::as_array_mut) {
                for e in exits {
                    if let Some(e) = e.as_object_mut() {
                        e.remove("arrival");
                    }
                }
            }
        }
    }
}

/// The path to the first place two results differ.
fn first_difference(a: &Value, b: &Value, at: &mut Vec<String>) -> Option<Vec<String>> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                at.push(k.clone());
                let d = match (x.get(k), y.get(k)) {
                    (Some(p), Some(q)) => first_difference(p, q, at),
                    _ => Some(at.clone()),
                };
                at.pop();
                if d.is_some() {
                    return d;
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                at.push("count".into());
                let d = at.clone();
                at.pop();
                return Some(d);
            }
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                at.push(i.to_string());
                let d = first_difference(p, q, at);
                at.pop();
                if d.is_some() {
                    return d;
                }
            }
            None
        }
        _ => (a != b).then(|| at.clone()),
    }
}

/// Where two results differ, in words: "its leads (the 1st: amount)".
fn where_words(path: &[String]) -> String {
    let Some(first) = path.first() else {
        return "its result".into();
    };
    let part = match first.as_str() {
        "leads" => "its leads".to_string(),
        "flows" => "the transfers it follows".to_string(),
        "small_branches" => "its small branches".to_string(),
        "stats" => "its totals".to_string(),
        "labels_seen" => "the labels it passed".to_string(),
        "seed_outputs" => "the outputs it starts from".to_string(),
        "seed_amount" => "the amount it traced".to_string(),
        "config" => "its settings".to_string(),
        other => format!("its {}", other.replace('_', " ")),
    };
    let mut rest = path[1..].iter().peekable();
    let mut detail = Vec::new();
    if let Some(n) = rest.peek().and_then(|s| s.parse::<usize>().ok()) {
        rest.next();
        detail.push(format!("the {}", ordinal(n + 1)));
    }
    let fields: Vec<String> = rest
        .map(|s| match s.parse::<usize>() {
            Ok(n) => format!("{}", n + 1),
            Err(_) => s.replace('_', " "),
        })
        .collect();
    if !fields.is_empty() {
        detail.push(fields.join(", "));
    }
    if detail.is_empty() {
        part
    } else {
        format!("{part} ({})", detail.join(": "))
    }
}

fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (1, x) if x != 11 => "st",
        (2, x) if x != 12 => "nd",
        (3, x) if x != 13 => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// The start a Bitcoin trace request names, as `btc_trace` reads it.
pub(crate) fn bitcoin_seed(req: &TraceRequest) -> crate::error::Result<Seed> {
    let first = bitcoin_start(&req.txid, req.vout, req.to.as_deref())?;
    if req.more.is_empty() {
        return Ok(first);
    }
    // Several starts (ADR-0095), the request's own first.
    let mut starts = vec![first];
    for s in &req.more {
        starts.push(bitcoin_start(&s.txid, s.vout, s.to.as_deref())?);
    }
    Ok(Seed::Several { starts })
}

/// One start: an output, the payment to an address, or the whole transaction.
fn bitcoin_start(txid: &str, vout: Option<u32>, to: Option<&str>) -> crate::error::Result<Seed> {
    let txid = ct_providers::bitcoin::normalize_txid(txid)?;
    Ok(match (vout, to.map(str::trim).filter(|s| !s.is_empty())) {
        (Some(_), Some(_)) => {
            return Err(crate::error::ServiceError::invalid(
                "choose either an output number or a recipient address, not both",
            ));
        }
        (Some(vout), None) => Seed::Output { txid, vout },
        (None, Some(to)) => Seed::Payment {
            txid,
            address: Address::parse(ct_core::Chain::Bitcoin, to)?,
        },
        (None, None) => Seed::Tx { txid },
    })
}

/// The start an account trace request names, as `account_trace` reads it.
pub(crate) fn account_seed(req: &AccountTraceRequest) -> crate::error::Result<AccountSeed> {
    let chain = req.chain;
    let token = match req
        .token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => None,
        Some(t) => Some(Address::parse(chain, t)?),
    };
    let mut more = Vec::new();
    for s in &req.more {
        more.push(ct_trace::account::AccountStart {
            tx_hash: ct_providers::account::normalize_tx_hash(chain, &s.hash)?,
            to: Address::parse(chain, s.to.trim())?,
            share: match s.share_units.as_deref().map(str::trim) {
                None | Some("") => None,
                Some(v) => Some(v.parse().map_err(|_| {
                    crate::error::ServiceError::invalid(
                        "The share to follow must be a whole number of base units",
                    )
                })?),
            },
            mixed_in: match s.mixed_in.as_deref().map(str::trim) {
                None | Some("") => None,
                Some(m) => Some(ct_providers::account::normalize_tx_hash(chain, m)?),
            },
        });
    }
    Ok(AccountSeed {
        tx_hash: ct_providers::account::normalize_tx_hash(chain, &req.hash)?,
        to: Address::parse(chain, req.to.trim())?,
        token,
        more,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_difference_is_said_in_words() {
        let p = |s: &str| s.split('.').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            where_words(&p("leads.0.amount")),
            "its leads (the 1st: amount)"
        );
        assert_eq!(where_words(&p("leads.count")), "its leads (count)");
        assert_eq!(
            where_words(&p("stats.below_threshold")),
            "its totals (below threshold)"
        );
        assert_eq!(where_words(&p("seed_amount")), "the amount it traced");
        assert_eq!(
            where_words(&p("flows.11.mixed_in")),
            "the transfers it follows (the 12th: mixed in)"
        );
    }
}
