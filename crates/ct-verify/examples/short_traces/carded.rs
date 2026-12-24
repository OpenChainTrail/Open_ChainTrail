//! The Bitcoin sets with the change card on (ADR-0035 A.15, ADR-0122).
//!
//! The seeds stay: each stored trace runs again with `change_card` on. What its recording holds
//! is used as it is, except its transactions, which are read again because older recordings
//! lack the kind of each signature: anything else in them that differs stops the run. What the
//! card asks for is read live. The new recording is then admitted by the set's own rules
//! (A.5): it replays, and every fact in it is checked live. One that is not admitted leaves
//! the trace as it was, listed with the reason.
//!
//! `cargo run --release -p ct-verify --example short_traces -- card bitcoin CACHE.sqlite`,
//! resumable; one client at half the usual pace.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, OutputSpend, UtxoTx};
use ct_providers::esplora::Esplora;
use ct_providers::{BitcoinProvider, HttpClient, HttpConfig, ProviderError};
use ct_store::{CachePolicy, CachedBitcoin, Store};
use ct_trace::testing::{Recorder, Recording};
use ct_trace::{NoLabels, TraceConfig, trace_bitcoin};
use ct_verify::btc::EsploraProofs;

use super::short::{self, Carded, Trace};
use super::{Outcome, btc_admission, head_commit, today};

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
    // Half the usual pace, for reading and checking alike.
    let http = HttpClient::new(HttpConfig {
        min_interval: Duration::from_millis(500),
        ..HttpConfig::default()
    })
    .map_err(|e| e.to_string())?;
    let live = CachedBitcoin::new(
        Esplora::mempool_space(http.clone()),
        Store::open(cache).map_err(|e| e.to_string())?,
        CachePolicy::default(),
    );
    let (a, b) = (
        EsploraProofs::mempool_space(http.clone()),
        EsploraProofs::blockstream(http),
    );
    for i in 0..m.traces.len() {
        let e = m.traces[i].clone();
        if m.carded.iter().any(|c| c.id == e.id) {
            continue;
        }
        let old = short::read_trace(set, &e)?;
        let new = again(&old, &live)
            .await
            .map_err(|err| format!("{}: {err}", e.id))?;
        let changed = changed(&old, &new);
        let left = match btc_admission(&a, &b, new, 2.0).await? {
            Outcome::Admitted(t, secs) => {
                m.traces[i].sha256 = short::write_trace(&short::trace_path(set, &e.id), &t);
                m.traces[i].check_secs = (secs * 10.0).round() / 10.0;
                None
            }
            // A source that did not answer says nothing about the trace: asked again on the next run.
            Outcome::Excluded(reason) if reason.starts_with("unverified") => {
                println!("{}: not checked, {reason}", e.id);
                continue;
            }
            Outcome::Excluded(reason) => Some(reason),
        };
        println!(
            "{}: {}{}",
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
