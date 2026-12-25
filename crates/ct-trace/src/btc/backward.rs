//! Backward: each transaction that funded traced outputs read, and the funds followed back
//! through its inputs, largest first (`docs/TRACING.md` §2, "Exact rules for a Bitcoin
//! trace"). Each step of a source is a method below, in the order [`Tracer::trace_back`]
//! takes them.

use std::collections::HashMap;

use ct_core::{Claim, Confidence, EntityCategory, TxInput, UtxoTx};
use ct_heuristics::btc::coinjoin::{ChangePair, change_pairs};
use ct_heuristics::btc::lightning::channel_close;
use ct_heuristics::btc::{CoinJoinInfo, TxShape, is_peel_step};

use super::{
    Endpoint, MINED_HIGH_COVERAGE_PCT, NamedService, Queue, Receiver, Source, Tracer,
    allocation_note, block_time, inconsistent, label_evidence, label_title,
    largest_receiver_address, stop_reason,
};
use crate::report::{Flow, FlowRole, LeadKind, Progress, SmallBranch, StopReason};

/// The backward trace's work: transactions waiting to be read, the shortest route seen to
/// each, and those held at the hop limit.
struct BackwardWork {
    pending: Queue<Source>,
    /// Fewest hops seen for each transaction, with that route and its counted hops.
    best: HashMap<String, (u32, u32, Vec<String>)>,
    /// Sources at the hop limit, decided at the end (a shorter route may still turn up).
    deferred: Vec<Source>,
}

impl BackwardWork {
    /// Nothing queued yet.
    fn new() -> Self {
        BackwardWork {
            pending: Queue::new(|s| s.amount()),
            best: HashMap::new(),
            deferred: Vec::new(),
        }
    }

    /// Queue a source, or add its receivers to the same transaction already queued; it
    /// takes the shortest route seen to it.
    fn push(&mut self, mut s: Source) {
        match self.best.get(&s.txid) {
            Some((h, d, p)) if *h <= s.hop => {
                s.hop = *h;
                s.depth = *d;
                s.path = p.clone();
            }
            _ => {
                self.best
                    .insert(s.txid.clone(), (s.hop, s.depth, s.path.clone()));
            }
        }
        match self.pending.get_mut(&s.txid) {
            Some(e) => {
                for r in s.receivers {
                    match e
                        .receivers
                        .iter_mut()
                        .find(|x| x.coin == r.coin && x.address == r.address)
                    {
                        Some(x) => x.amount += r.amount,
                        None => e.receivers.push(r),
                    }
                }
                if e.mixed_at.is_none() {
                    e.mixed_at = s.mixed_at.clone();
                }
                if s.hop < e.hop {
                    e.hop = s.hop;
                    e.depth = s.depth;
                    e.path = s.path;
                }
                self.pending.requeue(&s.txid);
            }
            None => {
                self.pending.insert(s.txid.clone(), s);
            }
        }
    }
}

/// A source whose transaction was read.
struct Back<'s> {
    src: &'s Source,
    tx: UtxoTx,
    time: Option<u64>,
}

impl Tracer<'_> {
    /// Trace the seed's funds back, largest first, until every branch has ended; sources
    /// held at the hop limit are read again when a shorter route reached them.
    pub(super) async fn backward(
        &mut self,
        seeds: Vec<Source>,
        min_amount: u64,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) {
        let mut work = BackwardWork::new();
        for s in seeds {
            work.push(s);
        }
        loop {
            while let Some(src) = work.pending.pop() {
                self.mixed_in = src.mixed_at.clone();
                self.via = largest_receiver_address(&src.receivers);
                progress(Progress {
                    txs_examined: self.stats.txs_examined,
                    pending: work.pending.len(),
                    leads: self.leads.len(),
                    checking: None,
                    reading: None,
                    seconds_left: None,
                    percent: None,
                    waiting: None,
                    to_read: Some(
                        self.still_to_read(
                            src.on_chain || work.pending.waiting().any(|s| s.on_chain),
                        ),
                    ),
                });
                self.expect_sources(&src, work.pending.waiting(), min_amount);
                self.trace_back(src, min_amount, &mut work).await;
            }
            if !self.retry_deferred_sources(&mut work) {
                break;
            }
        }
    }

    /// One source taken from the queue: it ends here (small, mined, out of a mix or a
    /// service, not followed), or its traced amount is followed back through the inputs.
    async fn trace_back(&mut self, src: Source, min_amount: u64, work: &mut BackwardWork) {
        let amount = src.amount();
        if amount < min_amount {
            self.small_source(&src, amount);
            return;
        }
        // Same limit as forward: funds are shown up to `max_hops` transactions away
        // (peel-chain steps along the change not counted).
        if src.depth >= self.config.max_hops {
            // Decided at the end: a shorter route to this transaction may still turn up.
            work.deferred.push(src);
            return;
        }
        let Some(tx) = self.fetch_source_tx(&src).await else {
            return;
        };
        let b = Back {
            src: &src,
            time: block_time(&tx),
            tx,
        };
        if inconsistent(&b.tx) {
            self.unexplored_receivers(
                StopReason::Error(format!(
                    "transaction {} pays out more than its inputs: inconsistent data",
                    b.tx.txid
                )),
                &src,
            );
            return;
        }
        let shape = self.shape_of(&b.tx);
        match &shape {
            TxShape::Coinbase => {
                self.mined_leads(&b);
                return;
            }
            TxShape::CoinJoin(info) => {
                self.out_of_coinjoin(&b, info, &shape, min_amount, work)
                    .await;
                return;
            }
            _ => {}
        }
        // Paid out by a service whose payouts spend its customers' deposit coins themselves: the
        // money came from the service, not from the strangers whose coins it used.
        if let Some(service) = self.change_to_service(&b.tx)
            && !src
                .receivers
                .iter()
                .all(|r| r.address.as_ref() == Some(&service.label.address))
        {
            self.paid_by_service(&b, service, amount);
            return;
        }
        let Some((service, dormant_note)) = self.source_verdict(&b, &shape).await else {
            return;
        };
        if let Some(conf) = service {
            self.service_source(&b, &shape, conf, amount).await;
            return;
        }
        self.allocate_to_inputs(&b, &shape, dormant_note, min_amount, work)
            .await;
    }

    /// One "not followed" lead per traced output of a source.
    fn unexplored_receivers(&mut self, stop: StopReason, src: &Source) {
        for r in &src.receivers {
            self.via = r.address.clone();
            self.unexplored(
                stop.clone(),
                r.address.clone(),
                &src.txid,
                r.vout(),
                r.amount,
                None,
                src.hop,
                &src.path,
            );
        }
    }

    /// Funds that came out of a transaction as a whole (a CoinJoin, a service payout): one
    /// edge from the transaction to each traced output it funded.
    fn flows_from_tx(
        &mut self,
        tx: &UtxoTx,
        src: &Source,
        time: Option<u64>,
        note: Option<String>,
    ) {
        for r in &src.receivers {
            if r.coin.as_deref() == Some(tx.txid.as_str()) {
                continue; // the receiver is this transaction itself
            }
            self.flows.push(Flow {
                txid: tx.txid.clone(),
                hop: src.hop,
                time,
                from: None,
                to: r.address.clone(),
                from_coin: Some(tx.txid.clone()),
                to_coin: r.coin.clone(),
                amount: r.amount,
                role: FlowRole::Source,
                peel: false,
                note: note.clone(),
                mixed_in: self.mixed_in.clone(),
            });
        }
    }

    /// A source under the minimum: a small branch per traced output.
    fn small_source(&mut self, src: &Source, amount: u64) {
        self.stats.below_threshold += amount;
        for r in &src.receivers {
            self.small.push(SmallBranch {
                txid: src.txid.clone(),
                vout: r.vout(),
                address: r.address.clone(),
                amount: r.amount,
                hop: src.hop,
                mixed_in: src.mixed_at.clone(),
            });
        }
    }

    /// The source's transaction, within the budget (a step back along a peel chain outside
    /// it); `None` when the source is not followed.
    async fn fetch_source_tx(&mut self, src: &Source) -> Option<UtxoTx> {
        let chain_step = src.on_chain
            && !self.txs.contains_key(&src.txid)
            && self.stats.chain_txs < self.chain_cap();
        if !chain_step && !self.budget_left(&src.txid) {
            self.unexplored_receivers(StopReason::Budget, src);
            return None;
        }
        match self.tx(&src.txid).await {
            Ok(t) if chain_step => {
                self.stats.chain_txs += 1;
                Some(t)
            }
            Ok(t) => Some(t),
            Err(e) => {
                self.unexplored_receivers(stop_reason(&e, ""), src);
                None
            }
        }
    }

    /// Newly mined coins: one lead per traced output (a fact).
    fn mined_leads(&mut self, b: &Back<'_>) {
        let (tx, src) = (&b.tx, b.src);
        let height = tx
            .block
            .as_ref()
            .map(|blk| blk.height.to_string())
            .unwrap_or_default();
        for r in &src.receivers {
            self.via = r.address.clone();
            self.add_lead(
                LeadKind::Mined,
                format!("Newly mined coins (block {height})"),
                None,
                r.address.clone(),
                Some(tx.txid.clone()),
                r.vout(),
                r.amount,
                b.time,
                src.hop,
                Claim::Fact,
                &src.path,
            );
        }
    }

    /// Traced outputs of a CoinJoin: a participant's change (matched by amount) is traced
    /// back to that participant's input; the rest came out of the mix, one mixer lead.
    async fn out_of_coinjoin(
        &mut self,
        b: &Back<'_>,
        info: &CoinJoinInfo,
        shape: &TxShape,
        min_amount: u64,
        work: &mut BackwardWork,
    ) {
        let (tx, src) = (&b.tx, b.src);
        let mut evidence = info.evidence.clone();
        let title = match self.name_mixer(tx) {
            Some(l) => {
                evidence.push(format!(
                    "{} in this transaction: {}",
                    l.address,
                    label_evidence(&l)
                ));
                format!("Likely came out of {}: {}", l.entity, info.kind.label())
            }
            None => format!("Likely came out of {}", info.kind.label()),
        };
        // A traced output that is a participant's change (matched by amount) came from that
        // participant's input, not out of the mix: trace that input back. The rest came out
        // of the CoinJoin.
        let pairs = change_pairs(tx, info);
        let mut rest = src.clone();
        rest.receivers.clear();
        for r in &src.receivers {
            let pair = r.vout().and_then(|v| pairs.iter().find(|p| p.output == v));
            let Some((p, input)) = pair.map(|p| (p, &tx.inputs[p.input])) else {
                rest.receivers.push(r.clone());
                continue;
            };
            let Some(prev_txid) = input.prev_txid.clone() else {
                rest.receivers.push(r.clone());
                continue;
            };
            self.change_back_to_input(b, info, r, p, input, prev_txid, min_amount, work)
                .await;
        }
        // What came out of the mix keeps the branch's own mixing: only the changes' routes
        // are inferences from here on. It is drawn next to the largest traced output that
        // came out of the mix (as any lead at a transaction is), not at a participant's
        // input checked above.
        self.mixed_in = src.mixed_at.clone();
        self.via = largest_receiver_address(&rest.receivers);
        let mixed: u64 = rest.receivers.iter().map(|r| r.amount).sum();
        if mixed > 0 {
            self.flows_from_tx(tx, &rest, b.time, Some(shape.describe()));
            self.add_lead(
                LeadKind::Endpoint,
                title,
                Some(EntityCategory::Mixer),
                None,
                Some(tx.txid.clone()),
                None,
                mixed,
                b.time,
                src.hop,
                Claim::Inference {
                    heuristic: "coinjoin".into(),
                    confidence: info.confidence,
                    evidence,
                },
                &src.path,
            );
        }
    }

    /// A participant's change in a CoinJoin, matched by amount: traced back to the
    /// participant's own input, which is checked like any other input first.
    #[allow(clippy::too_many_arguments)]
    async fn change_back_to_input(
        &mut self,
        b: &Back<'_>,
        info: &CoinJoinInfo,
        r: &Receiver,
        p: &ChangePair,
        input: &TxInput,
        prev_txid: String,
        min_amount: u64,
        work: &mut BackwardWork,
    ) {
        let (tx, src) = (&b.tx, b.src);
        let after = src.mixed_at.clone().or_else(|| Some(tx.txid.clone()));
        self.flows.push(Flow {
            txid: tx.txid.clone(),
            hop: src.hop,
            time: b.time,
            from: input.address.clone(),
            to: r.address.clone(),
            from_coin: Some(format!("{prev_txid}:{}", input.prev_vout)),
            to_coin: r.coin.clone(),
            amount: r.amount,
            role: FlowRole::Source,
            peel: false,
            note: Some(format!(
                "change of this input in a CoinJoin, matched by amount (input − {} sats mixed {} {} sats fee)",
                info.equal_value,
                if p.delta >= 0 { "+" } else { "−" },
                p.delta.unsigned_abs()
            )),
            mixed_in: after.clone(),
        });
        let mut path = src.path.clone();
        path.push(prev_txid.clone());
        // The participant's input may itself be an endpoint (an exchange paying into the
        // round): checked like any other input.
        if let Some(addr) = input.address.clone()
            && !self.start_addresses.contains(&addr)
        {
            self.via = Some(addr.clone());
            self.mixed_in = after.clone();
            let checked = if r.amount >= min_amount {
                self.endpoint_for(&addr).await
            } else {
                Ok(self.known_endpoint(&addr))
            };
            match checked {
                Ok(Some((title, category, claim))) => {
                    self.add_lead(
                        LeadKind::Endpoint,
                        title,
                        Some(category),
                        Some(addr),
                        Some(prev_txid.clone()),
                        None,
                        r.amount,
                        b.time,
                        src.hop + 1,
                        claim,
                        &path,
                    );
                    return;
                }
                Err(stop) => {
                    self.unexplored(
                        stop,
                        input.address.clone(),
                        &prev_txid,
                        Some(input.prev_vout),
                        r.amount,
                        b.time,
                        src.hop + 1,
                        &path,
                    );
                    return;
                }
                Ok(None) => {}
            }
        }
        work.push(Source {
            txid: prev_txid.clone(),
            hop: src.hop + 1,
            depth: src.depth + 1,
            on_chain: false,
            receivers: vec![Receiver {
                address: input.address.clone(),
                coin: Some(format!("{prev_txid}:{}", input.prev_vout)),
                amount: r.amount,
            }],
            path,
            mixed_at: after,
        });
    }

    /// Whether the funds left a service here, and the note on the transaction's edges;
    /// `None` when the source is not followed (an input sample could not be read).
    async fn source_verdict(
        &mut self,
        b: &Back<'_>,
        shape: &TxShape,
    ) -> Option<(Option<Confidence>, Option<String>)> {
        let (tx, src) = (&b.tx, b.src);
        // Not for the seed transaction: the user chose to trace back from there. A service
        // payout stops even at the start transaction (that is where the funds came from); a
        // consolidation at the start does not: the user traces back from its output, and its
        // inputs are where the funds came from.
        let at_start_consolidation = src.hop == 0 && matches!(shape, TxShape::Consolidation { .. });
        self.sample_failed = None;
        let mut verdict = self.service_shape(tx, shape).await;
        // A consolidation at the start is followed back whatever its inputs' age or origin:
        // a sample that could not be read does not stop it (the report says what could not
        // be checked, below).
        let unchecked = self.sample_failed.take();
        if let Some(stop) = &unchecked
            && !at_start_consolidation
        {
            self.unexplored_receivers(stop.clone(), src);
            return None;
        }
        // The start's own wallet is followed back, as a busy start address is.
        let own = tx
            .input_addresses()
            .iter()
            .any(|a| self.start_addresses.contains(a));
        if verdict.0.is_none() && !at_start_consolidation && !own {
            match self.paid_back(tx, shape).await {
                Ok(level) => verdict.0 = level,
                Err(stop) => {
                    self.unexplored_receivers(stop, src);
                    return None;
                }
            }
        }
        // Perpetrators' labelled addresses as at least half the inputs: their own wallet (a
        // few among many are customers of a service).
        let perpetrator = if verdict.0.is_some() && !at_start_consolidation {
            self.perpetrator_inputs(tx).filter(|(_, n, d)| n * 2 >= *d)
        } else {
            None
        };
        let (service, dormant_note) = match (verdict, perpetrator) {
            ((Some(_), note), _) if at_start_consolidation => (
                None,
                note.or_else(|| {
                    Some(format!(
                        "{}: followed back through its inputs because the trace starts here",
                        shape.describe()
                    ))
                }),
            ),
            ((Some(_), _), Some((l, n, d))) => {
                let note = format!(
                    "{}: {n} of its {d} input addresses are labelled {} ({}), so this is that wallet's own transaction, not a service; followed back",
                    shape.describe(),
                    l.entity,
                    l.category.as_str()
                );
                self.saw_label(l);
                (None, Some(note))
            }
            (v, _) => v,
        };
        let dormant_note = match &unchecked {
            Some(stop) => self.unchecked_at_start(dormant_note, stop, shape),
            None => dormant_note,
        };
        Some((service, dormant_note))
    }

    /// Funds paid out by a service known by where the transaction returned its change
    /// ([`Tracer::change_to_service`]).
    fn paid_by_service(&mut self, b: &Back<'_>, service: NamedService, amount: u64) {
        let (tx, src) = (&b.tx, b.src);
        let mut evidence = service.evidence;
        evidence.push(
            "the coins it spent were deposits of the service's customers, not the money of whoever \
             it paid, so the trace does not follow them back"
                .into(),
        );
        self.flows_from_tx(tx, src, b.time, Some("paid out by the service".into()));
        self.add_lead(
            LeadKind::Endpoint,
            format!("Likely {}: paid out by it", label_title(&service.label)),
            Some(service.label.category),
            None,
            Some(tx.txid.clone()),
            None,
            amount,
            b.time,
            src.hop,
            Claim::Inference {
                heuristic: "label.change_address".into(),
                confidence: service.confidence,
                evidence,
            },
            &src.path,
        );
    }

    /// Funds left a service wallet (withdrawal batch or swept hot wallet). The whole
    /// transaction is the service's: drawn as the transaction, not as one of its input
    /// addresses.
    async fn service_source(
        &mut self,
        b: &Back<'_>,
        shape: &TxShape,
        conf: Confidence,
        amount: u64,
    ) {
        let tx = &b.tx;
        // Told by an address it pays back to, not by its shape: that address says whose it is.
        if let Some((title, category, claim)) = self.paid_back_end(&tx.txid, conf) {
            let note = "sent from the same wallet as an address the trace stops at".to_string();
            self.source_lead(b, note, (title, category, claim), amount);
            return;
        }
        let what = format!("funds sent in a {}", shape.describe());
        // A payout of newly mined coins is a mining pool paying its miners: the funds come
        // from mining, not from deposits.
        let mined = if matches!(shape, TxShape::BatchPayout { .. }) {
            self.mined_inputs(tx).await
        } else {
            None
        };
        let end = match (mined, self.name_service(tx, false)) {
            (Some(mined), named) => mining_payout(shape, mined, named),
            (None, Some(n)) => {
                let mut evidence = vec![shape.describe()];
                evidence.extend(n.evidence);
                (
                    format!("Likely {}: {what}", label_title(&n.label)),
                    n.label.category,
                    Claim::Inference {
                        heuristic: "label.same_wallet".into(),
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
        self.source_lead(b, shape.describe(), end, amount);
    }

    /// The branch came out of a service's transaction as a whole: an edge to each traced
    /// output, and one lead at the transaction.
    fn source_lead(
        &mut self,
        b: &Back<'_>,
        note: String,
        (title, category, claim): Endpoint,
        amount: u64,
    ) {
        let (tx, src) = (&b.tx, b.src);
        self.flows_from_tx(tx, src, b.time, Some(note));
        self.add_lead(
            LeadKind::Endpoint,
            title,
            Some(category),
            None,
            Some(tx.txid.clone()),
            None,
            amount,
            b.time,
            src.hop,
            claim,
            &src.path,
        );
    }

    /// Where the traced funds were mixed with others going back: the branch's earlier
    /// mixing, this transaction when its inputs also paid an output that is not traced or
    /// it closes a Lightning channel, or none. Stamped on what follows.
    fn source_mixing_at(&mut self, b: &Back<'_>, channel_closes: bool) -> Option<String> {
        let (tx, src) = (&b.tx, b.src);
        // Mixed here if the inputs also paid an output that is not traced (fees are not
        // other people's funds; a whole transaction traced back is all traced).
        let whole = src
            .receivers
            .iter()
            .any(|r| r.coin.as_deref() == Some(tx.txid.as_str()));
        let untraced_output = !whole
            && tx
                .outputs
                .iter()
                .filter(|o| o.value > 0 && o.script_type.is_spendable())
                .any(|o| {
                    let coin = format!("{}:{}", tx.txid, o.index);
                    !src.receivers
                        .iter()
                        .any(|r| r.coin.as_deref() == Some(coin.as_str()))
                });
        let mixed_at = src
            .mixed_at
            .clone()
            .or_else(|| (untraced_output || channel_closes).then(|| tx.txid.clone()));
        self.mixed_in = mixed_at.clone();
        mixed_at
    }

    /// Allocate each traced output's amount pro-rata to the inputs, one edge per input and
    /// output (rounding counted with fees). If the inputs also paid outputs that are not
    /// traced, the inputs' shares are pro-rata from here on.
    async fn allocate_to_inputs(
        &mut self,
        b: &Back<'_>,
        shape: &TxShape,
        dormant_note: Option<String>,
        min_amount: u64,
        work: &mut BackwardWork,
    ) {
        let (tx, src) = (&b.tx, b.src);
        let total_in = tx.total_in().max(1) as u128;
        let channel = channel_close(tx);
        let mixed_at = self.source_mixing_at(b, channel.is_some());
        // A peel-chain step whose traced outputs are all its change: going back through it
        // stays on the chain, so the step uses neither a hop nor the transaction budget (as
        // forward: a peel chain is one flow, however long).
        let change = self.change_of(tx).await;
        let along_chain = is_peel_step(tx, change.as_ref())
            && change
                .as_ref()
                .is_some_and(|c| src.receivers.iter().all(|r| r.vout() == Some(c.output)));
        if along_chain {
            self.stats.peel_steps += 1;
        }
        let note = allocation_note(channel, dormant_note, shape);
        let per_input = self.split_over_inputs(b, total_in, along_chain, &note);
        self.expect_inputs(tx, &per_input, min_amount);
        for (k, input) in tx.inputs.iter().enumerate() {
            let share = per_input[k];
            if share == 0 {
                continue;
            }
            let Some(prev_txid) = input.prev_txid.clone() else {
                continue;
            };
            self.input_back(
                b,
                input,
                prev_txid,
                share,
                along_chain,
                &mixed_at,
                min_amount,
                work,
            )
            .await;
        }
    }

    /// Each traced output's amount split pro rata over the inputs, one edge per input and
    /// output: what each input passes back in all.
    fn split_over_inputs(
        &mut self,
        b: &Back<'_>,
        total_in: u128,
        along_chain: bool,
        note: &Option<String>,
    ) -> Vec<u64> {
        let (tx, src) = (&b.tx, b.src);
        let mut per_input = vec![0u64; tx.inputs.len()];
        let weights: Vec<u64> = tx.inputs.iter().map(|i| i.value).collect();
        for r in &src.receivers {
            // The amount traced into the transaction so far, over all its traced outputs,
            // split pro rata over the inputs and rounded down (`Splits`, one per
            // transaction, §5); each output is credited with what it raised each input's
            // part by. The rounding is counted with fees, so no input is credited with more
            // than it held.
            let (shares, lost_before, lost_now) =
                self.split.add(&tx.txid, r.amount, &weights, total_in);
            self.stats.fees = self.stats.fees - lost_before + lost_now;
            for (k, input) in tx.inputs.iter().enumerate() {
                let share = shares[k];
                if share == 0 {
                    continue;
                }
                let Some(prev_txid) = &input.prev_txid else {
                    continue;
                };
                self.flows.push(Flow {
                    txid: tx.txid.clone(),
                    hop: src.hop,
                    time: b.time,
                    from: input.address.clone(),
                    to: r.address.clone(),
                    from_coin: Some(format!("{prev_txid}:{}", input.prev_vout)),
                    to_coin: r.coin.clone(),
                    amount: share,
                    role: FlowRole::Source,
                    peel: along_chain,
                    note: note.clone(),
                    mixed_in: self.mixed_in.clone(),
                });
                per_input[k] += share;
            }
        }
        per_input
    }

    /// One input's share: an endpoint at its address, or the transaction that created the
    /// input queued as a source of its own.
    #[allow(clippy::too_many_arguments)]
    async fn input_back(
        &mut self,
        b: &Back<'_>,
        input: &TxInput,
        prev_txid: String,
        share: u64,
        along_chain: bool,
        mixed_at: &Option<String>,
        min_amount: u64,
        work: &mut BackwardWork,
    ) {
        let src = b.src;
        let mut path = src.path.clone();
        path.push(prev_txid.clone());
        self.via = input.address.clone();
        // Small shares use only what is already known (no lookups for them).
        let endpoint = match input.address.clone() {
            // The start's own address (change back to it) is never an endpoint.
            Some(addr) if self.start_addresses.contains(&addr) => None,
            Some(addr) if share >= min_amount => match self.endpoint_for(&addr).await {
                Ok(e) => e.map(|e| (addr, e)),
                Err(stop) => {
                    self.unexplored(
                        stop,
                        input.address.clone(),
                        &prev_txid,
                        Some(input.prev_vout),
                        share,
                        b.time,
                        src.hop + 1,
                        &path,
                    );
                    return;
                }
            },
            Some(addr) => self.known_endpoint(&addr).map(|e| (addr, e)),
            None => None,
        };
        if let Some((addr, (title, category, claim))) = endpoint {
            self.add_lead(
                LeadKind::Endpoint,
                title,
                Some(category),
                Some(addr),
                Some(prev_txid),
                None,
                share,
                b.time,
                src.hop + 1,
                claim,
                &path,
            );
            return;
        }
        work.push(Source {
            txid: prev_txid.clone(),
            hop: src.hop + 1,
            depth: src.depth + u32::from(!along_chain),
            on_chain: along_chain,
            receivers: vec![Receiver {
                address: input.address.clone(),
                coin: Some(format!("{prev_txid}:{}", input.prev_vout)),
                amount: share,
            }],
            path,
            mixed_at: mixed_at.clone(),
        });
    }

    /// Sources stopped at the hop limit that were later reached by a shorter route are
    /// followed by that route; the rest are "not followed". True when any was queued again.
    fn retry_deferred_sources(&mut self, work: &mut BackwardWork) -> bool {
        let mut again = false;
        for src in std::mem::take(&mut work.deferred) {
            if work
                .best
                .get(&src.txid)
                .is_some_and(|(h, d, _)| *h < src.hop && *d < self.config.max_hops)
            {
                work.push(src);
                again = true;
            } else {
                self.mixed_in = src.mixed_at.clone();
                self.unexplored_receivers(StopReason::HopLimit, &src);
            }
        }
        again
    }
}

/// A payout of newly mined coins: a mining pool paying its miners (High only when most of
/// the input value was seen to be mined), named by a label where there is one.
fn mining_payout(
    shape: &TxShape,
    (sampled, blocks, pct): (usize, Vec<String>, u64),
    named: Option<NamedService>,
) -> (String, EntityCategory, Claim) {
    let mut evidence = vec![
        shape.describe(),
        format!(
            "all {sampled} sampled inputs are newly mined coins (coinbase outputs of block{} {}); they hold {pct}% of the input value",
            if blocks.len() == 1 { "" } else { "s" },
            blocks.join(", ")
        ),
    ];
    // Most of the value must be seen to be mined for High.
    let confidence = if pct >= MINED_HIGH_COVERAGE_PCT {
        Confidence::High
    } else {
        evidence.push(format!(
            "the other {}% of the input value was not checked",
            100 - pct
        ));
        Confidence::Medium
    };
    let name = named.map(|x| {
        evidence.extend(x.evidence);
        label_title(&x.label)
    });
    (
        format!(
            "Likely mining pool payout{}: newly mined coins",
            name.map(|n| format!(" ({n})")).unwrap_or_default()
        ),
        EntityCategory::MiningPool,
        Claim::Inference {
            heuristic: "service.mining_payout".into(),
            confidence,
            evidence,
        },
    )
}
