//! Who a swap paid when it did not pay back the address that gave the coins (TRACING.md §4.3,
//! "swap and send").
//!
//! A forward account trace ends at an exchange contract that paid the sender nothing in the same
//! transaction. The transaction itself says who got the other coin: that address is read from the
//! transactions the trace has read already, and said beside the trace. No lead, amount or end
//! changes; the money goes on as a trace of its own from those payments.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{AccountTx, Address, Asset, Claim, EntityCategory, LabelLookup};
use ct_trace::account::allocate::mul_div;
use ct_trace::account::{AccountFlow, AccountLead, AccountTraceReport};
use ct_trace::{Direction, LeadKind};

use crate::views::{SwapPaidView, SwapPayeeView};

/// Addresses said for one trace, at most: the ones most of the traced money stands behind.
const PAYEES_SAID: usize = 8;
/// Of what a swap paid out in the other coin, the share in percent one address must have got to
/// be the one it was made for (the rest: fees).
const PAYEE_LEAST_PERCENT: u128 = 90;

/// The address `tx` paid another asset than `gave` for what `from` paid into `contract`, with the
/// asset and the amount: one that sends nothing in the transaction (a pool gives and takes), and
/// that got nearly all that left for such addresses. `None`: no one address, or several assets.
fn paid_other(
    tx: &AccountTx,
    from: &Address,
    contract: &Address,
    gave: &Asset,
) -> Option<(Address, Asset, u128)> {
    if !tx.success {
        return None;
    }
    let gives: BTreeSet<&str> = tx.transfers.iter().map(|t| t.from.as_str()).collect();
    let mut got: BTreeMap<(&str, Option<&str>), (u128, &ct_core::Transfer)> = BTreeMap::new();
    for t in &tx.transfers {
        let to = t.to.as_str();
        let outside = !gives.contains(to)
            && t.to != *contract
            && t.to != *from
            && !ct_trace::account::is_mint(&t.to)
            && t.asset.contract.as_ref() != Some(&t.to);
        if !outside || t.asset.contract == gave.contract || t.amount.raw == 0 {
            continue;
        }
        let key = (to, t.asset.contract.as_ref().map(Address::as_str));
        let sum = got.entry(key).or_insert((0, t));
        sum.0 = sum.0.saturating_add(t.amount.raw);
    }
    let assets: BTreeSet<_> = got.keys().map(|(_, a)| *a).collect();
    if assets.len() != 1 {
        return None;
    }
    let all = got.values().fold(0u128, |s, (n, _)| s.saturating_add(*n));
    let (most, t) = got.values().max_by_key(|(n, _)| *n)?;
    (most.saturating_mul(100) >= all.saturating_mul(PAYEE_LEAST_PERCENT))
        .then(|| (t.to.clone(), t.asset.clone(), *most))
}

/// Whether a lead ends at a contract that may have swapped: one a label calls a decentralised
/// exchange or protocol, or one the trace found to be a contract.
fn at_swap(l: &AccountLead) -> bool {
    l.kind == LeadKind::Endpoint
        && (matches!(l.category, Some(EntityCategory::Dex | EntityCategory::Defi))
            || matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "account.contract"))
}

/// The payments into `lead` the trace followed.
fn into_lead<'a>(
    report: &'a AccountTraceReport,
    lead: &'a AccountLead,
) -> impl Iterator<Item = &'a AccountFlow> {
    report.flows.iter().filter(move |f| {
        Some(&f.to) == lead.address.as_ref()
            && f.asset.contract == lead.asset.contract
            && f.swap.is_none()
    })
}

pub(crate) fn found(
    labels: &dyn LabelLookup,
    report: &AccountTraceReport,
    txs: &BTreeMap<String, AccountTx>,
) -> Vec<SwapPayeeView> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut out: Vec<(u128, SwapPayeeView)> = Vec::new();
    for (i, lead) in report.leads.iter().enumerate().filter(|(_, l)| at_swap(l)) {
        for f in into_lead(report, lead) {
            let Some(tx) = txs.get(&f.tx_hash) else {
                continue;
            };
            let Some((payee, asset, paid)) = paid_other(tx, &f.from, &f.to, &f.asset) else {
                continue;
            };
            let contract = f.to.to_string();
            let same = |v: &SwapPayeeView| {
                v.contract == contract
                    && v.address == payee.as_str()
                    && v.asset.contract.as_deref() == asset.contract.as_ref().map(Address::as_str)
            };
            let at = out.iter().position(|(_, v)| same(v)).unwrap_or_else(|| {
                out.push((
                    0,
                    SwapPayeeView {
                        contract: contract.clone(),
                        address: payee.to_string(),
                        name: labels.shown_name(&payee),
                        asset: (&asset).into(),
                        paid: Vec::new(),
                        amount: 0,
                        stands_for: 0,
                        leads: Vec::new(),
                    },
                ));
                out.len() - 1
            });
            let (stands_for, v) = &mut out[at];
            if !v.leads.contains(&(i as u32)) {
                v.leads.push(i as u32);
            }
            // The part of the payment that stands for `f`'s traced part of what was given for it.
            let share = match f.transfer_amount {
                0 => 0,
                whole => mul_div(paid, f.amount.min(whole), whole),
            };
            if let Some(p) = v.paid.iter_mut().find(|p| p.tx_hash == f.tx_hash) {
                // Another part of the same payment, which the trace followed on another way.
                p.share = p.share.saturating_add(share).min(p.amount);
                *stands_for = stands_for.saturating_add(f.seed_equivalent);
                continue;
            }
            *stands_for = stands_for.saturating_add(f.seed_equivalent);
            v.amount = v.amount.saturating_add(paid);
            v.paid.push(SwapPaidView {
                tx_hash: f.tx_hash.clone(),
                time: f.time,
                amount: paid,
                share,
            });
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.address.cmp(&b.1.address)));
    out.truncate(PAYEES_SAID);
    out.into_iter()
        .map(|(stands_for, v)| SwapPayeeView { stands_for, ..v })
        .collect()
}

#[cfg(test)]
mod tests;
