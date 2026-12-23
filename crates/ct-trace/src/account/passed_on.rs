//! USDC a contract passed on into Circle's CCTP in the transaction that paid it (ADR-0116).
//!
//! Most USDC sent to another chain goes through an app's contract, which burns it in the same
//! transaction: the trace ends at that contract. Where the transaction itself shows that what
//! was burned came out of the payment, the burn is noted with the lead, as a bridge's own
//! record is, and the trace can be carried on where the USDC landed. Read after the trace and
//! beside it: no lead, amount or stop changes.

use std::collections::BTreeMap;

use ct_core::{AccountTx, Address, BridgeDeposit, Confidence, EntityCategory};
use ct_providers::AccountProvider;

use super::report::{AccountTraceReport, BridgeExit, BridgeOutcome, PassedOn};
use crate::labels::LabelLookup;
use crate::report::{Direction, LeadKind};

/// Payments into contracts looked at for one trace: the largest leads first.
const MAX_READS: usize = 20;

/// One payment into a contract that carried traced funds.
struct Payment {
    tx_hash: String,
    from: Address,
    transfer: u128,
    traced: u128,
}

/// The one CCTP burn in `tx` that `amount` of `token` paid by `from` to `to` went into. Certain
/// from the transaction's own transfers: `from` made one transfer of the token, this one, and
/// received none; no other address gave up more of the token in the transaction than it
/// received. So all of the token that moved, what was burned with it, came out of this payment.
pub fn burn_of_payment<'t>(
    tx: &'t AccountTx,
    from: &Address,
    to: &Address,
    token: &Address,
    amount: u128,
) -> Option<&'t BridgeDeposit> {
    let mut burns = tx
        .bridge_deposits
        .iter()
        .flatten()
        .filter(|d| d.cctp.is_some());
    let burn = burns.next()?;
    if burns.next().is_some() || burn.token.as_ref() != Some(token) || burn.amount > amount {
        return None;
    }
    let mut net: BTreeMap<&Address, (u128, u128)> = BTreeMap::new();
    let mut paid = 0usize;
    for t in &tx.transfers {
        if t.asset.contract.as_ref() != Some(token) || t.amount.raw == 0 {
            continue;
        }
        let out = net.entry(&t.from).or_default();
        out.1 = out.1.checked_add(t.amount.raw)?;
        let into = net.entry(&t.to).or_default();
        into.0 = into.0.checked_add(t.amount.raw)?;
        if t.from == *from {
            if t.to != *to || t.amount.raw != amount {
                return None;
            }
            paid += 1;
        }
    }
    let sources = net.iter().filter(|(_, (got, gave))| gave > got);
    let only = sources.map(|(a, _)| *a).collect::<Vec<_>>() == [from];
    let received = net.get(from).is_some_and(|(got, _)| *got > 0);
    (paid == 1 && only && !received).then_some(burn)
}

/// The payments into `to` that the trace made: its starts first, then its flows, each sender's
/// in one transaction together.
fn payments(report: &AccountTraceReport, to: &Address) -> Vec<Payment> {
    let mut out: Vec<Payment> = Vec::new();
    let mut add = |tx_hash: &str, from: &Address, transfer: u128, traced: u128| match out
        .iter_mut()
        .find(|p| p.tx_hash == tx_hash && p.from == *from)
    {
        Some(p) => p.traced = p.traced.saturating_add(traced),
        None => out.push(Payment {
            tx_hash: tx_hash.to_string(),
            from: from.clone(),
            transfer,
            traced,
        }),
    };
    if report.starts.is_empty() {
        if report.seed_to == *to {
            add(
                &report.seed_tx,
                &report.seed_from,
                report.seed_transfer_amount,
                report.seed_amount,
            );
        }
    } else {
        for s in report.starts.iter().filter(|s| s.to == *to) {
            add(&s.tx, &s.from, s.amount, s.traced);
        }
    }
    for f in &report.flows {
        if f.to == *to && f.asset.contract == report.seed_asset.contract && f.amount > 0 {
            add(&f.tx_hash, &f.from, f.transfer_amount, f.amount);
        }
    }
    out
}

/// For each lead at a contract the trace could not see through, whether the contract passed the
/// payment on into CCTP in the same transaction; where it did, the burn is kept among the lead's
/// bridge exits. Reads each paying transaction once; one that cannot be read adds nothing.
pub async fn read_passed_on(
    report: &mut AccountTraceReport,
    provider: &dyn AccountProvider,
    labels: &dyn LabelLookup,
) {
    let Some(token) = report.seed_asset.contract.clone() else {
        return;
    };
    let usdc = ct_providers::usdc_burned_by_cctp(report.chain);
    if report.config.direction != Direction::Forward
        || !usdc.is_some_and(|u| token.as_str().eq_ignore_ascii_case(u))
    {
        return;
    }
    let mut left = MAX_READS;
    for i in 0..report.leads.len() {
        let lead = &report.leads[i];
        let bridge = lead.category == Some(EntityCategory::Bridge);
        let unseen = matches!(
            lead.category,
            Some(EntityCategory::UnknownService | EntityCategory::Dex)
        );
        let Some(to) = lead.address.clone() else {
            continue;
        };
        if lead.kind != LeadKind::Endpoint
            || !(bridge || unseen)
            || lead.asset.contract.as_ref() != Some(&token)
        {
            continue;
        }
        for p in payments(report, &to) {
            let known = report.leads[i]
                .bridge_exits
                .iter()
                .position(|e| e.tx_hash == p.tx_hash && e.from == p.from);
            let recorded = known.is_some_and(|k| {
                !matches!(
                    report.leads[i].bridge_exits[k].outcome,
                    BridgeOutcome::NotRecorded { .. }
                )
            });
            if recorded || left == 0 {
                continue;
            }
            left -= 1;
            let Ok(tx) = provider.tx(&p.tx_hash).await else {
                continue;
            };
            let Some(outcome) =
                passed_on(&tx, &p, &to, &token, labels, report.config.stop_confidence)
            else {
                continue;
            };
            let lead = &mut report.leads[i];
            match known {
                Some(k) => lead.bridge_exits[k].outcome = outcome,
                None => lead.bridge_exits.push(BridgeExit {
                    tx_hash: p.tx_hash,
                    from: p.from,
                    bridge: to.clone(),
                    asset: lead.asset.clone(),
                    amount: p.traced,
                    transfer_amount: p.transfer,
                    outcome,
                    arrival: None,
                }),
            }
        }
    }
}

fn passed_on(
    tx: &AccountTx,
    p: &Payment,
    to: &Address,
    token: &Address,
    labels: &dyn LabelLookup,
    stop: Confidence,
) -> Option<BridgeOutcome> {
    let burn = burn_of_payment(tx, &p.from, to, token, p.transfer)?;
    let recorder = super::bridge::bridge_label(labels, &burn.contract, stop)?;
    Some(BridgeOutcome::Recorded {
        destination: recorder.entity,
        destination_claim: recorder.claim,
        deposit: Box::new(burn.clone()),
        identical: 0,
        wrap: None,
        passed_on: Some(PassedOn {
            by: burn.depositor.clone()?,
            amount: super::allocate::mul_div(burn.amount, p.traced.min(p.transfer), p.transfer),
        }),
    })
}
