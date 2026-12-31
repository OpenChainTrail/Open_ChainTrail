//! Rows a source lists that the trace's history lacks, or the other way round, and what settles them.

use std::collections::BTreeMap;

use ct_core::TransferKind;

use crate::account::facts::{FactSource, HistoryFacts, ListedFee, UnaddressedFact};
use crate::report::Severity;

use super::balances::balance_check_history;
use super::claims::{MoveKey, describe_unaddressed, kind_name};
use super::compare::describe;
use super::histories::History;
use super::history_check::{CONFIRM_AT_MOST, HistoryCheck, move_matches};

/// What the sources said of a history before any listed something it lacks.
#[derive(Default)]
pub(super) struct Listing {
    /// A source could list it, or check it by balance, or tried and failed.
    pub(super) listed: bool,
    pub(super) unavailable: Vec<String>,
    /// What the balance checks could not explain.
    balance_gaps: Vec<String>,
    /// Token histories checked by balance, not transfer by transfer.
    balance_notes: Vec<String>,
}

impl Listing {
    /// A history source `s` does not list, checked by its balance (and nonce) instead.
    pub(super) async fn by_balance(
        &mut self,
        h: &History,
        s: &dyn FactSource,
        to_block: u64,
        asset: &str,
    ) {
        match balance_check_history(h, s, to_block).await {
            Ok(None) => {
                self.listed = true;
                if h.token.is_some() {
                    self.balance_notes.push(format!(
                        "its history of {asset} (blocks {} to {to_block}) checked by its token balance at both ends ({}), not transfer by transfer: the window is too wide to search",
                        h.first,
                        s.name()
                    ));
                } else if s.chain() == ct_core::Chain::Tron {
                    self.balance_notes.push(format!(
                        "its TRX history (blocks {} to {to_block}) checked by the balance at both ends ({}): what it moved adds up to the change, so nothing is missing, unless it adds up to nothing or to a change that is no listed movement",
                        h.first,
                        s.name()
                    ));
                }
            }
            Ok(Some(gap)) => {
                self.listed = true;
                self.balance_gaps.push(gap);
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => {
                self.listed = true;
                self.unavailable.push(e.to_string());
            }
        }
    }

    /// It was checked by what all its movements add up to, said in `how`.
    pub(super) fn by_sum(&mut self, how: String) {
        self.listed = true;
        self.balance_notes.push(how);
    }

    /// It could not be checked, for the reason `why`.
    pub(super) fn gap(&mut self, why: String) {
        self.listed = true;
        self.balance_gaps.push(why);
    }

    /// The history's outcome when no source listed anything it lacks.
    pub(super) fn outcome(self, asset: &str) -> HistoryCheck {
        let Listing {
            listed,
            unavailable,
            balance_gaps,
            balance_notes,
        } = self;
        HistoryCheck {
            listed,
            nothing_compared: false,
            later: None,
            outcome: if !balance_gaps.is_empty() {
                Some((Severity::Unverified, balance_gaps.join("; ")))
            } else if !balance_notes.is_empty() && unavailable.is_empty() {
                Some((Severity::Note, balance_notes.join("; ")))
            } else if !unavailable.is_empty() && listed {
                Some((
                    Severity::Unverified,
                    format!(
                        "its history of {asset} could not be listed: {}",
                        unavailable.join("; ")
                    ),
                ))
            } else {
                None
            },
        }
    }
}

/// What one source lists in a history's span that the history lacks.
pub(super) struct Missing<'f> {
    /// With its block, and how many of it the history holds: a source confirms it only where
    /// the transaction holds more.
    pub(super) moves: Vec<(MoveKey, u64, usize)>,
    pub(super) fees: Vec<&'f ListedFee>,
    pub(super) unaddressed: Vec<&'f (String, u64, UnaddressedFact)>,
}

impl<'f> Missing<'f> {
    /// What lies up to `reach` (the history must hold it) and what lies after it (arrived
    /// after the trace read the history, ADR-0088).
    pub(super) fn split_at(self, reach: u64) -> (Missing<'f>, Missing<'f>) {
        let (moves, moves_after) = self.moves.into_iter().partition(|(_, b, _)| *b <= reach);
        let (fees, fees_after) = self.fees.into_iter().partition(|f| f.block <= reach);
        let (unaddressed, unaddressed_after) = self
            .unaddressed
            .into_iter()
            .partition(|(_, b, _)| *b <= reach);
        (
            Missing {
                moves,
                fees,
                unaddressed,
            },
            Missing {
                moves: moves_after,
                fees: fees_after,
                unaddressed: unaddressed_after,
            },
        )
    }

    /// Movements, fees and movements without an address, together.
    pub(super) fn len(&self) -> usize {
        self.moves.len() + self.fees.len() + self.unaddressed.len()
    }

    /// The source lists nothing the history lacks.
    pub(super) fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.fees.is_empty() && self.unaddressed.is_empty()
    }
}

/// The movements (of kinds the source sees), fees and movements without an address that the
/// source lists and the history lacks.
pub(super) fn missing_from<'f>(h: &History, facts: &'f HistoryFacts) -> Missing<'f> {
    let mut need: BTreeMap<MoveKey, (usize, u64)> = BTreeMap::new();
    for l in facts.moves.iter().filter(|l| l.m.amount > 0) {
        if !facts.sees.kind(&l.m.kind) {
            continue;
        }
        let key = (
            l.tx_hash.clone(),
            kind_name(&l.m.kind),
            l.m.from.clone(),
            l.m.to.clone(),
            l.m.token.clone(),
            l.m.amount,
        );
        let e = need.entry(key).or_insert((0, l.block));
        e.0 += 1;
    }
    let moves = need
        .into_iter()
        .filter_map(|(k, (n, b))| {
            let held = h.items.get(&k).copied().unwrap_or(0);
            (held < n).then_some((k, b, held))
        })
        .collect();
    let fees: Vec<_> = if facts.sees_fees && h.token.is_none() {
        facts
            .fees
            .iter()
            .filter(|f| f.amount > 0 && !h.fees.contains(&f.tx_hash))
            .collect()
    } else {
        Vec::new()
    };
    let unaddressed: Vec<_> = facts
        .unaddressed
        .iter()
        .filter(|(tx, _, u)| {
            h.token.is_none()
                && u.owner == h.address
                && !h.unaddressed.contains(&(tx.clone(), u.inflow, u.amount))
        })
        .collect();
    Missing {
        moves,
        fees,
        unaddressed,
    }
}

/// Each missing movement and fee (at most [`CONFIRM_AT_MOST`] of each kind) looked for in its
/// transaction, with every source: those a source confirms, and those none does.
pub(super) async fn confirm_missing(
    h: &History,
    sources: &[&dyn FactSource],
    missing: &Missing<'_>,
) -> (Vec<String>, Vec<String>) {
    let mut confirmed = Vec::new();
    let mut unconfirmed = Vec::new();
    let mut settle = |text: String, seen_by: Option<String>| match seen_by {
        Some(by) => confirmed.push(format!("{text}, confirmed in the transaction by {by}")),
        None => unconfirmed.push(text),
    };
    for (k, block, held) in missing.moves.iter().take(CONFIRM_AT_MOST) {
        let kind = match k.1 {
            "native" => TransferKind::Native,
            "internal" => TransferKind::Internal,
            _ => TransferKind::Token,
        };
        let text = format!(
            "{} in {} (block {block})",
            describe(&kind, &k.2, &k.3, k.4.as_deref(), k.5),
            k.0
        );
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(f)) = t.tx(&k.0, Some(*block)).await
                && f.moves
                    .iter()
                    .filter(|m| move_matches(m, &kind, &k.2, &k.3, k.4.as_deref(), k.5))
                    .count()
                    > *held
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    for f in missing.fees.iter().take(CONFIRM_AT_MOST) {
        let text = format!(
            "its fee of {} in {} (block {})",
            f.amount, f.tx_hash, f.block
        );
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(x)) = t.tx(&f.tx_hash, Some(f.block)).await
                && x.from.as_deref() == Some(h.address.as_str())
                && x.fee == Some(f.amount)
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    for (tx, block, u) in missing.unaddressed.iter().take(CONFIRM_AT_MOST) {
        let text = format!("{} in {tx} (block {block})", describe_unaddressed(u));
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(x)) = t.tx(tx, Some(*block)).await
                && x.unaddressed.as_ref().is_some_and(|l| l.contains(u))
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    (confirmed, unconfirmed)
}
