//! The end of a trace: the bridge records of leads at bridges (ADR-0025) and the leads put in
//! order.

use super::*;

impl AccountTracer<'_> {
    /// Forward: for each lead at a labelled bridge, the deposit the bridge recorded for each
    /// transfer into it that carried traced funds (ADR-0025). Reads each deposit transaction
    /// once (usually already read).
    pub(super) async fn bridge_exits(&mut self) {
        for i in 0..self.leads.len() {
            let lead = &self.leads[i];
            let Some(bridge) = lead.address.clone() else {
                continue;
            };
            if lead.kind != LeadKind::Endpoint || lead.category != Some(EntityCategory::Bridge) {
                continue;
            }
            let asset = lead.asset.clone();
            // A trace that starts with transfers into the bridge: those first.
            let mut into: Vec<IntoBridge> =
                if self.starts.contains(&bridge) && self.seed_into.0 == asset.contract {
                    self.seed_into
                        .1
                        .iter()
                        .filter(|(to, _)| *to == bridge)
                        .map(|(_, into)| into.clone())
                        .collect()
                } else {
                    Vec::new()
                };
            for (f, &(index, lookup)) in self.flows.iter().zip(&self.flow_spots) {
                if f.to != bridge || f.asset.contract != asset.contract || f.amount == 0 {
                    continue;
                }
                // The same transfer (TRACING.md §4.5, "same transfer"): its transaction, sender
                // and index, or, numbered by another source, its transfer amount. Two
                // transfers are never one exit.
                match into.iter_mut().find(|(h, from, i, l, total, _)| {
                    *h == f.tx_hash
                        && *from == f.from
                        && if *l == lookup {
                            *i == index
                        } else {
                            *total == f.transfer_amount
                        }
                }) {
                    Some(e) => e.5 = e.5.saturating_add(f.amount),
                    None => into.push((
                        f.tx_hash.clone(),
                        f.from.clone(),
                        index,
                        lookup,
                        f.transfer_amount,
                        f.amount,
                    )),
                }
            }
            let mut exits = Vec::new();
            for (tx_hash, from, _, _, transfer_amount, amount) in into {
                let outcome = match self.tx(&tx_hash).await {
                    Ok(tx) => bridge::match_deposit(
                        &tx,
                        &from,
                        &bridge,
                        &asset,
                        transfer_amount,
                        self.labels,
                        self.config.stop_confidence,
                    ),
                    Err(e) => BridgeOutcome::NotRecorded {
                        reason: format!("could not read the transaction: {e}"),
                    },
                };
                exits.push(BridgeExit {
                    tx_hash,
                    from,
                    bridge: bridge.clone(),
                    asset: asset.clone(),
                    amount,
                    transfer_amount,
                    outcome,
                    arrival: None,
                });
            }
            self.leads[i].bridge_exits = exits;
        }
    }

    /// The keys followed through the part read of a history past the limit (rule 4c).
    pub(super) fn histories_in_part(&self) -> Vec<ReadInPart> {
        self.keys
            .held()
            .iter()
            .map(|key| &self.keys[key])
            .filter(|st| st.cut.is_some() && st.terminal.is_none())
            .filter_map(|st| {
                let events = st.history.as_deref()?;
                Some(ReadInPart {
                    address: st.key.0.clone(),
                    asset: st.asset.clone(),
                    movements: events.len() as u32,
                    last_time: events.last()?.time,
                    left: st.small_rest,
                })
            })
            .collect()
    }

    pub(super) fn finish(&mut self) {
        let max_hops = self.config.max_hops;
        if self.config.direction == Direction::Backward {
            // Targets at the hop limit on keys that were otherwise followed.
            let keys: Vec<Held> = self.keys.held();
            for key in keys {
                let st = &self.keys[&key];
                if st.terminal.is_some() {
                    continue;
                }
                let parked: Vec<Colour> = st
                    .targets
                    .values()
                    .filter(|c| c.hop >= max_hops)
                    .cloned()
                    .collect();
                if parked.is_empty() {
                    continue;
                }
                let asset = self.key_asset(&key);
                let amount = sat_sum(parked.iter().map(|c| c.amount));
                let equiv = sat_sum(parked.iter().map(|c| c.equiv));
                let certain = sat_sum(parked.iter().map(|c| c.certain));
                let main = parked
                    .iter()
                    .min_by_key(|c| c.hop)
                    .expect("non-empty")
                    .clone();
                let mixed_in = parked.iter().find_map(|c| c.mixed_at.clone());
                let claim = amount_claim(&mixed_in, self.config.rule);
                self.leads.push(AccountLead {
                    kind: LeadKind::Unexplored {
                        stop: StopReason::HopLimit,
                    },
                    title: "Not followed: hop limit reached".into(),
                    category: None,
                    address: Some(key.0.clone()),
                    via: main.from.clone(),
                    tx_hash: Some(main.tx_hash.clone()),
                    asset,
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
            }
        }
        self.leads.retain(|l| l.amount > 0 || l.seed_equivalent > 0);
        for l in &mut self.leads {
            l.certain = l.certain.min(l.amount);
            // Mixed only with a little of other funds (dust): the whole amount is traced
            // funds whatever the rule, so it is an on-chain fact after all. Identifications
            // keep their own claim.
            if l.amount > 0
                && l.certain == l.amount
                && matches!(l.kind, LeadKind::AtRest | LeadKind::Unexplored { .. })
                && matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic.starts_with("allocation."))
            {
                l.claim = Claim::Fact;
                l.confidence = Confidence::Certain;
            }
        }
        self.leads.sort_by(|a, b| {
            b.seed_equivalent
                .cmp(&a.seed_equivalent)
                .then(a.hops.cmp(&b.hops))
        });
    }
}
