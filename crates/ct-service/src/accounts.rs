//! The Ethereum, rollup and Tron commands: an address, a transaction, a trace and one finished
//! before, with the answers a trace's report can carry.

use ct_core::{AccountSummary, Address, Chain};
use ct_labels::LabelIndex;
use ct_providers::AccountProvider;
use ct_providers::account::normalize_tx_hash;
use ct_trace::Progress;
use ct_trace::account::deposit_code;
use ct_trace::same_key::{account_twin, account_twins};

use crate::btc::{key_name_view, same_key_views};
use crate::error::{Result, ServiceError};
use crate::label_commands::label_view;
use crate::requests::{check_as_of, normalize_account_trail};
use crate::views::*;
use crate::waits::Waits;
use crate::{AppService, app_build, app_version, now_secs, off_the_async_workers};
use crate::{
    answers, busy_start, evidence, fee_payer, label_notes, lookalike, payout_match, pays_into,
    recent, remake, start_payment, swap_payees, swaps, verify, whose,
};

/// What a contract's code says of whose deposit address it is (ADR-0127).
fn deposit_code_view(
    labels: &LabelIndex,
    chain: Chain,
    summary: &AccountSummary,
) -> Option<DepositCodeView> {
    let d = deposit_code(labels, chain, summary)?;
    Some(DepositCodeView {
        // The record behind the label, which carries its basis and caution.
        label: d
            .label
            .and_then(|l| labels.all(&l.address).into_iter().next())
            .map(|r| label_view(&r)),
        confidence: d.confidence,
        pays: d.family.pays.to_string(),
        contracts: d.family.contracts,
        paying: d.family.paying,
        as_of: d.family.as_of,
    })
}

/// The name a label on another chain gives an account run by its own key (ADR-0133). The chain is
/// asked for that signature only where there is such a label; a source that gives no answer
/// leaves the account unnamed, as it is without this rule.
async fn by_key(
    labels: &LabelIndex,
    p: &dyn AccountProvider,
    summary: &AccountSummary,
) -> Option<KeyNameView> {
    if summary.is_contract {
        return None;
    }
    let twin = account_twin(labels, &summary.address)?;
    let signed = p.own_signature(&summary.address).await.ok()??;
    key_name_view(labels, &summary.address, twin.proved(&signed))
}

impl AppService {
    /// Adds (or replaces) the source for an account chain (Ethereum, Tron).
    pub fn with_account_provider(mut self, provider: Box<dyn AccountProvider>) -> Self {
        let chain = provider.chain();
        self.accounts.retain(|p| p.chain() != chain);
        self.accounts.push(provider);
        self
    }

    pub(crate) fn account_provider(&self, chain: Chain) -> Result<&dyn AccountProvider> {
        self.accounts
            .iter()
            .find(|p| p.chain() == chain)
            .map(|p| p.as_ref())
            .ok_or_else(|| ServiceError::invalid(format!("{chain} is not available in this build")))
    }

    /// As [`Self::btc_trace_recall`] for Ethereum, the rollups and Tron.
    pub fn account_trace_recall(&self, req: AccountTraceRequest) -> Option<AccountTraceView> {
        self.recent.account(recent::key("account", &req))
    }

    /// An Ethereum or Tron transaction with every value movement in it.
    pub async fn account_tx(&self, req: AccountTxRequest) -> Result<AccountTxView> {
        let _work = self.work();
        let p = self.account_provider(req.chain)?;
        let hash = normalize_tx_hash(req.chain, &req.hash)?;
        let (tx, _) = p.tx_soon(&hash).await?;
        let method_name = match (&self.method_names, &tx.to, &tx.method) {
            (Some(n), Some(to), Some(m)) if req.chain.is_evm() => match n.method(to, m).await {
                Ok(found) => found.map(|m| MethodNameView {
                    name: m.name().to_string(),
                    selector: m.selector,
                    signature: m.signature,
                    basis: m.basis,
                }),
                Err(e) => {
                    tracing::warn!(
                        "method name not read: {}",
                        ct_providers::redact_ids(&e.to_string())
                    );
                    None
                }
            },
            _ => None,
        };
        let labels = self.labels();
        let label_of = |a: &Address| labels.all(a).into_iter().next().map(|r| label_view(&r));
        Ok(AccountTxView {
            chain: tx.chain,
            hash: tx.hash.clone(),
            block: tx.block.clone(),
            success: tx.success,
            from: tx.from.to_string(),
            to: tx.to.as_ref().map(ToString::to_string),
            from_label: label_of(&tx.from),
            to_label: tx.to.as_ref().and_then(label_of),
            fee: tx.fee,
            fee_asset: AssetView::from(&ct_core::Asset::native(tx.chain)),
            method: tx.method.clone(),
            method_name,
            transfers: tx
                .transfers
                .iter()
                .map(|t| TransferView {
                    index: t.index,
                    kind: t.kind,
                    from: t.from.to_string(),
                    to: t.to.to_string(),
                    from_label: label_of(&t.from),
                    to_label: label_of(&t.to),
                    asset: AssetView::from(&t.asset),
                    amount: t.amount.raw,
                })
                .collect(),
            internal_unlisted: tx.internal_unlisted,
        })
    }

    /// An account-chain address: its labels and one page of its activity, newest first. What
    /// takes longer to read is asked for on its own (ADR-0124): [`Self::account_facts`] and
    /// [`Self::account_holdings`].
    pub async fn account_address(&self, req: AccountAddressRequest) -> Result<AccountAddressView> {
        let _work = self.work();
        let p = self.account_provider(req.chain)?;
        let address = Address::parse(req.chain, req.address.trim())?;
        let cursor = req
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let page = p.recent(&address, cursor).await?;
        let labels = self.labels();
        let transfers = page
            .transfers
            .iter()
            .map(|t| {
                let (direction, counterparty) = if t.from == address && t.to == address {
                    ("self", &t.to)
                } else if t.to == address {
                    ("in", &t.from)
                } else {
                    ("out", &t.to)
                };
                AddressTransferView {
                    tx_hash: t.tx_hash.clone(),
                    block_height: t.block_height,
                    time: t.time,
                    direction: direction.to_string(),
                    counterparty: counterparty.to_string(),
                    counterparty_label: labels
                        .all(counterparty)
                        .into_iter()
                        .next()
                        .map(|r| label_view(&r)),
                    kind: t.kind,
                    asset: AssetView::from(&t.asset),
                    amount: t.amount.raw,
                }
            })
            .collect();
        Ok(AccountAddressView {
            chain: req.chain,
            address: address.to_string(),
            native: AssetView::from(&ct_core::Asset::native(req.chain)),
            labels: labels
                .all(&address)
                .into_iter()
                .map(|r| label_view(&r))
                .collect(),
            transfers,
            lookalikes: lookalike::on_page(&address, &page.transfers),
            next: page.next,
        })
    }

    /// What the chain says of an address as a whole: contract or account, native balance, how
    /// much it has moved and when.
    pub async fn account_facts(&self, req: AccountPlaceRequest) -> Result<AccountSummaryView> {
        let _work = self.work();
        let p = self.account_provider(req.chain)?;
        let address = Address::parse(req.chain, req.address.trim())?;
        let summary = p.account(&address).await?;
        let labels = self.labels();
        let twins = if summary.is_contract {
            Vec::new()
        } else {
            account_twins(&address)
        };
        Ok(AccountSummaryView {
            deposit_code: deposit_code_view(&labels, req.chain, &summary),
            by_key: by_key(&labels, p, &summary).await,
            same_key: same_key_views(twins),
            is_contract: summary.is_contract,
            contract_name: summary.contract_name,
            contract_name_source: summary.contract_name_source,
            tx_count: summary.tx_count,
            token_transfer_count: summary.token_transfer_count,
            tx_count_at_least: summary.tx_count_at_least,
            token_transfer_count_at_least: summary.token_transfer_count_at_least,
            balance: summary.balance,
            first_seen: summary.first_seen,
            last_seen: summary.last_seen,
        })
    }

    /// Whose customer's deposit address an account likely is, worked out from its own payments
    /// (ADR-0190); `None`: unknown. Asked for on its own, once those are on screen.
    pub async fn account_whose(&self, req: AccountPlaceRequest) -> Result<Option<WhoseView>> {
        let _work = self.work();
        let p = self.account_provider(req.chain)?;
        let address = Address::parse(req.chain, req.address.trim())?;
        whose::read(p, &self.labels().index, &address).await
    }

    /// The tokens an address holds now and whether it is on an issuer's freeze list. Either
    /// may fail alone: the failure is said, the other shown.
    pub async fn account_holdings(&self, req: AccountPlaceRequest) -> Result<AccountHoldingsView> {
        let _work = self.work();
        let p = self.account_provider(req.chain)?;
        let address = Address::parse(req.chain, req.address.trim())?;
        let (tokens, tokens_more, tokens_error) = match p.token_balances(&address).await {
            Ok(t) => {
                let list = t.tokens.iter().map(|b| TokenBalanceView {
                    asset: AssetView::from(&b.asset),
                    amount: b.amount,
                });
                (Some(list.collect()), t.more, None)
            }
            Err(e) => (None, false, Some(e.to_string())),
        };
        let (freezes, freezes_error) = self.freeze_views(p, &address).await;
        Ok(AccountHoldingsView {
            tokens,
            tokens_more,
            tokens_error,
            freezes,
            freezes_error,
        })
    }

    pub async fn account_trace(
        &self,
        req: AccountTraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<AccountTraceView> {
        let p = self.account_provider(req.chain)?;
        self.account_trace_with(p, req, progress).await
    }

    /// As [`Self::account_trace`]; setting `stop` ends the trace early with what was found.
    pub async fn account_trace_stoppable(
        &self,
        req: AccountTraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<AccountTraceView> {
        let p = self.account_provider(req.chain)?;
        let stoppable = ct_providers::account::Stoppable::new(p, stop);
        // The chain tip is read from the source itself: the stoppable one refuses every
        // request once stopped, and a stopped trace's facts need their tip too (without it
        // "Verify facts" can never pass them).
        let work = self.work();
        let key = recent::key("account", &req);
        let mut view = self.account_trace_on(&stoppable, p, req, progress).await?;
        if !stop.load(std::sync::atomic::Ordering::Relaxed) {
            self.recent.put_account(key.clone(), &view, &self.evidence);
        }
        self.keep_nothing_forgotten(&work, key, view.data.as_mut());
        Ok(view)
    }

    /// Runs an account trace on a given source (the stoppable wrapper, a replay).
    pub async fn account_trace_with(
        &self,
        provider: &dyn AccountProvider,
        req: AccountTraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<AccountTraceView> {
        self.account_trace_on(provider, provider, req, progress)
            .await
    }

    /// The trace read from `provider`; the chain tip it is recorded at is asked of `tip`
    /// (the same source, or the one under a stoppable wrapper). The one tip read goes into
    /// both the result and the facts kept for it.
    async fn account_trace_on(
        &self,
        provider: &dyn AccountProvider,
        tip: &dyn AccountProvider,
        req: AccountTraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<AccountTraceView> {
        // Every request the trace sends is noted for its evidence bundle (ADR-0060), with the
        // answers as received, of which those naming the report's transactions are held
        // (ADR-0072).
        let log = ct_providers::RequestLog::keeping_answers();
        let waits = Waits::new(&log, progress);
        let mut on_progress = |p: Progress| waits.report(p);
        let run = self.account_trace_run(provider, tip, req, &mut on_progress);
        let mut view = waits
            .during(ct_providers::with_request_log(&log, run))
            .await?;
        if let Some(data) = &mut view.data {
            data.requests = Some(log.list());
            self.hold_answers(&log, data.evidence.as_deref(), &view.report);
        }
        Ok(view)
    }

    /// Holds, under the trace's evidence id, the answers its log kept that name a transaction
    /// of its report (ADR-0072); the rest are let go here.
    pub(crate) fn hold_answers(
        &self,
        log: &ct_providers::RequestLog,
        evidence: Option<&str>,
        report: &impl serde::Serialize,
    ) {
        let (Some(id), Some(kept)) = (evidence, log.take_answers()) else {
            return;
        };
        let held = off_the_async_workers(|| answers::hold(kept, &answers::report_names(report)));
        self.evidence.set_answers(id, held);
    }

    /// The answers as received that name any of `txs`, of a trace of this run (ADR-0072): for
    /// the evidence bundle, only when its user asks for them. An answer holding a key saved in
    /// Settings is dropped here as well (counted in `withheld`).
    pub fn trace_answers(&self, req: TraceAnswersRequest) -> Result<TraceAnswersView> {
        let Some(held) = self.evidence.answers(req.evidence.trim()) else {
            return Ok(TraceAnswersView::default());
        };
        let wanted: std::collections::BTreeSet<String> =
            req.txs.iter().map(|t| answers::tx_name(t)).collect();
        let saved = self.settings.load();
        let keys: Vec<&str> = [
            &saved.alchemy_key,
            &saved.infura_key,
            &saved.trongrid_key,
            &saved.fastnear_key,
            &saved.blockscout_key,
        ]
        .into_iter()
        .filter_map(|k| k.as_deref())
        .collect();
        let mut view = TraceAnswersView {
            held: true,
            answers: Vec::new(),
            not_kept: held.not_kept,
            withheld: held.withheld,
        };
        // Both shells call this off the async workers (it encodes up to a trace's limit).
        for a in &held.answers {
            let names: Vec<String> = a
                .names
                .iter()
                .filter(|n| wanted.contains(*n))
                .cloned()
                .collect();
            if names.is_empty() {
                continue;
            }
            if answers::holds_key(&a.body, &keys) {
                view.withheld += 1;
                continue;
            }
            view.answers.push(AnswerView {
                sha256: a.sha256.clone(),
                host: a.host.clone(),
                base64: answers::base64(&a.body),
                names,
            });
        }
        Ok(view)
    }

    async fn account_trace_run(
        &self,
        provider: &dyn AccountProvider,
        tip: &dyn AccountProvider,
        req: AccountTraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<AccountTraceView> {
        use ct_trace::account::{AccountTraceConfig, trace_account};
        let chain = req.chain;
        let units = |s: &Option<String>, what: &str| -> Result<Option<u128>> {
            match s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                None => Ok(None),
                Some(v) => v.parse::<u128>().map(Some).map_err(|_| {
                    ServiceError::invalid(format!("{what} must be a whole number of base units"))
                }),
            }
        };
        let seed = remake::account_seed(&req)?;
        // A trace that goes on from an earlier one starts in the middle of a path: the
        // look-alike check belongs to the first one.
        let check_lookalike = req.continued_from.is_none().then(|| seed.clone());
        let defaults = AccountTraceConfig::default();
        let config = AccountTraceConfig {
            direction: req.direction,
            max_hops: req.max_hops.unwrap_or(defaults.max_hops).clamp(1, 100),
            max_addresses: req
                .max_addresses
                .unwrap_or_else(|| seed.usual_addresses())
                .clamp(1, 2_000),
            max_history: req
                .max_history
                .unwrap_or(defaults.max_history)
                .clamp(10, 100_000),
            min_amount: units(&req.min_units, "The minimum")?,
            rule: req.rule.unwrap_or_default(),
            check_addresses: req.check_addresses.unwrap_or(true),
            // A share of 0 is passed on (and refused), never read as "the whole transfer".
            seed_share: units(&req.share_units, "The share to follow")?,
            mixed_in: req
                .mixed_in
                .as_deref()
                .map(|m| normalize_tx_hash(chain, m))
                .transpose()?,
            continued_from: req
                .continued_from
                .as_deref()
                .map(|t| normalize_account_trail(chain, t))
                .transpose()?,
            as_of_height: req.as_of_height,
            ..defaults
        };
        if let Some(h) = req.as_of_height {
            check_as_of(h, provider.tip_height().await.ok())?;
        }
        let labels = self.labels();
        // Everything the trace reads is kept, so its facts can be verified (ADR-0016).
        // The source it reads (Alchemy for Ethereum): verification checks its facts
        // against other sources only.
        let history_source = provider.history_source();
        // What it will ask for next is fetched while it waits, at the sources' own pace.
        let ahead = ct_providers::account_ahead::AccountReadAhead::new(provider);
        let recorder = ct_trace::account::testing::AccountRecorder::new(&ahead);
        // Every label looked up is kept with the recording: a replay reads them from it.
        let recorded_labels = recorder.labels(&labels.index);
        let mut report = trace_account(&recorder, &recorded_labels, seed, config, progress).await?;
        // The last lookups (bridge arrivals, the look-alike check) are said as such: the page
        // would otherwise go on showing the trace's last request.
        progress(Progress {
            txs_examined: report.stats.histories,
            pending: 0,
            leads: report.leads.len(),
            checking: None,
            reading: Some(ct_trace::Reading::Finishing),
            seconds_left: None,
            percent: None,
            waiting: None,
            to_read: None,
            wallets: None,
        });
        // USDC a contract passed on into Circle's CCTP in the transaction that paid it (ADR-0117).
        ct_trace::account::read_passed_on(&mut report, &recorder, &recorded_labels).await;
        // Each deposit a bridge recorded, looked up on the chain it went to (ADR-0026), and each
        // withdrawal from a rollup on Ethereum (ADR-0027).
        let arrivals = match &self.arrivals {
            Some(reader) if !ct_trace::account::arrival_chains(chain).is_empty() => {
                ct_trace::account::read_arrivals(&mut report, reader.as_ref()).await
            }
            _ => Vec::new(),
        };
        let graph = ct_trace::account::graph::build(&report);
        // Whether the address the trace starts at looks like one its payer dealt with before
        // (ADR-0059); the transactions it names go into the trace's record.
        let lookalike = match &check_lookalike {
            Some(seed) => lookalike::at_seed(&recorder, seed, req.as_of_height).await,
            None => None,
        };
        // Whether a busy end no label names paid its own first payments into one exchange's
        // listed wallets (ADR-0100): one page each, read beside the trace's record.
        let mut pays_into =
            pays_into::at_busy_ends(provider, &labels, &report, req.as_of_height).await;
        // Whose deposit address an unnamed end on Tron possibly is, by who pays its fees
        // (ADR-0150): one page each; the loans join the trace's facts below.
        let mut fee_payer = fee_payer::at_ends(provider, &labels, &report, req.as_of_height).await;
        fee_payer::agree(&mut fee_payer, &mut pays_into);
        // Payments into a service that swaps across chains and what it paid out for them
        // (ADR-0104, ADR-0125).
        let swaps = match &self.swap_records {
            Some(records) if req.as_of_height.is_none() => {
                swaps::of_account(&self.swap_readers(records), &labels, &report, now_secs()).await
            }
            _ => Vec::new(),
        };
        let generated_at = now_secs();
        let tip_height = tip.tip_height().await.ok();
        // One that stood in is named too (ADR-0193).
        let read_from = recorder.read_from();
        let mut recording = recorder.into_recording();
        fee_payer::keep(&mut recording, &fee_payer);
        // Payments into FixedFloat or SideShift and what was possibly paid out for them
        // (ADR-0134): beside the report, not as of an earlier block.
        let payout_matches = if req.as_of_height.is_none() {
            let found = payout_match::account_deposits(&labels, &report, &recording);
            let stopped = || provider.stopped();
            let readers = self.payout_readers(&stopped);
            payout_match::notes(&readers, &labels, found, now_secs()).await
        } else {
            Vec::new()
        };
        // What the trace read about its start address says whether that address is itself a
        // busy wallet (ADR-0066); the trace followed it either way.
        let busy_start =
            busy_start::at_start(&report, recording.accounts.get(report.seed_to.as_str()));
        // Who got the other coin of a swap that did not pay the sender back.
        let swap_payees = swap_payees::found(&labels.index, &report, &recording.txs);
        // Who paid the start, where it was more than the one address the report names.
        let start_payers = start_payment::account_payers(&report, &recording.txs);
        // No history holds a movement after this block; how far each one read to its end is
        // complete is its last page's `complete_to`, read before the page (ADR-0088): a tip read
        // now is later than a busy address's history read minutes ago.
        recording.tip_height = req.as_of_height.or(tip_height);
        recording.history_source = Some(history_source);
        recording.tx_source = Some(provider.name().to_string());
        recording.arrivals = arrivals;
        recording.relayed = swaps::relay_links(chain, &swaps);
        let evidence = self.evidence.put(evidence::Evidence::Account { recording });
        // What a check of its answer only checks (ADR-0093).
        self.evidence
            .set_answer(&evidence, verify::answer_facts(&report));
        let data = TraceData {
            app_version: app_version(),
            build: app_build(),
            chain,
            source: read_from,
            tip_height,
            cached: self.cache_path.is_some(),
            labels: self.label_data(&labels),
            as_of_height: req.as_of_height,
            evidence: Some(evidence),
            requests: None,
        };
        let label_notes = label_notes::account(&labels, &report);
        Ok(AccountTraceView {
            report,
            graph,
            generated_at,
            data: Some(data),
            lookalike,
            busy_start,
            label_notes,
            pays_into,
            fee_payer,
            swap_payees,
            swaps,
            payout_matches,
            start_payers,
        })
    }
}
