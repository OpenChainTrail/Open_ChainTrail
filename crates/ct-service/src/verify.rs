//! "Verify facts" (ADR-0015/0016) and the settings it uses: every fact a trace read, checked
//! live against independent sources, never through the cache.

use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::Chain;
use ct_providers::ProviderError;
use ct_trace::Progress;
use ct_trace::account::testing::AccountRecording;
use ct_verify::account::FactSource;
use ct_verify::account::eth::{EthRpc, is_alchemy_key, is_infura_key};
use ct_verify::account::tron::TronNode;
use ct_verify::btc::{EsploraProofs, ProofSource, verify_recording_with};
use ct_verify::{AnswerFacts, CheckScope};

use crate::check_time::{self, Clock};
use crate::error::{ErrorKind, Result, ServiceError};
use crate::evidence::Evidence;
use crate::views::{
    CheckPlanView, SetAlchemyKeyRequest, SetBlockscoutKeyRequest, SetFastNearKeyRequest,
    SetInfuraKeyRequest, SetTronKeyRequest, SettingsView, VerificationView, VerifyRequest,
};
use crate::{AppService, now_secs, off_the_async_workers};

/// Shown with Ethereum results when no Infura key is set: why older facts are not verified.
pub const NO_INFURA_KEY: &str = "Ethereum facts are checked against Infura, which needs your free Infura key (add it in Settings): without it only the free public node checks them, which keeps receipts for about a week and sees no internal transfers or whole histories";

/// What an imported trace that passed Verify facts here is: the facts were checked, the
/// result shown is the file's, never re-made here (audit LA-6; the UI's `IMPORTED_CHECKED`).
pub const IMPORTED_CHECKED: &str = "its facts were checked here; its result is the file's";

/// A note on a saved trace's check that its case's activity log did not record (audit ER-8).
pub const ACTIVITY_LOG_NOT_WRITTEN: &str = "This check could not be written to the case's activity log, so the case report may still show an earlier check of this trace as its latest. Verify facts again to record it.";

/// The gap stated when the facts kept with a saved trace do not hold the transaction the
/// trace starts at (none at all, or those of another trace).
pub const FACTS_OF_ANOTHER_TRACE: &str = "the facts kept with this saved trace are not those of its result (they do not hold the transaction it starts at), so its result was not checked: run the trace again to check it";

/// Whether the facts kept with a saved trace hold the transaction its request starts at. It
/// does not show that the result was made from these facts, only rules out an empty record
/// and another trace's.
pub(crate) fn evidence_fits(evidence: &Evidence, request: &serde_json::Value) -> bool {
    let bare = |id: &str| {
        let id = id.trim();
        id.strip_prefix("0x")
            .or_else(|| id.strip_prefix("0X"))
            .unwrap_or(id)
            .to_ascii_lowercase()
    };
    let holds = |field: &str, mut ids: &mut dyn Iterator<Item = &String>| {
        request[field]
            .as_str()
            .map(bare)
            .filter(|seed| !seed.is_empty())
            .is_some_and(|seed| (&mut ids).any(|id| bare(id) == seed))
    };
    match evidence {
        Evidence::Bitcoin { recording } => holds("txid", &mut recording.txs.keys()),
        Evidence::Account { recording } => holds("hash", &mut recording.txs.keys()),
    }
}

/// The activity log's sentence for a check of a saved trace's facts. `before_saving`: the
/// check ran on the trace before it was saved into the case (the same facts are kept with it).
pub(crate) fn facts_checked_text(
    trace: &str,
    t: &crate::evidence::CheckTally,
    before_saving: bool,
) -> String {
    // Never to be read as the full check (ADR-0093).
    let facts = match t.scope {
        CheckScope::Payment => {
            "The payment and the address paid only (not the answer) of saved trace"
        }
        CheckScope::Answer => "Facts behind the answer only (not every fact) of saved trace",
        CheckScope::All => "Facts of saved trace",
    };
    let what = if before_saving {
        format!("{facts} {trace} checked before it was saved")
    } else {
        format!("{facts} {trace} checked")
    };
    if t.wrong > 0 {
        format!("{what}: {} wrong (do not rely on it)", t.wrong)
    } else if t.differs {
        format!(
            "{what}: its result is not the one its facts give, made again from them (do not rely on it)"
        )
    } else if t.passed {
        format!("{what}: all verified, none wrong")
    } else if t.answer_passed {
        format!(
            "{what}: all verified, none wrong; the full check of every fact the trace read was not run"
        )
    } else if t.stopped && t.confirmed > 0 {
        format!("{what}: stopped before the check finished; none wrong in what it had checked")
    } else if t.confirmed == 0 {
        // Never "none wrong" of facts nobody could check.
        format!("{what}: no fact could be checked, so its facts are not checked")
    } else {
        format!(
            "{what}: none wrong, but not everything could be checked ({} not verified, {} kinds of fact not checked yet)",
            t.unverified, t.gaps
        )
    }
}

/// The "facts verified" entry the case report reads a trace's latest check from.
pub(crate) fn facts_checked_entry(
    trace: &str,
    text: String,
    t: &crate::evidence::CheckTally,
) -> crate::cases::ActivityEntry {
    crate::cases::ActivityEntry::new(
        crate::cases::ActivityKind::FactsVerified,
        format!("trace:{trace}"),
        text,
    )
    .with_data(serde_json::json!({
        "passed": t.passed,
        "confirmed": t.confirmed,
        "wrong": t.wrong,
        "unverified": t.unverified,
        "gaps": t.gaps,
        "verified_at": t.verified_at,
        "result_differs": t.differs,
        "scope": t.scope,
        "answer_passed": t.answer_passed,
        "stopped": t.stopped,
    }))
}

/// The facts an account trace's answer rests on (ADR-0093): the transaction it starts from,
/// every transaction of the routes its result shows (each transfer drawn, each lead's route and
/// the transfer that reached it), and the addresses on those routes (each transfer's ends, each
/// lead's address). A quick check checks these and no others.
pub(crate) fn answer_facts(report: &ct_trace::account::AccountTraceReport) -> AnswerFacts {
    let mut a = AnswerFacts::default();
    a.payment_txs.insert(report.seed_tx.clone());
    a.paid.insert(report.seed_to.to_string());
    for s in &report.starts {
        a.payment_txs.insert(s.tx.clone());
        a.paid.insert(s.to.to_string());
    }
    a.txs.clone_from(&a.payment_txs);
    a.addresses.clone_from(&a.paid);
    for f in &report.flows {
        a.txs.insert(f.tx_hash.clone());
        a.addresses.insert(f.from.to_string());
        a.addresses.insert(f.to.to_string());
    }
    for l in &report.leads {
        a.txs.extend(l.path.iter().cloned());
        a.txs.extend(l.tx_hash.iter().cloned());
        a.addresses.extend(l.address.iter().map(|x| x.to_string()));
    }
    a
}

/// The same of a Bitcoin trace: its start, every transaction of the routes its result shows and
/// the addresses on them. Where those transactions' outputs went is checked with them.
///
/// Backward, a source is named by the transaction that funded the route, which the trace does
/// not read where it ends there (a labelled address, a limit): one not in `recording` is no fact
/// it read. The coin itself is checked with the transaction that spends it, whose proof reads
/// the funding transaction's own bytes.
pub(crate) fn bitcoin_answer_facts(
    report: &ct_trace::TraceReport,
    recording: &ct_trace::testing::Recording,
) -> AnswerFacts {
    let mut a = AnswerFacts::default();
    for o in &report.seed_outputs {
        a.payment_txs.insert(o.txid.clone());
        a.paid.extend(o.address.iter().map(|x| x.to_string()));
    }
    a.txs.clone_from(&a.payment_txs);
    a.addresses.clone_from(&a.paid);
    for f in &report.flows {
        a.txs.insert(f.txid.clone());
        let ends = f.from.iter().chain(&f.to);
        a.addresses.extend(ends.map(|x| x.to_string()));
    }
    for l in &report.leads {
        a.txs.extend(l.path.iter().cloned());
        a.addresses.extend(l.address.iter().map(|x| x.to_string()));
    }
    if report.direction == ct_trace::Direction::Backward {
        for t in report.leads.iter().filter_map(|l| l.txid.as_ref()) {
            if !recording.txs.contains_key(t) {
                a.txs.remove(t);
            }
        }
    }
    a
}

/// The facts the answer of a saved trace's result rests on; `None`: it cannot be read.
fn saved_answer(evidence: &Evidence, view: &serde_json::Value) -> Option<AnswerFacts> {
    let report = view["report"].clone();
    match evidence {
        Evidence::Bitcoin { recording } => serde_json::from_value(report)
            .ok()
            .map(|r| bitcoin_answer_facts(&r, recording)),
        Evidence::Account { .. } => serde_json::from_value(report)
            .ok()
            .map(|r| answer_facts(&r)),
    }
}

/// The chain a record's facts are of, and the work of checking them (`answer`: only those),
/// in about one request a unit.
fn check_work(evidence: &Evidence, answer: Option<&AnswerFacts>) -> (Chain, u64) {
    match evidence {
        // Two sources are asked (`verify_trace_run`).
        Evidence::Bitcoin { recording } => {
            (Chain::Bitcoin, ct_verify::btc::work(recording, answer, 2))
        }
        Evidence::Account { recording } => (
            recording.chain.unwrap_or(Chain::Ethereum),
            ct_verify::account::work(recording, answer),
        ),
    }
}

/// How often a running check's progress is told again while nothing in it moves.
const TELL_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether an Alchemy key may ask about Tron, which its owner switches on by app; a node that does not
/// answer now does not say it may not.
async fn alchemy_has_tron(key: &str) -> bool {
    let keys = ct_providers::HostKeys::default();
    ct_providers::set_alchemy_tron_key(&keys, Some(key.to_string()));
    match ct_providers::http_client_with_keys(keys) {
        Ok(http) => {
            let node = TronNode::alchemy(std::sync::Arc::new(http));
            !matches!(node.answers().await, Err(ProviderError::Rejected { .. }))
        }
        Err(_) => true,
    }
}

/// The sources an account trace on `chain` is checked against, with the user's keys.
async fn second_sources(
    chain: Chain,
    settings: &crate::settings::Settings,
    host_keys: &ct_providers::HostKeys,
    http: ct_providers::HttpClient,
) -> Result<Vec<Box<dyn FactSource>>> {
    let mut sources: Vec<Box<dyn FactSource>> = Vec::new();
    match chain {
        Chain::Tron => {
            sources.push(Box::new(TronNode::trongrid(http.clone())));
            // Another company's node (ADR-0179).
            sources.push(Box::new(TronNode::second(http, host_keys).await));
        }
        Chain::Ethereum => {
            // Infura checks traces read from Alchemy (ADR-0023); Alchemy checks
            // those read before (never facts a source gave itself, `account/check/`).
            if let Some(k) = &settings.infura_key {
                sources.push(Box::new(
                    EthRpc::infura(k.clone(), http.clone())
                        .with_names(std::sync::Arc::new(http.clone())),
                ));
            }
            if let Some(k) = &settings.alchemy_key {
                sources.push(Box::new(EthRpc::alchemy(k.clone(), http.clone())));
            }
            sources.push(Box::new(EthRpc::publicnode(http)));
        }
        // Rollups: Infura's node for the chain, the only second source (ADR-0026).
        Chain::Arbitrum | Chain::Optimism | Chain::Base => {
            let Some(k) = &settings.infura_key else {
                return Err(ServiceError::invalid(format!(
                    "Verify facts checks {} traces against Infura, which needs your free Infura key: add it in Settings",
                    chain.display_name()
                )));
            };
            let infura = EthRpc::infura_on(chain, k.clone(), http.clone())
                .ok_or_else(|| ServiceError::internal("no Infura node for the chain"))?;
            sources.push(Box::new(infura.with_names(std::sync::Arc::new(http))));
        }
        Chain::Bitcoin => {
            return Err(ServiceError::internal(
                "a Bitcoin trace kept as an account trace",
            ));
        }
    }
    Ok(sources)
}

impl AppService {
    /// Check every fact a trace read against independent sources. Progress counts facts
    /// checked (`txs_examined`) and left (`pending`); `stop` ends it early (what was not
    /// checked is then a gap, so it does not pass).
    pub async fn verify_trace(
        &self,
        req: VerifyRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<VerificationView> {
        let _work = self.work();
        // Every request the check sends is noted for the evidence bundle (ADR-0060).
        let log = ct_providers::RequestLog::new();
        let run = self.verify_trace_run(req, &log, progress, stop);
        let mut v = ct_providers::with_request_log(&log, run).await?;
        v.requests = Some(log.list());
        Ok(v)
    }

    /// The latest "Verify facts" of a trace of this app run, as it ended: a page opened again
    /// (a reload, the trace's link) shows it and every export from it says it. `None`: not
    /// checked in this run, or no longer held. Of a saved trace: the check kept beside it, only
    /// while its files are the ones that were checked (`cases/kept_check.rs`).
    pub fn verify_recall(&self, req: VerifyRequest) -> Option<VerificationView> {
        match (&req.case, &req.trace, &req.evidence) {
            // Reads and hashes the saved files: not on a worker the other requests need.
            (Some(case), Some(trace), _) => {
                off_the_async_workers(|| self.case_store().ok()?.kept_check(case, trace))
            }
            (None, _, Some(id)) => self.evidence.verification(id).map(|v| (*v).clone()),
            _ => None,
        }
    }

    /// The facts kept for a trace, as the evidence file's text (the evidence bundle's data
    /// record, ADR-0060): of a trace of this app run, or of a trace saved in a case.
    pub fn trace_evidence(&self, req: VerifyRequest) -> Result<crate::views::EvidenceTextView> {
        let bytes = match (&req.case, &req.trace, &req.evidence) {
            (Some(case), Some(trace), _) => self
                .case_store()?
                .read_evidence(case, trace)?
                .map(|b| Evidence::from_file(&b).map_err(|e| unreadable_record(&e)))
                .transpose()?
                .map(std::sync::Arc::new),
            (_, _, Some(id)) => self.evidence.get(id),
            _ => return Err(ServiceError::invalid("say which trace's facts to read")),
        };
        // It is handed to others: its names without where they come from (ADR-0170).
        let bytes = bytes.map(|e| crate::quiet::evidence(&e).to_file());
        // No record (an older saved trace, or the app was restarted): the bundle says so.
        let text = bytes
            .map(String::from_utf8)
            .transpose()
            .map_err(|_| unreadable_record("it is not text"))?;
        Ok(crate::views::EvidenceTextView { text })
    }

    /// The facts to check: a saved trace's record, or that of a trace of this app run.
    fn evidence_of(&self, req: &VerifyRequest) -> Result<std::sync::Arc<Evidence>> {
        match (&req.case, &req.trace, &req.evidence) {
            // Reading and parsing a saved record may take a while (a large trace, a case
            // lock): not on a worker the other requests need (audit PERF-9).
            (Some(case), Some(trace), _) => off_the_async_workers(|| -> Result<_> {
                let bytes = self.case_store()?.read_evidence(case, trace)?.ok_or_else(|| {
                    ServiceError::new(
                        ErrorKind::NotFound,
                        "This saved trace has no record of the facts it read (it was saved before OpenChainTrail kept them, or after the app was restarted). Run it again to verify it.",
                    )
                })?;
                Ok(std::sync::Arc::new(
                    Evidence::from_file(&bytes).map_err(|e| unreadable_record(&e))?,
                ))
            }),
            (_, _, Some(id)) => self.evidence.get(id).ok_or_else(|| {
                ServiceError::new(
                    ErrorKind::NotFound,
                    "The facts this trace read are no longer held (the app keeps those of its last 16 traces until it closes; a trace saved in a case keeps them). Run it again to verify it.",
                )
            }),
            _ => Err(ServiceError::invalid("say which trace to verify")),
        }
    }

    /// How long a check of this trace's facts takes, before it starts (ADR-0093): every fact,
    /// and, where that is much less work, only those its answer rests on. No request is sent.
    pub fn verify_plan(&self, req: VerifyRequest) -> Result<CheckPlanView> {
        let evidence = self.evidence_of(&req)?;
        let (chain, work) = check_work(&evidence, None);
        let answer = match (&req.case, &req.trace, &req.evidence) {
            (Some(case), Some(trace), _) => {
                saved_answer(&evidence, &self.case_store()?.trace(case, trace)?.view)
                    .map(std::sync::Arc::new)
            }
            (_, _, Some(id)) => self.evidence.answer(id),
            _ => None,
        };
        let keyed = self.tron_keyed();
        let band = |w: u64| check_time::band(chain, keyed, w);
        let work_of = |a: &AnswerFacts| check_work(&evidence, Some(a)).1;
        let much_less = |less: u64, more: u64| less.saturating_mul(2) <= more;
        let payment = answer.as_ref().map(|a| work_of(&a.payment()));
        let answer = answer.map(|a| work_of(&a)).filter(|w| much_less(*w, work));
        let shortest = answer.unwrap_or(work);
        let payment = payment
            .filter(|w| much_less(*w, shortest) && band(shortest).high > check_time::AT_ONCE);
        let all = band(work);
        Ok(CheckPlanView {
            all,
            answer: answer.map(band),
            payment: payment.map(band),
            with_keys: check_time::with_keys(chain, keyed, work, all),
        })
    }

    async fn verify_trace_run(
        &self,
        req: VerifyRequest,
        log: &ct_providers::RequestLog,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<VerificationView> {
        let evidence = self.evidence_of(&req)?;
        // A saved trace: the facts kept with it must be those its result was made from, at
        // least the transaction it starts at (an imported case file brings both, apart).
        let saved = match (&req.case, &req.trace) {
            (Some(case), Some(trace)) => Some(off_the_async_workers(|| {
                self.case_store()?.trace(case, trace)
            })?),
            _ => None,
        };
        // What this check will be of, read before it starts: it may run for minutes.
        let checked_of = match (&req.case, &req.trace) {
            (Some(case), Some(trace)) => {
                off_the_async_workers(|| self.case_store()?.checked_of(case, trace))?
            }
            _ => None,
        };
        let fits = saved
            .as_ref()
            .is_none_or(|s| evidence_fits(&evidence, &s.request));
        let http = self.http()?;
        let answer = self.answer_to_check(&req, &evidence, saved.as_ref())?;
        let (chain, _) = check_work(&evidence, answer.as_deref());
        let clock = std::sync::Mutex::new(Clock::start(
            chain,
            self.tron_keyed(),
            log.clone(),
            progress,
        ));
        let clock = || clock.lock().unwrap_or_else(|e| e.into_inner());
        let mut on_progress = |p: ct_verify::Progress| clock().report(p);
        let verified_at = now_secs();
        let check = self.check_facts(
            &evidence,
            http,
            answer.as_deref(),
            verified_at,
            &mut on_progress,
            stop,
        );
        // Told again each second while the check waits, so a page can say what for.
        let mut check = std::pin::pin!(check);
        let mut v = loop {
            match tokio::time::timeout(TELL_EVERY, &mut check).await {
                Ok(v) => break v?,
                Err(_) => {
                    clock().tell();
                    if stop.load(Ordering::Relaxed) {
                        // Nothing more is asked or waited for: a busy source's pause is minutes.
                        log.stop();
                    }
                }
            }
        };
        // What was being asked when the person stopped was not checked: the gap says how far the
        // check got, and a fact given up on half-way is no finding.
        v.findings.retain(|f| {
            f.severity != ct_verify::Severity::Unverified
                || !f.detail.contains(&ProviderError::Cancelled.to_string())
        });
        if !fits {
            // Not "all verified", and an imported trace keeps its mark: what was checked is
            // not what this trace shows.
            v.gaps.push(FACTS_OF_ANOTHER_TRACE.into());
        }
        // A saved trace's result made again from its facts (ADR-0088 part B): a result the
        // facts do not give is said so, never passed. A trace of this run was made here.
        if let Some(saved) = &saved {
            v.remade = Some(if fits {
                crate::remake::remake(&evidence, saved, &self.labels()).await
            } else {
                ct_verify::Remade::NotRemade {
                    why: "its kept facts are not those of its result".into(),
                }
            });
        }
        let tally = crate::evidence::CheckTally::of(&v);
        // Kept with the check wherever it is kept, for the evidence bundle.
        v.requests = Some(log.list());
        self.record_check(&req, &tally, &mut v)?;
        if let (Some(case), Some(trace), Some(of)) = (&req.case, &req.trace, &checked_of) {
            let kept = off_the_async_workers(|| self.case_store()?.keep_check(case, trace, of, &v));
            if let Err(e) = kept {
                // The result is shown and logged all the same; a report would check again.
                tracing::warn!("a check of a saved trace was not kept: {}", e.message);
            }
        }
        Ok(v)
    }

    /// The facts to check where only those of the answer are asked for (ADR-0093), named from the
    /// trace's result: a saved trace's, or one of this run's kept with its facts.
    fn answer_to_check(
        &self,
        req: &VerifyRequest,
        evidence: &Evidence,
        saved: Option<&crate::cases::CaseTraceView>,
    ) -> Result<Option<std::sync::Arc<AnswerFacts>>> {
        Ok(match req.scope {
            CheckScope::All => None,
            scope => {
                let held = match saved {
                    Some(s) => saved_answer(evidence, &s.view).map(std::sync::Arc::new),
                    None => req
                        .evidence
                        .as_deref()
                        .and_then(|id| self.evidence.answer(id)),
                };
                let held = held.ok_or_else(|| {
                    ServiceError::invalid(
                        "Checking only the answer's facts needs this trace's result, which is no longer held: check every fact instead",
                    )
                })?;
                Some(match scope {
                    CheckScope::Payment => std::sync::Arc::new(held.payment()),
                    _ => held,
                })
            }
        })
    }

    /// Every fact of `evidence` (or only the answer's) against its second sources.
    async fn check_facts(
        &self,
        evidence: &Evidence,
        http: ct_providers::HttpClient,
        answer: Option<&AnswerFacts>,
        verified_at: u64,
        on_progress: &mut (dyn FnMut(ct_verify::Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<VerificationView> {
        match evidence {
            Evidence::Bitcoin { recording } => {
                let a = EsploraProofs::mempool_space(http.clone());
                let b = EsploraProofs::blockstream(http);
                let sources: [&dyn ProofSource; 2] = [&a, &b];
                Ok(verify_recording_with(
                    recording,
                    recording.tip_height,
                    &sources,
                    verified_at,
                    on_progress,
                    stop,
                    answer,
                )
                .await)
            }
            Evidence::Account { recording } => {
                self.check_account(recording, http, answer, verified_at, on_progress, stop)
                    .await
            }
        }
    }

    /// An account trace's facts, and those of its bridges' arrivals on the other chains.
    async fn check_account(
        &self,
        recording: &AccountRecording,
        http: ct_providers::HttpClient,
        answer: Option<&AnswerFacts>,
        verified_at: u64,
        on_progress: &mut (dyn FnMut(ct_verify::Progress) + Send),
        stop: &AtomicBool,
    ) -> Result<VerificationView> {
        let chain = recording.chain.unwrap_or(Chain::Ethereum);
        let settings = self.settings.load();
        let sources = second_sources(chain, &settings, &self.host_keys, http).await?;
        let refs: Vec<&dyn FactSource> = sources.iter().map(|s| s.as_ref()).collect();
        let mut v = ct_verify::account::verify_account_recording_with(
            recording,
            &refs,
            verified_at,
            on_progress,
            stop,
            answer,
        )
        .await;
        if chain == Chain::Ethereum && settings.infura_key.is_none() {
            v.gaps.push(NO_INFURA_KEY.into());
        }
        if !recording.arrivals.is_empty() {
            self.check_arrivals(recording, &settings.infura_key, &mut v, stop)
                .await?;
        }
        if !recording.relayed.is_empty() {
            let chains = ct_verify::account::relayed_check_chains(recording);
            let sources = self.infura_on(chains, &settings.infura_key)?;
            let refs: Vec<&dyn FactSource> = sources.iter().map(|s| s.as_ref()).collect();
            ct_verify::account::verify_relayed(recording, &refs, &mut v, stop).await;
        }
        Ok(v)
    }

    /// Infura's node for each of these chains; none without its key.
    fn infura_on(
        &self,
        chains: Vec<Chain>,
        infura_key: &Option<String>,
    ) -> Result<Vec<Box<dyn FactSource>>> {
        let mut nodes: Vec<Box<dyn FactSource>> = Vec::new();
        if let Some(k) = infura_key {
            for c in chains {
                if let Some(s) = EthRpc::infura_on(c, k.clone(), self.http()?) {
                    nodes.push(Box::new(s));
                }
            }
        }
        Ok(nodes)
    }

    /// Bridge arrivals, on Infura's node for each chain they reached (ADR-0026).
    async fn check_arrivals(
        &self,
        recording: &AccountRecording,
        infura_key: &Option<String>,
        v: &mut VerificationView,
        stop: &AtomicBool,
    ) -> Result<()> {
        let chains = ct_verify::account::arrival_check_chains(recording);
        let l2 = self.infura_on(chains, infura_key)?;
        let refs: Vec<&dyn FactSource> = l2.iter().map(|s| s.as_ref()).collect();
        ct_verify::account::verify_arrivals(recording, &refs, v, stop).await;
        Ok(())
    }

    /// Keeps the outcome of a check: with a held trace's facts, or in a saved trace's case.
    fn record_check(
        &self,
        req: &VerifyRequest,
        tally: &crate::evidence::CheckTally,
        v: &mut VerificationView,
    ) -> Result<()> {
        // A trace of this run: its check is kept with its facts, and goes into the case's
        // activity log when the trace is saved (a check before "Save to case" must not be
        // lost to the case report).
        if let (None, Some(id)) = (&req.case, &req.evidence) {
            // Already saved in this run: the check belongs in that case's log now, or the
            // case report would call a trace just verified "not verified".
            if !off_the_async_workers(|| self.record_check_where_saved(id, tally)) {
                v.notes.push(ACTIVITY_LOG_NOT_WRITTEN.into());
            }
            // Kept whole, for the page opened again and its exports (`verify_recall`).
            self.evidence.set_verification(id, v);
            off_the_async_workers(|| {
                for (case, trace) in self.evidence.saved(id) {
                    self.keep_check_of_run(id, &case, &trace, v);
                }
            });
        }
        // A saved trace's verification goes into its case's activity log (ADR-0036).
        if let (Some(case), Some(trace)) = (&req.case, &req.trace) {
            let text = facts_checked_text(trace, tally, false);
            // The log and the mark wait for the case's lock: off the async workers.
            let logged = off_the_async_workers(|| -> Result<bool> {
                // An imported trace that passes: its facts were checked here, the result it
                // shows is still the file's (audit LA-6).
                let imported = v.passed()
                    && self
                        .case_store()?
                        .get(case)
                        .is_ok_and(|c| c.traces.iter().any(|t| &t.id == trace && t.imported));
                let text = if imported {
                    format!("{text} (imported trace: {IMPORTED_CHECKED})")
                } else {
                    text
                };
                let logged = self
                    .case_store()?
                    .log_locked(case, facts_checked_entry(trace, text, tally));
                if v.passed() {
                    self.case_store()?.mark_checked(case, trace)?;
                }
                Ok(logged)
            })?;
            if !logged {
                // The case report takes a trace's latest check from this log (audit ER-8).
                v.notes.push(ACTIVITY_LOG_NOT_WRITTEN.into());
            }
        }
        Ok(())
    }

    /// Keeps a check of a trace of this run beside its saved copy, where that copy is the result
    /// made here with the facts read here, unchanged.
    pub(crate) fn keep_check_of_run(
        &self,
        evidence: &str,
        case: &str,
        trace: &str,
        v: &VerificationView,
    ) {
        let kept = (|| -> Result<()> {
            let store = self.case_store()?;
            let Some(of) = store.checked_of(case, trace)? else {
                return Ok(());
            };
            let facts = self.evidence.get(evidence).map(|e| e.to_file());
            if facts.is_some_and(|f| ct_providers::sha256_hex(&f) == of.facts)
                && self.recent.made(evidence, &store.trace(case, trace)?.view)
            {
                store.keep_check(case, trace, &of, v)?;
            }
            Ok(())
        })();
        if let Err(e) = kept
            && e.kind != ErrorKind::NotFound
        {
            tracing::warn!("a check of a saved trace was not kept: {}", e.message);
        }
    }

    /// Records a check of a held trace's facts in every case the trace was saved into during
    /// this run (a saved trace that was removed since is skipped). `false`: a case's activity
    /// log could not be written.
    pub(crate) fn record_check_where_saved(
        &self,
        evidence: &str,
        tally: &crate::evidence::CheckTally,
    ) -> bool {
        let mut all = true;
        for (case, trace) in self.evidence.saved(evidence) {
            let Ok(store) = self.case_store() else {
                return false;
            };
            // The trace may have been removed from the case, or the case deleted.
            if !store
                .get(&case)
                .is_ok_and(|c| c.traces.iter().any(|t| t.id == trace))
            {
                continue;
            }
            let text = facts_checked_text(&trace, tally, false);
            all &= store.log_locked(&case, facts_checked_entry(&trace, text, tally));
        }
        all
    }

    /// Ethereum read from Alchemy, and Tron checked there, with this key from now on (`None`: no key).
    fn set_alchemy_key(&self, key: Option<String>) {
        ct_providers::set_alchemy_tron_key(&self.host_keys, key.clone());
        *self.alchemy_key.write().unwrap_or_else(|e| e.into_inner()) = key;
    }

    /// Whether TronGrid's and Alchemy's keys are set: the hosts of a Tron check then answer faster (ADR-0020), which
    /// the time a check says counts on.
    fn tron_keyed(&self) -> bool {
        let s = self.settings.load();
        s.trongrid_key.is_some() && s.alchemy_key.is_some()
    }

    /// The settings, without the key itself.
    pub fn settings_get(&self) -> SettingsView {
        let s = self.settings.load();
        let kept = self.settings.keys_kept();
        // The keychain answered after this program had started without the keys: from now on they
        // are used, and not only said to be there.
        if kept.problem.is_none() && self.keys_late.swap(false, Ordering::Relaxed) {
            self.use_keys(&s);
        }
        SettingsView {
            alchemy_key_set: s.alchemy_key.is_some(),
            alchemy_key_end: s.alchemy_key.as_deref().map(key_end),
            alchemy_check: None,
            infura_key_set: s.infura_key.is_some(),
            infura_key_end: s.infura_key.as_deref().map(key_end),
            infura_check: None,
            trongrid_key_set: s.trongrid_key.is_some(),
            trongrid_key_end: s.trongrid_key.as_deref().map(key_end),
            trongrid_check: None,
            fastnear_key_set: s.fastnear_key.is_some(),
            fastnear_key_end: s.fastnear_key.as_deref().map(key_end),
            fastnear_check: None,
            blockscout_key_set: s.blockscout_key.is_some(),
            blockscout_key_end: s.blockscout_key.as_deref().map(key_end),
            blockscout_check: None,
            proxy: s.proxy.as_deref().map(ct_providers::proxy_for_display),
            proxy_in_use: ct_providers::configured_proxy()
                .as_deref()
                .map(ct_providers::proxy_for_display),
            proxy_unusable: ct_providers::configured_proxy_error().is_some(),
            proxy_pending: ct_providers::proxy_pending().is_some(),
            damaged_in: self.settings.damaged().map(|p| p.display().to_string()),
            keychain_name: crate::keychain::NAME.into(),
            keys_in_keychain: kept.in_keychain,
            keychain_problem: kept.problem.map(|p| p.to_string()),
            set_aside: None,
        }
    }

    /// Ask the keychain again for the saved keys, at the person's word (ADR-0172): it was locked,
    /// or opening it was refused, when OpenChainTrail started. The keys apply at once.
    pub fn settings_open_keychain(&self) -> Result<SettingsView> {
        self.settings.open_keychain()?;
        self.use_keys(&self.settings.load());
        Ok(self.settings_get())
    }

    fn use_keys(&self, s: &crate::settings::Settings) {
        self.set_alchemy_key(s.alchemy_key.clone());
        ct_providers::set_trongrid_key(&self.host_keys, s.trongrid_key.clone());
        ct_providers::set_near_key(&self.host_keys, s.fastnear_key.clone());
        ct_providers::set_blockscout_key(&self.host_keys, s.blockscout_key.clone());
    }

    /// Set a settings file that cannot be read aside, so that settings can be saved again. A run
    /// that began with it still sends nothing until the next start: whether a proxy was asked for
    /// is not known, and the person is told to save it again first.
    pub fn settings_set_aside(&self) -> Result<SettingsView> {
        let name = self.settings.set_aside()?;
        let mut v = self.settings_get();
        v.set_aside = Some(name);
        Ok(v)
    }

    /// Save the TronGrid key (optional, ADR-0020) after TronGrid accepts it; an empty key
    /// removes it. Traces and Verify facts send it from then on.
    pub async fn settings_set_trongrid_key(&self, req: SetTronKeyRequest) -> Result<SettingsView> {
        let key = req.key.trim();
        let check = if key.is_empty() {
            None
        } else {
            if !ct_providers::is_tron_key(key) {
                return Err(ServiceError::invalid(
                    "That does not look like a TronGrid API key (20 to 64 letters, digits, - or _; usually like 1a2b3c4d-…). Copy it from your TronGrid account's API keys page.",
                ));
            }
            // Tried with a client of its own, so a refused key is never sent by the app's.
            let keys = ct_providers::HostKeys::default();
            ct_providers::set_trongrid_key(&keys, Some(key.to_string()));
            let http = ct_providers::http_client_with_keys(keys)?;
            let url = "https://api.trongrid.io/wallet/getnowblock";
            Some(match http.get_text("TronGrid", url).await {
                Ok(_) => "TronGrid accepted the key.".to_string(),
                Err(ProviderError::Rejected { status, body, .. }) => {
                    return Err(ServiceError::invalid(format!(
                        "TronGrid refused this key (HTTP {status}: {body}). Nothing was saved."
                    )));
                }
                Err(e) => format!("Saved, but the key could not be tried now: {e}"),
            })
        };
        // The key was tried first: the settings are read again only now, under their lock,
        // so a key saved while this one was being tried is kept.
        let value = (!key.is_empty()).then(|| key.to_string());
        let s = self.settings.update(|s| s.trongrid_key = value)?;
        ct_providers::set_trongrid_key(&self.host_keys, s.trongrid_key);
        let mut v = self.settings_get();
        v.trongrid_check = check;
        Ok(v)
    }

    /// Save the FastNEAR key (optional, ADR-0125) after FastNEAR accepts it; an empty key
    /// removes it. The reader of NEAR's ledger sends it from then on.
    pub async fn settings_set_fastnear_key(
        &self,
        req: SetFastNearKeyRequest,
    ) -> Result<SettingsView> {
        let key = req.key.trim();
        let mut check = None;
        if !key.is_empty() {
            if !ct_providers::is_near_key(key) {
                return Err(ServiceError::invalid(
                    "That does not look like a FastNEAR API key (16 to 200 letters, digits, -, _ or .). Copy it from dashboard.fastnear.com.",
                ));
            }
            // Tried with a client of its own, as the Tron keys are.
            let keys = ct_providers::HostKeys::default();
            ct_providers::set_near_key(&keys, Some(key.to_string()));
            let near = ct_providers::NearLedger::new(ct_providers::http_client_with_keys(keys)?);
            check = Some(match near.answers().await {
                Ok(()) => "FastNEAR accepted the key.".to_string(),
                Err(ProviderError::Rejected { status, body, .. }) => {
                    return Err(ServiceError::invalid(format!(
                        "FastNEAR refused this key (HTTP {status}: {body}). Nothing was saved."
                    )));
                }
                Err(e) => format!("Saved, but the key could not be tried now: {e}"),
            });
        }
        let value = (!key.is_empty()).then(|| key.to_string());
        let s = self.settings.update(|s| s.fastnear_key = value)?;
        ct_providers::set_near_key(&self.host_keys, s.fastnear_key);
        let mut v = self.settings_get();
        v.fastnear_check = check;
        Ok(v)
    }

    /// Save the Blockscout key (optional, ADR-0189) after Blockscout accepts it; an empty key
    /// removes it. Ethereum is read with it while Alchemy does not answer.
    pub async fn settings_set_blockscout_key(
        &self,
        req: SetBlockscoutKeyRequest,
    ) -> Result<SettingsView> {
        let key = req.key.trim();
        let mut check = None;
        if !key.is_empty() {
            if !ct_providers::is_blockscout_key(key) {
                return Err(ServiceError::invalid(
                    "That does not look like a Blockscout API key. Copy it from dev.blockscout.com.",
                ));
            }
            // Tried with a client of its own, as the Tron keys are.
            let keys = ct_providers::HostKeys::default();
            ct_providers::set_blockscout_key(&keys, Some(key.to_string()));
            let http = ct_providers::http_client_with_keys(keys)?;
            check = Some(match ct_providers::check_blockscout_key(&http).await {
                Ok(()) => "Blockscout accepted the key.".to_string(),
                Err(ProviderError::Rejected { status, body, .. }) => {
                    return Err(ServiceError::invalid(format!(
                        "Blockscout refused this key (HTTP {status}: {body}). Nothing was saved."
                    )));
                }
                Err(e) => format!("Saved, but the key could not be tried now: {e}"),
            });
        }
        let value = (!key.is_empty()).then(|| key.to_string());
        let s = self.settings.update(|s| s.blockscout_key = value)?;
        ct_providers::set_blockscout_key(&self.host_keys, s.blockscout_key);
        let mut v = self.settings_get();
        v.blockscout_check = check;
        Ok(v)
    }

    /// Save the Alchemy key after Alchemy accepts it (an empty key removes it): a refused key
    /// is not saved; one that cannot be tried now (no network) is saved and the result says so.
    pub async fn settings_set_alchemy_key(
        &self,
        req: SetAlchemyKeyRequest,
    ) -> Result<SettingsView> {
        let key = key_from_paste(&req.key, "alchemy.com", "/v2/");
        if key.is_empty() {
            self.settings.update(|s| s.alchemy_key = None)?;
            self.set_alchemy_key(None);
            return Ok(self.settings_get());
        }
        if !is_alchemy_key(key) {
            return Err(ServiceError::invalid(
                "That does not look like an Alchemy API key (20 to 64 letters, digits, - or _). Copy it from dashboard.alchemy.com → your app → API Key.",
            ));
        }
        let http = ct_providers::default_http_client()?;
        let check = match EthRpc::alchemy(key.to_string(), http).check().await {
            Ok(block) => {
                let tron = if alchemy_has_tron(key).await {
                    ""
                } else {
                    " Tron is not switched on for it: in Alchemy's dashboard open your app, then Networks, and switch Tron on. Until then Tron payments are checked at a slower open source."
                };
                format!("Alchemy accepted the key (latest block {block}).{tron}")
            }
            Err(ProviderError::Rejected { status, body, .. }) => {
                return Err(ServiceError::invalid(format!(
                    "Alchemy refused this key (HTTP {status}: {body}). Nothing was saved."
                )));
            }
            Err(e) => format!("Saved, but the key could not be tried now: {e}"),
        };
        self.settings
            .update(|s| s.alchemy_key = Some(key.to_string()))?;
        self.set_alchemy_key(Some(key.to_string()));
        let mut v = self.settings_get();
        v.alchemy_check = Some(check);
        Ok(v)
    }

    /// Save the Infura key after Infura accepts it (an empty key removes it), as with
    /// Alchemy's.
    pub async fn settings_set_infura_key(&self, req: SetInfuraKeyRequest) -> Result<SettingsView> {
        let key = key_from_paste(&req.key, "infura.io", "/v3/");
        if key.is_empty() {
            self.settings.update(|s| s.infura_key = None)?;
            return Ok(self.settings_get());
        }
        if !is_infura_key(key) {
            return Err(ServiceError::invalid(
                "That does not look like an Infura API key (32 letters a-f and digits). Copy it from app.infura.io → your API key.",
            ));
        }
        let http = ct_providers::default_http_client()?;
        let check = match EthRpc::infura(key.to_string(), http).check().await {
            Ok(block) => format!("Infura accepted the key (latest block {block})."),
            Err(ProviderError::Rejected { status, body, .. }) => {
                return Err(ServiceError::invalid(format!(
                    "Infura refused this key (HTTP {status}: {body}). Nothing was saved."
                )));
            }
            Err(e) => format!("Saved, but the key could not be tried now: {e}"),
        };
        self.settings
            .update(|s| s.infura_key = Some(key.to_string()))?;
        let mut v = self.settings_get();
        v.infura_check = Some(check);
        Ok(v)
    }
}

/// The key in what was pasted (ADR-0042): the key itself, or the whole endpoint address the
/// provider's dashboard shows beside it (`https://eth-mainnet.g.alchemy.com/v2/<key>`,
/// `wss://mainnet.infura.io/ws/v3/<key>`), of which only the key is kept. Only an address on
/// the provider's own `domain` with the key after `marker` is taken apart; anything else is
/// kept as typed, so the key check refuses it with its own message.
/// A kept record of facts that cannot be read, in words that say what it means and what to do
///: never the reader's message alone.
fn unreadable_record(why: &str) -> ServiceError {
    ServiceError::invalid(if why.starts_with(crate::evidence::NEWER_RECORD) {
        format!("The record of the facts this trace read was {why}.")
    } else {
        format!(
            "The record of the facts this trace read is damaged or was changed outside OpenChainTrail ({why}), so its facts cannot be checked from it. Run the trace again and verify the new run; the saved result is not changed."
        )
    })
}

fn key_from_paste<'a>(pasted: &'a str, domain: &str, marker: &str) -> &'a str {
    let t = pasted.trim();
    let Some((scheme, rest)) = t.split_once("://") else {
        return t;
    };
    if !["https", "http", "wss", "ws"].contains(&scheme.to_ascii_lowercase().as_str()) {
        return t;
    }
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    if host != domain && !host.ends_with(&format!(".{domain}")) {
        return t;
    }
    // `path` has no leading slash: look for the marker without its first one.
    let marker = &marker[1..];
    let after = if let Some(p) = path.strip_prefix(marker) {
        p
    } else if let Some(at) = path.find(&format!("/{marker}")) {
        &path[at + 1 + marker.len()..]
    } else {
        return t;
    };
    let key = after.split(['/', '?', '#']).next().unwrap_or("");
    if key.is_empty() { t } else { key }
}

/// The last two characters of a key, as a reminder of which one is saved: enough to tell two
/// keys apart, and no more of a secret on the page than that.
fn key_end(k: &str) -> String {
    k.chars()
        .rev()
        .take(2)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ServiceConfig;
    use crate::cases::{CaseAddTraceRequest, CaseCreateRequest, TraceKind};
    use crate::views::TraceRequest;
    use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};

    fn service(dir: &std::path::Path) -> AppService {
        let t1 = tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 100_010_000)],
            &[(&addr(2), 100_000_000)],
        );
        AppService::with_provider(
            Box::new(MemoryBitcoin::new([t1])),
            ServiceConfig::in_folder(dir),
            None,
        )
        .unwrap()
    }

    #[test]
    fn an_unreadable_record_says_what_to_do() {
        let e =
            Evidence::from_file(b"{\"format\":\"chaintrail-evidence\",\"version\":1,").unwrap_err();
        let m = unreadable_record(&e).message;
        assert!(
            m.starts_with("The record of the facts this trace read is damaged or was changed outside OpenChainTrail (")
                && m.ends_with("Run the trace again and verify the new run; the saved result is not changed."),
            "{m}"
        );
        let newer = format!(
            r#"{{"format":"{}","version":999}}"#,
            crate::evidence::EVIDENCE_FORMAT
        );
        let m = unreadable_record(&Evidence::from_file(newer.as_bytes()).unwrap_err()).message;
        assert_eq!(
            m,
            "The record of the facts this trace read was written by a newer version of OpenChainTrail (format version 999); update OpenChainTrail to read it."
        );
    }

    #[test]
    fn a_pasted_endpoint_gives_its_key() {
        let k = "aB3dE5gH7jK9mN1pQ3sT5vX7zA9cE1gH";
        let a = |p: &str| key_from_paste(p, "alchemy.com", "/v2/").to_string();
        assert_eq!(a(k), k);
        assert_eq!(a(&format!("  {k}\n")), k);
        assert_eq!(a(&format!("https://eth-mainnet.g.alchemy.com/v2/{k}")), k);
        assert_eq!(a(&format!("wss://base-mainnet.g.alchemy.com/v2/{k}/")), k);
        assert_eq!(
            a(&format!("HTTPS://ETH-MAINNET.G.ALCHEMY.COM/v2/{k}?x=1")),
            k
        );
        // Not the provider's own host, or no key after the marker: kept as typed.
        let other = format!("https://alchemy.com.example.org/v2/{k}");
        assert_eq!(a(&other), other);
        assert_eq!(
            a("https://eth-mainnet.g.alchemy.com/v2/"),
            "https://eth-mainnet.g.alchemy.com/v2/"
        );
        let i = "0123456789abcdef0123456789abcdef";
        let f = |p: &str| key_from_paste(p, "infura.io", "/v3/").to_string();
        assert_eq!(f(&format!("https://mainnet.infura.io/v3/{i}")), i);
        assert_eq!(f(&format!("wss://mainnet.infura.io/ws/v3/{i}")), i);
        assert_eq!(f(&format!("https://arbitrum-mainnet.infura.io/v3/{i}")), i);
        assert_eq!(f(i), i);
    }

    async fn trace(s: &AppService) -> crate::views::TraceView {
        s.btc_trace(
            TraceRequest {
                more: Vec::new(),
                txid: txid(1),
                vout: Some(0),
                to: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_txs: None,
                min_sats: Some(1),
                check_addresses: Some(false),
                share_sats: None,
                mixed_in: None,
                continued_from: None,
                as_of_height: None,
                past_start: false,
            },
            &mut |_| {},
        )
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_trace_keeps_what_it_read_and_a_case_keeps_it_too() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let t = trace(&s).await;
        let id = t
            .data
            .as_ref()
            .unwrap()
            .evidence
            .clone()
            .expect("evidence id");
        let Evidence::Bitcoin { recording } = s.evidence.get(&id).unwrap().as_ref().clone() else {
            panic!("a Bitcoin trace keeps Bitcoin evidence");
        };
        assert!(recording.txs.contains_key(&txid(1)));
        assert_eq!(recording.tip_height, Some(100));

        // Saved into a case: the evidence is written beside it, exported and imported.
        let case = s
            .case_create(CaseCreateRequest {
                title: "Case".into(),
                notes: None,
            })
            .unwrap();
        let case = s
            .case_add_trace(CaseAddTraceRequest {
                id: case.id.clone(),
                kind: TraceKind::Bitcoin,
                request: serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward"}),
                view: serde_json::to_value(&t).unwrap(),
                view_state: None,
                title: None,
                note: None,
            })
            .unwrap();
        let trace_id = case.traces[0].id.clone();
        let saved = s
            .case_store()
            .unwrap()
            .read_evidence(&case.id, &trace_id)
            .unwrap()
            .unwrap();
        assert!(matches!(
            Evidence::from_file(&saved),
            Ok(Evidence::Bitcoin { .. })
        ));
        let export = s
            .case_export(crate::cases::CaseExportRequest {
                without_about: false,
                id: case.id.clone(),
            })
            .unwrap();
        assert!(export.evidence.contains_key(&trace_id));
        let copy = s
            .case_import(crate::cases::CaseImportRequest {
                bundle: serde_json::value::to_raw_value(&export).unwrap(),
            })
            .unwrap();
        assert!(
            s.case_store()
                .unwrap()
                .read_evidence(&copy.id, &copy.traces[0].id)
                .unwrap()
                .is_some()
        );
        // Removing the trace removes its evidence.
        s.case_remove_trace(crate::cases::CaseTraceRequest {
            id: case.id.clone(),
            trace: trace_id.clone(),
        })
        .unwrap();
        assert!(
            s.case_store()
                .unwrap()
                .read_evidence(&case.id, &trace_id)
                .unwrap()
                .is_none()
        );
    }

    /// Saves `view` into a new case and reads it back as "Verify facts" does.
    fn saved(
        s: &AppService,
        kind: TraceKind,
        request: serde_json::Value,
        view: serde_json::Value,
    ) -> crate::cases::CaseTraceView {
        let case = s
            .case_create(CaseCreateRequest {
                title: "Case".into(),
                notes: None,
            })
            .unwrap();
        let case = s
            .case_add_trace(CaseAddTraceRequest {
                id: case.id.clone(),
                kind,
                request,
                view,
                view_state: None,
                title: None,
                note: None,
            })
            .unwrap();
        s.case_store()
            .unwrap()
            .trace(&case.id, &case.traces[0].id)
            .unwrap()
    }

    /// A saved trace's result made again from its facts (ADR-0088 part B): the same result
    /// is said to be, one changed by hand (its sums kept) is said to differ, and one another
    /// version made is not made again.
    #[tokio::test]
    async fn a_saved_result_is_made_again_from_its_facts() {
        use ct_verify::Remade;
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let t = trace(&s).await;
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        let evidence = s.evidence.get(&id).unwrap();
        let Evidence::Bitcoin { recording } = evidence.as_ref() else {
            panic!("Bitcoin evidence");
        };
        assert!(recording.labels.is_some(), "the labels looked up are kept");
        let request = serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward", "min_sats": 1, "check_addresses": false});
        let view = serde_json::to_value(&t).unwrap();
        let sound = saved(&s, TraceKind::Bitcoin, request.clone(), view.clone());
        assert_eq!(
            crate::remake::remake(&evidence, &sound, &s.labels()).await,
            Remade::Same
        );
        // Its amounts changed and made to add up again (the fees, the graph's lead and links
        // drawn from the changed report): the sums hold, the facts give another result.
        let mut changed = view.clone();
        let r = &mut changed["report"];
        let twice = |v: &serde_json::Value| serde_json::json!(v.as_u64().unwrap() * 2);
        r["leads"][0]["amount"] = twice(&r["leads"][0]["amount"]);
        r["leads"][0]["certain"] = twice(&r["leads"][0]["certain"]);
        r["seed_amount"] = twice(&r["seed_amount"]);
        r["seed_outputs"][0]["traced"] = twice(&r["seed_outputs"][0]["traced"]);
        let report: ct_trace::TraceReport =
            serde_json::from_value(changed["report"].clone()).unwrap();
        changed["graph"] = serde_json::to_value(ct_trace::graph::build(&report)).unwrap();
        let tampered = saved(&s, TraceKind::Bitcoin, request.clone(), changed);
        assert_eq!(
            crate::remake::remake(&evidence, &tampered, &s.labels()).await,
            Remade::Differs {
                at: "its leads (the 1st: amount)".into()
            }
        );
        // Made by another version: not made again, and said why.
        let mut older = view.clone();
        older["data"]["app_version"] = serde_json::json!("0.0.1");
        let older = saved(&s, TraceKind::Bitcoin, request, older);
        let Remade::NotRemade { why } = crate::remake::remake(&evidence, &older, &s.labels()).await
        else {
            panic!("not made again");
        };
        assert!(
            why.starts_with("it was made by OpenChainTrail 0.0.1, whose rules"),
            "{why}"
        );
        // A check whose result differs never passes, and its log line says so.
        let mut v = ct_verify::Verification {
            chain: ct_core::Chain::Bitcoin,
            sources: vec![],
            verified_at: 1,
            trace_tip: None,
            transactions: Default::default(),
            spends: Default::default(),
            addresses: Default::default(),
            histories: Default::default(),
            findings: vec![],
            gaps: vec![],
            notes: vec![],
            requests: None,
            remade: Some(Remade::Same),
            scope: Default::default(),
        };
        assert!(v.passed());
        v.remade = Some(Remade::Differs { at: "x".into() });
        assert!(!v.passed() && v.result_differs());
        let tally = crate::evidence::CheckTally {
            passed: v.passed(),
            confirmed: v.confirmed(),
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1,
            differs: true,
            scope: CheckScope::All,
            answer_passed: false,
            stopped: false,
        };
        assert_eq!(
            facts_checked_text(
                "t2",
                &crate::evidence::CheckTally {
                    passed: false,
                    confirmed: 0,
                    unverified: 3,
                    differs: false,
                    ..tally
                },
                false
            ),
            "Facts of saved trace t2 checked: no fact could be checked, so its facts are not checked"
        );
        assert_eq!(
            facts_checked_text("t2", &tally, false),
            "Facts of saved trace t2 checked: its result is not the one its facts give, made again from them (do not rely on it)"
        );
    }

    /// A list known by its number only names an end; the trace is saved, opened again from its
    /// files and checked where that list is gone: the same result, from the labels kept with its
    /// facts, and what was saved holds the list's number and nothing of where a name comes from.
    #[tokio::test]
    async fn a_trace_named_by_a_numbered_list_is_saved_and_made_again_without_it() {
        const SOURCE: &str = "Ask with this list's number and the address";
        let dir = tempfile::tempdir().unwrap();
        let labels = dir.path().join("labels");
        std::fs::create_dir_all(&labels).unwrap();
        let list = format!(
            "[pack]\nid = \"list-907\"\ntitle = \"Labels, list-907\"\nsource = \"{SOURCE}\"\n\
             licence = \"Facts\"\ncategory = \"exchange\"\nconfidence = \"medium\"\n\n\
             [[group]]\nentity = \"Example Exchange\"\nrole = \"hot wallet\"\nbitcoin = [\"{}\"]\n",
            addr(3)
        );
        std::fs::write(labels.join("list-907.toml"), list).unwrap();
        let pays = |n: u32, from: u32, sats: u64| {
            let (payer, paid) = (addr(n as u8), addr(n as u8 + 1));
            let from = txid(from);
            tx(
                &txid(n),
                100 + u64::from(n),
                &[(&from, 0, &payer, sats + 10_000)],
                &[(&paid, sats)],
            )
        };
        let chain = MemoryBitcoin::new([pays(1, 900, 100_010_000), pays(2, 1, 100_000_000)]);
        let config = ServiceConfig::in_folder(dir.path());
        let s = AppService::with_provider(Box::new(chain), config, None).unwrap();
        let t = trace(&s).await;
        assert_eq!(t.report.leads[0].title, "Example Exchange (exchange)");
        let request = serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward", "min_sats": 1, "check_addresses": false});
        let trace = saved(
            &s,
            TraceKind::Bitcoin,
            request,
            serde_json::to_value(&t).unwrap(),
        );
        let case = s.case_list().unwrap().cases[0].id.clone();
        let store = s.case_store().unwrap();
        let facts = store
            .read_evidence(&case, &trace.entry.id)
            .unwrap()
            .unwrap();
        // The list is gone, as an old number would be after years: another program folder.
        let elsewhere = tempfile::tempdir().unwrap();
        let without = service(elsewhere.path()).labels();
        assert!(without.packs().iter().all(|p| p.meta.id != "list-907"));
        assert_eq!(
            crate::remake::remake(&Evidence::from_file(&facts).unwrap(), &trace, &without).await,
            ct_verify::Remade::Same
        );
        let kept = format!(
            "{}{}",
            trace.view["report"],
            String::from_utf8_lossy(&facts)
        );
        assert!(kept.contains("list-907"));
        assert!(!kept.contains("http"), "{kept}");
    }

    /// The same on an account chain, where labels and arrivals are kept with the facts.
    #[tokio::test]
    async fn a_saved_account_result_is_made_again_from_its_facts() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        use ct_verify::Remade;
        let p = MemoryAccount::new((1..=4u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(n as u16),
                21_000,
                &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
            )
        }));
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path()).with_account_provider(Box::new(p));
        let request = crate::views::AccountTraceRequest {
            more: Vec::new(),
            chain: ct_core::Chain::Ethereum,
            hash: hash(1),
            to: eth(2).to_string(),
            token: None,
            direction: ct_trace::Direction::Forward,
            max_hops: None,
            max_addresses: None,
            max_history: None,
            min_units: Some("1".into()),
            rule: None,
            check_addresses: Some(false),
            share_units: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
        };
        let t = s.account_trace(request.clone(), &mut |_| {}).await.unwrap();
        let evidence = s
            .evidence
            .get(t.data.as_ref().unwrap().evidence.as_ref().unwrap())
            .unwrap();
        let request = serde_json::to_value(&request).unwrap();
        let view = serde_json::to_value(&t).unwrap();
        let sound = saved(&s, TraceKind::Account, request.clone(), view.clone());
        assert_eq!(
            crate::remake::remake(&evidence, &sound, &s.labels()).await,
            Remade::Same
        );
        let mut changed = view;
        changed["report"]["leads"][0]["title"] = serde_json::json!("Exchange X");
        let tampered = saved(&s, TraceKind::Account, request, changed);
        assert_eq!(
            crate::remake::remake(&evidence, &tampered, &s.labels()).await,
            Remade::Differs {
                at: "its leads (the 1st: title)".into()
            }
        );
    }

    /// A Bitcoin answer's facts, forward and backward: every transaction of its routes, each
    /// among the facts the trace kept (nothing is a gap that is none).
    #[tokio::test]
    async fn a_bitcoin_answers_facts_are_among_those_kept() {
        // Three payments in a row, 1 -> 2 -> 3, the first paid from a coin made in 900.
        let t = |n: u32, from: u32, a: u8| {
            let value = 100_000_000 - u64::from(n) * 1_000;
            tx(
                &txid(n),
                100 + u64::from(n),
                &[(&txid(from), 0, &addr(a), value + 1_000)],
                &[(&addr(a + 1), value)],
            )
        };
        let chain = MemoryBitcoin::new([t(1, 900, 1), t(2, 1, 2), t(3, 2, 3)]);
        for (direction, n, read) in [
            (ct_trace::Direction::Forward, 1, vec![1, 2, 3]),
            (ct_trace::Direction::Backward, 3, vec![2, 3]),
        ] {
            let seed = ct_trace::Seed::Output {
                txid: txid(n),
                vout: 0,
            };
            let config = ct_trace::TraceConfig {
                direction,
                max_hops: 2,
                ..Default::default()
            };
            let recorder = ct_trace::testing::Recorder::new(&chain);
            let report =
                ct_trace::trace_bitcoin(&recorder, &ct_trace::NoLabels, seed, config, &mut |_| {})
                    .await
                    .unwrap();
            let recording = recorder.into_recording();
            let answer = bitcoin_answer_facts(&report, &recording);
            for t in &answer.txs {
                assert!(recording.txs.contains_key(t), "{direction:?}: {t}");
            }
            for n in read {
                assert!(answer.txs.contains(&txid(n)), "{direction:?}: {n}");
            }
            for f in &report.flows {
                for x in f.from.iter().chain(&f.to) {
                    assert!(answer.addresses.contains(x.as_str()));
                }
            }
        }
    }

    #[tokio::test]
    async fn the_plan_says_how_long_a_check_takes_and_offers_the_answer_only_where_it_is_less() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let t = trace(&s).await;
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        // The answer's facts are kept with the trace, as an account trace's are.
        let answer = s.evidence.answer(&id).unwrap();
        let held = s.evidence.get(&id).unwrap();
        let Evidence::Bitcoin { mut recording } = (*held).clone() else {
            panic!("not a Bitcoin trace");
        };
        assert_eq!(*answer, bitcoin_answer_facts(&t.report, &recording));
        assert!(answer.txs.contains(&txid(1)));
        let req = || VerifyRequest {
            evidence: Some(id.clone()),
            ..Default::default()
        };
        let plan = s.verify_plan(req()).unwrap();
        assert!(plan.all.high > 0 && plan.all.low <= plan.all.high);
        // This small trace is its answer: a check of that alone would save nothing.
        assert_eq!(plan.answer, None);
        // An address's history of 500 transactions behind it: now it does.
        let page = (0..500)
            .map(|n| tx(&txid(1_000 + n), 50 + u64::from(n), &[], &[(&addr(2), 1)]))
            .collect();
        recording.histories.insert(addr(2).to_string(), page);
        let big = s.evidence.put(Evidence::Bitcoin { recording });
        s.evidence.set_answer(&big, (*answer).clone());
        let plan = s
            .verify_plan(VerifyRequest {
                evidence: Some(big),
                ..Default::default()
            })
            .unwrap();
        // 500 proofs: minutes, never "a minute or two"; the answer alone, seconds.
        assert!(plan.all.low > 5 * 60, "{plan:?}");
        assert!(plan.answer.unwrap().high < 60, "{plan:?}");
        assert!(s.verify_plan(VerifyRequest::default()).is_err());
    }

    /// The check of the answer (ADR-0093) checks what a trace of this run kept as its facts:
    /// the seed, every transfer the result shows and every lead's route, never fewer.
    #[tokio::test]
    async fn a_trace_keeps_the_facts_its_answer_rests_on() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let p = MemoryAccount::new((1..=4u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(n as u16),
                21_000,
                &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
            )
        }));
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path()).with_account_provider(Box::new(p));
        let request = crate::views::AccountTraceRequest {
            more: Vec::new(),
            chain: ct_core::Chain::Ethereum,
            hash: hash(1),
            to: eth(2).to_string(),
            token: None,
            direction: ct_trace::Direction::Forward,
            max_hops: None,
            max_addresses: None,
            max_history: None,
            min_units: Some("1".into()),
            rule: None,
            check_addresses: Some(false),
            share_units: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
        };
        let t = s.account_trace(request, &mut |_| {}).await.unwrap();
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        let answer = s.evidence.answer(&id).expect("the answer's facts are kept");
        assert_eq!(*answer, answer_facts(&t.report));
        assert!(answer.txs.contains(&hash(1)));
        for f in &t.report.flows {
            assert!(answer.txs.contains(&f.tx_hash), "{}", f.tx_hash);
            assert!(answer.addresses.contains(&f.to.to_string()));
        }
        assert!(!t.report.flows.is_empty());
        // The payment alone: its transaction and the address paid, whatever else was read.
        let payment = answer.payment();
        assert_eq!(payment.txs, [hash(1)].into());
        assert_eq!(payment.addresses, [eth(2).to_string()].into());
    }

    /// Where a busy wallet on the way makes even the check of the answer long, the payment and
    /// the address paid can be checked at once; a check that is short anyway offers no third.
    #[test]
    fn a_long_check_of_the_answer_has_the_payment_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let plan = |busy: u64| {
            let account = |tx_count| ct_core::AccountSummary {
                address: ct_core::Address::parse(
                    ct_core::Chain::Tron,
                    "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
                )
                .unwrap(),
                is_contract: false,
                contract_name: None,
                contract_name_source: None,
                code_hash: None,
                tx_count,
                token_transfer_count: 0,
                tx_count_at_least: false,
                token_transfer_count_at_least: false,
                balance: 0,
                first_seen: None,
                last_seen: None,
            };
            let recording = AccountRecording {
                chain: Some(Chain::Tron),
                accounts: [
                    ("Tpaid".to_string(), account(4)),
                    ("Tbusy".into(), account(busy)),
                ]
                .into(),
                ..Default::default()
            };
            let id = s.evidence.put(Evidence::Account { recording });
            s.evidence.set_answer(
                &id,
                AnswerFacts {
                    addresses: ["Tpaid".to_string(), "Tbusy".into()].into(),
                    paid: ["Tpaid".to_string()].into(),
                    ..Default::default()
                },
            );
            let request = VerifyRequest {
                evidence: Some(id),
                ..Default::default()
            };
            s.verify_plan(request).unwrap()
        };
        let long = plan(60_000);
        assert!(long.all.high > 180 && long.answer.is_none(), "{long:?}");
        assert!(long.payment.unwrap().high < 90, "{long:?}");
        assert_eq!(plan(5).payment, None);
    }

    /// "Verify facts" before "Save to case" (the natural order): the case's activity log
    /// records that check for the saved trace, with the time it ran, so the case report
    /// does not print a verified trace as not verified.
    #[tokio::test]
    async fn a_check_made_before_saving_is_recorded_in_the_case() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let t = trace(&s).await;
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        let tally = crate::evidence::CheckTally {
            passed: true,
            confirmed: 1,
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1_700_000_000,
            differs: false,
            scope: CheckScope::All,
            answer_passed: false,
            stopped: false,
        };
        s.evidence.set_check(&id, tally);
        let case = s
            .case_create(CaseCreateRequest {
                title: "Case".into(),
                notes: None,
            })
            .unwrap();
        let save = |view: &crate::views::TraceView| {
            s.case_add_trace(CaseAddTraceRequest {
                id: case.id.clone(),
                kind: TraceKind::Bitcoin,
                request: serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward"}),
                view: serde_json::to_value(view).unwrap(),
                view_state: None,
                title: None,
                note: None,
            })
            .unwrap()
        };
        let checks = |trace: &str| {
            s.case_activity(crate::cases::CaseActivityRequest {
                id: case.id.clone(),
                kind: Some(crate::cases::ActivityKind::FactsVerified),
                subject: Some(format!("trace:{trace}")),
                limit: None,
                skip: None,
            })
            .unwrap()
            .entries
        };
        let saved = save(&t);
        let first = saved.traces[0].id.clone();
        let entries = checks(&first);
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(entries[0].text.contains("checked before it was saved"));
        let data = entries[0].data.as_ref().unwrap();
        assert_eq!(data["passed"], true);
        assert_eq!(data["wrong"], 0);
        assert_eq!(data["verified_at"], 1_700_000_000u64);
        // The same trace run again and saved without a check: nothing recorded for it.
        let again = trace(&s).await;
        let unchecked = save(&again);
        assert!(checks(&unchecked.traces[1].id).is_empty());
    }

    /// The Bitcoin address page goes on past its newest transactions: `after`
    /// continues from the last row shown, and `more` ends with the history.
    #[tokio::test]
    async fn a_bitcoin_address_pages_back_to_its_first_transaction() {
        use crate::views::AddressRequest;
        let dir = tempfile::tempdir().unwrap();
        // 60 payments to one address, one a block.
        let txs: Vec<_> = (1..=60u32)
            .map(|i| {
                tx(
                    &txid(i),
                    100 + u64::from(i),
                    &[(&txid(900 + i), 0, &addr(1), 1_010_000)],
                    &[(&addr(2), 1_000_000)],
                )
            })
            .collect();
        let s = AppService::with_provider(
            Box::new(MemoryBitcoin::new(txs)),
            ServiceConfig::in_folder(dir.path()),
            None,
        )
        .unwrap();
        let page = |after: Option<String>| {
            s.btc_address(AddressRequest {
                address: addr(2).to_string(),
                pages: 2,
                after,
            })
        };
        let first = page(None).await.unwrap();
        assert_eq!(first.transactions.len(), 50);
        let mut seen: Vec<String> = first.transactions.iter().map(|t| t.txid.clone()).collect();
        let second = page(seen.last().cloned()).await.unwrap();
        assert_eq!(second.transactions.len(), 10);
        assert!(!second.more, "an empty page ended the history");
        seen.extend(second.transactions.iter().map(|t| t.txid.clone()));
        let mut all = seen.clone();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 60, "every transaction once");
        // Past the oldest: nothing, and nothing more.
        let past = page(seen.last().cloned()).await.unwrap();
        assert!(past.transactions.is_empty() && !past.more);
        // Two full pages further back: older ones may be left.
        let full = s
            .btc_address(AddressRequest {
                address: addr(2).to_string(),
                pages: 1,
                after: Some(first.transactions[0].txid.clone()),
            })
            .await
            .unwrap();
        assert_eq!(full.transactions.len(), 25);
        assert!(full.more);
        // Not a transaction id: refused, never read as "from the newest".
        assert!(page(Some("older".into())).await.is_err());
    }

    /// "Save to case", then "Verify facts" on the same page: the check is
    /// recorded for the saved trace in that case; a trace removed since is left alone.
    #[tokio::test]
    async fn a_check_made_after_saving_is_recorded_in_the_case() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let t = trace(&s).await;
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        let case = s
            .case_create(CaseCreateRequest {
                title: "Case".into(),
                notes: None,
            })
            .unwrap();
        let saved = s
            .case_add_trace(CaseAddTraceRequest {
                id: case.id.clone(),
                kind: TraceKind::Bitcoin,
                request: serde_json::json!({"txid": txid(1), "vout": 0, "direction": "forward"}),
                view: serde_json::to_value(&t).unwrap(),
                view_state: None,
                title: None,
                note: None,
            })
            .unwrap();
        let trace_id = saved.traces[0].id.clone();
        let checks = || {
            s.case_activity(crate::cases::CaseActivityRequest {
                id: case.id.clone(),
                kind: Some(crate::cases::ActivityKind::FactsVerified),
                subject: Some(format!("trace:{trace_id}")),
                limit: None,
                skip: None,
            })
            .unwrap()
            .entries
        };
        assert!(checks().is_empty());
        assert_eq!(
            s.evidence.saved(&id),
            vec![(case.id.clone(), trace_id.clone())]
        );
        let tally = crate::evidence::CheckTally {
            passed: true,
            confirmed: 1,
            wrong: 0,
            unverified: 0,
            gaps: 0,
            verified_at: 1_700_000_500,
            differs: false,
            scope: CheckScope::All,
            answer_passed: false,
            stopped: false,
        };
        assert!(s.record_check_where_saved(&id, &tally));
        let entries = checks();
        assert_eq!(entries.len(), 1, "{entries:?}");
        assert!(
            entries[0]
                .text
                .contains("checked: all verified, none wrong")
        );
        assert!(!entries[0].text.contains("before it was saved"));
        assert_eq!(
            entries[0].data.as_ref().unwrap()["verified_at"],
            1_700_000_500u64
        );
        // Removed from the case: a later check writes nothing there and is no failure.
        s.case_remove_trace(crate::cases::CaseTraceRequest {
            id: case.id.clone(),
            trace: trace_id.clone(),
        })
        .unwrap();
        assert!(s.record_check_where_saved(&id, &tally));
        assert_eq!(checks().len(), 1);
        // A trace never saved: nothing to record.
        assert!(s.record_check_where_saved("e0-0", &tally));
    }

    /// The facts kept with a saved trace must hold its seed: an empty record, or another
    /// trace's, never clears an imported trace's mark (audit LA-6, ST-2).
    #[test]
    fn facts_of_another_trace_or_none_do_not_fit() {
        use ct_trace::testing::Recording;
        let request = serde_json::json!({"txid": txid(1).to_uppercase(), "vout": 0});
        let empty = Evidence::Bitcoin {
            recording: Recording::default(),
        };
        assert!(!evidence_fits(&empty, &request));
        let mut recording = Recording::default();
        let t = ct_trace::testing::tx(&txid(1), 100, &[], &[]);
        recording.txs.insert(txid(1), t.clone());
        let own = Evidence::Bitcoin { recording };
        assert!(evidence_fits(&own, &request));
        assert!(!evidence_fits(&own, &serde_json::json!({"txid": txid(2)})));
        assert!(!evidence_fits(&own, &serde_json::json!({})));
        // An account trace's request names its transaction as `hash`.
        let account = Evidence::Account {
            recording: Default::default(),
        };
        assert!(!evidence_fits(
            &account,
            &serde_json::json!({"hash": format!("0x{}", txid(1))})
        ));
    }

    #[tokio::test]
    async fn verifying_an_unknown_trace_says_what_to_do() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        let stop = AtomicBool::new(false);
        let e = s
            .verify_trace(
                VerifyRequest {
                    evidence: Some("e0-0".into()),
                    ..Default::default()
                },
                &mut |_| {},
                &stop,
            )
            .await
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotFound);
        assert!(e.message.contains("Run it again"), "{}", e.message);
        assert!(
            s.verify_trace(VerifyRequest::default(), &mut |_| {}, &stop)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn the_key_is_checked_for_shape_and_never_shown() {
        let dir = tempfile::tempdir().unwrap();
        let s = service(dir.path());
        assert!(!s.settings_get().infura_key_set);
        // Not a key: refused before anything is sent.
        let e = s
            .settings_set_infura_key(SetInfuraKeyRequest {
                key: "not a key".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        // A saved key shows only its last two characters; an empty one removes it.
        s.settings
            .save(&crate::settings::Settings {
                infura_key: Some("0123456789abcdef0123456789ab5678".into()),
                alchemy_key: Some("alch_ABCDEFGHIJKLMNOPQRSTUVWXYZ9876".into()),
                trongrid_key: Some("0b2c4d6e-1a3b-4c5d-8e9f-0a1b2c3dAAAA".into()),
                fastnear_key: Some("not-a-real-fastnear-key-CC".into()),
                blockscout_key: Some("proapi_not-a-real-key-DD".into()),
                ..Default::default()
            })
            .unwrap();
        s.use_keys(&s.settings.load());
        let sent = |host: &str| s.host_keys.has(host);
        assert!(sent(ct_providers::ALCHEMY_TRON_HOST) && sent(ct_providers::TRONGRID_HOST));
        assert!(sent(ct_providers::NEAR_TX_HOST));
        let v = s.settings_get();
        assert!(v.infura_key_set);
        assert_eq!(v.infura_key_end.as_deref(), Some("78"));
        assert!(
            !serde_json::to_string(&v)
                .unwrap()
                .contains("0123456789abcdef")
        );
        let v = s
            .settings_set_infura_key(SetInfuraKeyRequest { key: " ".into() })
            .await
            .unwrap();
        assert!(!v.infura_key_set);
        // The Alchemy key likewise: its end only, removed by an empty one.
        assert!(v.alchemy_key_set);
        assert_eq!(v.alchemy_key_end.as_deref(), Some("76"));
        assert!(!serde_json::to_string(&v).unwrap().contains("alch_ABC"));
        let e = s
            .settings_set_alchemy_key(SetAlchemyKeyRequest {
                key: "not a key".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        let v = s
            .settings_set_alchemy_key(SetAlchemyKeyRequest { key: "".into() })
            .await
            .unwrap();
        assert!(!v.alchemy_key_set);
        // TronGrid's: its end only; a removed one is no longer sent, nor Alchemy's on Tron.
        assert!(v.trongrid_key_set);
        assert_eq!(v.trongrid_key_end.as_deref(), Some("AA"));
        assert!(!serde_json::to_string(&v).unwrap().contains("0b2c4d6e"));
        let e = s
            .settings_set_trongrid_key(SetTronKeyRequest {
                key: "not a key".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        let v = s
            .settings_set_trongrid_key(SetTronKeyRequest { key: "".into() })
            .await
            .unwrap();
        assert!(!v.trongrid_key_set);
        assert!(!sent(ct_providers::ALCHEMY_TRON_HOST));
        assert!(!sent(ct_providers::TRONGRID_HOST));
        // FastNEAR's likewise.
        assert_eq!(v.fastnear_key_end.as_deref(), Some("CC"));
        assert!(!serde_json::to_string(&v).unwrap().contains("not-a-real"));
        let set =
            |key: &str| s.settings_set_fastnear_key(SetFastNearKeyRequest { key: key.into() });
        let e = set("not a key").await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(!set("").await.unwrap().fastnear_key_set);
        assert!(!sent(ct_providers::NEAR_TX_HOST));
        // Blockscout's likewise.
        assert!(sent(ct_providers::BLOCKSCOUT_HOST));
        assert_eq!(v.blockscout_key_end.as_deref(), Some("DD"));
        assert!(!serde_json::to_string(&v).unwrap().contains("proapi_"));
        let set =
            |key: &str| s.settings_set_blockscout_key(SetBlockscoutKeyRequest { key: key.into() });
        let e = set("not a key").await.unwrap_err();
        assert_eq!(e.kind, ErrorKind::InvalidInput);
        assert!(!set("").await.unwrap().blockscout_key_set);
        assert!(!sent(ct_providers::BLOCKSCOUT_HOST));
    }
}
