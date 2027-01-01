//! `btc trace`: follow funds and print leads.

use std::fmt::Write as _;
use std::io::{IsTerminal, Write as _};

use anyhow::Result;
use ct_core::time::format_utc;
use ct_core::{Address, Chain, Claim};
use ct_providers::BitcoinProvider;
use ct_service::quiet;
use ct_trace::{Direction, FlowRole, Lead, LeadKind, Seed, TraceConfig, TraceReport};

use crate::lookup::btc;

pub struct TraceArgs {
    pub txid: String,
    pub vout: Option<u32>,
    pub to: Option<String>,
    /// More starts of the same trace (ADR-0095): `txid:vout` or `txid=address` each.
    pub also: Vec<String>,
    pub backward: bool,
    /// `None`: what is usual in that direction.
    pub max_hops: Option<u32>,
    /// `None`: what is usual in that direction for that many starts.
    pub max_txs: Option<u32>,
    pub min_btc: Option<String>,
    pub no_address_checks: bool,
    /// Save every fetched response here, for offline replay (golden tests, bug reports).
    pub record: Option<std::path::PathBuf>,
    /// Trace as the chain stood at this block (later spends ignored).
    pub as_of: Option<u64>,
    /// Then check every fact the trace read against the chain (ADR-0015).
    pub verify: bool,
}

/// One more start as `--also` writes it: `txid:vout` or `txid=address`.
fn also_start(text: &str) -> Result<Seed> {
    if let Some((txid, address)) = text.split_once('=') {
        return Ok(Seed::Payment {
            txid: txid.trim().to_string(),
            address: Address::parse(Chain::Bitcoin, address.trim())?,
        });
    }
    match text
        .split_once(':')
        .map(|(t, v)| (t.trim(), v.trim().parse::<u32>()))
    {
        Some((txid, Ok(vout))) => Ok(Seed::Output {
            txid: txid.to_string(),
            vout,
        }),
        _ => anyhow::bail!("--also {text}: write a start as txid:vout or txid=address"),
    }
}

pub async fn btc_trace(
    p: &dyn BitcoinProvider,
    labels: &dyn ct_core::LabelLookup,
    args: TraceArgs,
    json: bool,
) -> Result<Traced> {
    let seed = match (args.vout, &args.to) {
        (Some(vout), None) => Seed::Output {
            txid: args.txid.clone(),
            vout,
        },
        (None, Some(to)) => Seed::Payment {
            txid: args.txid.clone(),
            address: Address::parse(Chain::Bitcoin, to)?,
        },
        (None, None) => Seed::Tx {
            txid: args.txid.clone(),
        },
        (Some(_), Some(_)) => anyhow::bail!("use either --vout or --to, not both"),
    };
    let seed = if args.also.is_empty() {
        seed
    } else {
        let mut starts = vec![seed];
        for text in &args.also {
            starts.push(also_start(text)?);
        }
        Seed::Several { starts }
    };
    let min_amount = args.min_btc.as_deref().map(parse_btc).transpose()?;
    let direction = if args.backward {
        Direction::Backward
    } else {
        Direction::Forward
    };
    let config = TraceConfig {
        direction,
        max_hops: args
            .max_hops
            .unwrap_or_else(|| TraceConfig::usual_hops(direction)),
        max_txs: args
            .max_txs
            .unwrap_or_else(|| TraceConfig::usual_txs(direction, 1 + args.also.len())),
        min_amount,
        check_addresses: !args.no_address_checks,
        as_of_height: args.as_of,
        change_card: true,
        batch_runs: true,
        change_home: true,
        ..Default::default()
    };

    let show_progress = std::io::stderr().is_terminal();
    let mut progress = |pr: ct_trace::Progress| {
        if show_progress {
            let mut e = std::io::stderr().lock();
            let _ = write!(
                e,
                "\r  examined {} txs · {} branches queued · {} leads   ",
                pr.txs_examined, pr.pending, pr.leads
            );
            let _ = e.flush();
        }
    };
    // What the next coins need is fetched while the trace waits for the one it follows.
    let ahead = ct_providers::ahead::ReadAhead::new(p);
    let p: &dyn BitcoinProvider = &ahead;
    // The tip before the first request (ADR-0088): everything the trace reads is later.
    let start_height = match args.as_of {
        Some(h) => Some(h),
        None if args.record.is_some() || args.verify => p.tip_height().await.ok(),
        None => None,
    };
    let (report, recording) = if args.record.is_some() || args.verify {
        let recorder = ct_trace::testing::Recorder::new(p);
        let report =
            ct_trace::trace_bitcoin(&recorder, labels, seed, config, &mut progress).await?;
        (report, Some(recorder.into_recording()))
    } else {
        let report = ct_trace::trace_bitcoin(p, labels, seed, config, &mut progress).await?;
        (report, None)
    };
    if show_progress {
        eprintln!();
    }
    // The tip the trace ended at: an output unspent then may be spent by now.
    let recording = match recording {
        Some(mut rec) => {
            rec.tip_height = match args.as_of {
                Some(h) => Some(h),
                None => p.tip_height().await.ok(),
            };
            rec.start_height = start_height;
            Some(rec)
        }
        None => None,
    };
    if let (Some(path), Some(rec)) = (&args.record, &recording) {
        ct_service::write_export(path, serde_json::to_string(rec)?)?;
    }
    let verification = match (&recording, args.verify) {
        (Some(rec), true) => Some(crate::verify_cmd::verify(rec, rec.tip_height).await?),
        _ => None,
    };

    let verified = verification.as_ref().map(|v| v.passed());
    if json {
        let text = match verification {
            Some(v) => serde_json::to_string_pretty(&serde_json::json!({
                "report": report,
                "verification": v,
            }))?,
            None => serde_json::to_string_pretty(&report)?,
        } + "\n";
        return Ok(Traced { text, verified });
    }
    let starts = report.seed_outputs.iter().filter(|_| !args.backward);
    let mut text = listed_first(
        labels,
        starts.filter_map(|o| o.address.as_ref()),
        report.leads.iter().filter_map(|l| l.address.as_ref()),
        |a| {
            let mut flows = report.flows.iter();
            flows.any(|f| f.from.as_ref() == Some(a) && f.to.as_ref() != Some(a))
        },
    );
    text.push_str(&render(&report, p.name(), labels)?);
    if let Some(v) = &verification {
        text.push('\n');
        text.push_str(&crate::verify_cmd::render(v)?);
    }
    Ok(Traced { text, verified })
}

/// What a trace command prints, and whether `--verify` passed (`None`: not asked for).
pub struct Traced {
    pub text: String,
    pub verified: Option<bool>,
}

impl Traced {
    /// The text to print. A trace whose verification failed is printed through `emit` first
    /// and is then an error, so the command exits non-zero as `verify` does.
    pub fn finish(self, emit: impl FnOnce(&str) -> Result<()>) -> Result<String> {
        if self.verified == Some(false) {
            emit(&self.text)?;
            anyhow::bail!("verification failed");
        }
        Ok(self.text)
    }
}

/// The listed persons whose deposit address at a service a forward trace starts or ends at, said
/// before its answer (ADR-0165).
pub fn listed_first<'a>(
    labels: &dyn ct_core::LabelLookup,
    starts: impl Iterator<Item = &'a Address>,
    ends: impl Iterator<Item = &'a Address>,
    went_on: impl Fn(&Address) -> bool,
) -> String {
    let mut said = std::collections::HashSet::new();
    let ends: Vec<_> = ends.collect();
    // What went on from a start is not at its end, a remainder still there or not. Another start's
    // money that went on says nothing of this one's.
    let all = starts
        .filter(|a| ends.iter().any(|e| e != a) && (went_on(a) || !ends.contains(a)))
        .map(|a| (a, false));
    all.chain(ends.iter().map(|a| (*a, true)))
        .filter(|(a, _)| said.insert(*a))
        .filter_map(|(a, end)| {
            let (person, service) = (labels.listed(a)?, labels.lookup(a)?);
            Some(format!(
                "ON A SANCTIONS LIST: {}, with the address {a}.\n  A label calls that address their deposit address at {}: {}.\n\n",
                crate::lookup::describe_label(&person),
                service.entity,
                if end { "the trace ends there" } else { "what follows may be its payments to other customers" }
            ))
        })
        .collect()
}

/// Unfinished branches listed individually; the rest are summarised.
const SHOW_OPEN: usize = 5;

/// A lead's title as shown: a wallet known only by its activity is said as that, never as a
/// service (ADR-0138).
pub fn shown_title<'a>(title: &'a str, claim: &Claim) -> &'a str {
    match claim {
        Claim::Inference { heuristic, .. } => match heuristic.as_str() {
            "service.busy_address" | "service.busy_wallet" => "Busy wallet, owner unknown",
            "service.same_wallet" => "Spent from a busy wallet, owner unknown",
            "service.batch_run" => "Wallet that pays many people in batches, owner unknown",
            _ => title,
        },
        _ => title,
    }
}

/// What opens the name of an end at a listed person's deposit address (ADR-0165).
pub fn listed_words(labels: &dyn ct_core::LabelLookup, a: Option<&Address>) -> String {
    a.and_then(|a| labels.listed(a))
        .map(|p| format!("On a sanctions list ({}): ", p.entity))
        .unwrap_or_default()
}

fn render_lead(
    out: &mut String,
    n: usize,
    l: &Lead,
    seed_amount: u64,
    labels: &dyn ct_core::LabelLookup,
) -> Result<()> {
    writeln!(
        out,
        "{n:>3}. {:>18} {:>8}  {}{}",
        btc(l.amount),
        share(l.amount.into(), seed_amount.into()),
        listed_words(labels, l.address.as_ref()),
        shown_title(&l.title, &l.claim)
    )?;
    let kind = match &l.kind {
        LeadKind::Endpoint => "endpoint",
        LeadKind::AtRest => "at rest",
        LeadKind::Mined => "mined",
        LeadKind::Burned => "burned",
        LeadKind::Unexplored { .. } => "unexplored",
    };
    let basis = quiet::basis(&l.claim);
    writeln!(
        out,
        "      {kind} · {} confidence · {basis} · {} hop(s){}",
        l.confidence,
        l.hops,
        l.first_time
            .map(|t| format!(" · {}", format_utc(t)))
            .unwrap_or_default()
    )?;
    if let Some(a) = &l.address {
        writeln!(out, "      address {a}")?;
    }
    if let Some(t) = &l.txid {
        writeln!(out, "      tx      {t}")?;
    }
    if let Claim::Inference { evidence, .. } = &l.claim {
        for e in evidence {
            writeln!(out, "      why     {}", quiet::line(e))?;
        }
    }
    // A label says who; after mixing, how much is an allocation (inferences say so in their
    // evidence already).
    // The lower bound (TRACING.md §5): how much is traced funds whatever the rule.
    let all_certain = l.amount > 0 && l.certain >= l.amount;
    if let Some(m) = &l.mixed_in {
        if all_certain {
            writeln!(
                out,
                "      amount  on-chain fact whatever the rule: the other funds mixed in ({m}) could not have replaced any of it"
            )?;
        } else if l.certain > 0 {
            writeln!(
                out,
                "      amount  pro-rata share (funds mixed in {m}); at least {} of it is traced funds whatever the rule",
                btc(l.certain)
            )?;
        } else if !matches!(l.claim, Claim::Inference { .. }) {
            writeln!(
                out,
                "      amount  pro-rata share: the traced funds were mixed with other funds in {m} (an allocation, not an on-chain fact)"
            )?;
        }
    }
    Ok(())
}

/// Parse a decimal BTC amount ("0.05") into sats without floating point.
fn parse_btc(s: &str) -> Result<u64> {
    let t = crate::account_trace_cmd::decimal_point(s, 8)?;
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    if (int.is_empty() && frac.is_empty())
        || frac.len() > 8
        || !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit())
    {
        anyhow::bail!("not a BTC amount: {s}");
    }
    let int: u64 = if int.is_empty() { 0 } else { int.parse()? };
    let frac: u64 = format!("{frac:0<8}").parse()?;
    int.checked_mul(100_000_000)
        .and_then(|sats| sats.checked_add(frac))
        .ok_or_else(|| anyhow::anyhow!("more bitcoin than exists: {s}"))
}

/// Percentage with two decimals using integer maths, rounded as the app rounds it
/// (`formatShare` in app/ui/src/lib/format.ts): half up; a part above 0 that rounds to 0 is
/// "<0.01%", a part under the whole that rounds to it ">99.99%".
pub(crate) fn share(part: u128, whole: u128) -> String {
    if whole == 0 {
        return "-".into();
    }
    // Half up: ⌈⌊2·part·10,000 ÷ whole⌋ ÷ 2⌉, without overflow for any u128.
    let bps = ct_trace::account::allocate::mul_div(part, 20_000, whole).div_ceil(2);
    if bps == 0 && part > 0 {
        return "<0.01%".into();
    }
    if bps >= 10_000 && part < whole {
        return ">99.99%".into();
    }
    format!("{}.{:02}%", bps / 100, bps % 100)
}

fn render(r: &TraceReport, source: &str, labels: &dyn ct_core::LabelLookup) -> Result<String> {
    let mut out = String::new();
    let dir = match r.direction {
        Direction::Forward => "Forward trace (where did it go?)",
        Direction::Backward => "Backward trace (where did it come from?)",
    };
    writeln!(out, "{dir}")?;
    writeln!(out, "Seed      {}", r.seed)?;
    writeln!(out, "Amount    {}", btc(r.seed_amount))?;
    writeln!(
        out,
        "Rule      pro-rata · max {} hops · max {} txs · ignore branches under {}",
        r.config.max_hops,
        r.config.max_txs,
        btc(r.min_amount)
    )?;
    if let Some(h) = r.config.as_of_height {
        writeln!(
            out,
            "As of     block {h}: later transactions are ignored (address activity is today's)"
        )?;
    }
    writeln!(
        out,
        "Work      {} transactions{}, {} address checks via {source}",
        r.stats.txs_examined,
        if r.stats.chain_txs > 0 {
            format!(
                " ({} of them peel-chain steps, outside the transaction budget)",
                r.stats.chain_txs
            )
        } else {
            String::new()
        },
        r.stats.addresses_checked
    )?;
    writeln!(out)?;

    let heading = match r.direction {
        Direction::Forward => "LEADS: where the funds ended up",
        Direction::Backward => "LEADS: where the funds came from",
    };
    writeln!(out, "{heading}")?;
    let (open, found): (Vec<&Lead>, Vec<&Lead>) = r
        .leads
        .iter()
        .partition(|l| matches!(l.kind, LeadKind::Unexplored { .. }));
    if found.is_empty() {
        writeln!(out, "  (none found within the limits)")?;
    }
    for (n, l) in found.iter().enumerate() {
        render_lead(&mut out, n + 1, l, r.seed_amount, labels)?;
    }

    if !open.is_empty() {
        let total: u64 = open.iter().map(|l| l.amount).sum();
        writeln!(out)?;
        writeln!(
            out,
            "NOT FOLLOWED: {} in {} branch(es), {} of the funds",
            btc(total),
            open.len(),
            share(total.into(), r.seed_amount.into())
        )?;
        for l in open.iter().take(SHOW_OPEN) {
            writeln!(
                out,
                "  {:>18}  {}  ({})",
                btc(l.amount),
                l.address
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_else(|| l.txid.clone().unwrap_or_default()),
                l.title.trim_start_matches("Not followed: ")
            )?;
        }
        if open.len() > SHOW_OPEN {
            writeln!(
                out,
                "  … {} more (use --json for all)",
                open.len() - SHOW_OPEN
            )?;
        }
        writeln!(
            out,
            "  Raise --max-hops / --max-txs, or trace a branch on its own to go further."
        )?;
    }

    if !r.labels_seen.is_empty() {
        writeln!(out)?;
        writeln!(
            out,
            "LABELLED ADDRESSES PASSED THROUGH (not treated as endpoints)"
        )?;
        for l in &r.labels_seen {
            if let Some(person) = labels.listed(&l.address) {
                writeln!(
                    out,
                    "  {}  {}",
                    l.address,
                    crate::lookup::describe_label(&person)
                )?;
            }
            writeln!(
                out,
                "  {}  {} ({}, {} confidence)",
                l.address,
                l.entity,
                l.category.as_str(),
                l.claim.confidence()
            )?;
        }
    }

    writeln!(out)?;
    let leads_total: u64 = r.leads.iter().map(|l| l.amount).sum();
    writeln!(
        out,
        "Accounting  leads {} + fees {} + small branches {} = {}",
        btc(leads_total),
        btc(r.stats.fees),
        btc(r.stats.below_threshold),
        btc(r.accounted())
    )?;
    let changes = r
        .flows
        .iter()
        .filter(|f| matches!(f.role, FlowRole::Change { .. }))
        .count();
    if changes > 0 || r.stats.peel_steps > 0 {
        writeln!(
            out,
            "Change      {changes} hop(s) followed as same-owner change, {} peel-chain step(s)",
            r.stats.peel_steps
        )?;
    }
    if r.stats.budget_exhausted {
        writeln!(
            out,
            "Note        transaction budget used up; raise --max-txs to go further"
        )?;
    }
    if r.stats.start_input_checks_failed > 0 {
        writeln!(
            out,
            "Note        the inputs of {} start transaction(s) could not all be checked; followed anyway (nothing at the start is a service stop), see the edge notes",
            r.stats.start_input_checks_failed
        )?;
    }
    writeln!(
        out,
        "Caution     inferred leads are leads, not proof. Verify each one before acting."
    )?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    /// ADR-0165: the listing opens what a trace prints, once for each address.
    #[test]
    fn a_listed_persons_deposit_address_is_said_first() {
        let labels = ct_labels::LabelIndex::with_builtin().unwrap();
        let at = |a| ct_core::Address::parse(ct_core::Chain::Bitcoin, a).unwrap();
        let (listed, other) = (
            at("17UVSMegvrzfobKC82dHXpZLtLcqzW9stF"),
            at("1BoatSLRHtKNngkdXEeobR76b53LETtpyT"),
        );
        let text = super::listed_first(
            &labels,
            [].into_iter(),
            [&other, &listed, &listed].into_iter(),
            |_| false,
        );
        assert_eq!(text.matches("ON A SANCTIONS LIST: ").count(), 1);
        assert!(text.contains("their deposit address at Huobi (HTX): the trace ends there"));
        let text =
            super::listed_first(&labels, [&listed].into_iter(), [&other].into_iter(), |_| {
                true
            });
        assert!(text.contains("at Huobi (HTX): what follows may be"));
        let text = super::listed_first(
            &labels,
            [&listed].into_iter(),
            [&other, &listed].into_iter(),
            |_| true,
        );
        assert!(text.contains("what follows may be") && !text.contains("ends there"));
        // Two starts: only the other one's money went on.
        let text = super::listed_first(
            &labels,
            [&listed, &other].into_iter(),
            [&listed, &other].into_iter(),
            |a| a == &other,
        );
        assert!(text.contains("ends there") && !text.contains("what follows may be"));
        assert_eq!(
            super::listed_first(&labels, [&other].into_iter(), [].into_iter(), |_| true),
            ""
        );
    }

    /// A trace whose `--verify` failed is printed and then an error (a non-zero exit); one
    /// that passed, or was not verified, is only printed.
    #[test]
    fn a_failed_verification_is_printed_and_then_an_error() {
        use super::Traced;
        let traced = |verified| Traced {
            text: "the report".into(),
            verified,
        };
        let mut printed = String::new();
        let e = traced(Some(false))
            .finish(|t| {
                printed.push_str(t);
                Ok(())
            })
            .unwrap_err();
        assert_eq!(e.to_string(), "verification failed");
        assert_eq!(printed, "the report");
        for verified in [None, Some(true)] {
            let text = traced(verified)
                .finish(|_| panic!("printed by the caller, once"))
                .unwrap();
            assert_eq!(text, "the report");
        }
    }

    use super::*;

    #[test]
    fn btc_amounts_parse_exactly() {
        assert_eq!(parse_btc("1").unwrap(), 100_000_000);
        assert_eq!(parse_btc("0.05").unwrap(), 5_000_000);
        assert_eq!(parse_btc(".00000001").unwrap(), 1);
        assert!(parse_btc("0.000000001").is_err());
        assert!(parse_btc("1e3").is_err());
    }

    #[test]
    fn shares() {
        assert_eq!(share(1, 4), "25.00%");
        assert_eq!(share(1, 3), "33.33%");
        assert_eq!(share(2, 3), "66.67%");
        assert_eq!(share(0, 0), "-");
        assert_eq!(share(0, 7), "0.00%");
        assert_eq!(share(7, 7), "100.00%");
        // The app's own examples (format.test.ts): the same trace reads the same in both.
        assert_eq!(share(5_828_827_793, 7_499_998_307), "77.72%");
        assert_eq!(share(1, 100_000_000), "<0.01%");
        assert_eq!(share(99_999_999, 100_000_000), ">99.99%");
        // Exactly half a basis point rounds up.
        assert_eq!(share(1, 20_000), "0.01%");
        assert_eq!(share(u128::MAX - 1, u128::MAX), ">99.99%");
    }
}
