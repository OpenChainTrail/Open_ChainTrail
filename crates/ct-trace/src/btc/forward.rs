//! Forward: each traced coin followed into the transaction that spent it, largest first
//! (`docs/TRACING.md` §2, "Exact rules for a Bitcoin trace"). Each step of a coin is a
//! method below, in the order [`Tracer::follow_coin`] takes them.

use std::collections::{HashMap, HashSet};

use ct_core::{Address, Claim, Confidence, EntityCategory, Label, TxOutput, UtxoTx};
use ct_heuristics::btc::coinjoin::{ChangePair, Tx0Info, change_pairs};
use ct_heuristics::btc::lightning::channel_close;
use ct_heuristics::btc::{CoinJoinInfo, TxShape, is_peel_step};

use super::batches::BatchPayer;
use super::change_home::Home;
use super::{
    Coin, Endpoint, NamedService, Queue, Tracer, allocation_note, block_time, inconsistent,
    label_evidence, label_title, named_end, sanctioned_individual, stop_reason,
};
use crate::report::{Flow, FlowRole, LeadKind, Progress, SmallBranch, StopReason};

/// The forward trace's work: coins waiting to be followed, the shortest route seen to each,
/// coins held at the hop limit and coins already followed.
struct ForwardWork {
    pending: Queue<Coin>,
    /// Fewest hops seen for each coin, with that route: a coin reached again by a longer
    /// route keeps its shortest one (hops and path always agree).
    best: HashMap<String, (u32, u32, Vec<String>)>,
    /// Coins at the hop limit, decided at the end (a shorter route may still turn up).
    deferred: Vec<Coin>,
    /// Coins already followed. A transaction with several traced inputs is processed once
    /// per input, so a coin can be reached again after it was followed: the later part
    /// goes the same way, whatever its size (it is not a separate small branch).
    followed: HashSet<String>,
}

impl ForwardWork {
    /// Nothing queued yet.
    fn new() -> Self {
        ForwardWork {
            pending: Queue::new(|c| c.amount),
            best: HashMap::new(),
            deferred: Vec::new(),
            followed: HashSet::new(),
        }
    }

    /// Queue a coin, or add it to the same coin already queued; it takes the shortest route
    /// seen to it.
    fn push(&mut self, mut c: Coin) {
        let key = format!("{}:{}", c.txid, c.vout);
        match self.best.get(&key) {
            Some((h, d, p)) if *h <= c.hop => {
                c.hop = *h;
                c.depth = *d;
                c.path = p.clone();
            }
            _ => {
                self.best
                    .insert(key.clone(), (c.hop, c.depth, c.path.clone()));
            }
        }
        match self.pending.get_mut(&key) {
            Some(e) => {
                e.amount += c.amount;
                e.certain = (e.certain + c.certain).min(e.amount);
                if e.mixed_at.is_none() {
                    e.mixed_at = c.mixed_at.clone();
                }
                if c.hop < e.hop {
                    e.hop = c.hop;
                    e.depth = c.depth;
                    e.path = c.path;
                }
                self.pending.requeue(&key);
            }
            None => {
                self.pending.insert(key, c);
            }
        }
    }
}

/// A coin followed into the transaction that spent it.
struct Step<'c> {
    coin: &'c Coin,
    tx: UtxoTx,
    /// The coin's route and the spending transaction.
    path: Vec<String>,
    time: Option<u64>,
    hop: u32,
}

impl Step<'_> {
    /// A transfer from the coin into this transaction.
    #[allow(clippy::too_many_arguments)]
    fn flow(
        &self,
        to: Option<Address>,
        to_coin: String,
        amount: u64,
        role: FlowRole,
        peel: bool,
        note: Option<String>,
        mixed_in: Option<String>,
    ) -> Flow {
        Flow {
            txid: self.tx.txid.clone(),
            hop: self.hop,
            time: self.time,
            from: self.coin.address.clone(),
            to,
            from_coin: Some(format!("{}:{}", self.coin.txid, self.coin.vout)),
            to_coin: Some(to_coin),
            amount,
            role,
            peel,
            note,
            mixed_in,
        }
    }
}

impl Tracer<'_> {
    /// Follow the seed coins forward, largest first, until every branch has ended; coins
    /// held at the hop limit are followed again when a shorter route reached them.
    pub(super) async fn forward(
        &mut self,
        seeds: Vec<Coin>,
        min_amount: u64,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) {
        let mut work = ForwardWork::new();
        for c in seeds {
            work.push(c);
        }
        loop {
            while let Some(coin) = work.pending.pop() {
                self.via = coin.address.clone();
                self.mixed_in = coin.mixed_at.clone();
                self.sure = Some((coin.amount, coin.certain.min(coin.amount)));
                progress(Progress {
                    txs_examined: self.stats.txs_examined,
                    pending: work.pending.len(),
                    leads: self.leads.len(),
                    checking: None,
                    reading: None,
                    seconds_left: None,
                    percent: None,
                    waiting: None,
                    wallets: None,
                    to_read: Some(self.still_to_read(
                        coin.on_chain || work.pending.waiting().any(|c| c.on_chain),
                    )),
                });
                self.expect_coins(&coin, work.pending.waiting(), min_amount);
                self.follow_coin(coin, min_amount, &mut work).await;
            }
            if !self.retry_deferred(&mut work) {
                break;
            }
        }
    }

    /// One coin taken from the queue: it ends where it is (small, an endpoint, at rest, not
    /// followed), or it is followed into the transaction that spent it.
    async fn follow_coin(&mut self, coin: Coin, min_amount: u64, work: &mut ForwardWork) {
        let coin_key = format!("{}:{}", coin.txid, coin.vout);
        if coin.amount < min_amount && !work.followed.contains(&coin_key) {
            self.small_coin(&coin);
            return;
        }
        work.followed.insert(coin_key);
        if self.cut_by_budget(&coin).await || self.ends_at_its_address(&coin).await {
            return;
        }
        let Some(spending_txid) = self.spending_txid(&coin).await else {
            return;
        };
        if coin.depth >= self.config.max_hops {
            // Decided at the end: a shorter route to this coin may still turn up.
            work.deferred.push(coin);
            return;
        }
        let Some(stx) = self.fetch_spending_tx(&coin, &spending_txid).await else {
            return;
        };
        let mut path = coin.path.clone();
        path.push(stx.txid.clone());
        let step = Step {
            coin: &coin,
            time: block_time(&stx),
            hop: coin.hop + 1,
            path,
            tx: stx,
        };

        // Data that cannot be right (paying out more than came in) is a data error,
        // never allocated (the arithmetic would wrap).
        if inconsistent(&step.tx) {
            self.coin_unexplored(
                StopReason::Error(format!(
                    "transaction {} pays out more than its inputs: inconsistent data",
                    step.tx.txid
                )),
                &coin,
            );
            return;
        }
        // The payment out shows the address's keys, which can name it.
        if let Some(addr) = &coin.address
            && let Some(l) = self.label_by_key(addr)
        {
            if self.stops_at(&l) && !self.exempt(&coin) {
                self.coin_endpoint(&coin, addr.clone(), named_end(l));
                return;
            }
            self.saw_label(l);
        }
        let shape = self.shape_of(&step.tx);
        if let TxShape::CoinJoin(info) = &shape {
            self.enter_coinjoin(&step, info, &shape, work);
            return;
        }
        // A coin the service itself spent in one of its payouts: also at the start, where the
        // person paid the service's deposit address (nothing else reads the same way). A coin at
        // the change address is no deposit: only a trace started there holds one here.
        if let Some(service) = self.change_to_service(&step.tx)
            && coin.address.as_ref() != Some(&service.label.address)
        {
            self.spent_by_service(&step, service);
            return;
        }
        match self.change_home(&step.tx, &coin).await {
            Ok(Some(home)) => {
                self.change_home_endpoint(&step, home);
                return;
            }
            Ok(None) => {}
            Err(stop) => {
                self.coin_unexplored(stop, &coin);
                return;
            }
        }
        // Not for the seed coin: the user chose to trace from there (a scammer's address
        // that sweeps many victims' payments is not a service).
        let (service, dormant_note) = match self.verdict(&step.tx, &shape, self.exempt(&coin)).await
        {
            Ok(v) => v,
            Err(stop) => {
                self.coin_unexplored(stop, &coin);
                return;
            }
        };
        if let Some(conf) = service {
            self.service_endpoint(&step, &shape, conf);
            return;
        }
        if let Some(addr) = &coin.address
            && let Some(l) = self.wallet_named(&step.tx, &shape, addr)
        {
            self.wallet_endpoint(&step, &l);
            return;
        }
        match self.batch_payer(&step.tx, self.exempt(&coin)).await {
            Ok(Some(payer)) => {
                self.batch_payer_endpoint(&step, payer);
                return;
            }
            Ok(None) => {}
            Err(stop) => {
                self.coin_unexplored(stop, &coin);
                return;
            }
        }
        self.allocate_to_outputs(&step, &shape, dormant_note, work)
            .await;
    }

    /// A traced part reaches a coin: it waits to be followed, unless the coin is itself a
    /// start of the trace. That one is traced in full from the start, so the part ends there
    /// in a lead of its own and is never followed twice (ADR-0095).
    fn reach(&mut self, work: &mut ForwardWork, c: Coin) {
        if !self.start_coins.contains(&format!("{}:{}", c.txid, c.vout)) {
            work.push(c);
            return;
        }
        // The lead is of the part itself: its own mixing point and lower bound, not those
        // of the coin being followed.
        let mixed_in = std::mem::replace(&mut self.mixed_in, c.mixed_at.clone());
        self.sure_next = Some(c.certain.min(c.amount));
        // As for any lead at a coin, `via` is the address holding it.
        let via = std::mem::replace(&mut self.via, c.address.clone());
        self.unexplored(
            StopReason::AtStart,
            c.address.clone(),
            &c.txid,
            Some(c.vout),
            c.amount,
            c.time,
            c.hop,
            &c.path,
        );
        self.mixed_in = mixed_in;
        self.via = via;
    }

    /// A "not followed" lead for the whole coin.
    fn coin_unexplored(&mut self, stop: StopReason, coin: &Coin) {
        self.unexplored(
            stop,
            coin.address.clone(),
            &coin.txid,
            Some(coin.vout),
            coin.amount,
            coin.time,
            coin.hop,
            &coin.path,
        );
    }

    /// An endpoint lead at the address holding the coin.
    fn coin_endpoint(&mut self, coin: &Coin, addr: Address, (title, category, claim): Endpoint) {
        self.add_lead(
            LeadKind::Endpoint,
            title,
            Some(category),
            Some(addr),
            Some(coin.txid.clone()),
            None,
            coin.amount,
            coin.time,
            coin.hop,
            claim,
            &coin.path,
        );
    }

    /// The endpoint already known at the coin's address, without a new lookup (none for
    /// the start's own coins).
    fn known_endpoint_of(&self, coin: &Coin) -> Option<(Address, Endpoint)> {
        if self.exempt(coin) {
            return None;
        }
        let addr = coin.address.clone()?;
        let endpoint = self.known_endpoint(&addr)?;
        Some((addr, endpoint))
    }

    /// A coin under the minimum: a small branch, unless its address is already known as an
    /// endpoint.
    fn small_coin(&mut self, coin: &Coin) {
        // A small amount reaching an address already known as an endpoint still belongs to
        // it (e.g. a test payment before the main deposit). Only what is already known is
        // used: no extra lookups for small amounts.
        if let Some((addr, endpoint)) = self.known_endpoint_of(coin) {
            self.coin_endpoint(coin, addr, endpoint);
            return;
        }
        self.stats.below_threshold += coin.amount;
        self.small.push(SmallBranch {
            txid: coin.txid.clone(),
            vout: Some(coin.vout),
            address: coin.address.clone(),
            amount: coin.amount,
            hop: coin.hop,
            mixed_in: coin.mixed_at.clone(),
        });
    }

    /// Budget used up: no more requests for this coin unless where it went is already
    /// known; labels and earlier checks still apply. A coin at the hop limit is not
    /// followed either way: it is reported as that, not as budget. True when the coin ended
    /// here.
    async fn cut_by_budget(&mut self, coin: &Coin) -> bool {
        if self.budget_used() < self.config.max_txs
            || coin.depth >= self.config.max_hops
            || (coin.on_chain && self.stats.chain_txs < self.chain_cap())
        {
            return false;
        }
        // Where one output of its transaction went was read before the budget was used up, so
        // where this one went is asked too: the answer to the first may have been the whole
        // list or that one spend alone, and the trace must not end elsewhere for it.
        let known = self.spends_read.contains(&coin.txid)
            && match self.outspend(&coin.txid, coin.vout).await {
                Ok(s) => {
                    !s.spent
                        || s.spending_txid
                            .as_ref()
                            .is_some_and(|t| self.txs.contains_key(t))
                }
                // Followed as usual, which says what could not be read.
                Err(_) => true,
            };
        if known {
            return false;
        }
        match self.known_endpoint_of(coin) {
            Some((addr, endpoint)) => self.coin_endpoint(coin, addr, endpoint),
            None => self.coin_unexplored(StopReason::Budget, coin),
        }
        true
    }

    /// Endpoint at the address holding the coin (not for the seed itself: the user chose to
    /// trace from there). True when the coin ended here, as an endpoint or not followed.
    async fn ends_at_its_address(&mut self, coin: &Coin) -> bool {
        if self.exempt(coin) {
            return false;
        }
        let Some(addr) = coin.address.clone() else {
            return false;
        };
        match self.endpoint_for(&addr).await {
            Ok(Some(endpoint)) => {
                self.coin_endpoint(coin, addr, endpoint);
                true
            }
            Ok(None) => false,
            Err(stop) => {
                self.coin_unexplored(stop, coin);
                true
            }
        }
    }

    /// The transaction that spent the coin; `None` when the coin ended here (at rest, or
    /// not followed after a data error).
    async fn spending_txid(&mut self, coin: &Coin) -> Option<String> {
        let spend = match self.outspend(&coin.txid, coin.vout).await {
            Ok(s) => s,
            Err(e) => {
                self.coin_unexplored(stop_reason(&e, ""), coin);
                return None;
            }
        };
        if spend.spent && spend.spending_txid.is_none() {
            // Spent, but the source did not say by what: not "at rest".
            self.coin_unexplored(
                StopReason::Error(
                    "the data source reports this coin spent without the spending transaction"
                        .into(),
                ),
                coin,
            );
            return None;
        }
        let spending_txid = spend.spending_txid.clone().filter(|_| spend.spent);
        if spending_txid.is_none() {
            self.at_rest(coin);
        }
        spending_txid
    }

    /// An unspent coin: funds at rest (a fact once confirmed).
    fn at_rest(&mut self, coin: &Coin) {
        // Unconfirmed: the transaction can still be replaced or dropped.
        let (title, claim) = if coin.time.is_none() {
            (
                "Funds at rest (unconfirmed)",
                Claim::Inference {
                    heuristic: "unconfirmed".into(),
                    confidence: Confidence::Medium,
                    evidence: vec![format!(
                        "transaction {} is not confirmed yet: it can still be replaced or dropped, so the funds may not end up here",
                        coin.txid
                    )],
                },
            )
        } else {
            ("Funds at rest (unspent)", Claim::Fact)
        };
        let title = match self.config.as_of_height {
            Some(h) => format!("Funds at rest (unspent as of block {h})"),
            None => title.to_string(),
        };
        self.add_lead(
            LeadKind::AtRest,
            title,
            None,
            coin.address.clone(),
            Some(coin.txid.clone()),
            Some(coin.vout),
            coin.amount,
            coin.time,
            coin.hop,
            claim,
            &coin.path,
        );
    }

    /// The spending transaction, within the budget (a peel-chain step along the change
    /// outside it); `None` when the coin is not followed.
    async fn fetch_spending_tx(&mut self, coin: &Coin, spending_txid: &str) -> Option<UtxoTx> {
        let chain_step = self.chain_step(coin, spending_txid);
        if !chain_step && !self.budget_left(spending_txid) {
            self.coin_unexplored(StopReason::Budget, coin);
            return None;
        }
        match self.tx(spending_txid).await {
            Ok(t) if chain_step => {
                self.stats.chain_txs += 1;
                Some(t)
            }
            Ok(t) => Some(t),
            Err(e) => {
                self.coin_unexplored(stop_reason(&e, ""), coin);
                None
            }
        }
    }

    /// A coin entering a CoinJoin: this input's change, if the amounts identify it, is
    /// followed; the rest ends at the mix as one mixer lead.
    fn enter_coinjoin(
        &mut self,
        step: &Step,
        info: &CoinJoinInfo,
        shape: &TxShape,
        work: &mut ForwardWork,
    ) {
        let coin = step.coin;
        let stx = &step.tx;
        let mut evidence = info.evidence.clone();
        let title = match self.name_mixer(stx) {
            Some(l) => {
                evidence.push(format!(
                    "{} in this transaction: {}",
                    l.address,
                    label_evidence(&l)
                ));
                format!("Likely mixed in {}: {}", l.entity, info.kind.label())
            }
            None => format!("Likely mixed in {}", info.kind.label()),
        };
        // This input's change, if the amounts identify it (JoinMarket-style rounds), leaves
        // the CoinJoin unmixed and is followed; only the rest entered the mix.
        let pair = stx
            .inputs
            .iter()
            .position(|i| {
                i.prev_txid.as_deref() == Some(coin.txid.as_str()) && i.prev_vout == coin.vout
            })
            .and_then(|k| change_pairs(stx, info).into_iter().find(|p| p.input == k));
        let mut mixed = coin.amount;
        if let Some(p) = pair
            && let Some(out) = stx.outputs.iter().find(|o| o.index == p.output)
        {
            let (change, matched) = self.follow_coinjoin_change(step, info, &p, out, work);
            evidence.push(matched);
            mixed = coin.amount - change;
        }
        if mixed > 0 {
            if mixed < coin.amount {
                // The rest is what the inferred change leaves: no lower bound either. Set
                // only here, where the lead below takes it: with nothing left the mark
                // would reach another coin's lead.
                self.sure_next = Some(0);
            }
            // Each coin entering the CoinJoin gets its own edge to the transaction.
            let flow = step.flow(
                None,
                stx.txid.clone(),
                mixed,
                FlowRole::Payment,
                false,
                Some(shape.describe()),
                self.mixed_in.clone(),
            );
            self.flows.push(flow);
            self.add_lead(
                LeadKind::Endpoint,
                title,
                Some(EntityCategory::Mixer),
                None,
                Some(stx.txid.clone()),
                None,
                mixed,
                step.time,
                step.hop,
                Claim::Inference {
                    heuristic: "coinjoin".into(),
                    confidence: info.confidence,
                    evidence,
                },
                &step.path,
            );
        }
    }

    /// The coin's change in a CoinJoin, matched by amount, followed as a coin of its own:
    /// the amount passed to it and the evidence of the match.
    fn follow_coinjoin_change(
        &mut self,
        step: &Step,
        info: &CoinJoinInfo,
        p: &ChangePair,
        out: &TxOutput,
        work: &mut ForwardWork,
    ) -> (u64, String) {
        let coin = step.coin;
        let stx = &step.tx;
        // This input's traced amount so far × change ÷ input, rounded down (`Splits`):
        // later parts of the coin pass on only the increase.
        let v = stx.inputs[p.input].value as u128;
        let (inc, _, _) = self.split.add(
            &format!("{}#{}", stx.txid, p.input),
            coin.amount,
            &[out.value],
            v,
        );
        // Never more than this part of the coin (TRACING.md §3.3): a match is smaller than
        // its input, so this only guards the sum.
        let change = inc[0].min(coin.amount);
        let matched = format!(
            "this input's change, output {} ({} sats = input − {} sats mixed {} {} sats fee), was matched by amount and followed",
            out.index,
            out.value,
            info.equal_value,
            if p.delta >= 0 { "+" } else { "−" },
            p.delta.unsigned_abs()
        );
        // The change amount is arithmetic, but identifying it is an inference: from here on
        // amounts are not on-chain facts.
        let after = coin.mixed_at.clone().or_else(|| Some(stx.txid.clone()));
        let flow = step.flow(
            out.address.clone(),
            format!("{}:{}", stx.txid, out.index),
            change,
            FlowRole::Change {
                confidence: Confidence::High,
                evidence: vec![matched.clone()],
            },
            false,
            Some(format!(
                "change of this input in a CoinJoin, matched by amount ({})",
                info.kind.label()
            )),
            after.clone(),
        );
        self.flows.push(flow);
        self.reach(
            work,
            Coin {
                txid: stx.txid.clone(),
                vout: out.index,
                address: out.address.clone(),
                amount: change,
                hop: step.hop,
                depth: coin.depth + 1,
                on_chain: false,
                time: step.time,
                path: step.path.clone(),
                mixed_at: after,
                // Identifying the change is an inference: no lower bound (TRACING.md §5).
                certain: 0,
            },
        );
        (change, matched)
    }

    /// The deposit address itself may be listed (a sanctioned person's or a perpetrator's
    /// account at the service): the lead says whose it is.
    fn deposit_holder(&self, coin: &Coin) -> Option<Label> {
        coin.address
            .as_ref()
            .and_then(|a| self.label_of(a))
            .filter(|l| {
                (!l.category.is_endpoint() || sanctioned_individual(l))
                    && l.claim.confidence() >= self.config.stop_confidence
            })
    }

    fn holder_evidence(&mut self, label: Label) -> String {
        let evidence = format!(
            "the deposit address {} is listed as {}: {}",
            label.address,
            label_title(&label),
            label_evidence(&label)
        );
        self.saw_label(label);
        evidence
    }

    /// The coin was spent by the service itself, known by where that transaction returned its
    /// change ([`Tracer::change_to_service`]): the money ended at the service, at the address
    /// that held the coin.
    fn spent_by_service(&mut self, step: &Step, service: NamedService) {
        let coin = step.coin;
        let holder = self.deposit_holder(coin);
        let pays = step.tx.outputs.iter().any(|o| {
            o.script_type.is_spendable() && o.address.as_ref() != Some(&service.label.address)
        });
        let title = format!(
            "Likely {}: deposit{} {}",
            label_title(&service.label),
            holder
                .as_ref()
                .map(|l| format!(" of {}", label_title(l)))
                .unwrap_or_default(),
            if pays {
                "spent in one of its own payouts"
            } else {
                "gathered into its own wallet"
            }
        );
        let mut evidence = service.evidence;
        if pays {
            evidence.push(
                "what a payout pays belongs to the customer it pays, not to whoever made the \
                 deposit, so the trace does not follow it"
                    .into(),
            );
        }
        evidence.extend(holder.map(|l| self.holder_evidence(l)));
        self.add_lead(
            LeadKind::Endpoint,
            title,
            Some(service.label.category),
            coin.address.clone(),
            Some(step.tx.txid.clone()),
            None,
            coin.amount,
            step.time,
            step.hop,
            Claim::Inference {
                heuristic: "label.change_address".into(),
                confidence: service.confidence,
                evidence,
            },
            &step.path,
        );
    }

    /// The coin was spent by a service's wallet (a deposit swept, or a payout): an endpoint,
    /// named by a label on the wallet's addresses where there is one.
    fn service_endpoint(&mut self, step: &Step, shape: &TxShape, conf: Confidence) {
        let coin = step.coin;
        let holder = self.deposit_holder(coin);
        let what = match shape {
            TxShape::Consolidation {
                distinct_inputs, ..
            } => format!(
                "deposit{} swept together with {} other addresses",
                holder
                    .as_ref()
                    .map(|l| format!(" of {}", label_title(l)))
                    .unwrap_or_default(),
                distinct_inputs.saturating_sub(1)
            ),
            _ => format!("wallet paid out in a {}", shape.describe()),
        };
        let holder_evidence = holder.map(|l| self.holder_evidence(l));
        let consolidation = matches!(shape, TxShape::Consolidation { .. });
        let by_payback = self.paid_back_end(&step.tx.txid, conf);
        let named = match by_payback {
            Some(_) => None,
            None => self.name_service(&step.tx, consolidation),
        };
        let (title, category, mut claim) = match (by_payback, named) {
            (Some(end), _) => end,
            (None, Some(n)) => {
                let mut evidence = vec![shape.describe()];
                evidence.extend(n.evidence);
                (
                    format!("Likely {}: {what}", label_title(&n.label)),
                    n.label.category,
                    Claim::Inference {
                        heuristic: "label.same_wallet".into(),
                        // Both the shape and the label must hold.
                        confidence: n.confidence.min(conf),
                        evidence,
                    },
                )
            }
            (None, None) => (
                format!("Likely service: {what}"),
                EntityCategory::UnknownService,
                Claim::Inference {
                    heuristic: "service.tx_shape".into(),
                    confidence: conf,
                    evidence: vec![shape.describe()],
                },
            ),
        };
        if let (Some(e), Claim::Inference { evidence, .. }) = (holder_evidence, &mut claim) {
            evidence.push(e);
        }
        if self.exempt(coin)
            && let Claim::Inference { evidence, .. } = &mut claim
        {
            evidence.push(at_the_start());
        }
        self.add_lead(
            LeadKind::Endpoint,
            title,
            Some(category),
            coin.address.clone(),
            Some(step.tx.txid.clone()),
            None,
            coin.amount,
            step.time,
            step.hop,
            claim,
            &step.path,
        );
    }

    /// The coin's address was spent together with a labelled address of one service, in a
    /// payment of no service's shape: the address is in that service's wallet (ADR-0140).
    fn wallet_endpoint(&mut self, step: &Step, label: &Label) {
        let coin = step.coin;
        let mut evidence = vec![
            format!(
                "{} was spent together with the traced funds in this transaction",
                label.address
            ),
            label_evidence(label),
            "inputs spent together (outside CoinJoins) belong to one wallet".into(),
        ];
        if self.exempt(coin) {
            evidence.push(at_the_start());
        }
        let claim = Claim::Inference {
            heuristic: "label.same_wallet".into(),
            confidence: label.claim.confidence().min(Confidence::Medium),
            evidence,
        };
        self.add_lead(
            LeadKind::Endpoint,
            format!("Likely {}: spent from the same wallet", label_title(label)),
            Some(label.category),
            coin.address.clone(),
            Some(step.tx.txid.clone()),
            None,
            coin.amount,
            step.time,
            step.hop,
            claim,
            &step.path,
        );
    }

    /// The coin was spent by a wallet that pays many people, batch after batch (§3.4b): what it
    /// pays is other people's money. Said as what the wallet does, never as who it is, unless a
    /// label on one of its payments names it.
    fn batch_payer_endpoint(&mut self, step: &Step, payer: BatchPayer) {
        let coin = step.coin;
        let (title, category, heuristic) = match &payer.label {
            Some(l) => (
                format!(
                    "Likely {}: wallet that pays many people in batches",
                    label_title(l)
                ),
                l.category,
                "label.batch_run",
            ),
            None => (
                "Likely a wallet that pays many people in batches".into(),
                EntityCategory::UnknownService,
                "service.batch_run",
            ),
        };
        let confidence = payer
            .label
            .as_ref()
            .map_or(Confidence::Medium, |l| l.claim.confidence())
            .min(Confidence::Medium);
        self.add_lead(
            LeadKind::Endpoint,
            title,
            Some(category),
            coin.address.clone(),
            Some(step.tx.txid.clone()),
            None,
            coin.amount,
            step.time,
            step.hop,
            Claim::Inference {
                heuristic: heuristic.into(),
                confidence,
                evidence: payer.evidence,
            },
            &step.path,
        );
    }

    /// The coin was spent by a wallet whose change is gathered with a company's coins (§3.4c).
    fn change_home_endpoint(&mut self, step: &Step, home: Home) {
        let coin = step.coin;
        self.add_lead(
            LeadKind::Endpoint,
            format!(
                "Likely {}: the change went to its wallet",
                label_title(&home.label)
            ),
            Some(home.label.category),
            coin.address.clone(),
            Some(step.tx.txid.clone()),
            None,
            coin.amount,
            step.time,
            step.hop,
            Claim::Inference {
                heuristic: "label.change_home".into(),
                confidence: home.label.claim.confidence().min(Confidence::Medium),
                evidence: home.evidence,
            },
            &step.path,
        );
    }

    /// Where the traced funds in an ordinary transaction were mixed with others: the
    /// coin's earlier mixing, this transaction when an input is not wholly traced funds or
    /// it closes a Lightning channel, or none. Stamped on what follows; outputs of an
    /// unmixed transaction are wholly traced funds.
    fn mixing_at(&mut self, step: &Step, channel_closes: bool) -> Option<String> {
        let stx = &step.tx;
        // Mixed here unless every input is a coin wholly of traced, never-mixed funds (an
        // input reached only by a small or cut share is mostly other funds).
        let mixes = stx.inputs.iter().any(|i| match &i.prev_txid {
            Some(t) => !self.pure.contains(&format!("{t}:{}", i.prev_vout)),
            None => true,
        });
        let mixed_at = step
            .coin
            .mixed_at
            .clone()
            .or_else(|| (mixes || channel_closes).then(|| stx.txid.clone()));
        self.mixed_in = mixed_at.clone();
        if mixed_at.is_none() {
            for o in &stx.outputs {
                self.pure.insert(format!("{}:{}", stx.txid, o.index));
            }
        }
        mixed_at
    }

    /// Ordinary transaction: allocate pro-rata to outputs. If any input is not traced funds,
    /// the outputs' traced amounts are pro-rata shares from here on.
    async fn allocate_to_outputs(
        &mut self,
        step: &Step<'_>,
        shape: &TxShape,
        dormant_note: Option<String>,
        work: &mut ForwardWork,
    ) {
        let coin = step.coin;
        let stx = &step.tx;
        let total_in = stx.total_in().max(1) as u128;
        // A Lightning channel close pays out balances that can include off-chain payments:
        // from here on amounts are allocations, like after mixing.
        let channel = channel_close(stx);
        let mixed_at = self.mixing_at(step, channel.is_some());
        let change = self.change_of(stx).await;
        let peel = is_peel_step(stx, change.as_ref());
        if peel {
            self.stats.peel_steps += 1;
        }
        let note = allocation_note(channel, dormant_note, shape);
        // Pro-rata shares of everything traced into this transaction so far, rounded down
        // (`Splits`): a transaction whose inputs are all traced passes on exactly its
        // outputs' values; rounding and the fee's share are counted as fees.
        let spendable: Vec<_> = stx
            .outputs
            .iter()
            .filter(|o| o.script_type.is_spendable())
            .collect();
        let weights: Vec<u64> = spendable.iter().map(|o| o.value).collect();
        let (shares, lost_before, lost_now) =
            self.split.add(&stx.txid, coin.amount, &weights, total_in);
        // The lower bound (TRACING.md §5): none past a channel close, whose balances can
        // include payments made off-chain.
        let mut sures =
            self.split
                .add_sure(&stx.txid, coin.certain.min(coin.amount), &weights, total_in);
        if channel.is_some() {
            sures.iter_mut().for_each(|s| *s = 0);
        }
        // A Whirlpool Tx0: the premix outputs go on into mixes (one mixer lead for all of
        // them); the change and the coordinator fee are followed as usual. A weaker (Medium)
        // Tx0 reading is followed instead: if the premix outputs do enter Whirlpool, the mix
        // itself is recognised one hop later.
        let tx0 = match shape {
            TxShape::WhirlpoolTx0(info) if info.confidence == Confidence::High => {
                Some(info.clone())
            }
            _ => None,
        };
        let mut premix = 0u64;
        let mut premix_sure = 0u64;
        for ((o, share), sure) in spendable.into_iter().zip(shares).zip(sures) {
            if share == 0 {
                continue;
            }
            if tx0.as_ref().is_some_and(|i| o.value == i.premix_value) {
                premix += share;
                premix_sure += sure;
                continue;
            }
            let role = match &change {
                Some(c) if c.output == o.index && c.confidence.followable() => FlowRole::Change {
                    confidence: c.confidence,
                    evidence: c.evidence.clone(),
                },
                _ => FlowRole::Payment,
            };
            let along_chain = matches!(role, FlowRole::Change { .. });
            let flow = step.flow(
                o.address.clone(),
                format!("{}:{}", stx.txid, o.index),
                share,
                role,
                peel,
                note.clone(),
                self.mixed_in.clone(),
            );
            self.flows.push(flow);
            self.reach(
                work,
                Coin {
                    txid: stx.txid.clone(),
                    vout: o.index,
                    address: o.address.clone(),
                    amount: share,
                    hop: step.hop,
                    depth: coin.depth + u32::from(!(peel && along_chain)),
                    on_chain: peel && along_chain,
                    time: step.time,
                    path: step.path.clone(),
                    mixed_at: mixed_at.clone(),
                    certain: sure.min(share),
                },
            );
        }
        if let Some(info) = tx0
            && premix > 0
        {
            self.enter_whirlpool(step, shape, info, premix, premix_sure);
        }
        self.stats.fees = self.stats.fees - lost_before + lost_now;
    }

    /// A Whirlpool Tx0's premix outputs, which can only go on into mixes: one mixer lead
    /// for all of them, with the transaction's own lower bound.
    fn enter_whirlpool(
        &mut self,
        step: &Step,
        shape: &TxShape,
        info: Tx0Info,
        premix: u64,
        premix_sure: u64,
    ) {
        let stx = &step.tx;
        self.sure_next = Some(premix_sure.min(premix));
        let flow = step.flow(
            None,
            stx.txid.clone(),
            premix,
            FlowRole::Payment,
            false,
            Some(shape.describe()),
            self.mixed_in.clone(),
        );
        self.flows.push(flow);
        self.add_lead(
            LeadKind::Endpoint,
            format!(
                "Likely entering Whirlpool: {} premix outputs ({} BTC pool)",
                info.premix_count,
                ct_core::Amount::new(info.pool as u128, 8)
            ),
            Some(EntityCategory::Mixer),
            None,
            Some(stx.txid.clone()),
            None,
            premix,
            step.time,
            step.hop,
            Claim::Inference {
                heuristic: "coinjoin.whirlpool_tx0".into(),
                confidence: info.confidence,
                evidence: info.evidence,
            },
            &step.path,
        );
    }

    /// Coins stopped at the hop limit that were later reached by a shorter route are
    /// followed by that route; the rest are "not followed". True when any was queued again.
    fn retry_deferred(&mut self, work: &mut ForwardWork) -> bool {
        let mut again = false;
        for c in std::mem::take(&mut work.deferred) {
            let key = format!("{}:{}", c.txid, c.vout);
            if work
                .best
                .get(&key)
                .is_some_and(|(h, d, _)| *h < c.hop && *d < self.config.max_hops)
            {
                work.push(c);
                again = true;
            } else {
                self.via = c.address.clone();
                self.mixed_in = c.mixed_at.clone();
                self.sure = Some((c.amount, c.certain.min(c.amount)));
                self.coin_unexplored(StopReason::HopLimit, &c);
            }
        }
        again
    }
}

/// Why a trace ends at the very address it starts from (ADR-0105).
fn at_the_start() -> String {
    format!(
        "the trace starts at this address; it ends here because at least {} other addresses \
         spent with it carry that service's label, so the address is in the service's wallet, \
         not a wallet of its own",
        super::START_WALLET_LABELLED_MIN
    )
}
