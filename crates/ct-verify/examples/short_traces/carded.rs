//! The Bitcoin sets with the change card on (ADR-0035 A.15, ADR-0123).
//!
//! The seeds stay: each stored trace runs again with `change_card` on. What its recording holds
//! is used as it is, except its transactions, which are read again because older recordings
//! lack the kind of each signature: anything else in them that differs stops the run. What the
//! card asks for is read live. The new recording must replay, balance and stay within the
//! set's budget (A.5), and what is new in it is checked live: the facts the stored recording
//! did not hold, and the signatures of the transactions it did, from their bytes. What it held
//! was checked when it was admitted, and is again by every gate run. One that is not admitted
//! leaves the trace as it was, listed with the reason; a source that did not answer is no
//! reason, and the trace is asked again on the next run.
//!
//! `cargo run --release -p ct-verify --example short_traces -- card bitcoin CACHE.sqlite`,
//! resumable; one client, slower than usual, blockstream.info slowest (it refuses every request
//! for minutes after about 1,400).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, OutputSpend, ScriptType, UtxoTx};
use ct_providers::esplora::Esplora;
use ct_providers::requests::{RequestLog, with_request_log};
use ct_providers::{BitcoinProvider, HttpClient, HttpConfig, ProviderError};
use ct_store::{CachePolicy, CachedBitcoin, Store};
use ct_trace::testing::{Recorder, Recording};
use ct_trace::{NoLabels, TraceConfig, trace_bitcoin};
use ct_verify::Severity;
use ct_verify::btc::{EsploraProofs, ProofSource, raw, signatures, verify_recording};

use super::short::{self, Carded, Trace};
use super::{
    BTC_CHECK_SECS, BTC_SECS_PER_REQUEST, btc_pre_admit, btc_requests, head_commit, now_secs, today,
};

/// How long blockstream.info is left alone after it did not answer.
const REST: Duration = Duration::from_secs(600);

/// A stored recording, its transactions read again and what it lacks read live.
struct More<'a> {
    stored: &'a Recording,
    live: &'a dyn BitcoinProvider,
    /// A transaction that is not what was recorded.
    differs: Mutex<Option<String>>,
}

/// Without what older recordings do not hold.
fn as_before(mut t: UtxoTx) -> UtxoTx {
    for i in &mut t.inputs {
        i.signature = None;
        i.signed_alone = None;
    }
    t
}

#[async_trait]
impl BitcoinProvider for More<'_> {
    fn name(&self) -> &str {
        "the recording, then live"
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        match self.stored.tip_height {
            Some(h) => Ok(h),
            None => self.live.tip_height().await,
        }
    }

    async fn address_summary(&self, a: &Address) -> Result<AddressSummary, ProviderError> {
        match self.stored.summaries.get(a.as_str()) {
            Some(s) => Ok(s.clone()),
            None => self.live.address_summary(a).await,
        }
    }

    async fn address_txs(
        &self,
        a: &Address,
        after: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        match self.stored.histories.get(a.as_str()) {
            Some(page) if after.is_none() => Ok(page.clone()),
            _ => self.live.address_txs(a, after).await,
        }
    }

    async fn tx(&self, id: &str) -> Result<UtxoTx, ProviderError> {
        let t = self.live.tx(id).await?;
        if let Some(old) = self.stored.txs.get(id)
            && as_before(old.clone()) != as_before(t.clone())
        {
            *self.differs.lock().unwrap() = Some(id.to_string());
        }
        Ok(t)
    }

    async fn outspends(&self, id: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        match self.stored.outspends.get(id) {
            Some(s) => Ok(s.clone()),
            None => self.live.outspends(id).await,
        }
    }

    async fn known_spend(&self, id: &str, vout: u32) -> Option<OutputSpend> {
        let key = format!("{id}:{vout}");
        self.stored.shown_spends.get(&key).cloned()
    }
}

/// What `new` holds and `old` does not, in two parts: its transactions, each proved from its own
/// bytes and block, so one source is enough, with the spends they show; and the rest, where
/// two sources that agree are the check.
fn added(old: &Recording, new: &Recording) -> (Recording, Recording) {
    fn lacks<V: Clone>(
        old: &BTreeMap<String, V>,
        new: &BTreeMap<String, V>,
    ) -> BTreeMap<String, V> {
        let more = new.iter().filter(|(k, _)| !old.contains_key(*k));
        more.map(|(k, v)| (k.clone(), v.clone())).collect()
    }
    let empty = || Recording {
        tip_height: new.tip_height,
        start_height: new.start_height,
        ..Recording::default()
    };
    let (mut proved, mut agreed) = (empty(), empty());
    proved.txs = lacks(&old.txs, &new.txs);
    proved.habits = lacks(&old.habits, &new.habits);
    for (output, spend) in lacks(&old.shown_spends, &new.shown_spends) {
        let by = spend.spending_txid.as_ref().and_then(|t| new.txs.get(t));
        if let Some(by) = by {
            proved.txs.insert(by.txid.clone(), by.clone());
            proved.shown_spends.insert(output, spend);
        } else {
            agreed.shown_spends.insert(output, spend);
        }
    }
    agreed.outspends = lacks(&old.outspends, &new.outspends);
    agreed.summaries = lacks(&old.summaries, &new.summaries);
    agreed.histories = lacks(&old.histories, &new.histories);
    agreed.uses = lacks(&old.uses, &new.uses);
    (proved, agreed)
}

/// What is not settled about a trace: a wrong fact stops the run, no answer is asked again.
enum Trouble {
    Wrong(String),
    NoAnswer(String),
}

/// Whether two sources have to agree on anything in `agreed`.
fn needs_two(agreed: &Recording) -> bool {
    !(agreed.outspends.is_empty()
        && agreed.summaries.is_empty()
        && agreed.histories.is_empty()
        && agreed.uses.is_empty()
        && agreed.shown_spends.is_empty())
}

/// Every fact in `part` checked live, none wrong and none open.
async fn settled(part: &Recording, sources: &[&dyn ProofSource]) -> Result<(), Trouble> {
    let v = verify_recording(part, part.tip_height, sources, now_secs(), &mut |_| {}).await;
    let of = |s: Severity| {
        let f = v.findings.iter().find(|f| f.severity == s)?;
        Some(format!("{}: {}", f.subject, f.detail))
    };
    match (of(Severity::Mismatch), of(Severity::Unverified)) {
        (Some(e), _) => Err(Trouble::Wrong(e)),
        (None, Some(e)) => Err(Trouble::NoAnswer(e)),
        (None, None) => Ok(()),
    }
}

/// Check live what `new` holds and `old` did not; `b` is asked only where agreement is the check.
async fn check_added(
    old: &Recording,
    new: &Recording,
    a: &dyn ProofSource,
    b: &dyn ProofSource,
) -> Result<(), Trouble> {
    let (proved, agreed) = added(old, new);
    // What needs `b` first: where it does not answer, nothing else was asked for nothing.
    if needs_two(&agreed) {
        settled(&agreed, &[a, b]).await?;
    }
    settled(&proved, &[a]).await?;
    for t in new.txs.values().filter(|t| old.txs.contains_key(&t.txid)) {
        let no_answer = |e: String| Trouble::NoAnswer(format!("{}: {e}", t.txid));
        let bytes = a.raw_tx(&t.txid).await;
        let bytes = bytes.map_err(|e| no_answer(e.to_string()))?;
        let parsed = raw::parse(&bytes).map_err(no_answer)?;
        if parsed.txid != t.txid || parsed.inputs.len() != t.inputs.len() {
            return Err(no_answer("other bytes than its id's".into()));
        }
        for (k, (said, input)) in t.inputs.iter().zip(&parsed.inputs).enumerate() {
            if said.is_coinbase {
                continue;
            }
            let taproot = said.script_type == Some(ScriptType::P2tr);
            if said.signature.is_none() || said.signed_alone.is_none() {
                return Err(Trouble::Wrong(format!(
                    "{}: input {k} says no signature",
                    t.txid
                )));
            }
            if let Some(d) = signatures::differences(k, said, input, taproot).first() {
                return Err(Trouble::Wrong(format!("{}: {d}", t.txid)));
            }
        }
    }
    Ok(())
}

/// Print how many answers each host gave, by status.
fn asked(log: &RequestLog) {
    let mut n: BTreeMap<(String, u16), u32> = BTreeMap::new();
    for r in log.list().requests {
        *n.entry((r.host, r.status)).or_default() += 1;
    }
    let told: Vec<String> = n
        .iter()
        .map(|((host, status), n)| format!("{host} {status}: {n}"))
        .collect();
    println!("  {}", told.join(", "));
}

/// `t` again with the card on; `Err` where the run must stop.
async fn again(t: &Trace, live: &dyn BitcoinProvider) -> Result<Trace, String> {
    let Trace::Bitcoin {
        seed,
        config,
        recording,
        ..
    } = t
    else {
        return Err("not a Bitcoin trace".into());
    };
    let more = More {
        stored: recording,
        live,
        differs: Mutex::new(None),
    };
    let config = TraceConfig {
        change_card: true,
        ..config.clone()
    };
    let rec = Recorder::new(&more);
    let report = trace_bitcoin(&rec, &NoLabels, seed.clone(), config.clone(), &mut |_| {})
        .await
        .map_err(|e| format!("the trace failed: {e}"))?;
    let mut new = rec.into_recording();
    new.tip_height = recording.tip_height;
    if let Some(id) = more.differs.into_inner().unwrap() {
        return Err(format!("{id} is not what was recorded"));
    }
    Ok(Trace::Bitcoin {
        seed: seed.clone(),
        config,
        recording: new,
        report,
    })
}

/// Whether two traces end in other places or mark other change.
fn changed(a: &Trace, b: &Trace) -> bool {
    let told = |t: &Trace| {
        let mut v = match t {
            Trace::Bitcoin { report, .. } => serde_json::to_value(report).unwrap(),
            Trace::Account { .. } => unreachable!(),
        };
        v["config"] = serde_json::Value::Null;
        v
    };
    told(a) != told(b)
}

pub async fn run(set: &str, cache: &Path) -> Result<(), String> {
    let mut m = short::load_manifest(set).ok_or(format!("{set}: no manifest"))?;
    let commit = head_commit()?;
    let http = HttpClient::new(HttpConfig {
        min_interval: Duration::from_millis(500),
        ..HttpConfig::default()
    })
    .map_err(|e| e.to_string())?;
    // Refused once, it is left alone (`REST`), not tried again.
    let slow = HttpClient::new(HttpConfig {
        min_interval: Duration::from_millis(1_500),
        max_rate_limit_retries: 0,
        ..HttpConfig::default()
    })
    .map_err(|e| e.to_string())?;
    let live = CachedBitcoin::new(
        Esplora::mempool_space(http.clone()),
        Store::open(cache).map_err(|e| e.to_string())?,
        CachePolicy::default(),
    );
    let (a, b) = (
        EsploraProofs::mempool_space(http),
        EsploraProofs::blockstream(slow),
    );
    let mut rest: Option<Instant> = None;
    for i in 0..m.traces.len() {
        let e = m.traces[i].clone();
        if m.carded.iter().any(|c| c.id == e.id) {
            continue;
        }
        let old = short::read_trace(set, &e)?;
        let new = again(&old, &live)
            .await
            .map_err(|err| format!("{}: {err}", e.id))?;
        let (Trace::Bitcoin { recording: had, .. }, Trace::Bitcoin { recording: has, .. }) =
            (&old, &new)
        else {
            unreachable!()
        };
        // The whole check at the usual pace: what it took before, and what is new.
        let more = btc_requests(has).saturating_sub(btc_requests(had));
        let secs = e.check_secs + more as f64 * BTC_SECS_PER_REQUEST;
        let mut left = btc_pre_admit(&new).await?;
        if left.is_none() && secs > BTC_CHECK_SECS as f64 {
            left = Some(format!(
                "about {secs:.0} s to check, over the {BTC_CHECK_SECS} s budget"
            ));
        }
        if left.is_none() {
            let needs_both = needs_two(&added(had, has).1);
            if needs_both && rest.is_some_and(|at| at.elapsed() < REST) {
                println!("{} {}: kept for the next run", now_secs(), e.id);
                continue;
            }
            let log = RequestLog::new();
            let checked = with_request_log(&log, check_added(had, has, &a, &b)).await;
            asked(&log);
            match checked {
                Ok(()) => {}
                Err(Trouble::Wrong(w)) => return Err(format!("{}: wrong fact: {w}", e.id)),
                Err(Trouble::NoAnswer(w)) => {
                    println!("{} {}: not checked, {w}", now_secs(), e.id);
                    rest = Some(Instant::now());
                    continue;
                }
            }
            m.traces[i].sha256 = short::write_trace(&short::trace_path(set, &e.id), &new);
            m.traces[i].check_secs = (secs * 10.0).round() / 10.0;
        }
        let changed = changed(&old, &new);
        println!(
            "{} {}: {}, {more} more requests{}",
            now_secs(),
            e.id,
            if changed { "changed" } else { "same" },
            left.as_ref()
                .map(|r| format!(", left without the card: {r}"))
                .unwrap_or_default()
        );
        m.carded.push(Carded {
            id: e.id,
            commit: commit.clone(),
            date: today(),
            changed,
            left,
        });
        short::save_manifest(&m);
    }
    Ok(())
}
