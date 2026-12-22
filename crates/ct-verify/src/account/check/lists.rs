//! Transactions confirmed by the lists of the histories that hold them (ADR-0093).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use ct_trace::CheckStep;

use crate::account::facts::{FactSource, ListedFee, Span};

use super::claims::{Claim, MoveKey, kind_of, transfer_key};
use super::histories::History;
use super::history_check::{ListAnswer, move_matches};
use super::plan::{BLOCKS_AT_ONCE, dating_work};
use super::run::AccountRun;
use super::transactions::tx_checkers;

/// Transactions the history lists confirm, row by row (ADR-0093), and by which sources.
#[derive(Default)]
pub(super) struct Settled {
    pub(super) hashes: HashSet<String>,
    /// The sources whose lists confirmed them, and those that dated their blocks.
    listed_by: BTreeSet<String>,
    dated_by: BTreeSet<String>,
}

impl Settled {
    /// What the check says of how these were confirmed, beside its result.
    pub(super) fn note(&self) -> Option<String> {
        let n = self.hashes.len();
        (n > 0).then(|| {
            format!(
                "{n} transaction{} the trace read only in address histories {} confirmed by the lists {} gives of those histories (every transfer and fee the trace read in {}: its transaction, ends, asset, amount, block and time), with {} block{} dated by {}, instead of one transaction at a time",
                if n == 1 { "" } else { "s" },
                if n == 1 { "was" } else { "were" },
                self.listed_by.iter().cloned().collect::<Vec<_>>().join(" and "),
                if n == 1 { "it" } else { "each" },
                if n == 1 { "its" } else { "their" },
                if n == 1 { "" } else { "s" },
                self.dated_by.iter().cloned().collect::<Vec<_>>().join(" and "),
            )
        })
    }
}

/// The transactions whose every fact a history list confirms (ADR-0093): a transaction the
/// trace read only in histories (never whole, nothing moved through something that is not an
/// address), every transfer of which one list of one source holds as often (same transaction,
/// kind, ends, asset, amount, block and time), every fee of which the same source lists as its
/// payer's (amount, block, time), and every block of which another source dates at that time
/// from the chain's block headers. Only where every history the trace read was listed whole by
/// a source (so a transaction's other movements touching a history are checked by that
/// history's list, as the check of the transaction would) — else none, and each is checked on
/// its own. Never a source excluded from checking that transaction.
///
/// The blocks are dated a lot at a time, the work of each said in `run` (`dating` in all).
pub(super) async fn settle_by_lists(
    run: &mut AccountRun<'_, '_>,
    claims: &BTreeMap<String, Claim<'_>>,
    histories: &[History],
    listers: &[&dyn FactSource],
    lists: &[(Option<Span>, Vec<ListAnswer>)],
    sources: &[&dyn FactSource],
    dating: u64,
) -> Settled {
    let rec = run.rec;
    let mut out = Settled::default();
    let whole = histories.len() == lists.len()
        && lists
            .iter()
            .all(|(span, answers)| span.is_none() || answers.iter().any(|a| a.is_ok()));
    if histories.is_empty() || !whole {
        return out;
    }
    // Rows and fees by transaction: (history, source, row).
    let mut rows: HashMap<&str, Vec<(usize, usize, &crate::account::facts::Listed)>> =
        HashMap::new();
    let mut fees: HashMap<&str, Vec<(usize, usize, &ListedFee)>> = HashMap::new();
    for (hi, (_, answers)) in lists.iter().enumerate() {
        for (si, a) in answers.iter().enumerate() {
            let Ok(f) = a else { continue };
            for l in &f.moves {
                rows.entry(l.tx_hash.as_str())
                    .or_default()
                    .push((hi, si, l));
            }
            if f.sees_fees {
                for x in &f.fees {
                    fees.entry(x.tx_hash.as_str())
                        .or_default()
                        .push((hi, si, x));
                }
            }
        }
    }
    // Candidates: by which source's lists, and their blocks with the times the trace read.
    let mut candidates: Vec<(&str, usize, BTreeMap<u64, u64>)> = Vec::new();
    for (hash, c) in claims {
        if c.tx.is_some()
            || !c.unaddressed.is_empty()
            || (c.transfers.is_empty() && c.fees.is_empty())
        {
            continue;
        }
        let allowed = tx_checkers(rec, listers, hash);
        let here = rows.get(hash.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        let paid = fees.get(hash.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        for (si, s) in listers.iter().enumerate() {
            if !allowed.iter().any(|a| a.name() == s.name()) {
                continue;
            }
            if let Some(blocks) = listed_whole(c, histories, si, here, paid) {
                candidates.push((hash.as_str(), si, blocks));
                break;
            }
        }
    }
    // Each block dated by a source other than the one whose lists hold its rows.
    let mut dated: HashMap<(usize, u64), (u64, String)> = HashMap::new();
    let mut dating_left = dating;
    for d in sources {
        let wanted: BTreeSet<u64> = candidates
            .iter()
            .filter(|(_, si, _)| listers[*si].name() != d.name())
            .flat_map(|(_, si, blocks)| {
                blocks
                    .keys()
                    .filter(|b| !dated.contains_key(&(*si, **b)))
                    .copied()
                    .collect::<Vec<_>>()
            })
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let wanted: Vec<u64> = wanted.into_iter().collect();
        let mut times: BTreeMap<u64, u64> = BTreeMap::new();
        for lot in wanted.chunks(BLOCKS_AT_ONCE) {
            if run.should_stop() {
                break;
            }
            // A lot not dated: its transactions are checked on their own.
            let Ok(t) = d.block_times(&lot.iter().copied().collect()).await else {
                break;
            };
            times.extend(t);
            let units = dating_work(lot.len()).min(dating_left);
            dating_left -= units;
            run.worked(units);
            run.report(CheckStep::Transactions);
        }
        for (_, si, blocks) in &candidates {
            if listers[*si].name() == d.name() {
                continue;
            }
            for b in blocks.keys() {
                if let Some(t) = times.get(b) {
                    dated
                        .entry((*si, *b))
                        .or_insert_with(|| (*t, d.name().to_string()));
                }
            }
        }
    }
    for (hash, si, blocks) in candidates {
        let by: Option<Vec<&str>> = blocks
            .iter()
            .map(|(b, t)| match dated.get(&(si, *b)) {
                Some((time, name)) if time == t => Some(name.as_str()),
                _ => None,
            })
            .collect();
        if let Some(by) = by {
            out.hashes.insert(hash.to_string());
            out.listed_by.insert(listers[si].name().to_string());
            out.dated_by.extend(by.into_iter().map(str::to_string));
        }
    }
    out
}

/// Whether source `si`'s lists hold every transfer and fee of a claim (see
/// [`settle_by_lists`]); its blocks with the times the trace read, when they do.
fn listed_whole(
    c: &Claim<'_>,
    histories: &[History],
    si: usize,
    rows: &[(usize, usize, &crate::account::facts::Listed)],
    fees: &[(usize, usize, &ListedFee)],
) -> Option<BTreeMap<u64, u64>> {
    let mut blocks: BTreeMap<u64, u64> = BTreeMap::new();
    let mut place = |block: u64, time: u64| match blocks.insert(block, time) {
        Some(t) if t != time => None,
        _ => Some(()),
    };
    // Transfers by content, block and time: as many in one list as the claim holds.
    let mut want: BTreeMap<(MoveKey, u64, u64), usize> = BTreeMap::new();
    for t in &c.transfers {
        *want
            .entry((transfer_key(t), t.block_height, t.time))
            .or_default() += 1;
    }
    for ((key, block, time), n) in &want {
        let found = (0..histories.len()).any(|hi| {
            rows.iter()
                .filter(|(h, s, l)| {
                    *h == hi
                        && *s == si
                        && l.block == *block
                        && l.time == Some(*time)
                        && move_matches(
                            &l.m,
                            &kind_of(key.1),
                            &key.2,
                            &key.3,
                            key.4.as_deref(),
                            key.5,
                        )
                })
                .count()
                >= *n
        });
        if !found {
            return None;
        }
        place(*block, *time)?;
    }
    for f in &c.fees {
        let found = fees.iter().any(|(hi, s, x)| {
            *s == si
                && histories[*hi].token.is_none()
                && histories[*hi].address == f.payer.as_str()
                && x.amount == f.amount
                && x.block == f.block_height
                && x.time == Some(f.time)
        });
        if !found {
            return None;
        }
        place(f.block_height, f.time)?;
    }
    Some(blocks)
}
