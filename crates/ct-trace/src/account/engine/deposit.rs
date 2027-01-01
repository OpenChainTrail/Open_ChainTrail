//! The deposit-address check (TRACING.md §4.5 rule 15, ADR-0053): everything an address
//! received forwarded to one busy or labelled wallet, or to a few wallets of one service. And
//! the contracts a service makes for the same use, known by their code (rule 14a, ADR-0127).

use super::*;

/// A history as the sweep test reads it. A fee stands first in its transaction (`rank`); here it
/// comes after the transaction's last movement, so that what a payment left is told before it.
fn moves_of(history: &[HEvent]) -> Vec<Move<'_>> {
    let mut moves = Vec::with_capacity(history.len());
    let mut fee: Option<(&str, u128)> = None;
    for e in history {
        if let Some((_, amount)) = fee.take_if(|(tx, _)| *tx != e.tx_hash) {
            moves.push(Move::Fee { amount });
        }
        let amount = e.amount;
        match &e.kind {
            HKind::In(from) => moves.push(Move::In { from, amount }),
            HKind::Out(to) => moves.push(Move::Out { to, amount }),
            HKind::Fee => fee = Some((&e.tx_hash, amount)),
        }
    }
    moves.extend(fee.map(|(_, amount)| Move::Fee { amount }));
    moves
}

impl AccountTracer<'_> {
    /// The deposit-address pattern (TRACING.md §4.5 rule 15): everything forwarded to one busy
    /// or labelled wallet, or, with labels, to a few wallets of one labelled service.
    pub(super) async fn deposit_check(
        &mut self,
        key: &Key,
        history: &[HEvent],
    ) -> Option<Terminate> {
        // Step 1: the payments' recipients, in order of first payment.
        let mut recipients: Vec<Address> = Vec::new();
        for e in history {
            if let HKind::Out(to) = &e.kind
                && !recipients.contains(to)
            {
                recipients.push(to.clone());
            }
        }
        let moves = moves_of(history);
        match recipients.as_slice() {
            [] => None,
            [dest] => self.deposit_one(key, &moves, dest.clone()).await,
            _ => self.deposit_several(key, history, &moves, recipients).await,
        }
    }

    /// Whether rule 15's reserve test applies: ether on Ethereum, the one coin it was measured
    /// on (ADR-0173).
    fn keeps_reserves(&self, key: &Key) -> bool {
        key.1.is_none() && self.provider.chain() == ct_core::Chain::Ethereum
    }

    /// Rule 15 with one collecting wallet.
    pub(super) async fn deposit_one(
        &mut self,
        key: &Key,
        moves: &[Move<'_>],
        dest: Address,
    ) -> Option<Terminate> {
        let label = self.label_of(&dest).await;
        // Only custodial services collect deposits: a wallet that always pays the same DEX
        // pool, bridge or protocol is swapping or bridging (decoded when replayed), not a
        // deposit address of it.
        if label
            .as_ref()
            .is_some_and(|l| self.stops_at(l) && !collects_deposits(l.category))
        {
            return None;
        }
        let labelled = label.as_ref().is_some_and(|l| self.stops_at(l));
        let busy = if labelled {
            true
        } else {
            self.service_wallet(&dest).await
        };
        let reserve = labelled && self.keeps_reserves(key);
        let mut p = deposit_pattern(moves, reserve, |d| *d == dest && busy)?;
        // Gas funding: a token deposit address gets its first native coin (to pay the sweep's
        // fee) from the service; from the collecting wallet itself, the link is strong.
        if key.1.is_some()
            && let Some(funder) = self.first_native_funder(&key.0).await
        {
            if funder == dest {
                p.evidence.push(format!(
                    "its first {} (for fees) came from {dest} too",
                    self.native_symbol()
                ));
                p.confidence = Confidence::High;
            } else {
                // ADR-0053: without a label at the collector, the fee payer's is looked up. It
                // is a hint, never the name: a customer's own withdrawal from that service pays
                // a fresh wallet's first fee the same way.
                let funder_label = if labelled {
                    None
                } else {
                    self.labels.lookup(&funder).filter(|l| self.stops_at(l))
                };
                p.evidence
                    .push(self.funder_evidence(&funder, funder_label.as_ref()));
                if let Some(l) = funder_label.filter(|l| collects_deposits(l.category)) {
                    p.evidence.push(fee_payer_hint(&l));
                }
            }
        }
        let mut evidence = p.evidence.clone();
        let (title, category, confidence) = match label.filter(|_| labelled) {
            Some(l) => {
                evidence.push(label_evidence(&l));
                let t = format!("Likely {}: deposit address", company_title(&l));
                let c = l.category;
                let conf = p.confidence.min(l.claim.confidence());
                self.saw_label(l);
                (t, c, conf)
            }
            None => (
                "Likely service: deposit address".to_string(),
                EntityCategory::UnknownService,
                p.confidence,
            ),
        };
        Some(Terminate::Endpoint {
            title,
            category,
            claim: Claim::Inference {
                heuristic: "account.deposit_address".into(),
                confidence,
                evidence,
            },
        })
    }

    /// The end of an address named by its key, `named` (ADR-0133), as a deposit address where its
    /// own history shows that it is one: that says more than the name alone. A deposit check
    /// that finds a name says it itself; one that finds none takes this name.
    pub(super) async fn or_deposit(&mut self, key: &Held, named: Terminate) -> Terminate {
        let max_hops = self.config.max_hops;
        if self.config.direction != Direction::Forward
            || self.keys[key].colours.iter().all(|c| c.hop >= max_hops)
            || self.stats.histories >= self.config.max_addresses
        {
            return named;
        }
        let Ok(h) = self.history(key).await else {
            return named;
        };
        let found = self.deposit_check(key, &h.events).await;
        match (named, found) {
            (
                Terminate::Endpoint {
                    title,
                    category,
                    claim:
                        Claim::Inference {
                            heuristic,
                            confidence,
                            mut evidence,
                        },
                },
                Some(Terminate::Endpoint {
                    category: EntityCategory::UnknownService,
                    claim: Claim::Inference { evidence: more, .. },
                    ..
                }),
            ) => {
                evidence.extend(more);
                Terminate::Endpoint {
                    title: format!("{title}: deposit address"),
                    category,
                    claim: Claim::Inference {
                        heuristic,
                        confidence,
                        evidence,
                    },
                }
            }
            (_, Some(end)) => end,
            (named, None) => named,
        }
    }

    /// Rule 15 step 1b (ADR-0053): payments to two or more wallets. A deposit address when
    /// they are wallets of one labelled service: every labelled one names the same entity,
    /// and at most one has no label, which must be a busy service wallet paid wholly before
    /// or wholly after the labelled ones (the service moved wallets), with the address's
    /// first native coin (for fees) paid by that service.
    pub(super) async fn deposit_several(
        &mut self,
        key: &Key,
        history: &[HEvent],
        moves: &[Move<'_>],
        recipients: Vec<Address>,
    ) -> Option<Terminate> {
        let mut labelled: Vec<Label> = Vec::new();
        let mut unlabelled: Vec<Address> = Vec::new();
        for r in &recipients {
            match self.label_of(r).await.filter(|l| self.stops_at(l)) {
                Some(l) if !collects_deposits(l.category) => return None,
                Some(l) => labelled.push(l),
                None => unlabelled.push(r.clone()),
            }
        }
        let entity = labelled.first()?.entity.trim().to_string();
        if entity.is_empty()
            || labelled.iter().any(|l| l.entity.trim() != entity)
            || unlabelled.len() > DEPOSIT_MAX_UNLABELLED_COLLECTORS
        {
            return None;
        }
        let collectors: Vec<&Address> = recipients.iter().collect();
        let reserve = unlabelled.is_empty() && self.keeps_reserves(key);
        let found = sweep_test(moves, &collectors, reserve)?;
        let (sweeps, outside) = (found.sweeps, found.outside);
        if sweeps == 0 || outside == 0 {
            return None;
        }
        let native = self.native_symbol();
        // Gas funding (step 5), read before the unlabelled wallet's facts: without the
        // service paying the fee, that wallet is not tied to it.
        let funder = if key.1.is_some() {
            self.first_native_funder(&key.0).await
        } else {
            None
        };
        let funder_label = funder
            .as_ref()
            .and_then(|f| self.labels.lookup(f))
            .filter(|l| self.stops_at(l));
        let from_collector = funder
            .as_ref()
            .is_some_and(|f| labelled.iter().any(|l| &l.address == f));
        let funder_same = from_collector
            || funder_label
                .as_ref()
                .is_some_and(|l| collects_deposits(l.category) && l.entity.trim() == entity);
        let mut moved: Option<(Address, bool)> = None;
        if let Some(u) = unlabelled.first() {
            let pos = |to_u: bool| {
                history.iter().filter_map(move |e| match &e.kind {
                    HKind::Out(to) if (to == u) == to_u => Some(&e.pos),
                    _ => None,
                })
            };
            let (u_first, u_last) = (pos(true).min()?, pos(true).max()?);
            let (l_first, l_last) = (pos(false).min()?, pos(false).max()?);
            let after = u_first > l_last;
            if !(after || u_last < l_first) || !funder_same || !self.service_wallet(u).await {
                return None;
            }
            moved = Some((u.clone(), after));
        }
        let high = sweeps >= DEPOSIT_HIGH_SWEEPS && outside >= DEPOSIT_HIGH_SENDERS;
        let mut confidence = if high && found.reserves.is_empty() {
            Confidence::High
        } else {
            Confidence::Medium
        };
        let list = recipients
            .iter()
            .map(|r| r.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let mut evidence = vec![
            format!(
                "every payment from this address ({sweeps}) forwarded its whole balance to one of {} wallets: {list}",
                recipients.len()
            ),
            format!("it received from {outside} other address(es)"),
        ];
        evidence.extend(found.reserve_evidence());
        match &funder {
            Some(f) if from_collector => {
                evidence.push(format!("its first {native} (for fees) came from {f} too"));
                confidence = Confidence::High;
            }
            Some(f) => evidence.push(self.funder_evidence(f, funder_label.as_ref())),
            None => {}
        }
        for l in &labelled {
            evidence.push(format!("{}: {}", l.address, label_evidence(l)));
            confidence = confidence.min(l.claim.confidence());
        }
        if let Some((u, after)) = &moved {
            evidence.push(format!(
                "{u} has no label: a busy service wallet, paid only {} every payment to {entity}'s labelled wallets, by an address whose fees {entity} paid; likely {entity}'s {} collecting wallet",
                if *after { "after" } else { "before" },
                if *after { "newer" } else { "earlier" }
            ));
            confidence = confidence.min(Confidence::Medium);
        }
        let first = labelled.first().expect("one labelled").clone();
        let title = format!("Likely {}: deposit address", company_title(&first));
        let category = first.category;
        for l in labelled {
            self.saw_label(l);
        }
        Some(Terminate::Endpoint {
            title,
            category,
            claim: Claim::Inference {
                heuristic: "account.deposit_address".into(),
                confidence,
                evidence,
            },
        })
    }

    /// How a trace ends at a contract (what it is paid is pooled), rule 14a (ADR-0127): where
    /// its code is one a service makes its customers' deposit addresses with, the end is that
    /// deposit address, named by the label of the wallet such contracts pay. The contract need
    /// not have paid anyone yet, and its history is not read.
    pub(super) async fn contract_end(&mut self, s: &AccountSummary) -> Terminate {
        let Some(code) = deposit_code(self.labels, self.provider.chain(), s) else {
            return contract_endpoint(s, Vec::new());
        };
        let sure = code.confidence >= self.config.stop_confidence;
        let possibly = code.possibly(self.config.stop_confidence);
        let mut evidence = code.evidence;
        let (title, category) = match code.label {
            Some(l) if sure => {
                let end = (
                    format!("Likely {}: deposit address", company_title(&l)),
                    l.category,
                );
                self.saw_label(l);
                end
            }
            None if sure && self.service_wallet(&code.family.pays).await => {
                evidence.push(format!("{} is a busy wallet", code.family.pays));
                (
                    "Likely service: deposit address".to_string(),
                    EntityCategory::UnknownService,
                )
            }
            _ => {
                evidence.extend(possibly);
                return contract_endpoint(s, evidence);
            }
        };
        evidence.extend(contract_name_evidence(s));
        Terminate::Endpoint {
            title,
            category,
            claim: Claim::Inference {
                heuristic: "account.deposit_code".into(),
                confidence: code.confidence,
                evidence,
            },
        }
    }

    /// Rule 15 step 2: a service wallet by its facts (no contract code, busy).
    pub(super) async fn service_wallet(&mut self, a: &Address) -> bool {
        match self.summary(a).await {
            Ok(Some(s)) => !s.is_contract && service_from_account(&s).is_some(),
            _ => false,
        }
    }

    /// "its first TRX (for fees) came from F", with F's stopping label when it has one.
    pub(super) fn funder_evidence(&self, funder: &Address, label: Option<&Label>) -> String {
        let native = self.native_symbol();
        match label {
            Some(l) => format!(
                "its first {native} (for fees) came from {funder}, labelled {}",
                label_title(l)
            ),
            None => format!("its first {native} (for fees) came from {funder}"),
        }
    }

    pub(super) fn native_symbol(&self) -> &'static str {
        self.provider.chain().native_symbol()
    }

    /// Who first sent the address native coin (one page of its native history).
    pub(super) async fn first_native_funder(&mut self, address: &Address) -> Option<Address> {
        self.stats.requests += 1;
        self.tell(Some(Reading::History {
            address: address.as_str().to_string(),
            asset: self.native_symbol().to_string(),
            page: 1,
            movements: 0,
            most: self.config.max_history,
        }));
        let page = self.provider.history(address, None, None).await.ok()?;
        let as_of = self.config.as_of_height;
        page.transfers
            .into_iter()
            .filter(|t| as_of.is_none_or(|h| t.block_height <= h))
            .filter(|t| &t.to == address && &t.from != address && t.amount.raw > 0)
            .min_by_key(|t| t.position())
            .map(|t| t.from)
    }
}
