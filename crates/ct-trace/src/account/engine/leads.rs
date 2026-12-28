//! How a key ends in a lead: the endpoint, origin or stop it is classified as, and the lead
//! that holds its traced funds.

use super::*;

/// Why the trace goes no further at a contract whose payment could not be read.
fn unread_swap_text(e: &str) -> String {
    format!("what this contract paid out in the same transaction could not be read: {e}")
}

impl AccountTracer<'_> {
    pub(super) fn push_flow(&mut self, flow: AccountFlow, index: u32, lookup: bool) {
        self.flows.push(flow);
        self.flow_spots.push((index, lookup));
    }

    pub(super) fn key_asset(&self, key: &Held) -> Asset {
        self.keys[key].asset.clone()
    }

    /// Ends a key: every traced inflow (forward) or traced outflow (backward) goes into one lead.
    pub(super) fn terminate(&mut self, key: &Held, how: Terminate) {
        let how = match (&self.keys[key].unread_swap, how) {
            (Some(e), Terminate::Endpoint { .. }) => {
                Terminate::Unexplored(StopReason::Error(unread_swap_text(e)))
            }
            (_, how) => how,
        };
        let asset = self.key_asset(key);
        self.set_small_rest(key, 0);
        let st = &self.keys[key];
        let items: Vec<Colour> = match self.config.direction {
            Direction::Forward => st.colours.clone(),
            Direction::Backward => st.targets.values().cloned().collect(),
        };
        let mixed_in = items.iter().find_map(|c| c.mixed_at.clone());
        // Earlier replays (or swaps traced back) may already have sent part of these funds
        // on, and part may still be held: only the rest ends here.
        let sent: (u128, u128) = st.emitted.values().fold((0u128, 0u128), |acc, v| {
            (acc.0.saturating_add(v.0), acc.1.saturating_add(v.1))
        });
        let rest = st
            .rest_lead
            .map(|i| (self.leads[i].amount, self.leads[i].seed_equivalent))
            .unwrap_or_default();
        let amount = items
            .iter()
            .map(|c| c.amount)
            .fold(0u128, u128::saturating_add)
            .saturating_sub(sent.0.saturating_add(rest.0));
        let equiv = items
            .iter()
            .map(|c| c.equiv)
            .fold(0u128, u128::saturating_add)
            .saturating_sub(sent.1.saturating_add(rest.1));
        // Sure funds that arrived, less everything that may have left or is still held.
        let certain = items
            .iter()
            .map(|c| c.certain)
            .fold(0u128, u128::saturating_add)
            .saturating_sub(sent.0.saturating_add(rest.0))
            .min(amount);
        // Sent on or held beyond what reached it: the key's part of `over_allocated`.
        let surplus = sent
            .1
            .saturating_add(rest.1)
            .saturating_sub(sat_sum(items.iter().map(|c| c.equiv)));
        let terminal = st.terminal.clone();
        // The lead's time: the earliest of every traced amount that reached the key (the
        // route's own time may be later).
        let first_time = items.iter().filter_map(|c| c.time).min();
        self.set_over(key, surplus);
        if let Some(term) = terminal {
            // More funds reached a key that already ended: its lead takes them. Its route
            // stays; its time is again the earliest, which funds reaching it now can move back.
            let lead = &mut self.leads[term.lead];
            lead.amount = amount;
            lead.seed_equivalent = equiv;
            lead.certain = certain;
            lead.first_time = first_time;
            self.note_mixing(term.lead, mixed_in);
            self.unread_after_all(key, term.lead);
            return;
        }
        // Funds parked here at the hop limit end here too (they are at this address).
        if let Some((i, _, _)) = self.keys[key].parked_lead {
            self.leads[i].amount = 0;
            self.leads[i].seed_equivalent = 0;
            self.keys[key].parked_lead = None;
        }
        let main = items
            .iter()
            .min_by_key(|c| c.hop)
            .cloned()
            .expect("a key has traced funds before it ends");
        let (kind, title, category, claim) = match how {
            Terminate::Unexplored(stop) => {
                let title = match &stop {
                    StopReason::HopLimit => "Not followed: hop limit reached".to_string(),
                    StopReason::Budget => "Not followed: budget used up".to_string(),
                    StopReason::Error(e) => format!("Not followed: data error ({e})"),
                    StopReason::Stopped => "Not followed: trace stopped by you".to_string(),
                    StopReason::Unlisted(e) => format!("Not followed: {e}"),
                    StopReason::AtStart => crate::btc::AT_START_TITLE.to_string(),
                };
                (
                    LeadKind::Unexplored { stop },
                    title,
                    None,
                    amount_claim(&mixed_in, self.config.rule),
                )
            }
            Terminate::Endpoint {
                title,
                category,
                claim,
            } => (LeadKind::Endpoint, title, Some(category), claim),
            Terminate::Origin { title, claim } => (LeadKind::Mined, title, None, claim),
            Terminate::Burned { title } => (LeadKind::Burned, title, None, Claim::Fact),
            // Only reached with a lead in place (handled above).
            Terminate::Absorb => return,
        };
        let confidence = claim.confidence();
        self.leads.push(AccountLead {
            kind,
            title,
            category,
            address: Some(key.0.clone()),
            via: main.from.clone(),
            tx_hash: Some(main.tx_hash.clone()),
            asset,
            amount,
            seed_equivalent: equiv,
            certain,
            first_time,
            hops: main.hop,
            confidence,
            claim,
            path: main.path.clone(),
            mixed_in,
            bridge_exits: Vec::new(),
        });
        let lead = self.leads.len() - 1;
        let st = &mut self.keys[key];
        st.decided = true;
        st.terminal = Some(Terminal { lead });
    }

    /// A contract that ended as one that paid nothing back, and then a payment into it could not
    /// be read: its lead is not followed either.
    fn unread_after_all(&mut self, key: &Held, lead: usize) {
        let Some(e) = self.keys[key].unread_swap.as_deref().map(unread_swap_text) else {
            return;
        };
        if self.leads[lead].kind != LeadKind::Endpoint {
            return;
        }
        let l = &mut self.leads[lead];
        l.title = format!("Not followed: data error ({e})");
        l.kind = LeadKind::Unexplored {
            stop: StopReason::Error(e),
        };
        l.category = None;
        l.claim = amount_claim(&l.mixed_in, self.config.rule);
        l.confidence = l.claim.confidence();
    }

    /// A lead that takes more funds after it was made: once any of them were mixed with other
    /// funds, its amount is an allocation (and a lead whose claim was only about the amount,
    /// funds at rest or not followed, becomes an inference about it).
    pub(super) fn note_mixing(&mut self, lead: usize, mixed_in: Option<String>) {
        let rule = self.config.rule;
        let l = &mut self.leads[lead];
        let Some(m) = mixed_in else { return };
        if l.mixed_in.is_some() {
            return;
        }
        l.mixed_in = Some(m.clone());
        if l.claim == Claim::Fact
            && matches!(l.kind, LeadKind::AtRest | LeadKind::Unexplored { .. })
        {
            l.claim = match l.kind {
                LeadKind::AtRest => rest_claim(&Some(m), rule),
                _ => amount_claim(&Some(m), rule),
            };
            l.confidence = l.claim.confidence();
        }
    }

    /// Endpoint, origin or stop decided from labels and the address's summary (no history).
    pub(super) async fn classify(&mut self, key: &Held, exempt: bool) -> Option<Terminate> {
        let address = key.0.clone();
        // Before labels: some packs name the zero address, which would hide every mint/burn.
        if is_mint(&address) {
            let symbol = self.key_asset(key).symbol;
            return Some(match self.config.direction {
                // On OP Stack chains ether "from the zero address" is a deposit's mint: ether
                // the portal took on Ethereum (ADR-0026).
                Direction::Backward if key.1.is_none() && self.provider.chain().is_op_stack() => {
                    Terminate::Origin {
                        title: format!(
                            "Brought from Ethereum: {symbol} credited by a deposit through the {} portal",
                            self.provider.chain().display_name()
                        ),
                        claim: Claim::Fact,
                    }
                }
                Direction::Backward => Terminate::Origin {
                    title: format!("Newly issued {symbol}"),
                    claim: Claim::Fact,
                },
                Direction::Forward => Terminate::Burned {
                    title: format!("Destroyed: {symbol} sent to the zero address (burned)"),
                },
            });
        }
        let label = self.labels.lookup(&address);
        let mut followed = false;
        // The start address is followed whatever its label (the investigator chose it), unless
        // it holds contract code: then, as anywhere else, its label is the endpoint (a bridge's
        // deposit records are read for it), not "sent to a contract".
        let mut start_label = None;
        if let Some(l) = label.clone() {
            if self.stops_at(&l) {
                let end = Terminate::Endpoint {
                    title: label_title(&l),
                    category: l.category,
                    claim: l.claim.clone(),
                };
                if !exempt {
                    self.saw_label(l);
                    return Some(end);
                }
                start_label = Some(end);
            }
            followed = self.followed_through(&l);
            self.saw_label(l);
        }
        match self.summary(&address).await {
            Err(e) => {
                return Some(Terminate::Unexplored(StopReason::Error(format!(
                    "could not check {address}: {e}"
                ))));
            }
            Ok(Some(s)) => {
                // A smart-contract wallet (Safe) holds its owners' funds like a plain address:
                // followed, not an endpoint.
                if s.is_contract && !contract_wallet(&s) {
                    return Some(match start_label {
                        Some(end) => end,
                        None => self.contract_end(&s).await,
                    });
                }
                if !exempt
                    && !followed
                    && let Some(end) = self.end_by_same_key(&address).await
                {
                    let busy = service_from_account(&s).is_some();
                    return Some(if busy {
                        end
                    } else {
                        self.or_deposit(key, end).await
                    });
                }
                if !exempt
                    && !followed
                    && let Some(hint) = service_from_account(&s)
                    && hint.confidence >= self.config.stop_confidence
                {
                    return Some(Terminate::Endpoint {
                        title: "Likely service (busy wallet)".into(),
                        category: EntityCategory::UnknownService,
                        claim: Claim::Inference {
                            heuristic: "service.busy_wallet".into(),
                            confidence: hint.confidence,
                            evidence: hint.evidence,
                        },
                    });
                }
            }
            Ok(None) if !exempt && !followed => return self.end_by_same_key(&address).await,
            Ok(None) => {}
        }
        None
    }

    /// An address without a sure label of its own, ended at the service whose label another
    /// address of its key carries (ADR-0133).
    async fn end_by_same_key(&mut self, address: &Address) -> Option<Terminate> {
        let l = self.label_of(address).await.filter(|l| self.stops_at(l))?;
        if !by_same_key(&l) {
            return None;
        }
        // Not among the labels seen: the address carries none, and the end says it all.
        Some(Terminate::Endpoint {
            title: format!("Likely {}", label_title(&l)),
            category: l.category,
            claim: l.claim,
        })
    }

    /// How a key followed whatever its activity ends when its history is longer than the limit.
    pub(super) fn past_the_limit(&self, key: &Held) -> Terminate {
        Terminate::Unexplored(StopReason::Error(format!(
            "the address has more than {} movements of {}{HISTORY_LIMIT_END}",
            self.config.max_history,
            self.key_asset(key).symbol
        )))
    }

    /// Loads the key's history once; ends the key if it cannot be loaded or is too long. A
    /// history past the limit is a likely service's (busy wallet), except at an `exempt`
    /// address (the start, or a wallet labelled as a perpetrator's or a person's): there it is
    /// reported as not followed, never as a service.
    pub(super) async fn ensure_history(&mut self, key: &Held, exempt: bool) -> bool {
        if self.keys[key].history.is_some() {
            return true;
        }
        if self.stats.histories >= self.config.max_addresses {
            self.stats.budget_exhausted = true;
            self.terminate(key, Terminate::Unexplored(StopReason::Budget));
            return false;
        }
        let in_part = exempt && self.config.direction == Direction::Forward;
        match self.read_history(key, in_part).await {
            Ok(h) => {
                let state = &mut self.keys[key];
                state.cut = h.cut;
                state.history = Some(h.events);
                state.unlisted = h.unlisted;
                state.unaddressed = h.unaddressed;
                true
            }
            Err(Some(e)) => {
                self.terminate(key, Terminate::Unexplored(StopReason::Error(e)));
                false
            }
            Err(None) if exempt => {
                let end = self.past_the_limit(key);
                self.terminate(key, end);
                false
            }
            Err(None) => {
                let symbol = self.key_asset(key).symbol;
                self.terminate(
                    key,
                    Terminate::Endpoint {
                        title: "Likely service (busy wallet)".into(),
                        category: EntityCategory::UnknownService,
                        claim: Claim::Inference {
                            heuristic: "service.busy_wallet".into(),
                            confidence: Confidence::Medium,
                            evidence: vec![format!(
                                "the address has more than {} movements of {symbol} (busy wallet)",
                                self.config.max_history
                            )],
                        },
                    },
                );
                false
            }
        }
    }
}
