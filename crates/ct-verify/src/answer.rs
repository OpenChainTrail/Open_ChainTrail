//! The facts a trace's answer rests on (ADR-0093): what a check of the answer only checks.

use std::collections::{BTreeSet, HashSet};

use crate::report::CheckScope;

/// The transactions of the routes a trace's result shows and the addresses on them, named by the
/// app from that result. A check of the answer checks only these.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnswerFacts {
    pub txs: BTreeSet<String>,
    pub addresses: BTreeSet<String>,
    /// Those of them that are the payment itself: the transactions the trace starts at.
    pub payment_txs: BTreeSet<String>,
    /// And the addresses paid there.
    pub paid: BTreeSet<String>,
    /// Only the payment and the address paid: a check of these says so ([`CheckScope::Payment`]).
    pub payment_only: bool,
}

impl AnswerFacts {
    /// Only the payment and the address paid: what is left to check at once where the answer
    /// itself passes through busy wallets, whose counts alone take many minutes to confirm.
    pub fn payment(&self) -> AnswerFacts {
        AnswerFacts {
            txs: self.payment_txs.clone(),
            addresses: self.paid.clone(),
            payment_txs: self.payment_txs.clone(),
            paid: self.paid.clone(),
            payment_only: true,
        }
    }

    /// Which facts a check of `answer` covers.
    pub(crate) fn scope(answer: Option<&AnswerFacts>) -> CheckScope {
        match answer {
            None => CheckScope::All,
            Some(a) if a.payment_only => CheckScope::Payment,
            Some(_) => CheckScope::Answer,
        }
    }

    /// These facts as a recording's keys are compared with them.
    pub(crate) fn keys(&self) -> AnswerKeys {
        AnswerKeys {
            txs: self.txs.iter().map(|t| fact_key(t)).collect(),
            addresses: self.addresses.iter().map(|a| fact_key(a)).collect(),
        }
    }

    /// The gap stated when the recording does not hold all the answer's transactions
    /// (`held`: those it does): nothing of the answer is left out silently.
    pub(crate) fn not_kept<'a>(&self, held: impl Iterator<Item = &'a String>) -> Option<String> {
        let held: HashSet<String> = held.map(|t| fact_key(t)).collect();
        let missing: Vec<&str> = self
            .txs
            .iter()
            .filter(|t| !held.contains(&fact_key(t)))
            .map(String::as_str)
            .collect();
        (!missing.is_empty()).then(|| {
            format!(
                "{} transaction{} of the answer {} not among the facts kept with the trace: {}",
                missing.len(),
                if missing.len() == 1 { "" } else { "s" },
                if missing.len() == 1 { "is" } else { "are" },
                missing.join(", ")
            )
        })
    }
}

/// [`AnswerFacts`] by their keys ([`fact_key`]).
pub(crate) struct AnswerKeys {
    txs: HashSet<String>,
    addresses: HashSet<String>,
}

impl AnswerKeys {
    pub(crate) fn tx(&self, id: &str) -> bool {
        self.txs.contains(&fact_key(id))
    }

    pub(crate) fn address(&self, address: &str) -> bool {
        self.addresses.contains(&fact_key(address))
    }
}

/// A transaction id or address as the facts are compared: no `0x`, lowercase where it is hex
/// (an EVM id or address, a Bitcoin id), as written where it is not (a Tron or Bitcoin address
/// is case-sensitive).
fn fact_key(id: &str) -> String {
    let id = id.trim();
    match id.strip_prefix("0x").or_else(|| id.strip_prefix("0X")) {
        Some(hex) => hex.to_ascii_lowercase(),
        None if id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()) => {
            id.to_ascii_lowercase()
        }
        None => id.to_string(),
    }
}
