//! How much of a payment ends at a service the built-in labels name, over the sampled
//! short-trace sets (`tests/short_traces/{bitcoin,ethereum,tron}`, ADR-0035), with no request.
//!
//! Those payments were drawn from the chain by a fixed rule and never chosen, so the figure is
//! not tuned to a case somebody looked at. Each forward trace is replayed from its recording
//! with the built-in labels on (the sets themselves run with labels off). A replay that asks for
//! something its recording lacks is left out and counted.
//!
//! An end is **named** when a label states who is there, or when an address is found to be a
//! labelled service's deposit address; **unnamed** when it only behaves like a service. This
//! measures how often a name is given, not whether it is right: a label's own source says what it
//! rests on. A measurement for comparing two builds, not an error rate (ADR-0035 B).
//!
//! The last three columns also count an end **named from the same wallet**: a service's own
//! transaction (a sweep, a batch payout) that the engine names from a label on another address
//! of the wallet that made it (`label.same_wallet`, `label.change_address`, "Likely <name>: …"). The columns before
//! them leave such an end out, as they always did (ADR-0105).
//!
//! Traces are split in two halves by their number. Only the odd half is listed trace by trace;
//! the even half prints totals alone, so work guided by the list can be checked on the other.
//!
//! `cargo run --release -p ct-verify --example named_ends [-- --list]`

#[path = "../tests/short/mod.rs"]
mod short;

use ct_core::{Claim, EntityCategory};
use ct_labels::LabelIndex;
use ct_trace::account::testing::AccountReplay;
use ct_trace::account::trace_account;
use ct_trace::testing::Replay;
use ct_trace::{LeadKind, trace_bitcoin};
use short::Trace;

#[derive(Clone, Copy, PartialEq)]
enum End {
    Named,
    SameWallet,
    Unnamed,
    Other,
}

fn end(kind: &LeadKind, category: Option<EntityCategory>, claim: &Claim, title: &str) -> End {
    if *kind != LeadKind::Endpoint {
        return End::Other;
    }
    if category == Some(EntityCategory::UnknownService) {
        return End::Unnamed;
    }
    match claim {
        Claim::Attribution { .. } => End::Named,
        Claim::Inference { .. } if title.contains("deposit address") => End::Named,
        // A service found by its transaction's shape and named from a label on the same
        // wallet (TRACING.md §2, "Likely <name>: …"): counted apart, so the first columns
        // mean what they always did.
        Claim::Inference { heuristic, .. }
            if heuristic == "label.same_wallet" || heuristic == "label.change_address" =>
        {
            End::SameWallet
        }
        // A mixer seen by its transactions' shape: no name, and no service to ask.
        _ => End::Other,
    }
}

/// Where an end is, for the list: " at <address>", or nothing for an end found by a
/// transaction's shape.
fn place(address: Option<&ct_core::Address>) -> String {
    address.map(|a| format!(" at {a}")).unwrap_or_default()
}

/// One trace's ends: the seed amount and each end's share of it.
struct Ends {
    seed: u128,
    ends: Vec<(End, u128, String, String)>,
}

async fn traced(t: &Trace, labels: &LabelIndex) -> Result<Ends, String> {
    match t {
        Trace::Bitcoin {
            seed,
            config,
            recording,
            ..
        } => {
            let p = Replay::new(recording.clone());
            let r = trace_bitcoin(&p, labels, seed.clone(), config.clone(), &mut |_| {})
                .await
                .map_err(|e| e.to_string())?;
            if !p.misses().is_empty() {
                return Err("needs data the recording lacks".into());
            }
            let ends = r.leads.iter().map(|l| {
                let e = end(&l.kind, l.category, &l.claim, &l.title);
                (
                    e,
                    u128::from(l.amount),
                    l.title.clone(),
                    place(l.address.as_ref()),
                )
            });
            Ok(Ends {
                seed: u128::from(r.seed_amount),
                ends: ends.collect(),
            })
        }
        Trace::Account {
            seed,
            config,
            recording,
            ..
        } => {
            // The recording holds the empty label answers of a labels-off run: drop them, so
            // the replay asks the index.
            let mut recording = recording.clone();
            recording.labels = None;
            let p = AccountReplay::new(recording);
            let r = trace_account(
                &p,
                &p.labels(labels),
                seed.clone(),
                config.clone(),
                &mut |_| {},
            )
            .await
            .map_err(|e| e.to_string())?;
            if !p.misses().is_empty() {
                return Err("needs data the recording lacks".into());
            }
            let ends = r.leads.iter().map(|l| {
                let e = end(&l.kind, l.category, &l.claim, &l.title);
                (
                    e,
                    l.seed_equivalent,
                    l.title.clone(),
                    place(l.address.as_ref()),
                )
            });
            Ok(Ends {
                seed: r.seed_amount,
                ends: ends.collect(),
            })
        }
    }
}

/// Whole ten-thousandths of the seed.
fn share(amount: u128, seed: u128) -> u128 {
    (amount * 10_000).checked_div(seed).unwrap_or(0)
}

#[derive(Default)]
struct Tally {
    traces: u128,
    left_out: u128,
    /// Sums over traces of each kind's share, in ten-thousandths: every trace weighs the same.
    named: u128,
    unnamed: u128,
    /// Traces with a service end, and those whose largest one is named.
    with_service: u128,
    largest_named: u128,
    /// The same two with ends named from the same wallet counted, and those ends' shares.
    with_service_wide: u128,
    largest_named_wide: u128,
    same_wallet: u128,
}

fn percent(sum: u128, traces: u128) -> String {
    let x = sum.checked_div(traces).unwrap_or(0);
    format!("{}.{:02}%", x / 100, x % 100)
}

#[tokio::main]
async fn main() {
    let list = std::env::args().any(|a| a == "--list");
    let labels = LabelIndex::with_builtin().expect("the built-in labels");
    println!("Labels: {}\n", labels.digest());
    println!(
        "| Set | Half | Traces | Left out | Reached a service | Largest one named | Amount at a named service | At an unnamed one | Reached a service, same-wallet names counted | Largest one named so | Amount named from the same wallet |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    let mut lines = Vec::new();
    for chain in ["bitcoin", "ethereum", "tron"] {
        let m = short::load_manifest(chain).expect("the set's manifest");
        let mut halves = [Tally::default(), Tally::default()];
        for (i, e) in m.traces.iter().enumerate() {
            if e.direction != "forward" {
                continue;
            }
            let number: usize =
                e.id.split('-')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(i);
            let odd = number % 2 == 1;
            let tally = &mut halves[usize::from(!odd)];
            let t = short::read_trace(chain, e).expect("a readable trace");
            let r = match traced(&t, &labels).await {
                Ok(r) => r,
                Err(_) => {
                    tally.left_out += 1;
                    continue;
                }
            };
            tally.traces += 1;
            let sum = |k: End| -> u128 { r.ends.iter().filter(|x| x.0 == k).map(|x| x.1).sum() };
            let (named, unnamed) = (
                share(sum(End::Named), r.seed),
                share(sum(End::Unnamed), r.seed),
            );
            tally.named += named;
            tally.unnamed += unnamed;
            tally.same_wallet += share(sum(End::SameWallet), r.seed);
            let largest = r
                .ends
                .iter()
                .filter(|x| x.0 != End::Other && x.0 != End::SameWallet)
                .max_by_key(|x| x.1);
            if let Some((kind, _, _, _)) = largest {
                tally.with_service += 1;
                tally.largest_named += u128::from(*kind == End::Named);
            }
            let widest = r
                .ends
                .iter()
                .filter(|x| x.0 != End::Other)
                .max_by_key(|x| x.1);
            if let Some((kind, amount, title, at)) = widest {
                tally.with_service_wide += 1;
                tally.largest_named_wide += u128::from(*kind != End::Unnamed);
                if odd {
                    lines.push(format!(
                        "{chain} {}: {} {title}{at}",
                        e.id,
                        percent(share(*amount, r.seed), 1)
                    ));
                }
            }
        }
        for (name, t) in ["odd", "even"].iter().zip(&halves) {
            println!(
                "| {chain} | {name} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                t.traces,
                t.left_out,
                t.with_service,
                t.largest_named,
                percent(t.named, t.traces),
                percent(t.unnamed, t.traces),
                t.with_service_wide,
                t.largest_named_wide,
                percent(t.same_wallet, t.traces),
            );
        }
    }
    if list {
        println!(
            "\nLargest service end of each trace of the odd half (same-wallet names counted):"
        );
        for l in lines {
            println!("{l}");
        }
    }
}
