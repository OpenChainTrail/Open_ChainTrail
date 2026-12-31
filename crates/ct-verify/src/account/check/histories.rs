//! The histories the trace read: what each holds and the blocks it covers.

use std::collections::{BTreeMap, HashMap, HashSet};

use ct_core::TransferKind;
use ct_trace::account::testing::AccountRecording;

use super::claims::{MoveKey, transfer_key};

/// An address's history of one asset that the trace read, the blocks it covers, and what
/// it holds: each history is replayed on its own, so each must be complete.
/// Ether found by the balance between two blocks (both included), net: in, less out.
type Unlisted = (u64, u64, i128);

/// A native movement without an address on the other side (ADR-0039): transaction, into the
/// address, amount.
type Stated = (String, bool, u128);

pub(super) struct History {
    pub(super) address: String,
    pub(super) token: Option<String>,
    pub(super) first: u64,
    /// The block up to which it holds every movement: for a history not read to its end, the
    /// block before its last (that block may continue on the next page); for one read to its
    /// end, how far its source had listed when the trace read it (its last page's
    /// `complete_to`, ADR-0088), or the last block it holds if that is later.
    pub(super) reach: u64,
    /// Read to its end: a movement its source lists after `reach` arrived after the trace
    /// read it.
    ended: bool,
    /// Read to its end, but the recording does not say how far (made before ADR-0088, or the
    /// height could not be read): `reach` is only the last block it holds, and a movement
    /// after it up to this block (the tip the trace recorded as it ended) may have arrived
    /// before the trace read the history or after: that cannot be told.
    pub(super) unsure_to: Option<u64>,
    pub(super) items: HashMap<MoveKey, usize>,
    /// Transactions whose fee the history holds (native histories).
    pub(super) fees: HashSet<String>,
    /// The fees it holds, by transaction (native histories).
    pub(super) fee_amounts: HashMap<String, u128>,
    /// Ether the reader found by the balance but no list showed (rollups, ADR-0026): the
    /// blocks it changed within, and the amount, net (in, less out).
    pub(super) unlisted: Vec<Unlisted>,
    /// The block of each transaction it holds a movement (its other side named or not) or fee of.
    pub(super) blocks: HashMap<String, u64>,
    /// Native movements without an address on the other side it states (ADR-0039).
    pub(super) unaddressed: HashSet<Stated>,
}

impl History {
    /// Whether it holds every movement of `block`.
    pub(super) fn covers(&self, block: u64) -> bool {
        block >= self.first && block <= self.reach
    }

    /// Whether a movement of `block` it lacks may have arrived after it was read, in a
    /// recording that does not say when that was (see [`History::unsure_to`]).
    pub(super) fn unsure(&self, block: u64) -> bool {
        block > self.reach && self.unsure_to.is_some_and(|u| block <= u)
    }

    /// Up to which block its source's list is compared with it: for a history read to its
    /// end, the tip the trace recorded (later movements are said as later), else its reach.
    pub(super) fn listed_to(&self, tip: u64) -> u64 {
        if self.ended {
            tip.max(self.reach)
        } else {
            self.reach
        }
    }

    pub(super) fn holds(&self, kind: &TransferKind, token: Option<&str>) -> bool {
        match kind {
            TransferKind::Token => self.token.as_deref() == token && token.is_some(),
            _ => self.token.is_none() && token.is_none(),
        }
    }
}

/// The histories the trace read. `tip`: the tip the trace recorded as it ended (a history
/// read to its end without its read height is unsure up to it).
pub(super) fn histories(rec: &AccountRecording, tip: u64) -> Vec<History> {
    // Pages by (address, token): the lowest and highest block they hold, whether the first
    // page (from the address's first movement) was read, and whether the last page was the
    // end. Histories are read oldest first, page after page.
    type PageSpan = (Option<u64>, Option<u64>, bool, bool);
    // How far each history's last page says it was complete when read (ADR-0088): `None`
    // when a last page does not say.
    let mut read_to: HashMap<(String, String), Option<u64>> = HashMap::new();
    let mut by: BTreeMap<(String, String), PageSpan> = BTreeMap::new();
    let mut items: HashMap<(String, String), HashMap<MoveKey, usize>> = HashMap::new();
    let mut fees: HashMap<(String, String), HashSet<String>> = HashMap::new();
    let mut fee_amounts: HashMap<(String, String), HashMap<String, u128>> = HashMap::new();
    let mut unlisted: HashMap<(String, String), Vec<Unlisted>> = HashMap::new();
    let mut blocks: HashMap<(String, String), HashMap<String, u64>> = HashMap::new();
    let mut unaddressed: HashMap<(String, String), HashSet<Stated>> = HashMap::new();
    for (key, page) in &rec.history {
        let mut parts = key.splitn(3, '|');
        let (Some(a), Some(t), Some(cursor)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let id = (a.to_string(), t.to_string());
        let held = items.entry(id.clone()).or_default();
        for x in &page.transfers {
            *held.entry(transfer_key(x)).or_default() += 1;
        }
        fees.entry(id.clone())
            .or_default()
            .extend(page.fees.iter().map(|f| f.tx_hash.clone()));
        fee_amounts
            .entry(id.clone())
            .or_default()
            .extend(page.fees.iter().map(|f| (f.tx_hash.clone(), f.amount)));
        for u in &page.unlisted {
            let x = u.amount as i128;
            unlisted.entry(id.clone()).or_default().push((
                u.from_block,
                u.to_block,
                if u.inflow { x } else { -x },
            ));
        }
        unaddressed.entry(id.clone()).or_default().extend(
            page.unaddressed
                .iter()
                .map(|u| (u.tx_hash.clone(), u.inflow, u.amount)),
        );
        blocks.entry(id.clone()).or_default().extend(
            page.transfers
                .iter()
                .map(|t| (t.tx_hash.clone(), t.block_height))
                .chain(
                    page.fees
                        .iter()
                        .map(|f| (f.tx_hash.clone(), f.block_height)),
                )
                .chain(
                    page.unaddressed
                        .iter()
                        .map(|u| (u.tx_hash.clone(), u.block_height)),
                ),
        );
        let e = by.entry(id).or_insert((None, None, false, false));
        if cursor.is_empty() {
            e.2 = true;
        }
        let heights = page
            .transfers
            .iter()
            .map(|t| t.block_height)
            .chain(page.fees.iter().map(|f| f.block_height))
            .chain(
                page.unlisted
                    .iter()
                    .flat_map(|u| [u.from_block, u.to_block]),
            )
            .chain(page.unaddressed.iter().map(|u| u.block_height));
        for h in heights {
            e.0 = Some(e.0.map_or(h, |x: u64| x.min(h)));
            e.1 = Some(e.1.map_or(h, |x: u64| x.max(h)));
        }
        if page.next.is_none() {
            e.3 = true;
            let stamp = page.complete_to;
            read_to
                .entry((a.to_string(), t.to_string()))
                .and_modify(|r| *r = r.zip(stamp).map(|(x, y)| x.min(y)))
                .or_insert(stamp);
        }
    }
    by.into_iter()
        .filter_map(|((a, t), (first, last, from_start, ended))| {
            let id = (a.clone(), t.clone());
            let stamp = read_to.remove(&id).flatten();
            let held = last.unwrap_or(0);
            let (reach, unsure_to) = match (ended, stamp) {
                // Not read to its end: the last block may continue on the next page.
                (false, _) => (held.saturating_sub(1), None),
                // Every movement up to how far its source had listed, and up to the last one
                // it holds (its source had listed that far when it was read).
                (true, Some(r)) => (r.max(held), None),
                (true, None) => (held, Some(tip)),
            };
            Some(History {
                items: items.remove(&id).unwrap_or_default(),
                fees: fees.remove(&id).unwrap_or_default(),
                fee_amounts: fee_amounts.remove(&id).unwrap_or_default(),
                unlisted: unlisted.remove(&id).unwrap_or_default(),
                blocks: blocks.remove(&id).unwrap_or_default(),
                unaddressed: unaddressed.remove(&id).unwrap_or_default(),
                address: a,
                token: (!t.is_empty()).then_some(t),
                // Read from the address's first movement: it covers everything before.
                first: if from_start { 0 } else { first? },
                reach,
                ended,
                unsure_to,
            })
        })
        .collect()
}
