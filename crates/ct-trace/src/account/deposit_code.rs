//! What a contract's code says of it (TRACING.md §4.1a, ADR-0127). Many services give each
//! customer a small contract as their deposit address and make all of them with one code, so
//! a contract that holds such a code is one of theirs. Its name is the label of the wallet
//! these contracts pay: the list of codes names nobody.

use ct_core::{AccountSummary, Chain, CodeFamily, Confidence, EntityCategory, Label, LabelLookup};
use ct_heuristics::account::{contract_wallet, deposit_code_confidence};

use super::engine::collects_deposits;
use crate::btc::{label_evidence, label_title, sanctioned_individual};
use crate::rules::n;

/// A contract made with a listed code.
#[derive(Debug, Clone)]
pub struct DepositCode {
    pub family: CodeFamily,
    /// The label of the wallet these contracts pay, where it is a service's that gives its
    /// customers such addresses. Contracts that always pay a pool, a protocol or a mixer are
    /// no customers' deposit addresses; a bridge's are (it gives each customer one to pay into).
    pub label: Option<Label>,
    /// How sure the name is: the lower of what was counted and that label.
    pub confidence: Confidence,
    /// What it rests on, for a claim.
    pub evidence: Vec<String>,
}

impl DepositCode {
    /// The name as a possibility, for an end that does not take it: a trace that stops at names
    /// of the confidence `stop`.
    pub(super) fn possibly(&self, stop: Confidence) -> Option<String> {
        let l = self.label.as_ref()?;
        let counted = deposit_code_confidence(&self.family);
        Some(format!(
            "possibly a deposit address of {}: not named, since {}",
            label_title(l),
            if counted <= l.claim.confidence() && counted == Confidence::Low {
                "too few of these contracts were seen paying"
            } else if l.claim.confidence() >= stop {
                "a name from a contract's code is never more than medium, and this trace asks for more"
            } else {
                "the label of the wallet they pay is not sure enough"
            }
        ))
    }
}

/// What the code of the contract `s` says of it, where a list has that code. Reads nothing but
/// the labels.
pub fn deposit_code(
    labels: &dyn LabelLookup,
    chain: Chain,
    s: &AccountSummary,
) -> Option<DepositCode> {
    if !s.is_contract || contract_wallet(s) {
        return None;
    }
    let family = labels.by_code(chain, s.code_hash.as_deref()?)?;
    let counted = family
        .as_of
        .as_deref()
        .map(|d| format!(", counted {d}"))
        .unwrap_or_default();
    let mut evidence = vec![
        format!(
            "its code is the same, byte for byte, as that of {} contracts on {} (list {}{counted}): a service makes its customers' deposit addresses this way",
            n(family.contracts),
            chain.display_name(),
            family.source
        ),
        format!(
            "{} of them were seen paying out, most often to {}",
            n(family.paying),
            family.pays
        ),
    ];
    let label = labels.lookup(&family.pays).filter(|l| {
        l.category.is_endpoint()
            && !sanctioned_individual(l)
            && (collects_deposits(l.category) || l.category == EntityCategory::Bridge)
    });
    let mut confidence = deposit_code_confidence(&family);
    if let Some(l) = &label {
        evidence.push(format!("{}: {}", l.address, label_evidence(l)));
        confidence = confidence.min(l.claim.confidence());
    }
    Some(DepositCode {
        family,
        label,
        confidence,
        evidence,
    })
}
