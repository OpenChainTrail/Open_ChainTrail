//! The backward trace: a key's traced outflows traced to the inflows that funded them, through
//! swaps and unlisted ether (TRACING.md §5).

use super::*;
use crate::account::swap_split::{Part, equal_note, split_swap};

impl AccountTracer<'_> {
    /// One key going back: it ends here, or its traced outflows are traced to the inflows
    /// that funded them.
    pub(super) async fn backward(&mut self, key: &Held) {
        if self.backward_ends_here(key).await {
            return;
        }
        self.replay_backward(key);
    }

    /// Whether the key ends here going back (a swap's other side traced first): at its end,
    /// at the hop limit, or where its history cannot be read or replayed.
    pub(super) async fn backward_ends_here(&mut self, key: &Held) -> bool {
        if self.keys[key].swap {
            self.backward_swap(key).await;
        }
        if self.keys[key].terminal.is_some() {
            self.terminate(key, Terminate::Absorb);
            return true;
        }
        if !self.keys[key].decided {
            self.keys[key].decided = true;
            if let Some(end) = self.classify(key, false).await {
                // A contract that paid the traced funds in a swap: traced back through what
                // the recipient gave for them in the same transaction. What it paid otherwise
                // ends there. The same contracts as forward (a busy plain wallet ends as its
                // endpoint without the test); the test is repeated at every later step, for
                // payments that reach it then.
                if matches!(end, Terminate::Endpoint { .. })
                    && self.swap_contract(&key.0).await.is_some()
                {
                    self.keys[key].swap = true;
                    self.backward_swap(key).await;
                }
                self.terminate(key, end);
                return true;
            }
        }
        let max_hops = self.config.max_hops;
        if self.keys[key].targets.values().all(|c| c.hop >= max_hops) {
            self.terminate(key, Terminate::Unexplored(StopReason::HopLimit));
            return true;
        }
        let named = self.labelled_followed(key);
        if !self.ensure_history(key, named).await {
            return true;
        }
        if let Some(why) = self.unaddressed_stop(key) {
            self.terminate(key, Terminate::Unexplored(StopReason::Unlisted(why)));
            return true;
        }
        // Backward every inflow counts: unlisted ether is placed by the balance where it
        // arrived, or the trace stops here.
        if let Some(why) = self.place_unlisted(key).await {
            self.terminate(key, Terminate::Unexplored(StopReason::Unlisted(why)));
            return true;
        }
        false
    }

    /// The key's history replayed with every inflow its own colour, and each traced outflow
    /// (target) not traced back yet split over the inflows that funded it.
    pub(super) fn replay_backward(&mut self, key: &Held) {
        let asset = self.key_asset(key);
        let history = self.keys[key].history.clone().unwrap_or_default();
        let mut others = self.keys[key].other_unlisted.clone();
        others.sort_by_key(|u| u.to_block);
        let mut r = BackwardReplay::new(history, others, self.config.rule);
        let max_hops = self.config.max_hops;
        let st = &mut self.keys[key];
        let (spots, targets): (Vec<Spot>, Vec<Colour>) = st
            .targets
            .iter()
            .filter(|(_, c)| c.hop < max_hops)
            .map(|(spot, c)| (spot.clone(), c.clone()))
            .unzip();
        let mut found: Vec<Option<usize>> =
            spots.iter().map(|s| st.outflows.get(s).copied()).collect();
        match_events(&r.history, false, &targets, &mut found);
        for (spot, i) in spots.into_iter().zip(&found) {
            if let Some(i) = i {
                st.outflows.insert(spot, *i);
            }
        }
        for (target, found) in targets.iter().zip(found) {
            self.trace_target_back(key, &asset, &mut r, target, found);
        }
    }

    /// One traced outflow: the part not traced back yet, credited to the inflows that funded
    /// it (and to credits the history does not show). `found` is the history event it is.
    pub(super) fn trace_target_back(
        &mut self,
        key: &Held,
        asset: &Asset,
        r: &mut BackwardReplay,
        target: &Colour,
        found: Option<usize>,
    ) {
        // A traced outflow carries at most its transfer (its seed equivalent is traced back
        // in full).
        let cap = |a: u128| found.map_or(a, |ei| a.min(r.history[ei].amount));
        let spot = (target.pos, target.tx_hash.clone(), target.from.clone());
        let (done_a, done_e) = self.keys[key]
            .emitted
            .get(&spot)
            .copied()
            .unwrap_or_default();
        let (da, de) = (
            cap(target.amount).saturating_sub(cap(done_a)),
            target.equiv.saturating_sub(done_e),
        );
        if da == 0 && de == 0 {
            return;
        }
        let done_c = self.keys[key]
            .emitted_certain
            .get(&spot)
            .copied()
            .unwrap_or_default();
        let dc = cap(target.certain).saturating_sub(done_c).min(da);
        let st = &mut self.keys[key];
        st.emitted
            .insert(spot.clone(), (target.amount, target.equiv));
        st.emitted_certain.insert(spot, done_c + dc);
        let Some(ei) = found else {
            self.unexplained(
                key,
                asset,
                target,
                da,
                de,
                "the transfer is not in the sender's history",
            );
            return;
        };
        let (parts, rule_mixed, leasts) = r.funding(ei, target);
        let funded = sat_sum(parts.iter().map(|(_, a)| *a));
        let out_amount = r.history[ei].amount;
        // Part of the outflow came from credits the history does not show.
        let mut weights: Vec<u128> = parts.iter().map(|(_, a)| *a).collect();
        weights.push(out_amount.saturating_sub(funded));
        // Amounts are parts of the outflow (none more than its source put in); seed
        // equivalents are shared in the same proportions.
        let amounts = split(da, &weights);
        let equivs = apportion(de, &weights);
        let mixed = rule_mixed || parts.len() > 1;
        for (j, (c, _)) in parts.iter().enumerate() {
            if amounts[j] == 0 && equivs[j] == 0 {
                continue;
            }
            // Of the sure part of the outflow, at least what the source must have paid into
            // it beyond the rest of the outflow came from this source.
            let certain = dc
                .saturating_add(leasts[j])
                .saturating_sub(out_amount)
                .min(amounts[j]);
            // Several sources, a credit, or more from this source than every rule puts there:
            // the part is the rule's allocation, not a fact (TRACING.md §5).
            let mixed_at = target
                .mixed_at
                .clone()
                .or_else(|| (mixed || certain < amounts[j]).then(|| r.history[ei].tx_hash.clone()));
            let part = (amounts[j], equivs[j], certain);
            self.credit_source(key, asset, r, target, *c, part, mixed_at);
        }
        let k = parts.len();
        if amounts[k] > 0 || equivs[k] > 0 {
            self.stats.shortfalls += 1;
            self.unexplained(
                key,
                asset,
                target,
                amounts[k],
                equivs[k],
                "credited without a transfer the history shows (rewards, withdrawals or other credits)",
            );
        }
    }

    /// The part of a traced outflow that came from source colour `c`: a small branch, an
    /// unlisted source, or a flow from the inflow's sender, who becomes a target.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn credit_source(
        &mut self,
        key: &Held,
        asset: &Asset,
        r: &BackwardReplay,
        target: &Colour,
        c: usize,
        (amount, equiv, certain): (u128, u128, u128),
        mixed_at: Option<String>,
    ) {
        if let Some(u) = c.checked_sub(r.inflows.len()) {
            // Below the threshold: counted, not listed (it has no transfer to list).
            if equiv < self.min_amount {
                self.stats.below_threshold = self.stats.below_threshold.saturating_add(equiv);
                return;
            }
            let lead = UnlistedLead {
                piece: &r.others[u],
                amount,
                equiv,
                certain,
                mixed_at,
            };
            self.unlisted_source(key, asset, target, lead);
            return;
        }
        let e = &r.history[r.inflows[c]];
        let HKind::In(from) = &e.kind else { return };
        let hop = target.hop + 1;
        let mut path = target.path.clone();
        if path.last() != Some(&e.tx_hash) {
            path.push(e.tx_hash.clone());
        }
        if equiv < self.min_amount {
            self.stats.below_threshold = self.stats.below_threshold.saturating_add(equiv);
            self.small.push(AccountSmallBranch {
                tx_hash: e.tx_hash.clone(),
                from: from.clone(),
                to: key.0.clone(),
                asset: asset.clone(),
                amount,
                seed_equivalent: equiv,
                hop,
                mixed_in: mixed_at.clone(),
            });
            return;
        }
        self.push_flow(
            AccountFlow {
                tx_hash: e.tx_hash.clone(),
                hop,
                time: Some(e.time),
                from: from.clone(),
                to: key.0.clone(),
                asset: asset.clone(),
                amount,
                transfer_amount: e.amount,
                seed_equivalent: equiv,
                certain,
                role: AccountFlowRole::Source,
                note: None,
                mixed_in: mixed_at.clone(),
                swap: None,
            },
            e.pos.index,
            false,
        );
        self.add_target(
            (from.clone(), key.1.clone()),
            asset,
            Colour {
                pos: e.pos,
                tx_hash: e.tx_hash.clone(),
                from: Some(key.0.clone()),
                time: Some(e.time),
                amount,
                equiv,
                certain,
                hop,
                path,
                mixed_at,
                transfer: e.amount,
                lookup: false,
                start: false,
            },
        );
    }

    /// The address's facts if it is a contract that may swap, in both directions: a contract
    /// that is not a contract wallet, and not at a labelled endpoint other than a DEX or DeFi
    /// protocol (a bridge, mixer or exchange contract ends the trace even if something came
    /// back). Both directions need the address's facts (none with address checks off).
    pub(super) async fn swap_contract(&mut self, a: &Address) -> Option<AccountSummary> {
        let ends_here = self.labels.lookup(a).is_some_and(|l| {
            self.stops_at(&l) && !matches!(l.category, EntityCategory::Dex | EntityCategory::Defi)
        });
        if ends_here {
            return None;
        }
        match self.summary(a).await {
            Ok(Some(s)) if s.is_contract && !contract_wallet(&s) => Some(s),
            _ => None,
        }
    }

    /// Counts a swap once, however many replays pass through it.
    pub(super) fn count_swap(&mut self, tx_hash: &str, address: &Address, contract: &Address) {
        if self
            .swapped
            .insert((tx_hash.to_string(), address.clone(), contract.clone()))
        {
            self.stats.swaps += 1;
        }
    }

    /// Backward through a swap: the contract paid the recipient, who gave another asset to
    /// a contract in the same transaction. Returns whether any traced payment was a swap
    /// (those are marked as traced back; the others are left to end at the key).
    pub(super) async fn backward_swap(&mut self, key: &Held) -> bool {
        let asset = self.key_asset(key);
        let targets: Vec<Colour> = self.keys[key].targets.values().cloned().collect();
        let mut handled = false;
        let payments: Vec<_> = targets
            .iter()
            .map(|t| (key.0.clone(), t.tx_hash.clone()))
            .collect();
        self.expect_payments(&payments);
        for target in targets {
            let spot = (target.pos, target.tx_hash.clone(), target.from.clone());
            let (done_a, done_e) = self.keys[key]
                .emitted
                .get(&spot)
                .copied()
                .unwrap_or_default();
            if target.amount <= done_a && target.equiv <= done_e {
                continue;
            }
            let Some(recipient) = target.from.clone() else {
                continue;
            };
            let tx = match self.tx(&target.tx_hash).await {
                Ok(tx) => tx,
                Err(e) => {
                    self.keys[key].unread_swap = Some(e.to_string());
                    continue;
                }
            };
            let gave: Vec<_> = tx
                .transfers
                .iter()
                .filter(|t| {
                    t.from == recipient && t.asset.contract != asset.contract && t.amount.raw > 0
                })
                .cloned()
                .collect();
            if gave.is_empty() {
                continue;
            }
            handled = true;
            self.count_swap(&target.tx_hash, &recipient, &key.0);
            self.keys[key]
                .emitted
                .insert(spot, (target.amount, target.equiv));
            let target = Colour {
                amount: target.amount.saturating_sub(done_a),
                equiv: target.equiv.saturating_sub(done_e),
                ..target
            };
            let received: u128 = tx
                .transfers
                .iter()
                .filter(|t| t.to == recipient && t.asset.contract == asset.contract)
                // Saturating: spam-token amounts near 2^128 stop at u128::MAX, which only
                // lowers the amount traced back through what was given (never above it).
                .fold(0u128, |acc, t| acc.saturating_add(t.amount.raw))
                .max(target.amount);
            let one = !tx.transfers.iter().any(|t| {
                t.to == recipient && t.asset.contract != asset.contract && t.amount.raw > 0
            });
            // What was given back of the same asset was not got by the swap.
            let kept = received.saturating_sub(sat_sum(
                tx.transfers
                    .iter()
                    .filter(|t| t.from == recipient && t.asset.contract == asset.contract)
                    .map(|t| t.amount.raw),
            ));
            let shares = split_swap(target.equiv, &gave, one.then_some((&asset, kept)));
            for (g, part) in gave.iter().zip(shares) {
                let Some(Part {
                    equiv: share,
                    equal,
                }) = part
                else {
                    continue;
                };
                let amount = given_share(g.amount.raw, target.amount, received);
                let mixed_at = target.mixed_at.clone().or_else(|| Some(tx.hash.clone()));
                self.push_flow(
                    AccountFlow {
                        tx_hash: tx.hash.clone(),
                        hop: target.hop,
                        time: Some(g.time),
                        from: g.from.clone(),
                        to: g.to.clone(),
                        asset: g.asset.clone(),
                        amount,
                        transfer_amount: g.amount.raw,
                        seed_equivalent: share,
                        certain: 0,
                        role: AccountFlowRole::Swap,
                        note: Some(format!(
                            "{} came out of a swap: traced back through the {} given for it{}",
                            asset.symbol,
                            g.asset.symbol,
                            equal_note(equal)
                        )),
                        mixed_in: mixed_at.clone(),
                        swap: Some(SwapVia {
                            contract: g.to.clone(),
                            name: self.labels.lookup(&g.to).map(|l| label_title(&l)).or_else(
                                || {
                                    self.summaries
                                        .get(&g.to)
                                        .and_then(|s| s.as_ref().ok())
                                        .and_then(|s| s.contract_name.clone())
                                },
                            ),
                            equal,
                        }),
                    },
                    g.position().index,
                    true,
                );
                self.add_target(
                    (recipient.clone(), g.asset.contract.clone()),
                    &g.asset,
                    Colour {
                        pos: g.position(),
                        tx_hash: g.tx_hash.clone(),
                        from: Some(g.to.clone()),
                        time: Some(g.time),
                        amount,
                        equiv: share,
                        certain: 0,
                        hop: target.hop,
                        path: target.path.clone(),
                        mixed_at,
                        transfer: g.amount.raw,
                        lookup: true,
                        start: false,
                    },
                );
            }
        }
        handled
    }

    /// Backward: traced funds whose origin is not a transfer.
    pub(super) fn unexplained(
        &mut self,
        key: &Held,
        asset: &Asset,
        target: &Colour,
        amount: u128,
        equiv: u128,
        why: &str,
    ) {
        self.leads.push(AccountLead {
            kind: LeadKind::Mined,
            title: "Credited without a transfer".into(),
            category: None,
            address: Some(key.0.clone()),
            via: target.from.clone(),
            tx_hash: Some(target.tx_hash.clone()),
            asset: asset.clone(),
            amount,
            seed_equivalent: equiv,
            certain: 0,
            first_time: target.time,
            hops: target.hop,
            confidence: Confidence::Medium,
            claim: Claim::Inference {
                heuristic: "account.unexplained_credit".into(),
                confidence: Confidence::Medium,
                evidence: vec![why.to_string()],
            },
            path: target.path.clone(),
            mixed_in: target.mixed_at.clone(),
            bridge_exits: Vec::new(),
        });
    }

    /// Backward: the part of a traced payment that came from unlisted ether placed by the
    /// balance (ADR-0026). Who paid it is not listed, so it is not followed: a lead at the
    /// address, one per piece of unlisted ether (several payments can draw on one piece).
    pub(super) fn unlisted_source(
        &mut self,
        key: &Held,
        asset: &Asset,
        target: &Colour,
        l: UnlistedLead,
    ) {
        let why = self.unlisted_text(key, l.piece) + ", so who paid it is unknown";
        let title = format!("Not followed: {why}");
        // A source one hop back, as a source flow's (rule 29): the traced outflow's hop + 1,
        // its path (no transaction to add: who paid it is not listed).
        let hops = target.hop.saturating_add(1);
        if let Some(prev) = self.leads.iter_mut().find(|p| {
            p.address.as_ref() == Some(&key.0)
                && p.asset.contract == asset.contract
                && p.title == title
        }) {
            prev.amount = prev.amount.saturating_add(l.amount);
            prev.seed_equivalent = prev.seed_equivalent.saturating_add(l.equiv);
            prev.certain = prev.certain.saturating_add(l.certain);
            // The route of the part with the fewest hops (of equal ones the first).
            if hops < prev.hops {
                prev.hops = hops;
                prev.via = target.from.clone();
                prev.tx_hash = Some(target.tx_hash.clone());
                prev.path = target.path.clone();
            }
            prev.first_time = match (prev.first_time, target.time) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            if prev.mixed_in.is_none() && l.mixed_at.is_some() {
                prev.mixed_in = l.mixed_at;
                prev.claim = amount_claim(&prev.mixed_in, self.config.rule);
                prev.confidence = prev.claim.confidence();
            }
            return;
        }
        let claim = amount_claim(&l.mixed_at, self.config.rule);
        self.leads.push(AccountLead {
            kind: LeadKind::Unexplored {
                stop: StopReason::Unlisted(why),
            },
            title,
            category: None,
            address: Some(key.0.clone()),
            via: target.from.clone(),
            tx_hash: Some(target.tx_hash.clone()),
            asset: asset.clone(),
            amount: l.amount,
            seed_equivalent: l.equiv,
            certain: l.certain,
            first_time: target.time,
            hops,
            confidence: claim.confidence(),
            claim,
            path: target.path.clone(),
            mixed_in: l.mixed_at,
            bridge_exits: Vec::new(),
        });
    }
}
