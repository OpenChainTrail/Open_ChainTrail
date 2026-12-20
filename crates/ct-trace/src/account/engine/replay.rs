//! The replay arithmetic shared by both directions: a history's events in route order, the
//! sure (rule-independent) bounds, seed equivalents and the backward replay of one key.

use super::*;

/// The rule-independent lower bound of every outflow with one source inflow (colour `c`) as
/// the sure funds and every other inflow as other funds (backward, TRACING.md §5.1).
pub(super) fn source_bounds(events: &[Event], c: usize) -> Vec<u128> {
    lower_bounds(
        &events
            .iter()
            .map(|e| match *e {
                Event::In { amount, colour } if colour == Some(c) => Bound::In {
                    sure: amount,
                    other: 0,
                },
                Event::In { amount, .. } => Bound::In {
                    sure: 0,
                    other: amount,
                },
                Event::Out { amount } => Bound::Out { amount },
            })
            .collect::<Vec<_>>(),
    )
}

/// One entry of a forward replay's timeline: where it happened, the event, and the history
/// event it is (none for an inflow: inflows are split by colour).
pub(super) type TimelineEntry = (ChainPosition, Event, Option<usize>);

/// Which history event each traced inflow is: first by the same transfer, then by the
/// same transaction, sender and at least the amount (each event at most once).
pub(super) fn inflow_events(history: &[HEvent], colours: &[Colour]) -> Vec<Option<usize>> {
    let mut taken = vec![false; history.len()];
    let mut event_of: Vec<Option<usize>> = vec![None; colours.len()];
    for exact in [true, false] {
        for (ci, c) in colours.iter().enumerate() {
            if event_of[ci].is_some() {
                continue;
            }
            let found = if exact {
                history.iter().enumerate().position(|(i, e)| {
                    let HKind::In(from) = &e.kind else {
                        return false;
                    };
                    !taken[i]
                        && same_transfer(
                            (&c.pos, &c.tx_hash, c.from.as_ref()),
                            (&e.pos, &e.tx_hash, Some(from)),
                        )
                })
            } else {
                find_event(
                    history,
                    true,
                    &c.tx_hash,
                    &c.pos,
                    c.from.as_ref(),
                    c.amount,
                    &taken,
                )
            };
            if let Some(i) = found {
                event_of[ci] = Some(i);
                taken[i] = true;
            }
        }
    }
    event_of
}

/// The timeline in the history's chain order (stable: within one position history order is
/// kept; added inflows come after). Each entry's transaction and kind: from its history
/// event, or for an added inflow, from its colour; a traced inflow that must come after a
/// movement of its route comes right after it.
pub(super) fn in_route_order(
    tron: bool,
    history: &[HEvent],
    colours: &[Colour],
    timeline: Vec<TimelineEntry>,
    inflow_tx: &[String],
) -> Vec<TimelineEntry> {
    // Route order: a traced inflow reached this address after every transaction its route
    // went through before the one it arrived by, so it comes after this address's own
    // movements in them (the last of them in the history). On Ethereum it always does; on
    // Tron a block's inflows otherwise come first, and traced funds could pay for a
    // transaction they already went through (TRACING.md §4.5, "Route order").
    let after: Vec<Option<usize>> = colours
        .iter()
        .map(|c| {
            history
                .iter()
                .rposition(|e| e.tx_hash != c.tx_hash && c.path.contains(&e.tx_hash))
        })
        .collect();
    let mut order: Vec<usize> = (0..timeline.len()).collect();
    {
        let at = |hi: usize| {
            let e = &history[hi];
            chain_order(tron, &e.pos, rank(&e.kind), &e.tx_hash)
        };
        let key_of = |i: usize| {
            let (pos, e, hist) = &timeline[i];
            let own = match (hist, e) {
                (Some(hi), _) => (at(*hi), 0u8),
                (None, _) => (chain_order(tron, pos, 0, inflow_tx[i].as_str()), 0u8),
            };
            match e {
                Event::In {
                    colour: Some(ci), ..
                } => match after[*ci] {
                    Some(hi) => own.max((at(hi), 1)),
                    None => own,
                },
                _ => own,
            }
        };
        order.sort_by(|a, b| key_of(*a).cmp(&key_of(*b)));
    }
    order.into_iter().map(|i| timeline[i]).collect()
}

/// What each outflow (and the end) carries of sure traced funds, whatever the rule.
pub(super) fn sure_bounds(events: &[Event], colours: &[Colour]) -> Vec<u128> {
    lower_bounds(
        &events
            .iter()
            .map(|e| match *e {
                Event::In {
                    amount,
                    colour: Some(ci),
                } => {
                    let sure = colours[ci].certain.min(amount);
                    Bound::In {
                        sure,
                        other: amount - sure,
                    }
                }
                Event::In {
                    amount,
                    colour: None,
                } => Bound::In {
                    sure: 0,
                    other: amount,
                },
                Event::Out { amount } => Bound::Out { amount },
            })
            .collect::<Vec<_>>(),
    )
}

/// Seed equivalents follow each colour's amounts: each colour's equivalent shared over the
/// events its amount went to, and the end.
pub(super) struct Equivalents {
    pub(super) parts: Vec<Vec<u128>>,
    /// The event of each part (`usize::MAX`: the end).
    pub(super) at: Vec<Vec<usize>>,
}

impl Equivalents {
    /// Each colour's seed equivalent shared as the rule shared its amount.
    pub(super) fn new(colours: &[Colour], alloc: &crate::account::allocate::Allocation) -> Self {
        let mut parts: Vec<Vec<u128>> = Vec::new();
        let mut where_parts: Vec<Vec<usize>> = Vec::new();
        for (ci, c) in colours.iter().enumerate() {
            let mut weights = Vec::new();
            let mut at = Vec::new();
            for (i, p) in alloc.parts.iter().enumerate() {
                if let Some((_, a)) = p.iter().find(|(k, _)| *k == ci) {
                    weights.push(*a);
                    at.push(i);
                }
            }
            weights.push(
                alloc
                    .end
                    .iter()
                    .find(|(k, _)| *k == ci)
                    .map_or(0, |(_, a)| *a),
            );
            at.push(usize::MAX);
            parts.push(apportion(c.equiv, &weights));
            where_parts.push(at);
        }
        Equivalents {
            parts,
            at: where_parts,
        }
    }

    /// The seed equivalent colour `ci` carries at `event` (`usize::MAX`: what is held).
    pub(super) fn of(&self, ci: usize, event: usize) -> u128 {
        self.at[ci]
            .iter()
            .position(|e| *e == event)
            .map_or(0, |j| self.parts[ci][j])
    }
}

/// A backward replay of one key's history: every inflow its own colour (the history's
/// inflows, then the unlisted ether placed by balance), and what the rule allocated.
pub(super) struct BackwardReplay {
    pub(super) history: Vec<HEvent>,
    /// Unlisted ether placed by balance, by the last block it arrived by.
    pub(super) others: Vec<UnlistedNative>,
    /// The history entry of each inflow colour (the unlisted pieces' colours follow).
    pub(super) inflows: Vec<usize>,
    pub(super) events: Vec<Event>,
    /// The event of each history entry.
    pub(super) event_of: Vec<usize>,
    pub(super) colours: usize,
    pub(super) rule: AllocationRule,
    pub(super) alloc: crate::account::allocate::Allocation,
    /// Per source inflow (worked out when first asked): the least of each outflow that came
    /// from it, whatever the rule.
    pub(super) from_source: HashMap<usize, Vec<u128>>,
}

impl BackwardReplay {
    /// The history's events, with the unlisted pieces placed among them, and their
    /// allocation under `rule`.
    pub(super) fn new(
        history: Vec<HEvent>,
        others: Vec<UnlistedNative>,
        rule: AllocationRule,
    ) -> Self {
        // Every inflow is its own colour; the replay splits each outflow by where it came
        // from. The history's inflows come first, then the unlisted ether placed by balance,
        // each after everything in the last block it arrived by (nothing it could be
        // confused with is in its blocks).
        let inflows: Vec<usize> = history
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e.kind, HKind::In(_)))
            .map(|(i, _)| i)
            .collect();
        let colour_of: HashMap<usize, usize> =
            inflows.iter().enumerate().map(|(c, i)| (*i, c)).collect();
        let mut events: Vec<Event> = Vec::with_capacity(history.len() + others.len());
        let mut event_of: Vec<usize> = Vec::with_capacity(history.len());
        let mut next = 0;
        let unlisted_in = |o: usize| Event::In {
            amount: others[o].amount,
            colour: Some(inflows.len() + o),
        };
        for (i, e) in history.iter().enumerate() {
            while next < others.len() && others[next].to_block < e.pos.block_height {
                events.push(unlisted_in(next));
                next += 1;
            }
            event_of.push(events.len());
            events.push(match e.kind {
                HKind::In(_) => Event::In {
                    amount: e.amount,
                    colour: colour_of.get(&i).copied(),
                },
                _ => Event::Out { amount: e.amount },
            });
        }
        events.extend((next..others.len()).map(unlisted_in));
        let colours = inflows.len() + others.len();
        let alloc = allocate(&events, colours, rule);
        BackwardReplay {
            history,
            others,
            inflows,
            events,
            event_of,
            colours,
            rule,
            alloc,
            from_source: HashMap::new(),
        }
    }

    /// The least of event `ei` that came from source colour `c`, whatever the rule.
    pub(super) fn least_from(&mut self, c: usize, ei: usize) -> u128 {
        let events = &self.events;
        self.from_source
            .entry(c)
            .or_insert_with(|| source_bounds(events, c))[ei]
    }

    /// What funded history event `ei`, the target's outflow: its parts by source colour,
    /// whether the rule mixed them, and the least each source put in whatever the rule.
    pub(super) fn funding(
        &mut self,
        ei: usize,
        target: &Colour,
    ) -> (Vec<(usize, u128)>, bool, Vec<u128>) {
        // Route order: what this address received in a transaction the route went through
        // after this outflow cannot have paid for it (on Tron a block's inflows otherwise
        // come first): those inflows are replayed right after it, for this outflow only
        // (TRACING.md §4.5, "Route order").
        let later: Vec<usize> = (0..ei)
            .filter(|i| {
                let e = &self.history[*i];
                matches!(e.kind, HKind::In(_))
                    && e.tx_hash != target.tx_hash
                    && target.path.contains(&e.tx_hash)
            })
            .map(|i| self.event_of[i])
            .collect();
        if later.is_empty() {
            let at = self.event_of[ei];
            let parts = self.alloc.parts[at].clone();
            let leasts: Vec<u128> = parts.iter().map(|(c, _)| self.least_from(*c, at)).collect();
            (parts, self.alloc.mixed[at], leasts)
        } else {
            let mut order: Vec<usize> = (0..self.events.len())
                .filter(|i| !later.contains(i))
                .collect();
            let at = order
                .iter()
                .position(|i| *i == self.event_of[ei])
                .expect("the outflow is kept");
            order.splice(at + 1..at + 1, later.iter().copied());
            let moved: Vec<Event> = order.iter().map(|i| self.events[*i]).collect();
            let a = allocate(&moved, self.colours, self.rule);
            let leasts: Vec<u128> = a.parts[at]
                .iter()
                .map(|(c, _)| source_bounds(&moved, *c)[at])
                .collect();
            (a.parts[at].clone(), a.mixed[at], leasts)
        }
    }
}
