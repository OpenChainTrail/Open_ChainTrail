//! What the account engine holds per key (an address and an asset): its traced inflows
//! (forward) or traced outflows (backward) as colours, its history and what was sent on, in a
//! [`KeyState`] that only [`Keys`] makes, so a key the trace reached always has its state.

use super::*;
use crate::WalletsDone;

/// One traced inflow of a key: where it arrived and what it carries.
#[derive(Debug, Clone)]
pub(super) struct Colour {
    pub(super) pos: ChainPosition,
    pub(super) tx_hash: String,
    pub(super) from: Option<Address>,
    pub(super) time: Option<u64>,
    /// Traced amount (base units of the key's asset).
    pub(super) amount: u128,
    /// Seed-asset equivalent.
    pub(super) equiv: u128,
    /// Part of `amount` that is traced funds whatever the allocation rule (the
    /// rule-independent lower bound, TRACING.md §5).
    pub(super) certain: u128,
    pub(super) hop: u32,
    pub(super) path: Vec<String>,
    pub(super) mixed_at: Option<String>,
    /// The transfer's own amount: a traced inflow or outflow never carries more.
    pub(super) transfer: u128,
    /// Numbered by the transaction lookup (a seed transfer, or a swap's), not by a history.
    pub(super) lookup: bool,
    /// A seed transfer of the trace.
    pub(super) start: bool,
}

impl Colour {
    /// Whether `other` is a sighting of the same transfer (TRACING.md §4.5, "same transfer"). A
    /// transaction lookup and an address history can disagree on `tx_index` (token transfer
    /// lists do not say where a transaction sits in its block), so a transfer is known by its
    /// transaction, block and index within it, by the address on its other side (TronGrid's
    /// TRC-20 lists number each address's own transfers in a transaction, so two senders'
    /// payments to one address can both be index 0 in their senders' histories) and by its
    /// amount (an index of the lookup can be another transfer's in a history).
    pub(super) fn same_transfer(&self, other: &Colour) -> bool {
        self.tx_hash == other.tx_hash
            && self.pos.block_height == other.pos.block_height
            && self.pos.index == other.pos.index
            && self.from == other.from
            && self.transfer == other.transfer
    }

    /// Whether `other` is this transfer numbered by another source: one sighting from the
    /// transaction lookup, the other from a history, with the same transaction, block, other
    /// side and transfer amount (Tron lookups number a transaction's event logs, TronGrid's
    /// TRC-20 lists each address's own transfers in it).
    pub(super) fn renumbered(&self, other: &Colour) -> bool {
        self.lookup != other.lookup
            && self.tx_hash == other.tx_hash
            && self.pos.block_height == other.pos.block_height
            && self.from == other.from
            && self.transfer == other.transfer
    }

    /// Another sighting of the same transfer joins this one: amounts and `certain` parts add
    /// up to at most the transfer, seed equivalents in full; the route with fewer hops and the
    /// first mixing point are kept.
    pub(super) fn join(&mut self, c: Colour) {
        self.amount = self.amount.saturating_add(c.amount).min(self.transfer);
        self.equiv = self.equiv.saturating_add(c.equiv);
        self.certain = self.certain.saturating_add(c.certain).min(self.amount);
        if c.hop < self.hop {
            self.hop = c.hop;
            self.path = c.path;
        }
        if self.mixed_at.is_none() {
            self.mixed_at = c.mixed_at;
        }
    }
}

/// Which history event each traced transfer is: its inflows (`inflow`) or its outflows. First by
/// position (block and index), then without it, each in the order given and each event at most
/// once; `event_of` keeps the matches made before. A transfer is only ever an event of its own
/// transaction, other side and amount: sources do not always number a transaction's transfers
/// alike (TronGrid's TRC-20 lists count an address's own transfers, its transaction lookup counts
/// event logs), so an equal index alone may be another
/// transfer's. Two transfers of one transaction with the same sides and amount cannot be told
/// apart, but they are two.
pub(super) fn match_events(
    history: &[HEvent],
    inflow: bool,
    traced: &[Colour],
    event_of: &mut [Option<usize>],
) {
    let mut taken = vec![false; history.len()];
    for i in event_of.iter().flatten() {
        taken[*i] = true;
    }
    for by_position in [true, false] {
        for (c, found) in traced.iter().zip(event_of.iter_mut()) {
            if found.is_some() {
                continue;
            }
            *found = history.iter().enumerate().position(|(i, e)| {
                let side = match &e.kind {
                    HKind::In(from) if inflow => from,
                    HKind::Out(to) if !inflow => to,
                    _ => return false,
                };
                !taken[i]
                    && e.tx_hash == c.tx_hash
                    && Some(side) == c.from.as_ref()
                    && e.amount == c.transfer
                    && (!by_position
                        || (e.pos.block_height, e.pos.index) == (c.pos.block_height, c.pos.index))
            });
            if let Some(i) = *found {
                taken[i] = true;
            }
        }
    }
}

/// Whether the traced inflow `c`'s transfer is in the history: an incoming transfer of its
/// transaction from its sender, of the transfer's amount (TRACING.md §4.5 rule 27, "missing").
pub(super) fn in_history(history: &[HEvent], c: &Colour) -> bool {
    history.iter().any(|e| {
        matches!(&e.kind, HKind::In(from) if Some(from) == c.from.as_ref())
            && e.tx_hash == c.tx_hash
            && e.amount == c.transfer
    })
}

/// A movement's effect on a balance, as `i128` (amounts past 2^127 − 1 stop there: §5.1).
pub(super) fn signed(amount: u128) -> i128 {
    i128::try_from(amount).unwrap_or(i128::MAX)
}

#[derive(Debug, Clone)]
pub(super) enum HKind {
    In(Address),
    Out(Address),
    Fee,
}

/// Order of a movement's kind within a Tron block: incoming, fees, outgoing.
pub(super) fn rank(k: &HKind) -> u8 {
    match k {
        HKind::In(_) => 0,
        HKind::Fee => 1,
        HKind::Out(_) => 2,
    }
}

/// The key that puts an address's movements in chain order. Ethereum: exact position, then
/// hash. Tron sources do not say where a transaction sits in its block (`tx_index` 0), so
/// within a block incoming transfers are taken to come first (an address cannot spend what
/// it has not received), then fees, then outgoing transfers, each by transaction and
/// position. Used for the history and for every replay of it, so both agree.
pub(super) fn chain_order<'k>(
    tron: bool,
    pos: &ChainPosition,
    rank: u8,
    tx_hash: &'k str,
) -> (u64, u8, &'k str, ChainPosition, &'k str) {
    if tron {
        (pos.block_height, rank, tx_hash, *pos, "")
    } else {
        (pos.block_height, 0, "", *pos, tx_hash)
    }
}

/// An address's history of one asset as the replay needs it.
pub(super) struct History {
    pub(super) events: Vec<HEvent>,
    pub(super) unlisted: Vec<UnlistedNative>,
    pub(super) unaddressed: Vec<UnaddressedNative>,
    /// Longer than the limit and read in part: every movement before this block is there, none
    /// from it on.
    pub(super) cut: Option<u64>,
}

#[derive(Debug, Clone)]
pub(super) struct HEvent {
    pub(super) pos: ChainPosition,
    pub(super) tx_hash: String,
    pub(super) time: u64,
    pub(super) kind: HKind,
    pub(super) amount: u128,
}

/// What became of a key that is not followed: its lead holds every traced inflow (forward)
/// or traced outflow (backward) not sent on before it ended.
#[derive(Debug, Clone)]
pub(super) struct Terminal {
    pub(super) lead: usize,
}

/// What the trace knows of one key. Made by [`Keys::hold`] with the key's asset, so a held
/// key always has both its state and its asset.
pub(super) struct KeyState {
    /// The address and asset this is the state of.
    pub(super) key: Key,
    pub(super) asset: Asset,
    pub(super) colours: Vec<Colour>,
    /// Seed-equivalent received since the key was last processed (queue priority).
    pub(super) pending: u128,
    pub(super) decided: bool,
    pub(super) terminal: Option<Terminal>,
    pub(super) history: Option<Vec<HEvent>>,
    /// The history was read in part, up to and without this block ([`History::cut`]).
    pub(super) cut: Option<u64>,
    /// Forward, at a history read in part: the seed equivalent still there where it ends, less
    /// than the smallest branch followed and counted with those.
    pub(super) small_rest: u128,
    /// Ether the address's balance shows moving that its history does not list (ADR-0026),
    /// in pieces as narrow as placing it needed.
    pub(super) unlisted: Vec<UnlistedNative>,
    /// Unlisted ether placed by balance that is none of the traced inflows (forward:
    /// untraced inflows; backward: sources that cannot be followed), each arrived between
    /// two of the address's listed movements.
    pub(super) other_unlisted: Vec<UnlistedNative>,
    /// Native movements whose other side is not an address (ADR-0039): the history cannot
    /// be replayed with them.
    pub(super) unaddressed: Vec<UnaddressedNative>,
    /// The address's native balance after each block read so far.
    pub(super) balances: HashMap<u64, u128>,
    pub(super) balance_reads: u32,
    /// Traced (amount, equivalent) already sent on per outflow (forward) or already traced
    /// back per target (backward), by position, transaction and other side (Tron histories
    /// give every transfer of a block the same position).
    pub(super) emitted: HashMap<Spot, (u128, u128)>,
    /// The lower bound already sent on per outflow (forward) or traced back per target
    /// (backward).
    pub(super) emitted_certain: HashMap<Spot, u128>,
    pub(super) rest_lead: Option<usize>,
    /// Forward: the seed equivalent this key sent on beyond what its traced inflows now
    /// carry (its part of `over_allocated`, TRACING.md §4.5 rule 7).
    pub(super) over: u128,
    pub(super) parked_lead: Option<(usize, u128, u128)>,
    /// Backward: the outflows of this address whose funding is traced back, with the traced
    /// amount and equivalent, ordered by the position each was first reached with, then
    /// transaction, then recipient (TRACING.md §4.5, "target order"; so the first route, and
    /// the order they are traced back in, never depend on a hash map's order). One entry per
    /// transfer.
    pub(super) targets: BTreeMap<Spot, Colour>,
    /// Backward: the history event each target was found to be, kept so that a target reached
    /// later never takes one already traced back.
    pub(super) outflows: HashMap<Spot, usize>,
    /// Backward: a contract (not a contract wallet) that ended as an endpoint: every step
    /// tests its traced payments not yet handled for a swap output, traced back through what
    /// the recipients gave for them (so the result never depends on which payment reached it
    /// first).
    pub(super) swap: bool,
    /// A contract whose payment may have been a swap that could not be read: why. It ends as
    /// not followed, never as a contract that paid nothing back.
    pub(super) unread_swap: Option<String>,
}

impl KeyState {
    pub(super) fn new(key: Key, asset: Asset) -> Self {
        KeyState {
            key,
            asset,
            colours: Vec::new(),
            pending: 0,
            decided: false,
            terminal: None,
            history: None,
            cut: None,
            small_rest: 0,
            unlisted: Vec::new(),
            other_unlisted: Vec::new(),
            unaddressed: Vec::new(),
            balances: HashMap::new(),
            balance_reads: 0,
            emitted: HashMap::new(),
            emitted_certain: HashMap::new(),
            rest_lead: None,
            over: 0,
            parked_lead: None,
            targets: BTreeMap::new(),
            outflows: HashMap::new(),
            swap: false,
            unread_swap: None,
        }
    }
}

/// A key the trace holds state for. Only [`Keys`] makes one, and a state is never dropped,
/// so the state of a held key is always there: reading it cannot fail. It reads as its
/// [`Key`] (address, asset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Held {
    index: usize,
    key: Key,
}

impl std::ops::Deref for Held {
    type Target = Key;
    fn deref(&self) -> &Key {
        &self.key
    }
}

/// The state of every key the trace reached, in the order first reached.
#[derive(Default)]
pub(super) struct Keys {
    states: Vec<KeyState>,
    index: HashMap<Key, usize>,
}

impl Keys {
    /// The state of `key`, made with `asset` the first time the key is reached.
    pub(super) fn hold(&mut self, key: &Key, asset: &Asset) -> &mut KeyState {
        let i = match self.index.get(key) {
            Some(&i) => i,
            None => {
                self.states.push(KeyState::new(key.clone(), asset.clone()));
                self.index.insert(key.clone(), self.states.len() - 1);
                self.states.len() - 1
            }
        };
        &mut self.states[i]
    }

    /// The state of `key`, if the trace reached it.
    pub(super) fn get(&self, key: &Key) -> Option<&KeyState> {
        self.index.get(key).map(|&i| &self.states[i])
    }

    /// Every key reached, in the order first reached.
    pub(super) fn held(&self) -> Vec<Held> {
        self.states
            .iter()
            .enumerate()
            .map(|(index, st)| Held {
                index,
                key: st.key.clone(),
            })
            .collect()
    }

    /// The key with the largest pending traced value (the last reached among equals), if any.
    pub(super) fn next_pending(&self) -> Option<Held> {
        self.states
            .iter()
            .enumerate()
            .filter(|(_, st)| st.pending > 0)
            .max_by_key(|(_, st)| st.pending)
            .map(|(index, st)| Held {
                index,
                key: st.key.clone(),
            })
    }

    /// The `n` keys that come next as things stand, in [`Self::next_pending`]'s order.
    pub(super) fn largest_pending(&self, n: usize) -> Vec<Held> {
        let mut waiting: Vec<(u128, usize)> = (self.states.iter().enumerate())
            .filter(|(_, st)| st.pending > 0)
            .map(|(i, st)| (st.pending, i))
            .collect();
        waiting.sort_unstable_by(|a, b| b.cmp(a));
        (waiting.into_iter().take(n))
            .map(|(_, index)| Held {
                index,
                key: self.states[index].key.clone(),
            })
            .collect()
    }

    /// The wallets reached, and how many of them have nothing waiting. `now`: the one being worked
    /// on, which is not done.
    pub(super) fn wallets(&self, now: Option<&Address>) -> WalletsDone {
        let all: HashSet<&Address> = self.states.iter().map(|st| &st.key.0).collect();
        let waiting: HashSet<&Address> = (self.states.iter().filter(|st| st.pending > 0))
            .map(|st| &st.key.0)
            .chain(now)
            .collect();
        WalletsDone {
            checked: all.len() - waiting.len().min(all.len()),
            known: all.len(),
        }
    }

    /// How many keys have traced value waiting.
    pub(super) fn pending(&self) -> usize {
        self.states.iter().filter(|st| st.pending > 0).count()
    }
}

impl std::ops::Index<&Held> for Keys {
    type Output = KeyState;
    fn index(&self, h: &Held) -> &KeyState {
        &self.states[h.index]
    }
}

impl std::ops::IndexMut<&Held> for Keys {
    fn index_mut(&mut self, h: &Held) -> &mut KeyState {
        &mut self.states[h.index]
    }
}
