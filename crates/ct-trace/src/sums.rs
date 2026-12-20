//! Whether a trace result's amounts add up (ADR-0088 part B): the engine's own accounting
//! (leads + fees + small branches = the amount traced; on account chains plus what could not
//! be taken back, and not under Poison, whose amounts are upper bounds) and every amount its
//! graph shows, which the graph builder derives from the report alone.
//!
//! The engine never writes a result that breaks one of these. A file changed by hand can: a
//! case file read in, or a saved trace opened, is refused with the first sum that fails, in
//! plain words, so that a changed amount is never shown or printed as the trace's. Exact
//! integers throughout: sums are taken in `u128` (Bitcoin) or stop at the largest number as
//! the engine's own do (account chains, TRACING.md §5.1).

use std::collections::BTreeMap;

use ct_core::Amount;

use crate::account::{AccountGraphView, AccountTraceReport};
use crate::graph::{GraphView, build};
use crate::report::TraceReport;

/// The first sum of a Bitcoin trace result that does not hold, in plain words; `None` when
/// every one does.
pub fn bitcoin_fault(report: &TraceReport, graph: &GraphView) -> Option<String> {
    let btc = |sats: u128| format!("{} BTC", Amount::new(sats, 8).to_decimal_string());
    let seed = u128::from(report.seed_amount);
    let leads: u128 = report.leads.iter().map(|l| u128::from(l.amount)).sum();
    let accounted =
        leads + u128::from(report.stats.fees) + u128::from(report.stats.below_threshold);
    if accounted != seed {
        return Some(format!(
            "its leads, fees and small branches come to {}, while it traced {}",
            btc(accounted),
            btc(seed)
        ));
    }
    if let Some(l) = report.leads.iter().find(|l| l.certain > l.amount) {
        return Some(format!(
            "a lead's part that is traced funds whatever the rule ({}) is more than the lead ({})",
            btc(l.certain.into()),
            btc(l.amount.into())
        ));
    }
    let listed: u128 = report
        .small_branches
        .iter()
        .map(|b| u128::from(b.amount))
        .sum();
    if listed > u128::from(report.stats.below_threshold) {
        return Some(format!(
            "the small branches it lists come to {}, more than the {} it counts under the minimum",
            btc(listed),
            btc(report.stats.below_threshold.into())
        ));
    }
    // Reports made before `traced` existed have 0 in every seed output (then it is not
    // stated); in a newer one the traced parts are the amount traced, exactly.
    let outputs = &report.seed_outputs;
    if outputs.iter().any(|o| o.traced > 0) {
        let traced: u128 = outputs.iter().map(|o| u128::from(o.traced)).sum();
        if traced != seed {
            return Some(format!(
                "the outputs it starts from carry {} of traced funds, while it traced {}",
                btc(traced),
                btc(seed)
            ));
        }
    }
    // No difference from the graph the report gives: every amount holds.
    let fault = bitcoin_graph(graph, &build(report), &btc)?;
    // Graphs drawn before 2026-12-18 read a traced 0 in one seed output as the whole output
    // (now: a share rounded down to nothing). The same report drawn that way is the same
    // result.
    let drawn_earlier =
        outputs.iter().any(|o| o.traced == 0) && outputs.iter().any(|o| o.traced > 0) && {
            let mut earlier = report.clone();
            for o in &mut earlier.seed_outputs {
                if o.traced == 0 {
                    o.traced = o.amount;
                }
            }
            bitcoin_graph(graph, &build(&earlier), &btc).is_none()
        };
    (!drawn_earlier).then_some(fault)
}

/// Every amount the saved graph shows against the graph the report gives: each point's
/// traced value in and out and the total of its leads, each link's amount.
fn bitcoin_graph(
    saved: &GraphView,
    built: &GraphView,
    btc: &dyn Fn(u128) -> String,
) -> Option<String> {
    fn points(g: &GraphView) -> BTreeMap<&str, [u128; 3]> {
        g.nodes
            .iter()
            .map(|n| {
                let lead = n.lead.as_ref().map_or(0, |l| l.amount);
                (
                    n.id.as_str(),
                    [n.amount_in, n.amount_out, lead].map(u128::from),
                )
            })
            .collect()
    }
    fn links(g: &GraphView) -> BTreeMap<(&str, &str, &str), u128> {
        let mut m: BTreeMap<(&str, &str, &str), u128> = BTreeMap::new();
        for e in &g.edges {
            *m.entry((&e.txid, &e.source, &e.target)).or_default() += u128::from(e.amount);
        }
        m
    }
    if let Some((id, h, w)) = first_difference(&points(saved), &points(built)) {
        let label = saved
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map_or(id, |n| n.label.as_str());
        return Some(point_text(label, h, w, btc));
    }
    let (key, h, w) = first_difference(&links(saved), &links(built))?;
    Some(link_text(key.0, h, w, btc))
}

/// The first key whose values differ (a key missing on one side has the default there).
fn first_difference<K: Ord + Copy, V: Default + PartialEq + Copy>(
    have: &BTreeMap<K, V>,
    want: &BTreeMap<K, V>,
) -> Option<(K, V, V)> {
    have.keys().chain(want.keys()).find_map(|k| {
        let (h, w) = (
            have.get(k).copied().unwrap_or_default(),
            want.get(k).copied().unwrap_or_default(),
        );
        (h != w).then_some((*k, h, w))
    })
}

/// The first sum of an account trace result that does not hold, in plain words; `None` when
/// every one does.
pub fn account_fault(report: &AccountTraceReport, graph: &AccountGraphView) -> Option<String> {
    let asset = &report.seed_asset;
    let units = move |raw: u128| {
        format!(
            "{} {}",
            Amount::new(raw, asset.decimals).to_decimal_string(),
            asset.symbol
        )
    };
    let seed = report.seed_amount;
    if seed > report.seed_transfer_amount {
        return Some(format!(
            "it traced {}, more than the transfer it starts from ({})",
            units(seed),
            units(report.seed_transfer_amount)
        ));
    }
    if report.config.rule.conserves() {
        let allowed = seed.saturating_add(report.stats.over_allocated);
        if report.accounted() != allowed {
            let more = if report.stats.over_allocated > 0 {
                format!(
                    " and {} its accounting could not take back",
                    units(report.stats.over_allocated)
                )
            } else {
                String::new()
            };
            return Some(format!(
                "its leads, fees and small branches come to {}, while it traced {}{more}",
                units(report.accounted()),
                units(seed)
            ));
        }
    }
    if let Some(l) = report.leads.iter().find(|l| l.certain > l.amount) {
        let own = |raw| {
            format!(
                "{} {}",
                Amount::new(raw, l.asset.decimals).to_decimal_string(),
                l.asset.symbol
            )
        };
        return Some(format!(
            "a lead's part that is traced funds whatever the rule ({}) is more than the lead ({})",
            own(l.certain),
            own(l.amount)
        ));
    }
    if let Some(f) = report
        .flows
        .iter()
        .find(|f| f.amount > f.transfer_amount || f.certain > f.amount)
    {
        return Some(format!(
            "a transfer it follows in transaction {} carries more traced funds than the transfer \
             holds",
            short(&f.tx_hash)
        ));
    }
    let listed = report
        .small_branches
        .iter()
        .map(|b| b.seed_equivalent)
        .fold(0, u128::saturating_add);
    if listed > report.stats.below_threshold {
        return Some(format!(
            "the small branches it lists come to {}, more than the {} it counts under the minimum",
            units(listed),
            units(report.stats.below_threshold)
        ));
    }
    account_graph(graph, &crate::account::graph::build(report), &units)
}

/// As [`bitcoin_graph`]; amounts in seed-asset units, each link in its own asset too.
fn account_graph(
    saved: &AccountGraphView,
    built: &AccountGraphView,
    units: &dyn Fn(u128) -> String,
) -> Option<String> {
    fn points(g: &AccountGraphView) -> BTreeMap<&str, [u128; 3]> {
        g.nodes
            .iter()
            .map(|n| {
                let lead = n.lead.as_ref().map_or(0, |l| l.seed_equivalent);
                (n.id.as_str(), [n.equiv_in, n.equiv_out, lead])
            })
            .collect()
    }
    /// Per transaction, pair and asset: the amount in the asset, in the seed asset, and the
    /// part certain whatever the rule.
    fn links(g: &AccountGraphView) -> BTreeMap<(&str, &str, &str, Option<&str>), [u128; 3]> {
        let mut m: BTreeMap<_, [u128; 3]> = BTreeMap::new();
        for e in &g.edges {
            let contract = e.asset.contract.as_ref().map(|c| c.as_str());
            let sums = m
                .entry((
                    e.tx_hash.as_str(),
                    e.source.as_str(),
                    e.target.as_str(),
                    contract,
                ))
                .or_default();
            for (sum, v) in sums
                .iter_mut()
                .zip([e.amount, e.seed_equivalent, e.certain])
            {
                *sum = sum.saturating_add(v);
            }
        }
        m
    }
    if let Some((id, h, w)) = first_difference(&points(saved), &points(built)) {
        let label = saved
            .nodes
            .iter()
            .find(|n| n.id == id)
            .map_or(id, |n| n.label.as_str());
        return Some(point_text(label, h, w, units));
    }
    let (key, h, w) = first_difference(&links(saved), &links(built))?;
    Some(if h[1] != w[1] {
        link_text(key.0, h[1], w[1], units)
    } else {
        format!(
            "a link of its graph in transaction {} carries another amount than the trace's \
             transfers there",
            short(key.0)
        )
    })
}

/// What a point's amounts are against what the trace gives it: `[in, out, its leads]`.
fn point_text(
    label: &str,
    have: [u128; 3],
    want: [u128; 3],
    units: &dyn Fn(u128) -> String,
) -> String {
    let what = ["into", "out of", "at the leads of"];
    let i = (0..3).find(|&i| have[i] != want[i]).unwrap_or(0);
    format!(
        "its graph shows {} {} {label}, while the trace's own record gives {}",
        units(have[i]),
        what[i],
        units(want[i])
    )
}

fn link_text(tx: &str, have: u128, want: u128, units: &dyn Fn(u128) -> String) -> String {
    format!(
        "a link of its graph in transaction {} carries {}, while the trace's transfers there \
         come to {}",
        short(tx),
        units(have),
        units(want)
    )
}

/// A transaction id as the page shortens it.
fn short(tx: &str) -> String {
    crate::graph::short_address(tx)
}

#[cfg(test)]
mod tests;
