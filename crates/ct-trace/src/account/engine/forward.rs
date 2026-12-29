//! The forward trace: a key's history replayed with its traced inflows coloured, the traced
//! part of each outflow sent on (TRACING.md §4.5).

use super::*;
use crate::account::swap_split::{Part, equal_note, split_swap};

impl AccountTracer<'_> {
    pub(super) async fn forward(&mut self, key: &Held) {
        if self.keys[key].terminal.is_some() {
            self.terminate(key, Terminate::Absorb);
            return;
        }
        let exempt = self.starts.contains(&key.0);
        if !self.keys[key].decided {
            self.keys[key].decided = true;
            if let Some(end) = self.classify(key, exempt).await {
                self.terminate(key, end);
                return;
            }
        }
        // Funds at the hop limit are not followed (they are reported at the end unless a
        // shorter route reached the same inflow).
        let max_hops = self.config.max_hops;
        if self.keys[key].colours.iter().all(|c| c.hop >= max_hops) {
            self.park(key);
            return;
        }
        let named = exempt || self.labelled_followed(key);
        if !self.ensure_history(key, named).await {
            return;
        }
        // Rule 4c: a history read in part is replayed only where that part holds all that
        // matters: every traced inflow, and the traced funds leaving again.
        if self.keys[key].cut.is_some() && !self.left_in_part(key) {
            let end = self.past_the_limit(key);
            self.terminate(key, end);
            return;
        }
        if !exempt
            && self.keys[key].cut.is_none()
            && let Some(history) = self.keys[key].history.clone()
            && let Some(end) = self.deposit_check(key, &history).await
        {
            self.terminate(key, end);
            return;
        }
        if let Some(why) = self.unaddressed_stop(key) {
            self.terminate(key, Terminate::Unexplored(StopReason::Unlisted(why)));
            return;
        }
        if let Some(why) = self.place_unlisted(key).await {
            self.terminate(key, Terminate::Unexplored(StopReason::Unlisted(why)));
            return;
        }
        self.replay_forward(key).await;
        self.park(key);
    }

    /// Whether the part read of a history past the limit shows all the traced funds leaving
    /// (rule 4c): every traced inflow below the hop limit arrived within it, and what the rule
    /// leaves there where it ends is less than the smallest branch followed. Movements after it
    /// cannot change where the funds went before, and all of them together carry less than a
    /// branch the trace would leave out anyway.
    fn left_in_part(&self, key: &Held) -> bool {
        let Some(cut) = self.keys[key].cut else {
            return true;
        };
        let max_hops = self.config.max_hops;
        let colours: Vec<Colour> = self.keys[key]
            .colours
            .iter()
            .filter(|c| c.hop < max_hops)
            .cloned()
            .collect();
        if colours.iter().any(|c| c.pos.block_height >= cut) {
            return false;
        }
        let history = self.keys[key].history.as_deref().unwrap_or_default();
        let events: Vec<Event> = self
            .forward_timeline(key, history, &colours)
            .iter()
            .map(|(_, e, _)| *e)
            .collect();
        let alloc = allocate(&events, colours.len(), self.config.rule);
        let equivs = Equivalents::new(&colours, &alloc);
        let rest = sat_sum((0..colours.len()).map(|ci| equivs.of(ci, usize::MAX)));
        rest == 0 && alloc.end.iter().all(|(_, a)| *a == 0) || rest < self.min_amount
    }

    /// What is still at a key whose history was read in part, counted as a branch below the
    /// minimum: it is one, whichever later payments took it.
    pub(super) fn set_small_rest(&mut self, key: &Held, rest: u128) {
        let old = std::mem::replace(&mut self.keys[key].small_rest, rest);
        self.stats.below_threshold = self
            .stats
            .below_threshold
            .saturating_sub(old)
            .saturating_add(rest);
    }

    /// Reports traced inflows at the hop limit as "not followed".
    pub(super) fn park(&mut self, key: &Held) {
        let max_hops = self.config.max_hops;
        let parked: Vec<Colour> = self.keys[key]
            .colours
            .iter()
            .filter(|c| c.hop >= max_hops)
            .cloned()
            .collect();
        let amount = sat_sum(parked.iter().map(|c| c.amount));
        let equiv = sat_sum(parked.iter().map(|c| c.equiv));
        let certain = sat_sum(parked.iter().map(|c| c.certain));
        match self.keys[key].parked_lead {
            // Always what is parked now: an inflow first reached by a long route and later
            // by a shorter one is followed, and leaves this lead. So does its route: the lead
            // never names a transfer whose funds were followed.
            Some((i, _, _)) => {
                let lead = &mut self.leads[i];
                lead.amount = amount;
                lead.seed_equivalent = equiv;
                lead.certain = certain;
                if let Some(main) = parked.iter().min_by_key(|c| c.hop) {
                    lead.via = main.from.clone();
                    lead.tx_hash = Some(main.tx_hash.clone());
                    lead.first_time = main.time;
                    lead.hops = main.hop;
                    lead.path = main.path.clone();
                }
                self.keys[key].parked_lead = Some((i, amount, equiv));
                self.note_mixing(i, parked.iter().find_map(|c| c.mixed_at.clone()));
            }
            None if parked.is_empty() => {}
            None => {
                let main = parked
                    .iter()
                    .min_by_key(|c| c.hop)
                    .expect("non-empty")
                    .clone();
                let mixed_in = parked.iter().find_map(|c| c.mixed_at.clone());
                self.leads.push(AccountLead {
                    kind: LeadKind::Unexplored {
                        stop: StopReason::HopLimit,
                    },
                    title: "Not followed: hop limit reached".into(),
                    category: None,
                    address: Some(key.0.clone()),
                    via: main.from.clone(),
                    tx_hash: Some(main.tx_hash.clone()),
                    asset: self.key_asset(key),
                    amount,
                    seed_equivalent: equiv,
                    certain,
                    first_time: main.time,
                    hops: main.hop,
                    confidence: amount_claim(&mixed_in, self.config.rule).confidence(),
                    claim: amount_claim(&mixed_in, self.config.rule),
                    path: main.path,
                    mixed_in,
                    bridge_exits: Vec::new(),
                });
                let i = self.leads.len() - 1;
                self.keys[key].parked_lead = Some((i, amount, equiv));
            }
        }
    }

    /// Replay the key's history with its traced inflows coloured: each outflow's traced part
    /// is sent on, what is still held becomes its funds at rest.
    pub(super) async fn replay_forward(&mut self, key: &Held) {
        let asset = self.key_asset(key);
        let history = self.keys[key].history.clone().unwrap_or_default();
        let max_hops = self.config.max_hops;
        let colours: Vec<Colour> = self.keys[key]
            .colours
            .iter()
            .filter(|c| c.hop < max_hops)
            .cloned()
            .collect();
        let timeline = self.forward_timeline(key, &history, &colours);
        let events: Vec<Event> = timeline.iter().map(|(_, e, _)| *e).collect();
        let alloc = allocate(&events, colours.len(), self.config.rule);
        // What each outflow (and the end) carries of sure traced funds, whatever the rule.
        let bounds = sure_bounds(&events, &colours);
        if alloc.shortfall > 0 {
            self.stats.shortfalls += 1;
        }
        let equivs = Equivalents::new(&colours, &alloc);
        let carried = self
            .emit_outflows(
                key, &asset, &history, &colours, &timeline, &alloc, &bounds, &equivs,
            )
            .await;
        // Sent on beyond what the outflows now carry: a correction that cannot be taken back.
        let over = sat_sum(self.keys[key].emitted.iter().map(|(spot, (_, sent_e))| {
            sent_e.saturating_sub(carried.get(spot).copied().unwrap_or(0))
        }));
        self.set_over(key, over);
        // What is still held.
        let rest_amount = sat_sum(alloc.end.iter().map(|(_, a)| *a));
        let rest_equiv = sat_sum((0..colours.len()).map(|ci| equivs.of(ci, usize::MAX)));
        if self.keys[key].cut.is_some() {
            self.set_small_rest(key, rest_equiv);
            return;
        }
        let rest_certain = bounds.last().copied().unwrap_or(0).min(rest_amount);
        self.set_rest(
            key,
            &asset,
            (rest_amount, rest_equiv, rest_certain),
            &colours,
            &alloc,
        );
    }

    /// The replayed timeline: history events, traced inflows coloured, in chain order. An
    /// inflow the history does not show (it should) is added where it happened.
    pub(super) fn forward_timeline(
        &self,
        key: &Held,
        history: &[HEvent],
        colours: &[Colour],
    ) -> Vec<TimelineEntry> {
        let mut timeline: Vec<TimelineEntry> = Vec::new();
        // The transaction of each inflow entry (empty for outflows: they name their event).
        let mut inflow_tx: Vec<String> = Vec::new();
        let mut placed = vec![false; colours.len()];
        let event_of = inflow_events(history, colours);
        for (hi, e) in history.iter().enumerate() {
            match &e.kind {
                HKind::In(_) => {
                    let mut left = e.amount;
                    for (ci, c) in colours.iter().enumerate() {
                        if !placed[ci] && event_of[ci] == Some(hi) {
                            // No more than the transfer carries (traced funds can come back
                            // through the seed transfer on Tron, where a block's inflows come
                            // first). The inflow's whole equivalent is still shared over its
                            // parts, so nothing is over-allocated.
                            let a = c.amount.min(left);
                            left -= a;
                            placed[ci] = true;
                            timeline.push((
                                e.pos,
                                Event::In {
                                    amount: a,
                                    colour: Some(ci),
                                },
                                None,
                            ));
                            inflow_tx.push(e.tx_hash.clone());
                        }
                    }
                    if left > 0 {
                        timeline.push((
                            e.pos,
                            Event::In {
                                amount: left,
                                colour: None,
                            },
                            None,
                        ));
                        inflow_tx.push(e.tx_hash.clone());
                    }
                }
                HKind::Out(_) | HKind::Fee => {
                    timeline.push((e.pos, Event::Out { amount: e.amount }, Some(hi)));
                    inflow_tx.push(String::new());
                }
            }
        }
        // Unlisted ether placed by balance that is none of the traced inflows: untraced,
        // after everything in the last block it arrived by (nothing it could be confused
        // with is in its blocks).
        for u in self.keys[key].other_unlisted.clone() {
            timeline.push((
                ChainPosition {
                    block_height: u.to_block,
                    tx_index: u32::MAX,
                    index: u32::MAX,
                },
                Event::In {
                    amount: u.amount,
                    colour: None,
                },
                None,
            ));
            inflow_tx.push(String::new());
        }
        // A key whose source lists unlisted ether: a traced inflow missing from the history
        // is a whole transfer that arrived unlisted (placing counted all of it, rule 27), so
        // the rest of it, beyond the traced part, is other funds where it arrived.
        let unlisted_key = !self.keys[key].unlisted.is_empty();
        for (ci, c) in colours.iter().enumerate() {
            if !placed[ci] {
                timeline.push((
                    c.pos,
                    Event::In {
                        amount: c.amount,
                        colour: Some(ci),
                    },
                    None,
                ));
                inflow_tx.push(c.tx_hash.clone());
                let rest = c.transfer.saturating_sub(c.amount);
                if unlisted_key && rest > 0 && !in_history(history, c) {
                    timeline.push((
                        c.pos,
                        Event::In {
                            amount: rest,
                            colour: None,
                        },
                        None,
                    ));
                    inflow_tx.push(c.tx_hash.clone());
                }
            }
        }
        let tron = self.provider.chain() == ct_core::Chain::Tron;
        in_route_order(tron, history, colours, timeline, &inflow_tx)
    }

    /// Follows each outflow's traced part not sent on yet (a fee's is counted as fees).
    /// Returns the seed equivalent each outflow carries in this replay.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn emit_outflows(
        &mut self,
        key: &Held,
        asset: &Asset,
        history: &[HEvent],
        colours: &[Colour],
        timeline: &[TimelineEntry],
        alloc: &crate::account::allocate::Allocation,
        bounds: &[u128],
        equivs: &Equivalents,
    ) -> HashMap<Spot, u128> {
        // The seed equivalent each outflow carries in this replay (none: 0).
        let mut carried: HashMap<Spot, u128> = HashMap::new();
        // The payments large enough to follow, for reading ahead only.
        let mut coming: Vec<(usize, (Address, String))> = Vec::new();
        for (i, (_, _, hist)) in timeline.iter().enumerate() {
            let equiv = sat_sum(alloc.parts[i].iter().map(|(c, _)| equivs.of(*c, i)));
            if let Some(e) = hist.map(|hi| &history[hi])
                && let HKind::Out(to) = &e.kind
                && equiv >= self.min_amount
            {
                coming.push((i, (to.clone(), e.tx_hash.clone())));
            }
        }
        let mut coming = coming.into_iter().peekable();
        for (i, (pos, _, hist)) in timeline.iter().enumerate() {
            let Some(hi) = hist else { continue };
            if alloc.parts[i].is_empty() {
                continue;
            }
            let amount = sat_sum(alloc.parts[i].iter().map(|(_, a)| *a));
            let equiv = sat_sum(alloc.parts[i].iter().map(|(c, _)| equivs.of(*c, i)));
            let side = match &history[*hi].kind {
                HKind::Out(to) => Some(to.clone()),
                _ => None,
            };
            let spot = (*pos, history[*hi].tx_hash.clone(), side);
            let (sent_a, sent_e) = self.keys[key]
                .emitted
                .get(&spot)
                .copied()
                .unwrap_or_default();
            carried.insert(spot.clone(), equiv);
            let (da, de) = (amount.saturating_sub(sent_a), equiv.saturating_sub(sent_e));
            if da == 0 && de == 0 {
                continue;
            }
            let sure = bounds[i].min(amount);
            let sent_c = self.keys[key]
                .emitted_certain
                .get(&spot)
                .copied()
                .unwrap_or_default();
            let dc = sure.saturating_sub(sent_c).min(da);
            let st = &mut self.keys[key];
            st.emitted
                .insert(spot.clone(), (sent_a.max(amount), sent_e.max(equiv)));
            st.emitted_certain.insert(spot, sent_c + dc);
            let main_ci = alloc.parts[i]
                .iter()
                .max_by_key(|(_, a)| *a)
                .map(|(c, _)| *c)
                .expect("non-empty");
            let main = colours[main_ci].clone();
            let event = history[*hi].clone();
            let mixed_at = colours
                .iter()
                .enumerate()
                .filter(|(ci, _)| alloc.parts[i].iter().any(|(k, _)| k == ci))
                .find_map(|(_, c)| c.mixed_at.clone())
                // Mixed under the rule, or more of it traced than every rule carries: either
                // way the amount is the rule's allocation, not a fact (TRACING.md §5).
                .or_else(|| (alloc.mixed[i] || sure < amount).then(|| event.tx_hash.clone()));
            match &event.kind {
                HKind::Fee => self.stats.fees = self.stats.fees.saturating_add(de),
                HKind::Out(to) => {
                    while coming.next_if(|(at, _)| *at < i).is_some() {}
                    let payments: Vec<_> = coming.clone().map(|(_, p)| p).take(64).collect();
                    self.expect_payments(&payments);
                    self.emit_out(key, asset, &event, to, (da, de, dc), &main, mixed_at)
                        .await
                }
                HKind::In(_) => {}
            }
        }
        carried
    }

    /// The key's part of `over_allocated` is now `over`.
    pub(super) fn set_over(&mut self, key: &Held, over: u128) {
        let old = std::mem::replace(&mut self.keys[key].over, over);
        self.stats.over_allocated = self
            .stats
            .over_allocated
            .saturating_sub(old)
            .saturating_add(over);
    }

    pub(super) fn set_rest(
        &mut self,
        key: &Held,
        asset: &Asset,
        (amount, equiv, certain): (u128, u128, u128),
        colours: &[Colour],
        alloc: &crate::account::allocate::Allocation,
    ) {
        let held: Vec<&Colour> = colours
            .iter()
            .enumerate()
            .filter(|(ci, _)| alloc.end.iter().any(|(k, _)| k == ci))
            .map(|(_, c)| c)
            .collect();
        let main = held
            .iter()
            .min_by_key(|c| c.hop)
            .map(|c| (*c).clone())
            .or_else(|| colours.first().cloned())
            .expect("traced funds");
        // Still held, but the address also held other funds since they arrived (or an
        // inflow was already an allocation): the amount is an allocation. `certain < amount`
        // is a guard only: a held inflow with less than its amount certain already carries a
        // mixing point, and sure funds held next to other funds make every rule mix (no case
        // is known where it decides).
        let mixed_in = held.iter().find_map(|c| c.mixed_at.clone()).or_else(|| {
            (alloc.end_mixed || alloc.mixed.iter().any(|m| *m) || certain < amount)
                .then(|| main.tx_hash.clone())
        });
        if let Some(i) = self.keys[key].rest_lead {
            self.leads[i].amount = amount;
            self.leads[i].seed_equivalent = equiv;
            self.leads[i].certain = certain;
            self.note_mixing(i, mixed_in);
            return;
        }
        if amount == 0 && equiv == 0 {
            return;
        }
        let claim = rest_claim(&mixed_in, self.config.rule);
        self.leads.push(AccountLead {
            kind: LeadKind::AtRest,
            title: match self.config.as_of_height {
                Some(h) => format!("Funds at rest (still held as of block {h})"),
                None => "Funds at rest (still held)".into(),
            },
            category: None,
            address: Some(key.0.clone()),
            via: main.from.clone(),
            tx_hash: Some(main.tx_hash.clone()),
            asset: asset.clone(),
            amount,
            seed_equivalent: equiv,
            certain,
            first_time: main.time,
            hops: main.hop,
            confidence: claim.confidence(),
            claim,
            path: main.path.clone(),
            mixed_in,
            bridge_exits: Vec::new(),
        });
        let i = self.leads.len() - 1;
        self.keys[key].rest_lead = Some(i);
    }

    /// Follows the traced part of one outgoing transfer: to its recipient, or through a swap.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn emit_out(
        &mut self,
        key: &Held,
        asset: &Asset,
        event: &HEvent,
        to: &Address,
        (amount, equiv, certain): (u128, u128, u128),
        main: &Colour,
        mixed_at: Option<String>,
    ) {
        let hop = main.hop + 1;
        let mut path = main.path.clone();
        if path.last() != Some(&event.tx_hash) {
            path.push(event.tx_hash.clone());
        }
        if equiv < self.min_amount {
            self.stats.below_threshold = self.stats.below_threshold.saturating_add(equiv);
            self.small.push(AccountSmallBranch {
                tx_hash: event.tx_hash.clone(),
                from: key.0.clone(),
                to: to.clone(),
                asset: asset.clone(),
                amount,
                seed_equivalent: equiv,
                hop,
                mixed_in: mixed_at.clone(),
            });
            return;
        }
        // A swap: sent to a contract that paid this address another asset in the same tx.
        let contract = self.swap_contract(to).await;
        let read = match &contract {
            Some(_) => Some(self.tx(&event.tx_hash).await),
            None => None,
        };
        let unread = read.as_ref().and_then(|r| r.as_ref().err());
        let unread_swap = unread.map(ToString::to_string);
        if let (Some(s), Some(Ok(tx))) = (contract, read) {
            let address = &key.0;
            let sent: u128 = tx
                .transfers
                .iter()
                .filter(|t| &t.from == address && t.asset.contract == asset.contract)
                // Saturating: spam-token amounts near 2^128 stop at u128::MAX, which only
                // lowers the share applied to what came back (never above it).
                .fold(0u128, |acc, t| acc.saturating_add(t.amount.raw))
                .max(event.amount);
            let received: Vec<_> = tx
                .transfers
                .iter()
                .filter(|t| {
                    &t.to == address && t.asset.contract != asset.contract && t.amount.raw > 0
                })
                .cloned()
                .collect();
            if !received.is_empty() {
                self.count_swap(&event.tx_hash, &key.0, to);
                let via = self
                    .labels
                    .lookup(to)
                    .map(|l| label_title(&l))
                    .or_else(|| s.contract_name.clone())
                    .unwrap_or_else(|| format!("contract {to}"));
                let mixed = mixed_at.or_else(|| Some(event.tx_hash.clone()));
                let swap_via = SwapVia {
                    contract: to.clone(),
                    name: self
                        .labels
                        .lookup(to)
                        .map(|l| label_title(&l))
                        .or_else(|| s.contract_name.clone()),
                    equal: None,
                };
                self.push_flow(
                    AccountFlow {
                        tx_hash: event.tx_hash.clone(),
                        hop,
                        time: Some(event.time),
                        from: address.clone(),
                        to: to.clone(),
                        asset: asset.clone(),
                        amount,
                        transfer_amount: event.amount,
                        seed_equivalent: equiv,
                        certain,
                        role: AccountFlowRole::Payment,
                        note: Some(format!("swapped via {via}")),
                        mixed_in: mixed.clone(),
                        swap: Some(swap_via.clone()),
                    },
                    event.pos.index,
                    false,
                );
                // What was given is known as one amount only where nothing else was given.
                let one = !tx.transfers.iter().any(|t| {
                    &t.from == address && t.asset.contract != asset.contract && t.amount.raw > 0
                });
                // What came back of the same asset was not swapped.
                let swapped = sent.saturating_sub(sat_sum(
                    tx.transfers
                        .iter()
                        .filter(|t| &t.to == address && t.asset.contract == asset.contract)
                        .map(|t| t.amount.raw),
                ));
                let shares = split_swap(equiv, &received, one.then_some((asset, swapped)));
                for (r, part) in received.iter().zip(shares) {
                    let Some(Part {
                        equiv: share,
                        equal,
                    }) = part
                    else {
                        continue;
                    };
                    let got = mul_div(r.amount.raw, amount, sent);
                    self.push_flow(
                        AccountFlow {
                        tx_hash: event.tx_hash.clone(),
                        hop,
                        time: Some(event.time),
                        from: r.from.clone(),
                        to: address.clone(),
                        asset: r.asset.clone(),
                        amount: got,
                        transfer_amount: r.amount.raw,
                        seed_equivalent: share,
                        // What came back is an allocation (ADR-0012).
                        certain: 0,
                        role: AccountFlowRole::Swap,
                        note: Some(format!(
                            "{} {} swapped for {} via {via}: the traced share of what was sent, applied to what came back{}",
                            asset.symbol, "funds", r.asset.symbol, equal_note(equal)
                        )),
                        mixed_in: mixed.clone(),
                        swap: Some(SwapVia { equal, ..swap_via.clone() }),
                    },
                        r.position().index, true,
                    );
                    self.add_colour(
                        (address.clone(), r.asset.contract.clone()),
                        &r.asset,
                        Colour {
                            pos: r.position(),
                            tx_hash: r.tx_hash.clone(),
                            from: Some(r.from.clone()),
                            time: Some(r.time),
                            amount: got,
                            equiv: share,
                            certain: 0,
                            hop,
                            path: path.clone(),
                            mixed_at: mixed.clone(),
                            transfer: r.amount.raw,
                            lookup: true,
                            start: false,
                        },
                    );
                }
                return;
            }
        }
        self.push_flow(
            AccountFlow {
                tx_hash: event.tx_hash.clone(),
                hop,
                time: Some(event.time),
                from: key.0.clone(),
                to: to.clone(),
                asset: asset.clone(),
                amount,
                transfer_amount: event.amount,
                seed_equivalent: equiv,
                certain,
                role: AccountFlowRole::Payment,
                note: None,
                mixed_in: mixed_at.clone(),
                swap: None,
            },
            event.pos.index,
            false,
        );
        if unread_swap.is_some() {
            self.state(&(to.clone(), key.1.clone()), asset).unread_swap = unread_swap;
        }
        self.add_colour(
            (to.clone(), key.1.clone()),
            asset,
            Colour {
                pos: event.pos,
                tx_hash: event.tx_hash.clone(),
                from: Some(key.0.clone()),
                time: Some(event.time),
                amount,
                equiv,
                certain,
                hop,
                path,
                mixed_at,
                transfer: event.amount,
                lookup: false,
                start: false,
            },
        );
    }
}
