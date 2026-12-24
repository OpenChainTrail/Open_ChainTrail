//! Wallets joined through others nobody asked about (`docs/TRACING.md` §3.5, "Looking further
//! out"): the strong signs seen in everything read, as one web, and the ways through it.
//!
//! One transaction that spends coins of thirty addresses is one event with thirty members, not
//! 435 links, so a way through it is one step. An address that is a service's, or as busy as
//! one, is closed: no way leads through it, because strangers meet there.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use ct_core::{Address, UtxoTx};

use super::{Known, LinkKind, joint, passes_through};

/// An event of more addresses than this is a service sweeping its customers' addresses more
/// often than a person's: no way leads through it.
pub const CONNECT_OUT_MAX_MEMBERS: usize = 50;

/// A change link never makes a group of more addresses than this.
pub const CONNECT_CHANGE_MAX_GROUP: usize = 200;

/// What a step costs, in millionths of the natural logarithm of its chance, so that a way's
/// chances multiply by adding: measured for a change link 0.98, for coins spent together 0.995.
fn cost(kind: LinkKind) -> u32 {
    match kind {
        LinkKind::Change => 20_203,
        _ => 5_013,
    }
}
/// A way of this cost or less has a chance of 0.95 or more: two change links in a row and two
/// shared spends, never three change links.
pub const CONNECT_WAY_MAX_COST: u32 = 51_293;

/// One strong sign: every member has one owner, as sure as `kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: LinkKind,
    pub members: BTreeSet<Address>,
    /// The transactions it rests on, oldest first.
    pub txids: Vec<String>,
}

/// The strong signs in `txs`, the history of `address`. `whole`: all of it is there. Addresses
/// emptied together are none: by itself that joins nobody ([`LinkKind::confidence`]).
pub fn events(address: &Address, txs: &[UtxoTx], whole: bool) -> Vec<Event> {
    let mut out: Vec<Event> = txs
        .iter()
        .filter(|t| t.block.is_some() && !t.is_coinbase() && joint(t).is_none())
        .map(|t| Event {
            kind: LinkKind::SpentTogether,
            members: t.input_addresses().into_iter().cloned().collect(),
            txids: vec![t.txid.clone()],
        })
        .collect();
    if whole {
        let known = Known {
            whole: BTreeSet::from([address.clone()]),
            txs: txs.iter().map(|t| (t.txid.as_str(), t)).collect(),
            ..Known::default()
        };
        if let Some((other, used)) = passes_through(address, &known) {
            out.push(Event {
                kind: LinkKind::PassThrough,
                members: BTreeSet::from([address.clone(), other]),
                txids: used.into_iter().map(|(_, id)| id.to_string()).collect(),
            });
        }
    }
    out.retain(|e| (2..=CONNECT_OUT_MAX_MEMBERS).contains(&e.members.len()));
    out
}

/// How an address was reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Events between it and the start.
    pub steps: u32,
    /// What those steps cost together: the least of the shortest ways.
    pub cost: u32,
    /// The event it was reached by (its place in the web) and the member before it.
    pub by: Option<(usize, Address)>,
}

/// The strong signs seen so far, by address.
#[derive(Debug, Default)]
pub struct Web {
    events: Vec<Event>,
    of: BTreeMap<Address, Vec<usize>>,
    seen: BTreeSet<(LinkKind, Vec<String>)>,
    closed: BTreeSet<Address>,
}

impl Web {
    /// Adds an event once, however many histories show it.
    pub fn add(&mut self, event: Event) {
        if !self.seen.insert((event.kind, event.txids.clone())) {
            return;
        }
        for a in &event.members {
            self.of
                .entry(a.clone())
                .or_default()
                .push(self.events.len());
        }
        self.events.push(event);
    }

    /// No way leads through `address` from now on; it can still be where one starts or ends.
    pub fn close(&mut self, address: &Address) {
        self.closed.insert(address.clone());
    }

    /// The sign the event at `n` is (a [`Step`]'s `by`).
    pub fn kind(&self, n: usize) -> LinkKind {
        self.events[n].kind
    }

    pub fn is_closed(&self, address: &Address) -> bool {
        self.closed.contains(address)
    }

    /// Every address strong signs lead to from `start`, by the fewest steps. A closed start
    /// leads nowhere. Change links are left out where they would make the group too large.
    pub fn reach(&self, start: &Address) -> BTreeMap<Address, Step> {
        let all = self.reach_by(start, true);
        let by_change = |s: &Step| {
            s.by.as_ref()
                .is_some_and(|(n, _)| self.kind(*n) == LinkKind::Change)
        };
        if all.len() > CONNECT_CHANGE_MAX_GROUP && all.values().any(by_change) {
            return self.reach_by(start, false);
        }
        all
    }

    fn reach_by(&self, start: &Address, change: bool) -> BTreeMap<Address, Step> {
        let first = Step {
            steps: 0,
            cost: 0,
            by: None,
        };
        let mut out = BTreeMap::from([(start.clone(), first)]);
        let mut used = vec![false; self.events.len()];
        let mut next = BinaryHeap::from([Reverse((0, 0, start.clone()))]);
        while let Some(Reverse((steps, so_far, a))) = next.pop() {
            if self.closed.contains(&a) || (out[&a].steps, out[&a].cost) != (steps, so_far) {
                continue;
            }
            for &n in self.of.get(&a).into_iter().flatten() {
                let event = &self.events[n];
                let left_out = !change && event.kind == LinkKind::Change;
                if left_out || std::mem::replace(&mut used[n], true) {
                    continue;
                }
                let at = (steps + 1, so_far + cost(event.kind));
                for m in &event.members {
                    if out.get(m).is_none_or(|s| at < (s.steps, s.cost)) {
                        let by = Some((n, a.clone()));
                        out.insert(
                            m.clone(),
                            Step {
                                steps: at.0,
                                cost: at.1,
                                by,
                            },
                        );
                        next.push(Reverse((at.0, at.1, m.clone())));
                    }
                }
            }
        }
        out
    }
}

/// The addresses between the start of `reach` and `end`, in order from the start. `None` where
/// it does not lead there.
pub fn between(reach: &BTreeMap<Address, Step>, end: &Address) -> Option<Vec<Address>> {
    let mut out = Vec::new();
    let mut at = &reach.get(end)?.by;
    while let Some((_, before)) = at {
        at = &reach[before].by;
        if at.is_some() {
            out.push(before.clone());
        }
    }
    out.reverse();
    Some(out)
}
