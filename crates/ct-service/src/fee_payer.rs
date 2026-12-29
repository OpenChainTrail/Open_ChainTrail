//! Whose deposit address an end of a forward Tron trace possibly is, by who pays its fees
//! (ADR-0150, TRACING.md §4.13).
//!
//! The rule is `ct_heuristics::fee_payer`. One page is read for each end looked at, the newest
//! of its transactions. The note is said beside the trace: no lead, no amount and no end
//! changes. The loan it rests on is kept with the trace's facts, so "Verify facts" reads it
//! again from the second source; the company's name is the label the lender has.

use ct_core::{Address, Chain, Claim, Confidence, EntityCategory, FeePage};
use ct_heuristics::fee_payer::{FEE_PAYER_HEURISTIC, ListedLoan, Payee, fee_payer};
use ct_heuristics::pays_into::without_wallet_number;
use ct_labels::{FeeLender, LabelIndex, LabelRecord};
use ct_providers::AccountProvider;
use ct_trace::account::AccountTraceReport;
use ct_trace::account::testing::{AccountRecording, FeeLoanFact};
use ct_trace::rules::{FEE_PAYER_MAX_READS, FEE_PAYER_MIN_SHARE_PERCENT};
use ct_trace::{LeadKind, StopReason};

use crate::views::{FeePayerView, PaysIntoView};

/// The ends to look at: those no label and no rule names, each address once, the largest first,
/// that hold at least [`FEE_PAYER_MIN_SHARE_PERCENT`] of the traced amount, at most
/// [`FEE_PAYER_MAX_READS`]. Each with the indexes of its leads.
fn candidates(labels: &LabelIndex, report: &AccountTraceReport) -> Vec<(Address, Vec<u32>)> {
    let mut by: Vec<(Address, Vec<u32>, u128)> = Vec::new();
    for (i, l) in report.leads.iter().enumerate() {
        let Some(a) = &l.address else { continue };
        let ends_elsewhere = match &l.kind {
            LeadKind::Burned | LeadKind::Mined => true,
            LeadKind::Unexplored { stop } => matches!(stop, StopReason::AtStart),
            _ => false,
        };
        let named = !matches!(l.category, None | Some(EntityCategory::UnknownService));
        if ends_elsewhere || named || labels.fee_lender(a).is_some() || !labels.all(a).is_empty() {
            continue;
        }
        match by.iter_mut().find(|c| &c.0 == a) {
            Some(c) => {
                c.1.push(i as u32);
                c.2 = c.2.saturating_add(l.seed_equivalent);
            }
            None => by.push((a.clone(), vec![i as u32], l.seed_equivalent)),
        }
    }
    by.retain(|c| {
        c.2.saturating_mul(100)
            >= u128::from(FEE_PAYER_MIN_SHARE_PERCENT).saturating_mul(report.seed_amount)
    });
    by.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    by.truncate(FEE_PAYER_MAX_READS);
    by.into_iter().map(|c| (c.0, c.1)).collect()
}

/// The label that names a lender's company: its best one, where every label at Medium or above
/// names the same.
fn named(labels: &LabelIndex, lender: &Address) -> Option<LabelRecord> {
    let mut sure = labels
        .all(lender)
        .into_iter()
        .filter(|l| l.confidence >= Confidence::Medium && !l.entity.is_empty());
    let first = sure.next()?;
    let company = without_wallet_number(&first.entity).to_string();
    sure.all(|l| without_wallet_number(&l.entity) == company)
        .then(|| first.into_owned())
}

/// The note for one address from the page of its transactions.
pub(crate) fn on_page(
    labels: &LabelIndex,
    address: &Address,
    page: &FeePage,
    as_of: Option<u64>,
    leads: Vec<u32>,
) -> Option<FeePayerView> {
    let until = |height: u64| as_of.is_none_or(|h| height <= h);
    let known: Vec<(&ct_core::FeeLoan, &FeeLender, LabelRecord)> = page
        .loans
        .iter()
        .filter(|l| until(l.block_height))
        .filter_map(|l| {
            let listed = labels.fee_lender(&l.lender)?;
            Some((l, listed, named(labels, &l.lender)?))
        })
        .collect();
    let loans: Vec<ListedLoan<'_>> = known
        .iter()
        .map(|(l, listed, label)| ListedLoan {
            time: l.time,
            first: listed.first,
            last: listed.last,
            periods: listed.periods,
            company: &label.entity,
            label: label.confidence,
        })
        .collect();
    let paid: Vec<(String, Vec<LabelRecord>)> = page
        .paid
        .iter()
        .filter(|(height, to)| until(*height) && to != address)
        .map(|(_, to)| {
            (
                to.to_string(),
                labels.all(to).into_iter().map(|l| l.into_owned()).collect(),
            )
        })
        .collect();
    let payees: Vec<Payee<'_>> = paid
        .iter()
        .map(|(to, all)| Payee {
            address: to,
            companies: all.iter().map(|l| l.entity.as_str()).collect(),
        })
        .collect();
    let found = fee_payer(&loans, &payees)?;
    // The loan shown, and read again by the check: the latest by the lender seen most often.
    let shown = *found
        .loans
        .iter()
        .max_by_key(|i| (loans[**i].label, loans[**i].periods, loans[**i].time))?;
    let (loan, listed, label) = &known[shown];
    let mut to: Vec<&str> = payees.iter().map(|p| p.address).collect();
    to.sort_unstable();
    to.dedup();
    let who = &found.company;
    let evidence = vec![
        format!(
            "{} lent this address energy or bandwidth in transaction {}",
            loan.lender, loan.tx_hash
        ),
        format!(
            "in {} periods of Tron's blocks this wallet lent to {} addresses that pay USDT, and at least 95 of 100 of them paid only wallets of {who}",
            listed.periods, listed.addresses
        ),
        format!("the lender carries the label of {who} ({})", label.source),
        "a new address on Tron cannot pay a fee by itself, so a company lends energy to the addresses it gives its customers".into(),
        "this note changes no amount and no end".into(),
    ];
    Some(FeePayerView {
        address: address.to_string(),
        entity: found.company.clone(),
        category: label.category,
        lender: loan.lender.to_string(),
        loan_tx: loan.tx_hash.clone(),
        loan_time: loan.time,
        loans: found.loans.len() as u32,
        payees: to.len() as u32,
        periods: listed.periods,
        served: listed.addresses,
        first_time: listed.first,
        last_time: listed.last,
        list: listed.source.clone(),
        leads,
        claim: Claim::Inference {
            heuristic: FEE_PAYER_HEURISTIC.into(),
            confidence: found.confidence,
            evidence,
        },
    })
}

/// The notes of a finished trace. A page that cannot be read gives none: nothing said means
/// nothing was established either way.
pub(crate) async fn at_ends(
    provider: &dyn AccountProvider,
    labels: &LabelIndex,
    report: &AccountTraceReport,
    as_of: Option<u64>,
) -> Vec<FeePayerView> {
    if report.direction != ct_trace::Direction::Forward || report.chain != Chain::Tron {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (address, leads) in candidates(labels, report) {
        match provider.fee_page(&address).await {
            Ok(page) => out.extend(on_page(labels, &address, &page, as_of, leads)),
            Err(e) => tracing::warn!(
                "who pays an end's fees not read: {}",
                ct_providers::redact_ids(&e.to_string())
            ),
        }
    }
    out
}

/// One address, one name: where [`crate::pays_into`] names another exchange for it, this
/// note is dropped (two signs that disagree say nothing about a lender); where it names the same
/// one, this surer note stands alone.
pub(crate) fn agree(fees: &mut Vec<FeePayerView>, pays_into: &mut Vec<PaysIntoView>) {
    let same = |f: &FeePayerView, p: &PaysIntoView| {
        without_wallet_number(&p.entity) == without_wallet_number(&f.entity)
    };
    fees.retain(|f| {
        pays_into
            .iter()
            .all(|p| p.address != f.address || same(f, p))
    });
    pays_into.retain(|p| fees.iter().all(|f| p.address != f.address));
}

/// The loans the notes rest on, into the trace's facts.
pub(crate) fn keep(recording: &mut AccountRecording, notes: &[FeePayerView]) {
    for n in notes {
        recording.fee_loans.insert(
            n.loan_tx.clone(),
            FeeLoanFact {
                lender: n.lender.clone(),
                receiver: n.address.clone(),
            },
        );
    }
}

#[cfg(test)]
mod tests;
