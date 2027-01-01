//! In-memory Bitcoin provider and transaction builders, for tests of the engine and of
//! anything built on it. Never used with real data.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use ct_core::{
    Address, AddressSummary, BlockRef, Chain, OutputSpend, ScriptType, TxHabits, TxInput, TxOutput,
    UtxoTx,
};
use ct_providers::bitcoin::Held;
use ct_providers::bitcoin::uses;
use ct_providers::{BitcoinProvider, ProviderError, TxsBetween};

/// The key of a page of an address's history in a recording: the address, and for a later page
/// the transaction it comes after.
pub fn history_key(address: &Address, after_txid: Option<&str>) -> String {
    match after_txid {
        Some(t) => format!("{address} after {t}"),
        None => address.as_str().to_string(),
    }
}

/// Deterministic fake address number `n`.
pub fn addr(n: u8) -> Address {
    Address::bitcoin_p2pkh([n; 20])
}

/// Deterministic fake txid number `n`.
pub fn txid(n: u32) -> String {
    format!("{n:064x}")
}

/// Builds a confirmed P2PKH transaction. Inputs: `(prev_txid, prev_vout, address, value)`.
/// Outputs: `(address, value)`.
pub fn tx(
    id: &str,
    height: u64,
    inputs: &[(&str, u32, &Address, u64)],
    outputs: &[(&Address, u64)],
) -> UtxoTx {
    let total_in: u64 = inputs.iter().map(|i| i.3).sum();
    let total_out: u64 = outputs.iter().map(|o| o.1).sum();
    UtxoTx {
        chain: Chain::Bitcoin,
        txid: id.to_string(),
        block: Some(BlockRef {
            height,
            hash: format!("{height:064x}"),
            time: 1_700_000_000 + height * 600,
        }),
        version: 2,
        locktime: 0,
        inputs: inputs
            .iter()
            .map(|(prev, vout, a, v)| TxInput {
                prev_txid: Some(prev.to_string()),
                prev_vout: *vout,
                address: Some((*a).clone()),
                value: *v,
                script_type: Some(ScriptType::P2pkh),
                is_coinbase: false,
                sequence: u32::MAX,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            })
            .collect(),
        outputs: outputs
            .iter()
            .enumerate()
            .map(|(n, (a, v))| TxOutput {
                index: n as u32,
                address: Some((*a).clone()),
                value: *v,
                script_type: ScriptType::P2pkh,
                script_pubkey: String::new(),
            })
            .collect(),
        fee: total_in.saturating_sub(total_out),
        vsize: 200,
    }
}

/// A coinbase transaction paying `value` to `to`.
pub fn coinbase(id: &str, height: u64, to: &Address, value: u64) -> UtxoTx {
    let mut t = tx(id, height, &[], &[(to, value)]);
    t.inputs.push(TxInput {
        prev_txid: None,
        prev_vout: u32::MAX,
        address: None,
        value: 0,
        script_type: None,
        is_coinbase: true,
        sequence: u32::MAX,
        witness_script: None,
        signed_alone: None,
        signature: None,
        keys: None,
    });
    t.fee = 0;
    t
}

/// Adds a funding transaction (10 blocks earlier) for every input whose previous
/// transaction is not in `txs`, so checks that look at inputs' history find one.
pub fn with_funding(txs: impl IntoIterator<Item = UtxoTx>) -> Vec<UtxoTx> {
    let mut txs: Vec<UtxoTx> = txs.into_iter().collect();
    let known: std::collections::HashSet<String> = txs.iter().map(|t| t.txid.clone()).collect();
    // prev txid -> (height, outputs by vout)
    type Outputs = HashMap<u32, (Address, u64)>;
    let mut missing: HashMap<String, (u64, Outputs)> = HashMap::new();
    for t in &txs {
        let height = t.block.as_ref().map_or(1_000, |b| b.height);
        for i in &t.inputs {
            let (Some(prev), Some(a)) = (&i.prev_txid, &i.address) else {
                continue;
            };
            if known.contains(prev) {
                continue;
            }
            let e = missing
                .entry(prev.clone())
                .or_insert((height, HashMap::new()));
            e.0 = e.0.min(height);
            e.1.insert(i.prev_vout, (a.clone(), i.value));
        }
    }
    let filler = addr(255);
    for (prev, (height, outs)) in missing {
        let last = outs.keys().max().copied().unwrap_or(0);
        let outputs: Vec<(Address, u64)> = (0..=last)
            .map(|v| outs.get(&v).cloned().unwrap_or((filler.clone(), 1_000)))
            .collect();
        let total: u64 = outputs.iter().map(|o| o.1).sum();
        let source = format!("f{}", &prev[1..]);
        let out_ref: Vec<(&Address, u64)> = outputs.iter().map(|(a, v)| (a, *v)).collect();
        txs.push(tx(
            &prev,
            height.saturating_sub(10).max(1),
            &[(&source, 0, &addr(254), total + 1_000)],
            &out_ref,
        ));
    }
    txs
}

/// Serves transactions from memory. Spends are derived from the transactions added, so a
/// graph is built just by adding its transactions.
#[derive(Default)]
pub struct MemoryBitcoin {
    txs: HashMap<String, UtxoTx>,
    summaries: HashMap<Address, AddressSummary>,
    /// Addresses whose check fails (data source error).
    failing: Vec<Address>,
    /// Addresses whose history read fails.
    failing_histories: Vec<Address>,
    /// Calls per method, for budget assertions.
    pub calls: Mutex<HashMap<&'static str, u32>>,
}

impl MemoryBitcoin {
    pub fn new(txs: impl IntoIterator<Item = UtxoTx>) -> Self {
        MemoryBitcoin {
            txs: txs.into_iter().map(|t| (t.txid.clone(), t)).collect(),
            ..Default::default()
        }
    }

    /// Checking this address fails, as when the data source is down.
    pub fn with_failing_summary(mut self, address: &Address) -> Self {
        self.failing.push(address.clone());
        self
    }

    /// Reading this address's history fails, as when the data source is down.
    pub fn with_failing_history(mut self, address: &Address) -> Self {
        self.failing_histories.push(address.clone());
        self
    }

    pub fn with_summary(mut self, address: &Address, tx_count: u64, spent_outputs: u64) -> Self {
        self.summaries.insert(
            address.clone(),
            AddressSummary {
                address: address.clone(),
                tx_count,
                received_outputs: tx_count,
                received: 0,
                spent_outputs,
                spent: 0,
                unconfirmed_tx_count: 0,
                unconfirmed_delta: 0,
            },
        );
        self
    }

    fn count(&self, method: &'static str) {
        *self.calls.lock().unwrap().entry(method).or_default() += 1;
    }

    pub fn call_count(&self, method: &str) -> u32 {
        self.calls.lock().unwrap().get(method).copied().unwrap_or(0)
    }
}

#[async_trait]
impl BitcoinProvider for MemoryBitcoin {
    fn name(&self) -> &str {
        "memory"
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        Ok(self
            .txs
            .values()
            .filter_map(|t| t.block.as_ref().map(|b| b.height))
            .max()
            .unwrap_or(0))
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary, ProviderError> {
        self.count("address_summary");
        if self.failing.contains(address) {
            return Err(ProviderError::Unavailable {
                source_name: "memory".into(),
                detail: "HTTP 503".into(),
            });
        }
        let paid = paid(self.txs.values(), address);
        let said = self.summaries.get(address).cloned();
        let said = said.map(|s| AddressSummary {
            // Never less than the transactions added show.
            received_outputs: s.received_outputs.max(paid),
            ..s
        });
        Ok(said.unwrap_or_else(|| AddressSummary {
            address: address.clone(),
            tx_count: 2,
            received_outputs: paid,
            received: 0,
            spent_outputs: 1,
            spent: 0,
            unconfirmed_tx_count: 0,
            unconfirmed_delta: 0,
        }))
    }

    /// The transactions an address is said to have beyond those added lie in later blocks, so
    /// that its page never contradicts its counts.
    async fn address_uses(&self, address: &Address) -> Result<Vec<(String, u64)>, ProviderError> {
        let mut page = uses(&self.address_txs(address, None).await?);
        let said = self.summaries.get(address).map_or(0, |s| s.tx_count);
        while page.len() < MEMORY_PAGE && (page.len() as u64) < said {
            page.insert(0, (format!("later {}", page.len()), u64::MAX));
        }
        Ok(page)
    }

    /// The address's confirmed transactions, newest block first, then by id; 25 a page.
    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        self.count("address_txs");
        if self.failing_histories.contains(address) {
            return Err(ProviderError::Unavailable {
                source_name: "memory".into(),
                detail: "HTTP 503".into(),
            });
        }
        let all = memory_history(self.txs.values(), address);
        let from = match after_txid {
            Some(t) => all
                .iter()
                .position(|x| x.txid == t)
                .map_or(all.len(), |i| i + 1),
            None => 0,
        };
        Ok(all.into_iter().skip(from).take(MEMORY_PAGE).collect())
    }

    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween, ProviderError> {
        self.count("address_txs_between");
        if self.failing_histories.contains(address) {
            return Err(ProviderError::RateLimited("memory".into()));
        }
        let asked = |t: &UtxoTx| {
            t.block
                .as_ref()
                .is_some_and(|b| (from..=to).contains(&b.time))
        };
        let mut txs = memory_history(self.txs.values(), address);
        txs.retain(asked);
        Ok(TxsBetween {
            txs,
            complete: true,
        })
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx, ProviderError> {
        self.count("tx");
        self.txs
            .get(txid)
            .cloned()
            .ok_or_else(|| ProviderError::NotFound(txid.to_string()))
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        self.count("outspends");
        let tx = self
            .txs
            .get(txid)
            .ok_or_else(|| ProviderError::NotFound(txid.to_string()))?;
        Ok(tx
            .outputs
            .iter()
            .map(|o| {
                let spender = self.txs.values().find_map(|t| {
                    t.inputs
                        .iter()
                        .position(|i| {
                            i.prev_txid.as_deref() == Some(txid) && i.prev_vout == o.index
                        })
                        .map(|vin| (t, vin as u32))
                });
                match spender {
                    Some((t, vin)) => OutputSpend {
                        spent: true,
                        spending_txid: Some(t.txid.clone()),
                        spending_vin: Some(vin),
                        block: t.block.clone(),
                    },
                    None => OutputSpend {
                        spent: false,
                        spending_txid: None,
                        spending_vin: None,
                        block: None,
                    },
                }
            })
            .collect())
    }
}

/// Transactions per page of an address's history in [`MemoryBitcoin`] (as Esplora's).
pub const MEMORY_PAGE: usize = 25;

/// An address's confirmed transactions among `txs`, newest block first, then by id: the
/// order [`MemoryBitcoin`] pages them in.
/// How many outputs of these transactions pay the address, at least one.
pub fn paid<'a>(txs: impl Iterator<Item = &'a UtxoTx>, address: &Address) -> u64 {
    let to_it = |t: &UtxoTx| {
        t.outputs
            .iter()
            .filter(|o| o.address.as_ref() == Some(address))
            .count()
    };
    txs.map(to_it).sum::<usize>().max(1) as u64
}

pub fn memory_history<'a>(txs: impl Iterator<Item = &'a UtxoTx>, address: &Address) -> Vec<UtxoTx> {
    let mut all: Vec<UtxoTx> = txs
        .filter(|t| t.block.is_some())
        .filter(|t| {
            t.inputs.iter().any(|i| i.address.as_ref() == Some(address))
                || t.outputs
                    .iter()
                    .any(|o| o.address.as_ref() == Some(address))
        })
        .cloned()
        .collect();
    all.sort_by(|a, b| {
        let h = |t: &UtxoTx| t.block.as_ref().map(|b| b.height);
        h(b).cmp(&h(a)).then(a.txid.cmp(&b.txid))
    });
    all
}

/// Everything a trace fetched, so it can be replayed offline (golden tests, bug reports).
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Recording {
    pub txs: std::collections::BTreeMap<String, UtxoTx>,
    pub outspends: std::collections::BTreeMap<String, Vec<OutputSpend>>,
    /// Outputs whose spend the trace read from the spending transaction itself, on the page of
    /// their address, keyed `txid:vout` (ADR-0119); not in `outspends`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shown_spends: std::collections::BTreeMap<String, OutputSpend>,
    /// Keyed by address string.
    pub summaries: std::collections::BTreeMap<String, AddressSummary>,
    /// First pages of address histories (newest confirmed transactions), keyed by address
    /// string: what the deposit-forwarding rule read (TRACING.md §3.3a). A later page's key is
    /// [`history_key`]'s.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub histories: std::collections::BTreeMap<String, Vec<UtxoTx>>,
    /// How transactions were put together that the trace only compared with a payment (the change
    /// card, TRACING.md §3.2); not in `txs`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub habits: std::collections::BTreeMap<String, TxHabits>,
    /// When an address was used, by the first page of its history: the transactions' ids and
    /// block heights, newest first, keyed by address string. All the change card asks of a page;
    /// not in `histories`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub uses: std::collections::BTreeMap<String, Vec<(String, u64)>>,
    /// The chain tip when the trace finished (recordings made before this was kept have
    /// none): an output unspent in the recording may have been spent after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_height: Option<u64>,
    /// The chain tip read before the trace's first request (ADR-0088): every answer it read
    /// was given after it (but answers the app reused, up to 10 minutes old), so a spend in a
    /// later block may have happened after the trace read the output, never a wrong fact.
    /// Recordings made before this was kept have none: their `tip_height` was read as the
    /// trace ended, later than what it read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_height: Option<u64>,
    /// Every address the trace looked up in its label index and the answer (the label, or
    /// none), keyed by address string, so a replay gives the same result whatever the label
    /// packs hold now (ADR-0088 part B, as account recordings do). `None` in recordings made
    /// before it was kept, and in those made without labels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<std::collections::BTreeMap<String, Option<ct_core::Label>>>,
    /// The listed keys the trace met in shared-signature scripts and what the label index knew
    /// of each (ADR-0132). A key that is not here was not listed.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub keys: std::collections::BTreeMap<String, ct_core::KeyFamily>,
    /// The labels of the other addresses that one key the trace met runs, on Bitcoin, Ethereum,
    /// its rollups and Tron (ADR-0133), keyed by `chain|address`; only those found.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub twins: std::collections::BTreeMap<String, ct_core::Label>,
}

/// The key of a label among a recording's `twins`: a rollup's addresses are written as
/// Ethereum's own, so the chain is part of it.
pub fn twin_key(address: &Address) -> String {
    format!("{}|{address}", address.chain())
}

/// Wraps a provider and records every successful answer.
pub struct Recorder<'a> {
    inner: &'a dyn BitcoinProvider,
    recording: Mutex<Recording>,
}

impl<'a> Recorder<'a> {
    pub fn new(inner: &'a dyn BitcoinProvider) -> Self {
        Recorder {
            inner,
            recording: Mutex::new(Recording::default()),
        }
    }

    pub fn into_recording(self) -> Recording {
        self.recording.into_inner().unwrap()
    }

    /// `labels` as the trace sees them, every lookup and its answer recorded (with no lookup
    /// at all, the recording still says labels were recorded: none were asked for).
    pub fn labels<'b>(&'b self, labels: &'b dyn crate::LabelLookup) -> RecordedLabels<'b> {
        self.recording
            .lock()
            .unwrap()
            .labels
            .get_or_insert_with(Default::default);
        RecordedLabels {
            inner: labels,
            recording: &self.recording,
        }
    }
}

/// A label index whose every answer is recorded ([`Recorder::labels`]).
pub struct RecordedLabels<'b> {
    inner: &'b dyn crate::LabelLookup,
    recording: &'b Mutex<Recording>,
}

impl crate::LabelLookup for RecordedLabels<'_> {
    fn lookup(&self, address: &Address) -> Option<ct_core::Label> {
        let l = self.inner.lookup(address);
        self.recording
            .lock()
            .unwrap()
            .labels
            .get_or_insert_with(Default::default)
            .insert(address.to_string(), l.clone());
        l
    }

    fn of_twin(&self, twin: &Address) -> Option<ct_core::Label> {
        let l = self.inner.of_twin(twin)?;
        let mut rec = self.recording.lock().unwrap();
        rec.twins.insert(twin_key(twin), l.clone());
        Some(l)
    }

    fn by_key(&self, x: &str) -> Option<ct_core::KeyFamily> {
        let f = self.inner.by_key(x)?;
        let mut rec = self.recording.lock().unwrap();
        rec.keys.insert(x.to_string(), f.clone());
        Some(f)
    }

    fn glance(&self, address: &Address) -> Option<ct_core::Label> {
        self.inner.glance(address)
    }
}

#[async_trait]
impl BitcoinProvider for Recorder<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn ahead(&self, expected: Vec<ct_providers::ahead::Expected>) {
        self.inner.ahead(expected);
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        self.inner.tip_height().await
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary, ProviderError> {
        let s = self.inner.address_summary(address).await?;
        self.recording
            .lock()
            .unwrap()
            .summaries
            .insert(address.as_str().to_string(), s.clone());
        Ok(s)
    }

    /// Not part of a trace: passed on, never recorded.
    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween, ProviderError> {
        self.inner.address_txs_between(address, from, to).await
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        let page = self.inner.address_txs(address, after_txid).await?;
        let mut r = self.recording.lock().unwrap();
        if after_txid.is_none() {
            r.uses.remove(address.as_str());
        }
        r.histories
            .insert(history_key(address, after_txid), page.clone());
        Ok(page)
    }

    async fn address_uses(&self, address: &Address) -> Result<Vec<(String, u64)>, ProviderError> {
        let uses = self.inner.address_uses(address).await?;
        let mut r = self.recording.lock().unwrap();
        if !r.histories.contains_key(address.as_str()) {
            r.uses.insert(address.as_str().to_string(), uses.clone());
        }
        Ok(uses)
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx, ProviderError> {
        let t = self.inner.tx(txid).await?;
        let mut r = self.recording.lock().unwrap();
        r.habits.remove(txid);
        r.txs.insert(txid.to_string(), t.clone());
        Ok(t)
    }

    async fn habits(&self, txid: &str) -> Result<TxHabits, ProviderError> {
        let h = self.inner.habits(txid).await?;
        let mut r = self.recording.lock().unwrap();
        if !r.txs.contains_key(txid) {
            r.habits.insert(txid.to_string(), h.clone());
        }
        Ok(h)
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        let s = self.inner.outspends(txid).await?;
        self.recording
            .lock()
            .unwrap()
            .outspends
            .insert(txid.to_string(), s.clone());
        Ok(s)
    }

    async fn known_spend(&self, txid: &str, vout: u32) -> Option<OutputSpend> {
        let s = self.inner.known_spend(txid, vout).await?;
        self.recording
            .lock()
            .unwrap()
            .shown_spends
            .insert(format!("{txid}:{vout}"), s.clone());
        Some(s)
    }

    async fn held(&self, what: Held<'_>) -> bool {
        self.inner.held(what).await
    }
}

/// Serves exactly what a [`Recording`] holds; anything else is "not found", and counted
/// ([`Replay::misses`]): the engine turns some failed reads into a quieter result (a sample
/// it could not take), so a replay test must check that nothing was missing.
pub struct Replay {
    recording: Recording,
    misses: Mutex<Vec<String>>,
}

impl Replay {
    pub fn new(recording: Recording) -> Self {
        Replay {
            recording,
            misses: Mutex::new(Vec::new()),
        }
    }

    /// What it serves.
    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// Every request the recording could not answer, in order.
    pub fn misses(&self) -> Vec<String> {
        self.misses.lock().unwrap().clone()
    }

    fn missing(&self, what: String) -> ProviderError {
        self.misses.lock().unwrap().push(what.clone());
        ProviderError::NotFound(what)
    }

    /// The labels the recorded trace looked up, as it saw them; `fallback` only for a
    /// recording that kept none. An address the recording has no answer for is a miss
    /// ([`Self::misses`]) and unlabelled.
    pub fn labels<'b>(&'b self, fallback: &'b dyn crate::LabelLookup) -> ReplayLabels<'b> {
        ReplayLabels {
            replay: self,
            fallback,
        }
    }
}

/// The labels of a [`Replay`] ([`Replay::labels`]).
pub struct ReplayLabels<'b> {
    replay: &'b Replay,
    fallback: &'b dyn crate::LabelLookup,
}

impl crate::LabelLookup for ReplayLabels<'_> {
    fn lookup(&self, address: &Address) -> Option<ct_core::Label> {
        match &self.replay.recording.labels {
            Some(map) => match map.get(address.as_str()) {
                Some(l) => l.clone(),
                None => {
                    self.replay
                        .misses
                        .lock()
                        .unwrap()
                        .push(format!("label of {address}"));
                    None
                }
            },
            None => self.fallback.lookup(address),
        }
    }

    fn of_twin(&self, twin: &Address) -> Option<ct_core::Label> {
        let r = &self.replay.recording;
        match &r.labels {
            Some(_) => r.twins.get(&twin_key(twin)).cloned(),
            None => self.fallback.of_twin(twin),
        }
    }

    fn by_key(&self, x: &str) -> Option<ct_core::KeyFamily> {
        match &self.replay.recording.labels {
            Some(_) => self.replay.recording.keys.get(x).cloned(),
            None => self.fallback.by_key(x),
        }
    }
}

#[async_trait]
impl BitcoinProvider for Replay {
    fn name(&self) -> &str {
        "replay"
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        Ok(self
            .recording
            .txs
            .values()
            .filter_map(|t| t.block.as_ref().map(|b| b.height))
            .max()
            .unwrap_or(0))
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary, ProviderError> {
        self.recording
            .summaries
            .get(address.as_str())
            .cloned()
            .ok_or_else(|| self.missing(format!("address {address}")))
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        let key = history_key(address, after_txid);
        match self.recording.histories.get(&key) {
            Some(page) => Ok(page.clone()),
            None => Err(self.missing(format!("address transactions {key}"))),
        }
    }

    async fn address_uses(&self, address: &Address) -> Result<Vec<(String, u64)>, ProviderError> {
        match self.recording.uses.get(address.as_str()) {
            Some(uses) => Ok(uses.clone()),
            None => Ok(uses(&self.address_txs(address, None).await?)),
        }
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx, ProviderError> {
        self.recording
            .txs
            .get(txid)
            .cloned()
            .ok_or_else(|| self.missing(format!("transaction {txid}")))
    }

    async fn habits(&self, txid: &str) -> Result<TxHabits, ProviderError> {
        match self.recording.habits.get(txid) {
            Some(h) => Ok(h.clone()),
            None => Ok(TxHabits::from(&self.tx(txid).await?)),
        }
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        self.recording
            .outspends
            .get(txid)
            .cloned()
            .ok_or_else(|| self.missing(format!("spends of {txid}")))
    }

    async fn known_spend(&self, txid: &str, vout: u32) -> Option<OutputSpend> {
        let key = format!("{txid}:{vout}");
        self.recording.shown_spends.get(&key).cloned()
    }

    /// What the recording has: a fact it does not have is asked for only where nothing else
    /// settles the answer, so a trace recorded when they were asked in another order replays.
    async fn held(&self, what: Held<'_>) -> bool {
        let r = &self.recording;
        match what {
            Held::Activity(a) => r.summaries.contains_key(a.as_str()),
            Held::Uses(a) => {
                r.uses.contains_key(a.as_str()) || r.histories.contains_key(a.as_str())
            }
            Held::Tx(t) => r.txs.contains_key(t) || r.habits.contains_key(t),
            Held::Outspends(t) => r.outspends.contains_key(t),
        }
    }
}
