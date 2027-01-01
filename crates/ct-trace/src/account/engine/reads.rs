//! What the account engine reads and looks up: transactions, address facts, histories (with
//! the ether a history does not list placed by balance, ADR-0026) and labels.

use super::*;

impl AccountTracer<'_> {
    pub(super) fn check_budget(&self) -> u32 {
        self.config
            .max_addresses
            .saturating_mul(ACCOUNT_CHECKS_PER_ADDRESS)
            .max(20)
    }

    /// The address's summary, cached. `Ok(None)` when checks are off or their budget is spent.
    pub(super) async fn summary(&mut self, a: &Address) -> Result<Option<AccountSummary>, String> {
        if let Some(r) = self.summaries.get(a) {
            return r.clone().map(Some);
        }
        if !self.config.check_addresses || self.stats.addresses_checked >= self.check_budget() {
            return Ok(None);
        }
        self.stats.addresses_checked += 1;
        self.tell(Some(Reading::Address {
            address: a.as_str().to_string(),
        }));
        let r = self.provider.account(a).await.map_err(|e| e.to_string());
        self.summaries.insert(a.clone(), r.clone());
        r.map(Some)
    }

    /// The label of `a`: its own, or the one another address of its key has on another chain
    /// where it has none or only a weak one of a service.
    pub(super) async fn label_of(&mut self, a: &Address) -> Option<Label> {
        let own = self.labels.lookup(a);
        if own
            .as_ref()
            .is_some_and(|l| l.claim.confidence() > Confidence::Low || !l.category.is_endpoint())
        {
            return own;
        }
        let by_key = self.same_key(a).await;
        match (own, by_key) {
            (Some(own), Some(k)) if k.claim.confidence() <= own.claim.confidence() => Some(own),
            (own, by_key) => by_key.or(own),
        }
    }

    /// The name `a` has by its key (ADR-0133), remembered. A request is made only where the
    /// same digits carry a service's label on another chain: for a transaction that shows that
    /// `a` is run by its own key. Without one, or where the request fails, there is no name.
    pub(super) async fn same_key(&mut self, a: &Address) -> Option<Label> {
        if let Some(l) = self.same_key.get(a) {
            return l.clone();
        }
        let named = match account_twin(self.labels, a) {
            None => None,
            Some(twin) => {
                self.stats.requests += 1;
                self.tell(Some(Reading::Address {
                    address: a.as_str().to_string(),
                }));
                let signed = self.provider.own_signature(a).await;
                signed.ok().flatten().map(|tx| twin.proved(&tx))
            }
        };
        self.same_key.insert(a.clone(), named.clone());
        named
    }

    pub(super) async fn tx(&mut self, hash: &str) -> Result<AccountTx, ProviderError> {
        if let Some(t) = self.txs.get(hash) {
            return Ok(t.clone());
        }
        self.stats.requests += 1;
        self.tell(Some(Reading::Transaction {
            hash: hash.to_string(),
        }));
        let t = self.provider.tx(hash).await?;
        self.txs.insert(hash.to_string(), t.clone());
        Ok(t)
    }

    /// Whether a source says, in one request, that this token history is longer than the trace
    /// reads (ADR-0118), so that it is not read only to be given up. Asked only where the
    /// address's own counts allow it, never of a trace as of a block (the counts are of now).
    /// Anything but a clear yes, a failed request included, means reading the history.
    ///
    /// `in_part`: a key whose first movements may be enough (rule 4c). They are not when the last
    /// traced payment arrived after more transfers than the trace reads: that is asked instead,
    /// unless the counts are so large that they would hardly be enough.
    async fn known_too_long(&mut self, key: &Key, in_part: bool) -> bool {
        let (address, Some(token)) = key else {
            return false;
        };
        let limit = self.config.max_history;
        let n = limit.saturating_add(SELF_TRANSFER_ROOM);
        let Some(Ok(s)) = self.summaries.get(address) else {
            return false;
        };
        let may_be = s.token_transfer_count > u64::from(n) || s.token_transfer_count_at_least;
        if !may_be || self.config.as_of_height.is_some() {
            return false;
        }
        let worth_reading = u64::from(limit).saturating_mul(IN_PART_LIMITS);
        let mut before = None;
        if in_part && !s.token_transfer_count_at_least && s.token_transfer_count <= worth_reading {
            let max_hops = self.config.max_hops;
            let colours = self.keys.get(key).map_or(&[][..], |s| &s.colours);
            let last = colours
                .iter()
                .filter(|c| c.hop < max_hops)
                .max_by_key(|c| c.pos.block_height);
            let Some((c, time)) = last.and_then(|c| Some((c, c.time?))) else {
                return false;
            };
            before = Some(Moment {
                block_height: c.pos.block_height,
                time,
            });
        }
        self.stats.requests += 1;
        self.tell(Some(Reading::Address {
            address: address.as_str().to_string(),
        }));
        let past = self
            .provider
            .transfers_past(address, token, n, before)
            .await;
        matches!(past, Ok(Some(p)) if p.listed >= n)
    }

    /// The address's full history of the asset, oldest first. `Err(None)`: longer than the
    /// limit; `Err(Some(e))`: a data error.
    pub(super) async fn history(&mut self, key: &Key) -> Result<History, Option<String>> {
        self.read_history(key, false).await
    }

    /// As [`Self::history`]; with `in_part`, a token history longer than the limit is given as
    /// far as it was read, up to and without the last block read (which may go on on the next
    /// page), with [`History::cut`] set (TRACING.md §4.5 rule 4c). Never one of the chain's own
    /// coin: what its source does not list is only known once it is read to its end.
    pub(super) async fn read_history(
        &mut self,
        key: &Key,
        in_part: bool,
    ) -> Result<History, Option<String>> {
        let (address, token) = key;
        let mut events = Vec::new();
        let mut unlisted = Vec::new();
        let mut unaddressed = Vec::new();
        let mut cursor: Option<String> = None;
        // Cursors already used: a source that hands one out twice would page forever.
        let mut seen = std::collections::HashSet::new();
        self.stats.histories += 1;
        let asset = match (self.keys.get(key).map(|s| &s.asset), token) {
            (Some(a), _) => a.symbol.clone(),
            (None, Some(t)) => t.as_str().to_string(),
            (None, None) => self.native_symbol().to_string(),
        };
        if self.known_too_long(key, in_part).await {
            return Err(None);
        }
        let mut page_no = 0u32;
        let mut cut = None;
        loop {
            self.stats.requests += 1;
            page_no += 1;
            self.tell(Some(Reading::History {
                address: address.as_str().to_string(),
                asset: asset.clone(),
                page: page_no,
                movements: events.len() as u32,
                most: self.config.max_history,
            }));
            let page = self
                .provider
                .history(address, token.as_ref(), cursor.as_deref())
                .await
                .map_err(|e| Some(e.to_string()))?;
            // As of a block: later movements had not happened. Pages run oldest first, so
            // once one reaches past it, no later page is needed.
            let as_of = self.config.as_of_height;
            let past = |h: u64| as_of.is_some_and(|a| h > a);
            let reached_end = page.transfers.iter().any(|t| past(t.block_height))
                || page.fees.iter().any(|f| past(f.block_height));
            // Unlisted ether wholly after the as-of block had not moved yet.
            unlisted.extend(page.unlisted.into_iter().filter(|u| !past(u.from_block)));
            unaddressed.extend(
                page.unaddressed
                    .into_iter()
                    .filter(|u| !past(u.block_height)),
            );
            for t in page.transfers {
                if past(t.block_height) {
                    continue;
                }
                if t.from == t.to {
                    continue; // a transfer to oneself moves nothing
                }
                let kind = if &t.to == address {
                    HKind::In(t.from.clone())
                } else if &t.from == address {
                    HKind::Out(t.to.clone())
                } else {
                    continue;
                };
                events.push(HEvent {
                    pos: t.position(),
                    tx_hash: t.tx_hash,
                    time: t.time,
                    kind,
                    amount: t.amount.raw,
                });
            }
            for f in page.fees {
                if f.amount > 0 && !past(f.block_height) {
                    events.push(HEvent {
                        pos: f.position(),
                        tx_hash: f.tx_hash,
                        time: f.time,
                        kind: HKind::Fee,
                        amount: f.amount,
                    });
                }
            }
            if events.len() as u32 > self.config.max_history {
                let last = events.iter().map(|e| e.pos.block_height).max();
                let Some(last) = last.filter(|_| in_part && token.is_some()) else {
                    return Err(None);
                };
                events.retain(|e| e.pos.block_height < last);
                cut = Some(last);
                break;
            }
            if reached_end {
                break;
            }
            match page.next {
                Some(n) if seen.insert(n.clone()) => cursor = Some(n),
                Some(n) => {
                    return Err(Some(format!(
                        "the data source repeated a page of the history ({n})"
                    )));
                }
                None => break,
            }
        }
        let tron = self.provider.chain() == ct_core::Chain::Tron;
        events.sort_by(|a, b| {
            chain_order(tron, &a.pos, rank(&a.kind), &a.tx_hash).cmp(&chain_order(
                tron,
                &b.pos,
                rank(&b.kind),
                &b.tx_hash,
            ))
        });
        Ok(History {
            events,
            unlisted,
            unaddressed,
            cut,
        })
    }

    /// Why the key's history cannot be replayed, if it cannot: the native coin moved between
    /// the address and something that is not an address (a Tron Bancor exchange's pool,
    /// ADR-0039), which no trace can follow; what the address held after it is unknown to
    /// the replay. Stated, never guessed: the trace stops here.
    pub(super) fn unaddressed_stop(&self, key: &Held) -> Option<String> {
        if key.1.is_some() {
            return None;
        }
        let state = &self.keys[key];
        let first = state.unaddressed.first()?;
        let symbol = self.key_asset(key).symbol;
        let amount = ct_core::Amount::new(first.amount, self.key_asset(key).decimals);
        let more = state.unaddressed.len() - 1;
        Some(format!(
            "{amount} {symbol} {} {} in transaction {} (block {}){}: its other side is not an address, so the trace cannot follow it or replay this address's {symbol} after it",
            if first.inflow {
                "reached this address from"
            } else {
                "left this address into"
            },
            first.via,
            first.tx_hash,
            first.block_height,
            match more {
                0 => String::new(),
                1 => ", and once more by such an exchange".to_string(),
                n => format!(", and {n} more times by such exchanges"),
            },
        ))
    }

    /// Whether the address is a contract, from its facts (`None`: unknown).
    /// Uses the checks' facts when they were read; else reads its own, kept apart
    /// (`placement_facts`), never used by an address check.
    pub(super) async fn is_contract(&mut self, a: &Address) -> Option<bool> {
        if let Some(r) = self
            .summaries
            .get(a)
            .or_else(|| self.placement_facts.get(a))
        {
            return r.as_ref().ok().map(|s| s.is_contract);
        }
        self.stats.requests += 1;
        self.tell(Some(Reading::Address {
            address: a.as_str().to_string(),
        }));
        let r = self.provider.account(a).await.map_err(|e| e.to_string());
        self.placement_facts.insert(a.clone(), r.clone());
        r.ok().map(|s| s.is_contract)
    }

    /// Place the key's unlisted ether by its balance (ADR-0026, `unlisted.rs`), so the
    /// replay can count it where it arrived: forward, what is none of the traced funds as
    /// untraced inflows; backward, each piece as a source of its own that cannot be followed
    /// (who paid it is not listed). Why the history cannot be replayed, if it cannot. Only
    /// for an address that is not a contract: its ether leaves only by its own (listed)
    /// transactions, so all its unlisted ether arrived; a contract's could also have left
    /// unlisted, and is not placed ([`Self::unlisted_stop`]).
    pub(super) async fn place_unlisted(&mut self, key: &Held) -> Option<String> {
        if self.keys[key].unlisted.is_empty() || key.1.is_some() {
            return None;
        }
        // Backward there are no traced inflows; each inflow is a source of its own, so where
        // unlisted ether arrived among them matters too unless the rule only looks at what
        // the address held at each payment (pro rata, poison).
        // Forward, the traced inflows the replay counts: those below the hop limit. A traced
        // inflow at the limit counts as other funds in the replay (rule 5), so its ether is
        // placed like any other untraced inflow.
        let backward = self.config.direction == Direction::Backward;
        let max_hops = self.config.max_hops;
        let colours: Vec<Colour> = if backward {
            Vec::new()
        } else {
            self.keys[key]
                .colours
                .iter()
                .filter(|c| c.hop < max_hops)
                .cloned()
                .collect()
        };
        let inflows_order = backward
            && !matches!(
                self.config.rule,
                AllocationRule::ProRata | AllocationRule::Poison
            );
        if self.is_contract(&key.0).await != Some(false) {
            return self.unlisted_stop(key, &colours);
        }
        let history = self.keys[key].history.clone().unwrap_or_default();
        let listed: Vec<unlisted::Listed> = history
            .iter()
            .map(|e| match e.kind {
                HKind::In(_) => unlisted::Listed {
                    block: e.pos.block_height,
                    net: signed(e.amount),
                    marker: inflows_order,
                },
                HKind::Out(_) | HKind::Fee => unlisted::Listed {
                    block: e.pos.block_height,
                    net: -signed(e.amount),
                    marker: true,
                },
            })
            .collect();
        let arrivals: Vec<unlisted::Arrival> = colours
            .iter()
            .map(|c| unlisted::Arrival {
                block: c.pos.block_height,
                // The transfer itself arrived unlisted, whatever share of it is traced.
                unlisted: if in_history(&history, c) {
                    0
                } else {
                    c.transfer
                },
            })
            .collect();
        self.tell(Some(Reading::Balances {
            address: key.0.as_str().to_string(),
        }));
        let state = &mut self.keys[key];
        let pieces = state.unlisted.clone();
        let mut balances = std::mem::take(&mut state.balances);
        let before = state.balance_reads;
        let mut reads = before;
        let placed = unlisted::Placer {
            provider: self.provider,
            address: &key.0,
            balances: &mut balances,
            reads: &mut reads,
        }
        .place(&pieces, &listed, &arrivals, self.config.as_of_height)
        .await;
        self.stats.requests += reads - before;
        let state = &mut self.keys[key];
        state.balances = balances;
        state.balance_reads = reads;
        match placed {
            Ok(p) => {
                if !p.other.is_empty() && self.placed.insert(key.0.clone()) {
                    self.stats.unlisted_placed += 1;
                }
                let state = &mut self.keys[key];
                state.unlisted = p.pieces;
                state.other_unlisted = p.other;
                None
            }
            Err((u, why)) => {
                let then = match why {
                    unlisted::Why::SameBlock => {
                        ", in a block where the address also moved ether or traced funds reached it: their order within the block is unknown".to_string()
                    }
                    unlisted::Why::Left => ", so when it moved is unknown".to_string(),
                    unlisted::Why::Unread(e, a, b) => format!(
                        ", and its balance could not be read to place it in {} ({e})",
                        blocks_text(a, b)
                    ),
                    unlisted::Why::TooMany(a, b) => format!(
                        ", and placing it in {} would take more than {} balance reads",
                        blocks_text(a, b),
                        unlisted::MAX_BALANCE_READS
                    ),
                };
                Some(self.unlisted_text(key, &u) + &then)
            }
        }
    }

    /// "x ETH more reached this address in blocks a to b than …" for unlisted ether `u`.
    pub(super) fn unlisted_text(&self, key: &Held, u: &UnlistedNative) -> String {
        let asset = self.key_asset(key);
        let blocks = blocks_text(u.from_block, u.to_block);
        format!(
            "{} {} {} this address in {blocks} than its listed transfers show (its balance says so); {} does not list ether moved by contracts",
            ct_core::Amount::new(u.amount, asset.decimals),
            asset.symbol,
            if u.inflow {
                "more reached"
            } else {
                "more left"
            },
            self.provider.name(),
        )
    }

    /// Why the key's history cannot be replayed (forward: `colours` are its traced inflows),
    /// if it cannot: ether moved that its source does not list (ADR-0026). A traced inflow the
    /// history lacks (a bridge arrival paid by a contract) accounts for unlisted ether arriving
    /// in its blocks when the amounts are equal; anything else stops the trace there, since
    /// what moved when is unknown.
    pub(super) fn unlisted_stop(&self, key: &Held, colours: &[Colour]) -> Option<String> {
        let state = &self.keys[key];
        let history = state.history.as_deref().unwrap_or_default();
        for u in &state.unlisted {
            let added = sat_sum(
                colours
                    .iter()
                    .filter(|c| (u.from_block..=u.to_block).contains(&c.pos.block_height))
                    .filter(|c| !in_history(history, c))
                    .map(|c| c.transfer),
            );
            if u.inflow && added == u.amount {
                continue;
            }
            return Some(self.unlisted_text(key, u) + ", so when it moved is unknown");
        }
        None
    }

    pub(super) fn stops_at(&self, label: &Label) -> bool {
        label.category.is_endpoint()
            && !sanctioned_individual(label)
            && label.claim.confidence() >= self.config.stop_confidence
    }

    /// A perpetrator's or a person's wallet: followed through, whatever its activity.
    pub(super) fn followed_through(&self, label: &Label) -> bool {
        (!label.category.is_endpoint() || sanctioned_individual(label))
            && label.claim.confidence() >= self.config.stop_confidence
    }

    /// Whether the key's address is labelled as a perpetrator's or a person's wallet.
    pub(super) fn labelled_followed(&self, key: &Held) -> bool {
        self.labels
            .lookup(&key.0)
            .is_some_and(|l| self.followed_through(&l))
    }

    pub(super) fn saw_label(&mut self, label: Label) {
        if !self.labels_seen.iter().any(|l| l.address == label.address) {
            self.labels_seen.push(LabelSeen {
                entity: label.shown().to_string(),
                address: label.address,
                category: label.category,
                claim: label.claim,
            });
        }
    }
}
