//! Wallets joined through others nobody asked about (`docs/TRACING.md` §3.5, "Looking further
//! out"): the strong signs seen in everything read, as one web, and the ways through it.
//!
//! One transaction that spends coins of thirty addresses is one event with thirty members, not
//! 435 links, so a way through it is one step. An address that is a service's, or as busy as
//! one, is closed: no way leads through it, because strangers meet there.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ct_core::{Address, UtxoTx};

use super::{Known, LinkKind, joint, passes_through, waves};

/// An event of more addresses than this is a service sweeping its customers' addresses more
/// often than a person's: no way leads through it.
pub const CONNECT_OUT_MAX_MEMBERS: usize = 50;

/// One strong sign: every member has one owner, as sure as `kind`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: LinkKind,
    pub members: BTreeSet<Address>,
    /// The transactions it rests on, oldest first.
    pub txids: Vec<String>,
}

/// The strong signs in `txs`, the history of `address`. `quiet`: it is quiet and no service,
/// so addresses emptied into it in one go count. `whole`: all of its history is there.
pub fn events(address: &Address, txs: &[UtxoTx], quiet: bool, whole: bool) -> Vec<Event> {
    let mut out: Vec<Event> = txs
        .iter()
        .filter(|t| t.block.is_some() && !t.is_coinbase() && joint(t).is_none())
        .map(|t| Event {
            kind: LinkKind::SpentTogether,
            members: t.input_addresses().into_iter().cloned().collect(),
            txids: vec![t.txid.clone()],
        })
        .collect();
    if quiet {
        out.extend(waves(address, txs).into_iter().map(|w| Event {
            kind: LinkKind::EmptiedTogether,
            members: w.from.iter().map(|e| e.from.clone()).collect(),
            txids: w.from.into_iter().map(|e| e.txid).collect(),
        }));
    }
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

    pub fn is_closed(&self, address: &Address) -> bool {
        self.closed.contains(address)
    }

    /// Every address strong signs lead to from `start`, by the fewest steps. A closed start
    /// leads nowhere.
    pub fn reach(&self, start: &Address) -> BTreeMap<Address, Step> {
        let first = Step { steps: 0, by: None };
        let mut out = BTreeMap::from([(start.clone(), first)]);
        let mut used = vec![false; self.events.len()];
        let mut next = VecDeque::from([(start.clone(), 0)]);
        while let Some((a, steps)) = next.pop_front() {
            if self.closed.contains(&a) {
                continue;
            }
            for &n in self.of.get(&a).into_iter().flatten() {
                if std::mem::replace(&mut used[n], true) {
                    continue;
                }
                for m in &self.events[n].members {
                    if !out.contains_key(m) {
                        let steps = steps + 1;
                        let by = Some((n, a.clone()));
                        out.insert(m.clone(), Step { steps, by });
                        next.push_back((m.clone(), steps));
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
