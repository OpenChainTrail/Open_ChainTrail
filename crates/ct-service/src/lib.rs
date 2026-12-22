//! The application service: everything the desktop app and `chaintrail serve` can ask for.
//!
//! One method per UI command, each taking a request struct and returning a view struct
//! (`views.rs`). Both front ends call exactly these methods, so they behave identically.

mod answers;
mod busy_start;
pub mod cases;
mod check_time;
pub mod error;
pub mod evidence;
mod freezes;
mod fsutil;
mod label_notes;
pub mod labels;
pub mod logfile;
mod lookalike;
mod payout_chain;
mod pays_into;
mod privacy;
pub mod progress;
pub mod recent;
mod remake;
pub mod settings;
mod swaps;
mod timestamp;
pub mod update;
mod verify;
pub mod views;
pub mod withdrawal;

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use ct_core::time::format_utc;
use ct_core::{Address, Chain, ScriptType};
use ct_heuristics::btc::{TxShape, classify, detect_change, is_peel_step};
use ct_labels::{LabelIndex, LabelRecord};
use ct_providers::account::normalize_tx_hash;
use ct_providers::bitcoin::normalize_txid;
use ct_providers::{AccountProvider, BitcoinProvider, ProviderError};
use ct_trace::{Progress, TraceConfig};

pub use error::{ErrorKind, Result, ServiceError};
pub use fsutil::write_export;
use views::*;

/// How to build the service.
#[derive(Debug, Clone, Default)]
pub struct ServiceConfig {
    /// SQLite cache file; `None` uses the default location.
    pub cache: Option<PathBuf>,
    /// Do not use a cache at all.
    pub no_cache: bool,
    /// Extra folder of label packs.
    pub extra_labels: Option<PathBuf>,
    /// Folder of case files; `None` uses `cases` in the app's data folder.
    pub cases: Option<PathBuf>,
    /// The settings file; `None` uses `settings.json` in the app's data folder.
    pub settings: Option<PathBuf>,
    /// The log file the desktop app writes (`chaintrail.log`), emptied by "Forget my data";
    /// `None` when logs go elsewhere (the CLI writes them to the terminal).
    pub log_file: Option<PathBuf>,
    /// Folder of the user's own label packs and downloaded updates; `None` uses `labels` in
    /// the app's data folder.
    pub user_labels: Option<PathBuf>,
    /// Folder of the last finished traces (`recent.rs`); `None` uses `recent` in the app's
    /// data folder, and with `no_cache` nothing is kept on disk at all.
    pub recent: Option<PathBuf>,
}

impl ServiceConfig {
    /// Every file the service keeps (cases, settings, the user's labels) under `dir`, none in
    /// the app's data folder, and no cache: tests run on it, never on the user's own files.
    pub fn in_folder(dir: &std::path::Path) -> Self {
        ServiceConfig {
            no_cache: true,
            cases: Some(dir.join("cases")),
            settings: Some(dir.join("settings.json")),
            user_labels: Some(dir.join("labels")),
            ..ServiceConfig::default()
        }
    }
}

pub struct AppService {
    provider: Box<dyn BitcoinProvider>,
    /// Ethereum and Tron sources, one per chain.
    accounts: Vec<Box<dyn AccountProvider>>,
    labels: RwLock<Arc<LabelIndex>>,
    config: ServiceConfig,
    cache_path: Option<PathBuf>,
    warnings: RwLock<Vec<String>>,
    cases: Option<cases::CaseStore>,
    /// What this run's traces read, for "Verify facts".
    evidence: evidence::EvidenceStore,
    /// The last finished traces, shown again when their link is reopened (`recent.rs`).
    recent: recent::RecentTraces,
    settings: settings::SettingsStore,
    /// The saved Alchemy key, read by the Ethereum source for every request (Ethereum comes
    /// from Alchemy, ADR-0023); updated when Settings saves or removes it.
    alchemy_key: Arc<RwLock<Option<String>>>,
    /// Method names for Ethereum transactions (Sourcify, ADR-0024); `None` in tests.
    method_names: Option<Arc<ct_providers::Sourcify>>,
    /// THORChain's own record of payments into it (ADR-0104); `None` in tests unless set.
    swap_node: Option<Arc<ct_providers::ThorNode>>,
    /// Reads bridge deposits' arrivals on the rollups after an Ethereum trace (ADR-0026);
    /// `None` in tests unless set.
    arrivals: Option<Arc<dyn ct_trace::account::ArrivalReader>>,
    /// Keys the HTTP clients send in a header (TronGrid's and Tronscan's, ADR-0020); every
    /// client the service makes shares them, so a key saved in Settings applies at once.
    host_keys: ct_providers::HostKeys,
    /// The cache, for "Forget my data"; `None` without one.
    store: Option<ct_store::Store>,
    /// Where the cache file is, or would be when it could not be opened: "Forget my data"
    /// deletes the copies of a damaged cache moved aside beside it.
    cache_file: Option<PathBuf>,
}

/// Said when what was pasted is neither a transaction id nor an address of a chain read here.
pub const NOT_AN_ID: &str = "This is not a transaction id or an address ChainTrail can read. Check that you copied all of it, with nothing added or cut off. ChainTrail reads Bitcoin, Ethereum (with Arbitrum, OP Mainnet and Base) and Tron.";

impl AppService {
    pub fn new(config: ServiceConfig) -> Result<Self> {
        // Cases, the cache and the log sit in ChainTrail's own folder: owner-only, also when an
        // earlier version made it with the default mode (Unix).
        ct_store::make_app_data_private();
        // The proxy saved in Settings applies to every client made from here on, so it is set
        // before the first one (a proxy changed later applies when the app starts again).
        // A saved proxy that cannot be read or used never becomes direct connections: no
        // request is sent until it is put right, and the start page says so.
        let mut warnings = Vec::new();
        match startup_proxy(&settings::SettingsStore::new(settings_path(&config))) {
            Ok(proxy) => {
                ct_providers::set_proxy(proxy);
                ct_providers::set_proxy_error(None);
            }
            Err(reason) => {
                ct_providers::set_proxy(None);
                warnings.push(format!(
                    "ChainTrail is not connecting to anything: {reason}. Until this is put right no lookup is sent (so none goes around a proxy you asked for)."
                ));
                ct_providers::set_proxy_error(Some(reason));
            }
        }
        let live = ct_providers::default_bitcoin_provider()?;
        let mut store = None;
        let mut cache_file = None;
        let (provider, cache_path): (Box<dyn BitcoinProvider>, _) = if config.no_cache {
            (Box::new(live), None)
        } else {
            let path = match &config.cache {
                Some(p) => p.clone(),
                None => ct_store::Store::default_path().ok_or_else(|| {
                    ServiceError::internal("no user data folder found; choose a cache file")
                })?,
            };
            cache_file = Some(path.clone());
            match open_cache(&path, &mut warnings) {
                Some(s) => {
                    store = Some(s.clone());
                    (
                        Box::new(ct_store::CachedBitcoin::new(
                            live,
                            s,
                            ct_store::CachePolicy::default(),
                        )),
                        Some(path),
                    )
                }
                None => (Box::new(live), None),
            }
        };
        let cached = |p: Box<dyn AccountProvider>| -> Box<dyn AccountProvider> {
            match &store {
                Some(s) => Box::new(ct_store::CachedAccount::new(
                    p,
                    s.clone(),
                    ct_store::CachePolicy::default(),
                )),
                None => Box::new(p),
            }
        };
        let mut service = Self::with_provider(provider, config, cache_path)?;
        service.store = store.clone();
        service.cache_file = cache_file;
        // Ethereum and Tron share one HTTP client (per-host request spacing, the saved keys)
        // and the cache.
        let http = service.http()?;
        let slot = service.alchemy_key.clone();
        let key: ct_providers::KeySource =
            Arc::new(move || slot.read().unwrap_or_else(|e| e.into_inner()).clone());
        // Ethereum from Alchemy, with the key saved in Settings, in the disk cache like Tron
        // (Alchemy's terms allow it, ADR-0023).
        // Arbitrum One, OP Mainnet and Base from Alchemy with the same key (ADR-0026).
        for chain in [
            Chain::Ethereum,
            Chain::Arbitrum,
            Chain::Optimism,
            Chain::Base,
        ] {
            let p =
                ct_providers::evm_provider(chain, http.clone(), key.clone()).expect("an EVM chain");
            service = service.with_account_provider(cached(Box::new(p)));
        }
        service.method_names = Some(Arc::new(ct_providers::Sourcify::new(http.clone())));
        service.swap_node = Some(Arc::new(ct_providers::ThorNode::new(http.clone())));
        // Arrivals are read live, not from the cache: a deposit not there yet may be later.
        let readers = [Chain::Ethereum]
            .iter()
            .chain(Chain::ROLLUPS.iter())
            .filter_map(|c| ct_providers::evm_provider(*c, http.clone(), key.clone()))
            .collect();
        service.arrivals = Some(Arc::new(ct_trace::account::BridgeArrivals::new(readers)));
        let tron = cached(Box::new(ct_providers::tron_provider(http)));
        service = service.with_account_provider(tron);
        service
            .warnings
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .extend(warnings);
        Ok(service)
    }

    /// Use a specific provider (tests, replay).
    pub fn with_provider(
        provider: Box<dyn BitcoinProvider>,
        config: ServiceConfig,
        cache_path: Option<PathBuf>,
    ) -> Result<Self> {
        let user_labels = config.user_labels.clone().or_else(labels::user_labels_dir);
        let (index, problems) =
            labels::load_index_from(user_labels.as_deref(), config.extra_labels.as_deref())?;
        let cases = config
            .cases
            .clone()
            .or_else(|| Some(ct_store::app_data_dir()?.join("cases")))
            .map(cases::CaseStore::new);
        let settings = settings::SettingsStore::new(settings_path(&config));
        let saved = settings.load();
        let alchemy_key = Arc::new(RwLock::new(saved.alchemy_key));
        let host_keys = ct_providers::HostKeys::default();
        ct_providers::set_tron_keys(&host_keys, saved.trongrid_key, saved.tronscan_key);
        let evidence = evidence::EvidenceStore::default();
        // Finished traces are lookups like the cache's: on disk only where a cache is kept.
        let recent = config
            .recent
            .clone()
            .or_else(|| {
                (!config.no_cache)
                    .then(ct_store::app_data_dir)
                    .flatten()
                    .map(|d| d.join("recent"))
            })
            .map(|dir| recent::RecentTraces::open(dir, &evidence))
            .unwrap_or_default();
        Ok(AppService {
            alchemy_key,
            method_names: None,
            swap_node: None,
            arrivals: None,
            host_keys,
            provider,
            accounts: Vec::new(),
            labels: RwLock::new(Arc::new(index)),
            config,
            warnings: RwLock::new(problems),
            cases,
            evidence,
            recent,
            settings,
            store: None,
            cache_file: cache_path.clone(),
            cache_path,
        })
    }

    /// A client for the public sources that sends the keys saved in Settings (shared, so a
    /// key saved later applies to it too).
    pub(crate) fn http(&self) -> Result<ct_providers::HttpClient> {
        Ok(ct_providers::http_client_with_keys(self.host_keys.clone())?)
    }

    /// Adds (or replaces) the source for an account chain (Ethereum, Tron).
    pub fn with_account_provider(mut self, provider: Box<dyn AccountProvider>) -> Self {
        let chain = provider.chain();
        self.accounts.retain(|p| p.chain() != chain);
        self.accounts.push(provider);
        self
    }

    fn account_provider(&self, chain: Chain) -> Result<&dyn AccountProvider> {
        self.accounts
            .iter()
            .find(|p| p.chain() == chain)
            .map(|p| p.as_ref())
            .ok_or_else(|| ServiceError::invalid(format!("{chain} is not available in this build")))
    }

    /// The readers a swap note needs (ADR-0104): this app's own readers of every chain.
    fn swap_readers<'a>(&'a self, node: &'a ct_providers::ThorNode) -> swaps::Readers<'a> {
        swaps::Readers {
            node,
            bitcoin: self.provider.as_ref(),
            accounts: &self.accounts,
        }
    }

    fn labels(&self) -> Arc<LabelIndex> {
        self.labels
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The folder of the user's own label packs ([`ServiceConfig::user_labels`]).
    fn user_labels_dir(&self) -> Option<PathBuf> {
        self.config
            .user_labels
            .clone()
            .or_else(labels::user_labels_dir)
    }

    fn reload_labels(&self) -> Result<()> {
        let (index, problems) = labels::load_index_from(
            self.user_labels_dir().as_deref(),
            self.config.extra_labels.as_deref(),
        )?;
        *self.labels.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(index);
        let mut w = self.warnings.write().unwrap_or_else(|e| e.into_inner());
        w.retain(|x| !x.starts_with("label pack "));
        w.extend(problems);
        Ok(())
    }

    pub fn status(&self) -> StatusView {
        let labels = self.labels();
        StatusView {
            version: app_version(),
            provider: self.provider.name().to_string(),
            account_sources: self
                .accounts
                .iter()
                .map(|p| SourceView {
                    chain: p.chain(),
                    name: p.name().to_string(),
                })
                .collect(),
            cache: self.cache_path.as_ref().map(|p| p.display().to_string()),
            labelled_addresses: labels.len(),
            packs: labels.packs().len(),
            user_labels_dir: self.user_labels_dir().map(|p| p.display().to_string()),
            warnings: self
                .warnings
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        }
    }

    /// Work out whether the user pasted an address or a transaction id, and on which chain.
    /// Bitcoin and Tron transaction ids look alike (64 hex characters): Bitcoin is asked
    /// first, then Tron.
    pub async fn resolve(&self, req: ResolveRequest) -> Result<ResolveView> {
        let q = req.query.trim();
        let hex64 = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
        if let Some(body) = q.strip_prefix("0x").or_else(|| q.strip_prefix("0X"))
            && hex64(body)
        {
            let txid = normalize_tx_hash(Chain::Ethereum, q)?;
            // Ethereum first, then its rollups (ADR-0026): the first that has it. When
            // Ethereum itself cannot answer (no key), it stays on Ethereum, whose page says
            // why. When Ethereum has no such transaction and a rollup cannot be read, the
            // other rollups are still asked; if none of them has it, the failed read is
            // reported, not "Ethereum has no such transaction" (audit ER-13).
            let mut failed: Vec<(Chain, ProviderError)> = Vec::new();
            for chain in [
                Chain::Ethereum,
                Chain::Arbitrum,
                Chain::Base,
                Chain::Optimism,
            ] {
                let Ok(p) = self.account_provider(chain) else {
                    continue;
                };
                match p.tx(&txid).await {
                    Ok(_) => return Ok(ResolveView::Transaction { txid, chain }),
                    Err(ProviderError::NotFound(_)) => continue,
                    Err(_) if chain == Chain::Ethereum => break,
                    Err(e) => failed.push((chain, e)),
                }
            }
            if !failed.is_empty() {
                let names: Vec<&str> = failed.iter().map(|(c, _)| c.display_name()).collect();
                let (_, first) = failed.swap_remove(0);
                return Err(ServiceError::new(
                    ServiceError::from(first).kind,
                    format!(
                        "Ethereum has no transaction with this hash, and {} could not be asked whether it is there: try again.",
                        names.join(" and ")
                    ),
                ));
            }
            return Ok(ResolveView::Transaction {
                txid,
                chain: Chain::Ethereum,
            });
        }
        if hex64(q) {
            let id = q.to_ascii_lowercase();
            let bitcoin = self.provider.tx(&id).await;
            let tron = match (&bitcoin, self.account_provider(Chain::Tron)) {
                (Err(ProviderError::NotFound(_)), Ok(tron)) => Some(tron.tx(&id).await),
                _ => None,
            };
            return match (bitcoin, tron) {
                (Ok(_), _) => Ok(ResolveView::Transaction {
                    txid: id,
                    chain: Chain::Bitcoin,
                }),
                (_, Some(Ok(_))) => Ok(ResolveView::Transaction {
                    txid: id,
                    chain: Chain::Tron,
                }),
                (Err(ProviderError::NotFound(_)), Some(Err(ProviderError::NotFound(_))))
                | (Err(ProviderError::NotFound(_)), None) => Err(ServiceError::new(
                    ErrorKind::NotFound,
                    "No Bitcoin or Tron transaction has this id.",
                )),
                // A source could not answer: Bitcoin, as the transaction page will say if
                // it is not there.
                _ => Ok(ResolveView::Transaction {
                    txid: id,
                    chain: Chain::Bitcoin,
                }),
            };
        }
        // In plain words: the parser's own reason ("bech32: decoding segwit address failed")
        // tells a first-time user nothing (review 4).
        let address = Address::detect(q).map_err(|_| ServiceError::invalid(NOT_AN_ID))?;
        Ok(ResolveView::Address {
            chain: address.chain(),
            supported: address.chain() == Chain::Bitcoin
                || self.account_provider(address.chain()).is_ok(),
            address: address.to_string(),
        })
    }

    pub async fn btc_address(&self, req: AddressRequest) -> Result<AddressView> {
        let address = Address::parse(Chain::Bitcoin, &req.address)?;
        let summary = self.provider.address_summary(&address).await?;
        // Older pages go on from the last transaction already shown (review 5: the page
        // showed the 50 newest and nothing else).
        let from = req.after.as_deref().map(normalize_txid).transpose()?;
        let mut txs = Vec::new();
        // The history ended: a page came back empty.
        let mut ended = false;
        for _ in 0..req.pages.clamp(1, 20) {
            let after = txs
                .last()
                .map(|t: &ct_core::UtxoTx| t.txid.clone())
                .or_else(|| from.clone());
            let page = self
                .provider
                .address_txs(&address, after.as_deref())
                .await?;
            if page.is_empty() {
                ended = true;
                break;
            }
            txs.extend(page);
        }
        let transactions = txs
            .iter()
            .map(|t| {
                let received: u64 = t
                    .outputs
                    .iter()
                    .filter(|o| o.address.as_ref() == Some(&address))
                    .map(|o| o.value)
                    .sum();
                let sent: u64 = t
                    .inputs
                    .iter()
                    .filter(|i| i.address.as_ref() == Some(&address))
                    .map(|i| i.value)
                    .sum();
                TxBrief {
                    txid: t.txid.clone(),
                    height: t.block.as_ref().map(|b| b.height),
                    time: t.block.as_ref().map(|b| b.time),
                    net: received as i64 - sent as i64,
                    fee: t.fee,
                    inputs: t.inputs.len(),
                    outputs: t.outputs.len(),
                }
            })
            .collect::<Vec<_>>();
        let labels = self.labels();
        Ok(AddressView {
            address: address.to_string(),
            chain: Chain::Bitcoin,
            balance: summary.balance() as u64,
            // From the newest, the count says whether older ones are left; further back only
            // an empty page does.
            more: !ended && (from.is_some() || (transactions.len() as u64) < summary.tx_count),
            labels: labels
                .all(&address)
                .into_iter()
                .map(|r| label_view(&r))
                .collect(),
            summary,
            transactions,
        })
    }

    pub async fn btc_tx(&self, req: TxRequest) -> Result<TxView> {
        let txid = normalize_txid(&req.txid)?;
        let tx = self.provider.tx(&txid).await?;
        let spends = self.provider.outspends(&txid).await?;
        let labels = self.labels();
        let label_of = |a: Option<&Address>| {
            a.and_then(|a| labels.all(a).into_iter().next().map(|r| label_view(&r)))
        };
        let shape = classify(&tx);
        let change = detect_change(&tx);
        let peel = is_peel_step(&tx, change.as_ref());
        Ok(TxView {
            txid: tx.txid.clone(),
            block: tx.block.clone(),
            fee: tx.fee,
            vsize: tx.vsize,
            total_in: tx.total_in(),
            total_out: tx.total_out(),
            shape: shape_view(&shape),
            change: change.map(|c| ChangeView {
                output: c.output,
                confidence: c.confidence,
                evidence: c.evidence,
            }),
            peel,
            inputs: tx
                .inputs
                .iter()
                .map(|i| InputView {
                    address: i.address.as_ref().map(ToString::to_string),
                    value: i.value,
                    script_type: i.script_type.as_ref().map(script_name),
                    prev_txid: i.prev_txid.clone(),
                    prev_vout: i.prev_vout,
                    coinbase: i.is_coinbase,
                    label: label_of(i.address.as_ref()),
                })
                .collect(),
            outputs: tx
                .outputs
                .iter()
                .map(|o| {
                    let s = spends.get(o.index as usize);
                    OutputView {
                        index: o.index,
                        address: o.address.as_ref().map(ToString::to_string),
                        value: o.value,
                        script_type: script_name(&o.script_type),
                        label: label_of(o.address.as_ref()),
                        spendable: o.script_type.is_spendable(),
                        spent: s.is_some_and(|s| s.spent),
                        spent_by: s.and_then(|s| s.spending_txid.clone()),
                        spent_height: s.and_then(|s| s.block.as_ref().map(|b| b.height)),
                    }
                })
                .collect(),
        })
    }

    pub async fn btc_trace(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<TraceView> {
        self.btc_trace_stoppable(req, progress, &std::sync::atomic::AtomicBool::new(false))
            .await
    }

    /// As [`Self::btc_trace`]; setting `stop` ends the trace early: what was found so far is
    /// reported and the branches still open are "not followed: trace stopped by you".
    pub async fn btc_trace_stoppable(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<TraceView> {
        let key = recent::key("btc", &req);
        // Every request the trace sends is noted for its evidence bundle (ADR-0060), with the
        // answers as received, of which those naming the report's transactions are held
        // (ADR-0072).
        let log = ct_providers::RequestLog::keeping_answers();
        let mut view =
            ct_providers::with_request_log(&log, self.btc_trace_run(req, progress, stop)).await?;
        if let Some(data) = &mut view.data {
            data.requests = Some(log.list());
            self.hold_answers(&log, data.evidence.as_deref(), &view.report);
        }
        // A trace the user stopped is not the answer to its request: never shown again as one.
        if !stop.load(std::sync::atomic::Ordering::Relaxed) {
            self.recent.put_bitcoin(key, &view, &self.evidence);
        }
        Ok(view)
    }

    /// The result of this request if it was traced since the app started, as it was traced
    /// then (`generated_at` says when); nothing is read. `None`: trace it.
    pub fn btc_trace_recall(&self, req: TraceRequest) -> Option<TraceView> {
        self.recent.bitcoin(recent::key("btc", &req))
    }

    /// As [`Self::btc_trace_recall`] for Ethereum, the rollups and Tron.
    pub fn account_trace_recall(&self, req: AccountTraceRequest) -> Option<AccountTraceView> {
        self.recent.account(recent::key("account", &req))
    }

    async fn btc_trace_run(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<TraceView> {
        let seed = remake::bitcoin_seed(&req)?;
        let defaults = TraceConfig::default();
        let config = TraceConfig {
            direction: req.direction,
            max_hops: req.max_hops.unwrap_or(defaults.max_hops).clamp(1, 100),
            max_txs: req.max_txs.unwrap_or(defaults.max_txs).clamp(1, 5_000),
            min_amount: req.min_sats,
            check_addresses: req.check_addresses.unwrap_or(true),
            // A share of 0 is passed on (and refused), never read as "the whole output".
            seed_share: req.share_sats,
            mixed_in: req.mixed_in.as_deref().map(normalize_txid).transpose()?,
            continued_from: req
                .continued_from
                .as_deref()
                .map(normalize_trail)
                .transpose()?,
            as_of_height: req.as_of_height,
            ..defaults
        };
        // The tip before the first request (ADR-0088): every answer the trace reads is given
        // after it, so "Verify facts" judges a spend or a confirmation against it, not against
        // the tip read as the trace ends.
        let start_height = match req.as_of_height {
            Some(h) => {
                check_as_of(h, self.provider.tip_height().await.ok())?;
                Some(h)
            }
            None => self.provider.tip_height().await.ok(),
        };
        let labels = self.labels();
        let provider = ct_providers::bitcoin::Stoppable::new(self.provider.as_ref(), stop);
        // Everything the trace reads is kept, so its facts can be verified (ADR-0016).
        let recorder = ct_trace::testing::Recorder::new(&provider);
        // Every label looked up is kept with the recording: a replay reads them from it
        // (ADR-0088 part B), whatever the packs hold by then.
        let recorded_labels = recorder.labels(labels.as_ref());
        let report =
            ct_trace::trace_bitcoin(&recorder, &recorded_labels, seed, config, progress).await?;
        let graph = ct_trace::graph::build(&report);
        let generated_at = now_secs();
        let tip_height = self.provider.tip_height().await.ok();
        let mut recording = recorder.into_recording();
        recording.tip_height = req.as_of_height.or(tip_height);
        recording.start_height = start_height;
        // Possibly a service's payout chain on the way (ADR-0098): beside the report.
        let payout_chains = payout_chain::found(&report, &recording.txs);
        // Payments into THORChain and what the network paid out for them (ADR-0104): beside
        // the report. Not for a trace as of an earlier block, nor one the user stopped.
        let swaps = match &self.swap_node {
            Some(node)
                if req.as_of_height.is_none()
                    && !stop.load(std::sync::atomic::Ordering::Relaxed) =>
            {
                let found = swaps::bitcoin_deposits(&labels, &report, &recording.txs);
                swaps::notes(&self.swap_readers(node), found).await
            }
            _ => Vec::new(),
        };
        // Who sent a forward trace's payment: the addresses its start transactions spent from.
        let paid_by: Vec<ct_core::Address> = if report.direction == ct_trace::Direction::Forward {
            let mut seeds: Vec<&str> = report
                .seed_outputs
                .iter()
                .map(|o| o.txid.as_str())
                .collect();
            seeds.dedup();
            seeds
                .iter()
                .filter_map(|t| recording.txs.get(*t))
                .flat_map(|t| t.inputs.iter().filter_map(|i| i.address.clone()))
                .collect()
        } else {
            Vec::new()
        };
        // What a check of its answer only checks (ADR-0093).
        let answer = verify::bitcoin_answer_facts(&report, &recording);
        let evidence = self.evidence.put(evidence::Evidence::Bitcoin { recording });
        self.evidence.set_answer(&evidence, answer);
        let data = TraceData {
            app_version: app_version(),
            chain: Chain::Bitcoin,
            source: self.provider.name().to_string(),
            tip_height,
            cached: self.cache_path.is_some(),
            labels: self.label_data(&labels),
            as_of_height: req.as_of_height,
            evidence: Some(evidence),
            requests: None,
        };
        // What the label data says of the start and of the sanctions labels' dates (review
        // 5, findings 6 and 8): beside the report, never in it.
        let label_notes = label_notes::bitcoin(&labels, &report, paid_by.iter());
        Ok(TraceView {
            report,
            graph,
            generated_at,
            data: Some(data),
            label_notes,
            payout_chains,
            swaps,
        })
    }

    /// An Ethereum or Tron transaction with every value movement in it.
    pub async fn account_tx(&self, req: AccountTxRequest) -> Result<AccountTxView> {
        let p = self.account_provider(req.chain)?;
        let hash = normalize_tx_hash(req.chain, &req.hash)?;
        let tx = p.tx(&hash).await?;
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

    /// An account-chain address: facts, labels and one page of its activity, newest first.
    pub async fn account_address(&self, req: AccountAddressRequest) -> Result<AccountAddressView> {
        let p = self.account_provider(req.chain)?;
        let address = Address::parse(req.chain, req.address.trim())?;
        let cursor = req
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let summary = p.account(&address).await?;
        let page = p.recent(&address, cursor).await?;
        // Current token balances with the first page (a failure is shown, not fatal).
        let (tokens, tokens_error) = if cursor.is_none() {
            match p.token_balances(&address).await {
                Ok(t) => (
                    Some(
                        t.iter()
                            .map(|b| TokenBalanceView {
                                asset: AssetView::from(&b.asset),
                                amount: b.amount,
                            })
                            .collect(),
                    ),
                    None,
                ),
                Err(e) => (None, Some(e.to_string())),
            }
        } else {
            (None, None)
        };
        let (freezes, freezes_error) = if cursor.is_none() {
            self.freeze_views(p, &address).await
        } else {
            (None, None)
        };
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
            summary: AccountSummaryView {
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
            },
            labels: labels
                .all(&address)
                .into_iter()
                .map(|r| label_view(&r))
                .collect(),
            transfers,
            lookalikes: lookalike::on_page(&address, &page.transfers),
            next: page.next,
            tokens,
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
        let key = recent::key("account", &req);
        let view = self.account_trace_on(&stoppable, p, req, progress).await?;
        if !stop.load(std::sync::atomic::Ordering::Relaxed) {
            self.recent.put_account(key, &view, &self.evidence);
        }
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
        let run = self.account_trace_run(provider, tip, req, progress);
        let mut view = ct_providers::with_request_log(&log, run).await?;
        if let Some(data) = &mut view.data {
            data.requests = Some(log.list());
            self.hold_answers(&log, data.evidence.as_deref(), &view.report);
        }
        Ok(view)
    }

    /// Holds, under the trace's evidence id, the answers its log kept that name a transaction
    /// of its report (ADR-0072); the rest are let go here.
    fn hold_answers(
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
            &saved.tronscan_key,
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
                .unwrap_or(defaults.max_addresses)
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
        let recorder = ct_trace::account::testing::AccountRecorder::new(provider);
        // Every label looked up is kept with the recording: a replay reads them from it.
        let recorded_labels = recorder.labels(labels.as_ref());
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
        });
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
        let pays_into = pays_into::at_busy_ends(provider, &labels, &report, req.as_of_height).await;
        // Payments into THORChain and what the network paid out for them (ADR-0104).
        let swaps = match &self.swap_node {
            Some(node) if req.as_of_height.is_none() => {
                let found = swaps::account_deposits(&labels, &report);
                swaps::notes(&self.swap_readers(node), found).await
            }
            _ => Vec::new(),
        };
        let generated_at = now_secs();
        let tip_height = tip.tip_height().await.ok();
        let mut recording = recorder.into_recording();
        // What the trace read about its start address says whether that address is itself a
        // busy wallet (ADR-0066); the trace followed it either way.
        let busy_start =
            busy_start::at_start(&report, recording.accounts.get(report.seed_to.as_str()));
        // No history holds a movement after this block; how far each one read to its end is
        // complete is its last page's `complete_to`, read before the page (ADR-0088): a tip read
        // now is later than a busy address's history read minutes ago.
        recording.tip_height = req.as_of_height.or(tip_height);
        recording.history_source = Some(history_source);
        recording.tx_source = Some(provider.name().to_string());
        recording.arrivals = arrivals;
        let evidence = self.evidence.put(evidence::Evidence::Account { recording });
        // What a check of its answer only checks (ADR-0093).
        self.evidence
            .set_answer(&evidence, verify::answer_facts(&report));
        let data = TraceData {
            app_version: app_version(),
            chain,
            source: provider.name().to_string(),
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
            swaps,
        })
    }

    pub fn label_lookup(&self, req: LabelLookupRequest) -> Result<Vec<LabelView>> {
        // Labels are kept per chain: the same hex address on Base is not Ethereum's party.
        let address = address_on(req.chain, &req.address)?;
        Ok(self
            .labels()
            .all(&address)
            .into_iter()
            .map(|r| label_view(&r))
            .collect())
    }

    pub fn label_packs(&self) -> Vec<PackView> {
        self.labels()
            .packs()
            .iter()
            .map(|p| PackView {
                id: p.meta.id.clone(),
                title: p.meta.title.clone(),
                source: p.meta.source.clone(),
                licence: p.meta.licence.clone(),
                as_of: p.meta.as_of.clone(),
                labels: p.labels,
                origin: p.origin.clone(),
                category: p.meta.category,
                confidence: p.meta.confidence,
                digest: p.digest.clone(),
            })
            .collect()
    }

    /// The label data in use, as a trace records it.
    fn label_data(&self, labels: &LabelIndex) -> LabelDataView {
        let user = self.user_labels_dir();
        LabelDataView {
            digest: labels.digest(),
            labelled_addresses: labels.len(),
            packs: labels
                .packs()
                .iter()
                .map(|p| {
                    let path = std::path::Path::new(&p.origin);
                    let builtin = p.origin == "built-in";
                    PackRef {
                        id: p.meta.id.clone(),
                        title: p.meta.title.clone(),
                        as_of: p.meta.as_of.clone(),
                        labels: p.labels,
                        origin: if builtin {
                            "built-in"
                        } else if user.as_deref().is_some_and(|u| path.starts_with(u)) {
                            "user"
                        } else {
                            "extra"
                        }
                        .to_string(),
                        // Built-in packs name their file in data/labels, so their digest
                        // can be checked against the published file.
                        file: p.file.clone(),
                        digest: p.digest.clone(),
                    }
                })
                .collect(),
        }
    }

    /// Add a label to the user's own pack and reload.
    pub fn label_add(&self, req: AddLabelRequest) -> Result<Vec<LabelView>> {
        let address = address_on(req.chain, &req.address)?;
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        labels::add_user_label(
            &dir,
            &address,
            &req.entity,
            req.category,
            req.confidence,
            req.note,
            req.source,
        )?;
        self.reload_labels()?;
        self.label_lookup(LabelLookupRequest {
            address: address.to_string(),
            chain: Some(address.chain()),
        })
    }

    /// Remove one of the user's own labels (their pack only; built-in labels never change)
    /// and reload. Returns the address's labels as they are now.
    pub fn label_remove(&self, req: RemoveLabelRequest) -> Result<Vec<LabelView>> {
        let address = address_on(req.chain, &req.address)?;
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        labels::remove_user_label(&dir, &address, &req.entity)?;
        self.reload_labels()?;
        self.label_lookup(LabelLookupRequest {
            address: address.to_string(),
            chain: Some(address.chain()),
        })
    }

    /// "My own exchange withdrawal" (ADR-0050): read the transaction, find the wallet that paid
    /// the user's address and, with `save`, label it as the exchange in the user's own pack.
    pub async fn label_from_withdrawal(
        &self,
        req: WithdrawalSeedRequest,
    ) -> Result<WithdrawalSeedView> {
        let exchange = req.exchange.trim().to_string();
        if exchange.is_empty() {
            return Err(ServiceError::invalid("name the exchange you withdrew from"));
        }
        let to = Address::parse(req.chain, &req.to)?;
        let (hash, time, payers) = if req.chain == Chain::Bitcoin {
            let txid = normalize_txid(&req.hash)?;
            let tx = self.provider.tx(&txid).await?;
            let payers = withdrawal::bitcoin_payers(&tx, &to)?;
            (txid, tx.block.as_ref().map(|b| b.time), payers)
        } else {
            let hash = normalize_tx_hash(req.chain, &req.hash)?;
            let tx = self.account_provider(req.chain)?.tx(&hash).await?;
            let payers = withdrawal::account_payers(&tx, &to)?;
            (hash, tx.block.as_ref().map(|b| b.time), payers)
        };
        let day = time.map(|t| date(t).chars().take(10).collect::<String>());
        let labels = self.labels();
        let mut wallets: Vec<SeedWalletView> = payers
            .iter()
            .map(|a| {
                let have: Vec<LabelView> =
                    labels.all(a).into_iter().map(|r| label_view(&r)).collect();
                let status = withdrawal::status(have.iter().map(|l| l.entity.as_str()), &exchange);
                SeedWalletView {
                    address: a.to_string(),
                    status: status.to_string(),
                    labels: have,
                    note: withdrawal::seed_note(
                        &exchange,
                        &hash,
                        &to,
                        day.as_deref(),
                        req.chain == Chain::Bitcoin,
                    ),
                }
            })
            .collect();
        let mut saved = 0;
        if req.save {
            let dir = self
                .user_labels_dir()
                .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
            // Writing the labels waits for their lock and reloads every pack: not on a
            // worker the other requests need (as `label_add` runs, audit ST-9).
            saved = off_the_async_workers(|| -> Result<usize> {
                let mut saved = 0;
                for (w, a) in wallets.iter_mut().zip(&payers) {
                    if w.status == "new" {
                        labels::add_user_label(
                            &dir,
                            a,
                            &exchange,
                            ct_core::EntityCategory::Exchange,
                            ct_core::Confidence::Medium,
                            Some(w.note.clone()),
                            Some(hash.clone()),
                        )?;
                        saved += 1;
                    }
                }
                if saved > 0 {
                    self.reload_labels()?;
                    let labels = self.labels();
                    for (w, a) in wallets.iter_mut().zip(&payers) {
                        w.labels = labels.all(a).into_iter().map(|r| label_view(&r)).collect();
                    }
                }
                Ok(saved)
            })?;
        }
        Ok(WithdrawalSeedView {
            chain: req.chain,
            hash,
            day,
            exchange,
            to: to.to_string(),
            wallets,
            saved,
        })
    }

    /// Whether a newer version is published: one request to GitHub, only when the user asks
    /// (Settings' button), never on its own (`update.rs`).
    pub async fn update_check(&self) -> Result<update::UpdateView> {
        update::check(&app_version()).await
    }

    /// Send one SHA-256 digest to the public OpenTimestamps calendars and hand back their
    /// answers (ADR-0072): only when the user asks, for an evidence bundle (`timestamp.rs`).
    pub async fn timestamp_digest(&self, req: TimestampRequest) -> Result<TimestampView> {
        timestamp::stamp(req).await
    }

    /// Download the latest OFAC list into the user labels folder and reload.
    pub async fn update_ofac(&self) -> Result<OfacUpdateView> {
        let dir = self
            .user_labels_dir()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))?;
        let xml = labels::download_ofac().await?;
        let path = dir.join("ofac-sdn.toml");
        // Parsing the list, writing it under the labels' lock and reloading every pack: not
        // on a worker the other requests need (audit ST-9).
        let (pack, stats) = off_the_async_workers(|| -> Result<_> {
            let written = labels::write_ofac_pack(&xml, &path)?;
            self.reload_labels()?;
            Ok(written)
        })?;
        Ok(OfacUpdateView {
            as_of: pack.pack.as_of,
            addresses: stats.addresses,
            entries: stats.entries,
            unsupported: stats.unsupported,
            reassigned: stats.reassigned,
            invalid: stats.invalid,
            path: path.display().to_string(),
        })
    }
}

/// Case files (ADR-0013): one method per UI command, as for everything else.
impl AppService {
    fn case_store(&self) -> Result<&cases::CaseStore> {
        self.cases.as_ref().ok_or_else(|| {
            ServiceError::internal("no user data folder found, so cases cannot be kept")
        })
    }

    pub fn case_list(&self) -> Result<cases::CaseListView> {
        Ok(self.case_store()?.list())
    }

    pub fn case_create(&self, req: cases::CaseCreateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.create(req)
    }

    pub fn case_get(&self, req: cases::CaseIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.get(&req.id)
    }

    pub fn case_update(&self, req: cases::CaseUpdateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.update(req)
    }

    pub fn case_delete(&self, req: cases::CaseIdRequest) -> Result<()> {
        self.case_store()?.delete(&req.id)
    }

    /// Save a trace (its request and the result as shown) into a case, with the facts it
    /// read when this run still holds them (so it can be verified later).
    pub fn case_add_trace(&self, req: cases::CaseAddTraceRequest) -> Result<cases::CaseFile> {
        let held = req.view["data"]["evidence"]
            .as_str()
            .and_then(|id| Some((self.evidence.get(id)?, self.evidence.check(id))));
        // A check made before saving is recorded with the trace, when the facts checked are
        // those of the trace being saved (at least its starting transaction).
        let checked = held
            .as_ref()
            .filter(|(e, _)| verify::evidence_fits(e, &req.request))
            .and_then(|(_, check)| *check);
        // Saved with the facts of this very trace: a check run on its page afterwards is
        // recorded in the case too (review 5: "save, then verify" left the case unverified).
        let saved_from = held
            .as_ref()
            .filter(|(e, _)| verify::evidence_fits(e, &req.request))
            .and_then(|_| req.view["data"]["evidence"].as_str().map(str::to_string));
        let evidence = held.map(|(e, _)| e.to_file());
        let case = req.id.clone();
        let file = self.case_store()?.add_trace_with(req, evidence, checked)?;
        // Saved traces are appended.
        if let (Some(id), Some(added)) = (saved_from, file.traces.last()) {
            self.evidence.note_saved(&id, &case, &added.id);
        }
        Ok(file)
    }

    pub fn case_trace(&self, req: cases::CaseTraceRequest) -> Result<cases::CaseTraceView> {
        self.case_store()?.trace(&req.id, &req.trace)
    }

    pub fn case_update_trace(&self, req: cases::CaseUpdateTraceRequest) -> Result<cases::CaseFile> {
        self.case_store()?.update_trace(req)
    }

    pub fn case_workspace(&self, req: cases::CaseIdRequest) -> Result<cases::CaseWorkspace> {
        self.case_store()?.workspace(&req.id)
    }

    pub fn case_set_workspace(
        &self,
        req: cases::CaseWorkspaceRequest,
    ) -> Result<cases::CaseWorkspace> {
        self.case_store()?.set_workspace(req)
    }

    pub fn case_save_finding(&self, req: cases::CaseFindingRequest) -> Result<cases::CaseFile> {
        self.case_store()?.save_finding(req)
    }

    pub fn case_remove_finding(&self, req: cases::CaseFindingIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_finding(req)
    }

    pub fn case_add_bookmark(&self, req: cases::CaseBookmarkRequest) -> Result<cases::CaseFile> {
        self.case_store()?.add_bookmark(req)
    }

    pub fn case_remove_bookmark(
        &self,
        req: cases::CaseBookmarkIdRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.remove_bookmark(req)
    }

    /// Keep a picture in a case: a snip of a saved trace's view, or one the investigator
    /// supplied (ADR-0075).
    pub fn case_picture_add(&self, req: cases::CasePictureAddRequest) -> Result<cases::CaseFile> {
        self.case_store()?.add_picture(req)
    }

    pub fn case_picture_update(
        &self,
        req: cases::CasePictureUpdateRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.update_picture(req)
    }

    pub fn case_pictures_order(
        &self,
        req: cases::CasePicturesOrderRequest,
    ) -> Result<cases::CaseFile> {
        self.case_store()?.order_pictures(req)
    }

    pub fn case_picture_remove(&self, req: cases::CasePictureIdRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_picture(req)
    }

    /// A picture's file, handed out only while it gives its fingerprint.
    pub fn case_picture_image(
        &self,
        req: cases::CasePictureIdRequest,
    ) -> Result<cases::PictureImageView> {
        self.case_store()?.picture_image(req)
    }

    pub fn case_activity(
        &self,
        req: cases::CaseActivityRequest,
    ) -> Result<cases::CaseActivityView> {
        self.case_store()?.activity(req)
    }

    pub fn case_log(&self, req: cases::CaseLogRequest) -> Result<()> {
        self.case_store()?.log(req)
    }

    /// Search the cases on this computer (ADR-0036 stage 3).
    pub fn case_search(&self, req: cases::CaseSearchRequest) -> Result<cases::CaseSearchView> {
        self.case_store()?.search(req)
    }

    pub fn case_remove_trace(&self, req: cases::CaseTraceRequest) -> Result<cases::CaseFile> {
        self.case_store()?.remove_trace(&req.id, &req.trace)
    }

    /// Write or remove a note on an address or transaction in a case.
    pub fn case_annotate(&self, req: cases::CaseAnnotateRequest) -> Result<cases::CaseFile> {
        self.case_store()?.annotate(req)
    }

    /// The whole case in one file (to keep with other records or open on another computer).
    pub fn case_export(&self, req: cases::CaseIdRequest) -> Result<cases::CaseExport> {
        self.case_store()?.export(&req.id)
    }

    /// Add an exported case as a new case.
    pub fn case_import(&self, req: cases::CaseImportRequest) -> Result<cases::CaseFile> {
        self.case_store()?
            .import(cases::ImportText::from_request(req.bundle)?)
    }
}

/// Runs work that blocks (file locks waited for, every label pack parsed) so that the async
/// workers go on serving other requests meanwhile: on the multi-threaded runtime both shells
/// use, this worker's other tasks are handed over first. Elsewhere (a test's single thread,
/// no runtime) there is nobody to hand them to, and the work simply runs.
fn off_the_async_workers<T>(work: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(tokio::runtime::RuntimeFlavor::MultiThread) => tokio::task::block_in_place(work),
        _ => work(),
    }
}

/// Continuations keep the chain of seeds back to the first trace ("first > … > previous").
/// Past this many, the first and the latest are kept.
const MAX_TRAIL: usize = 12;

/// A chain of trace seeds separated by " > ", each normalised.
/// A block to trace as of must exist: at or below the current tip (when the source says).
fn check_as_of(height: u64, tip: Option<u64>) -> Result<()> {
    match tip {
        Some(tip) if height > tip => Err(ServiceError::invalid(format!(
            "block {height} is not mined yet (the chain is at block {tip})"
        ))),
        _ => Ok(()),
    }
}

fn normalize_trail(text: &str) -> Result<String> {
    let mut parts: Vec<String> = text
        .split(" > ")
        .map(normalize_seed)
        .collect::<Result<_>>()?;
    if parts.len() > MAX_TRAIL {
        parts.drain(1..parts.len() - (MAX_TRAIL - 1));
    }
    Ok(parts.join(" > "))
}

/// The longest token symbol kept in a continuation's trail, in characters.
const MAX_SEED_SYMBOL: usize = 64;

/// A chain of account-trace seeds ("hash → address (SYMBOL)", as reports write them)
/// separated by " > ", each checked and normalised, at most `MAX_TRAIL` long.
fn normalize_account_trail(chain: Chain, text: &str) -> Result<String> {
    let mut parts: Vec<String> = text
        .split(" > ")
        .map(|part| {
            let bad = || ServiceError::invalid(format!("not a trace seed: {part}"));
            // A trace from several starts (ADR-0095): its count, first start and symbol.
            let (count, one) = several_starts(part);
            let (hash, rest) = one.split_once('→').ok_or_else(bad)?;
            let rest = rest.trim();
            let (address, symbol) = match rest.split_once(' ') {
                Some((a, s)) => (a, Some(s.trim())),
                None => (rest, None),
            };
            let symbol = match (count, part.rsplit_once(" (")) {
                (Some(_), Some((_, s))) if symbol.is_none() => Some(format!("({s}")),
                _ => symbol.map(str::to_string),
            };
            let hash = normalize_tx_hash(chain, hash.trim())?;
            let address = Address::parse(chain, address.trim_end_matches(';'))?;
            let start = match count {
                Some(n) => format!("{n} starts: {hash} → {address}; …"),
                None => format!("{hash} → {address}"),
            };
            Ok(match symbol {
                None => start,
                // The symbol is the token contract's own text, as the trace wrote it in its
                // seed (`UNI-V2`, `USD₮0`, `?` for none): kept as it is, bounded and plain.
                Some(s) => {
                    let sym = s
                        .strip_prefix('(')
                        .and_then(|s| s.strip_suffix(')'))
                        .map(str::trim)
                        .filter(|s| {
                            !s.is_empty()
                                && s.chars().count() <= MAX_SEED_SYMBOL
                                && !s.chars().any(char::is_control)
                                && !labels::invisible_or_direction(s)
                        })
                        .ok_or_else(bad)?;
                    format!("{start} ({sym})")
                }
            })
        })
        .collect::<Result<_>>()?;
    if parts.len() > MAX_TRAIL {
        parts.drain(1..parts.len() - (MAX_TRAIL - 1));
    }
    Ok(parts.join(" > "))
}

/// A seed text of a trace from several starts ("N starts: first; second; …", ADR-0095): the
/// count and the first start's text (an account seed's symbol, after the last start, is not
/// part of it). A trail keeps the count and the first start: "N starts: first; …".
fn several_starts(text: &str) -> (Option<u32>, &str) {
    let Some((count, starts)) = text.trim().split_once(" starts: ") else {
        return (None, text);
    };
    match count.parse::<u32>() {
        Ok(n) if n >= 2 => (
            Some(n),
            starts.split("; ").next().unwrap_or_default().trim(),
        ),
        _ => (None, text),
    }
}

/// A trace seed as written in reports ("txid", "txid:vout" or "txid → address"), checked and
/// normalised so only a real seed is recorded as the trace a continuation came from.
fn normalize_seed(text: &str) -> Result<String> {
    if let (Some(n), first) = several_starts(text) {
        return Ok(format!("{n} starts: {}; …", normalize_seed(first)?));
    }
    let (tx, address) = match text.split_once('→') {
        Some((tx, address)) => (tx.trim(), Some(address.trim())),
        None => (text.trim(), None),
    };
    let (txid, vout) = match tx.split_once(':') {
        Some((txid, vout)) => {
            let vout: u32 = vout
                .parse()
                .map_err(|_| ServiceError::invalid(format!("not an output number: {vout}")))?;
            (txid, Some(vout))
        }
        None => (tx, None),
    };
    let txid = normalize_txid(txid)?;
    Ok(match (vout, address) {
        (Some(_), Some(_)) => {
            return Err(ServiceError::invalid(format!("not a trace seed: {text}")));
        }
        (Some(vout), None) => format!("{txid}:{vout}"),
        (None, Some(address)) => format!(
            "{txid} → {}",
            Address::parse(Chain::Bitcoin, address)?.as_str()
        ),
        (None, None) => txid,
    })
}

/// An address on the chain named, or, without one, on the chain its form says (a `0x` address
/// is Ethereum's): labels are kept per chain (audit LA-11).
fn address_on(chain: Option<Chain>, text: &str) -> Result<Address> {
    Ok(match chain {
        Some(chain) => Address::parse(chain, text.trim())?,
        None => Address::detect(text)?,
    })
}

fn label_view(r: &LabelRecord) -> LabelView {
    LabelView {
        entity: r.entity.clone(),
        category: r.category,
        category_name: r.category.as_str().to_string(),
        confidence: r.confidence,
        pack: r.pack_id.clone(),
        source: r.source.clone(),
        as_of: r.as_of.clone(),
        note: r.note.clone(),
        basis: r.basis,
        role: r.role.clone(),
        listed_from: r.listed_from.clone(),
        listed_to: r.listed_to.clone(),
        caution: r.caution.clone(),
    }
}

fn script_name(s: &ScriptType) -> String {
    match s {
        ScriptType::P2pk => "p2pk".into(),
        ScriptType::P2pkh => "p2pkh".into(),
        ScriptType::P2sh => "p2sh".into(),
        ScriptType::P2wpkh => "p2wpkh".into(),
        ScriptType::P2wsh => "p2wsh".into(),
        ScriptType::P2tr => "p2tr".into(),
        ScriptType::Multisig => "multisig".into(),
        ScriptType::OpReturn => "op_return".into(),
        ScriptType::Other(o) => o.clone(),
    }
}

fn shape_view(shape: &TxShape) -> ShapeView {
    let (kind, coinjoin_confidence, evidence) = match shape {
        TxShape::Coinbase => ("coinbase", None, vec![]),
        TxShape::CoinJoin(i) => ("coinjoin", Some(i.confidence), i.evidence.clone()),
        TxShape::WhirlpoolTx0(i) => ("whirlpool_tx0", Some(i.confidence), i.evidence.clone()),
        TxShape::Consolidation { .. } => ("consolidation", None, vec![]),
        TxShape::BatchPayout { .. } => ("batch_payout", None, vec![]),
        TxShape::Simple => ("simple", None, vec![]),
    };
    ShapeView {
        kind: kind.into(),
        description: shape.describe(),
        service_confidence: shape.service_confidence(),
        coinjoin_confidence,
        evidence,
    }
}

/// Human-readable date for messages.
/// The settings file: the one configured, else `settings.json` in the app's data folder.
fn settings_path(config: &ServiceConfig) -> Option<PathBuf> {
    config
        .settings
        .clone()
        .or_else(|| Some(ct_store::app_data_dir()?.join("settings.json")))
}

/// The proxy this run uses, from the settings: `Ok(None)` for none saved. An error (its
/// words go to the user, so they hold no address: a proxy may carry a password) when the
/// settings cannot be read, so whether a proxy was asked for is not known, or hold a proxy
/// that is not a proxy address. The caller then sends nothing instead of connecting directly.
fn startup_proxy(
    settings: &settings::SettingsStore,
) -> std::result::Result<Option<String>, String> {
    let saved = settings.try_load().map_err(|e| e.to_string())?;
    match saved.proxy {
        None => Ok(None),
        Some(p) => ct_providers::parse_proxy(&p).map(Some).map_err(|why| {
            format!("the proxy saved in Settings cannot be used ({why}); save it again in Settings, or remove it, then start ChainTrail again")
        }),
    }
}

/// Open the cache. A damaged file is moved aside (`<name>.broken-<time>`) and a new one
/// started; if the cache still cannot be used (in use by another program, disk full), the
/// app runs without it. Either way the problem is reported, never a failure to start.
fn open_cache(path: &std::path::Path, warnings: &mut Vec<String>) -> Option<ct_store::Store> {
    let first = match ct_store::Store::open(path) {
        Ok(s) => return Some(s),
        // Written by a newer ChainTrail: never moved aside (it is not damaged, and that
        // version still needs it); this one runs without a cache.
        Err(e @ ct_store::StoreError::SchemaTooNew { .. }) => {
            warnings.push(format!(
                "The cache was written by a newer version of ChainTrail ({e}); running without it. Update ChainTrail to use it again."
            ));
            return None;
        }
        Err(e) => e.to_string(),
    };
    let damaged = [
        "not a database",
        "malformed",
        "corrupt",
        "file is not a database",
    ]
    .iter()
    .any(|k| first.contains(k));
    if damaged {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let aside = path.with_extension(format!("broken-{stamp}"));
        if std::fs::rename(path, &aside).is_ok() {
            match ct_store::Store::open(path) {
                Ok(s) => {
                    warnings.push(format!(
                        "The cache was damaged ({first}); it was kept beside the new one as {} and a new one started.",
                        crate::error::file_name(&aside)
                    ));
                    return Some(s);
                }
                Err(e) => {
                    warnings.push(format!(
                        "The cache could not be recreated ({e}); running without it."
                    ));
                    return None;
                }
            }
        }
    }
    warnings.push(format!(
        "The cache could not be opened ({first}); running without it (slower, nothing is kept)."
    ));
    None
}

/// This build's version, as traces record it and the app shows it: the package version, and
/// for a build that is not a release `+<build id>` (`CT_BUILD_ID` when it was compiled, set by
/// the test-build workflow to `test.<commit>`), so a report never names a release it was not
/// made with.
pub fn app_version() -> String {
    match option_env!("CT_BUILD_ID") {
        Some(id) if !id.is_empty() => format!("{}+{id}", env!("CARGO_PKG_VERSION")),
        _ => env!("CARGO_PKG_VERSION").to_string(),
    }
}

/// The time now, in Unix seconds.
pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn date(unix: u64) -> String {
    format_utc(unix)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::LabelLookup;

    /// A saved proxy that cannot be used, or settings that cannot be read, never mean
    /// "connect directly" (audit SEC-2, ER-1).
    #[test]
    fn a_proxy_that_cannot_be_used_is_an_error_at_start_never_no_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = settings::SettingsStore::new(Some(path.clone()));
        // No settings yet, and settings without a proxy: direct, as asked.
        assert_eq!(startup_proxy(&store), Ok(None));
        std::fs::write(&path, r#"{"alchemy_key":"k"}"#).unwrap();
        assert_eq!(startup_proxy(&store), Ok(None));
        std::fs::write(&path, r#"{"proxy":"socks5h://127.0.0.1:9050"}"#).unwrap();
        assert_eq!(
            startup_proxy(&store),
            Ok(Some("socks5h://127.0.0.1:9050".into()))
        );
        // No port: not a proxy address.
        std::fs::write(&path, r#"{"proxy":"socks5h://me:secret@127.0.0.1"}"#).unwrap();
        let e = startup_proxy(&store).unwrap_err();
        assert!(e.contains("cannot be used") && e.contains("port"), "{e}");
        assert!(!e.contains("secret"), "{e}");
        // Settings that cannot be read may hold a proxy.
        std::fs::write(&path, r#"{"proxy":"socks5h://127.0.0.1:9050""#).unwrap();
        let e = startup_proxy(&store).unwrap_err();
        assert!(e.contains("settings.json"), "{e}");
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d =
            std::env::temp_dir().join(format!("ct-service-{name}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// `ServiceConfig::in_folder` keeps the user's labels in its folder: a pack there is read
    /// (a broken one reported), a label added is written there, and nothing of the app's own
    /// data folder is read (audit TEST-14).
    #[test]
    fn a_folder_config_reads_and_writes_the_users_labels_there() {
        let dir = temp_dir("labels-folder");
        std::fs::create_dir_all(dir.join("labels")).unwrap();
        std::fs::write(dir.join("labels/broken.toml"), "not a pack").unwrap();
        let s = AppService::with_provider(
            Box::new(ct_trace::testing::MemoryBitcoin::new([])),
            ServiceConfig::in_folder(&dir),
            None,
        )
        .unwrap();
        let status = s.status();
        assert_eq!(
            status.user_labels_dir,
            Some(dir.join("labels").display().to_string())
        );
        assert!(
            status.warnings.iter().any(|w| w.contains("broken.toml")),
            "{:?}",
            status.warnings
        );
        s.label_add(AddLabelRequest {
            address: "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa".into(),
            chain: None,
            entity: "Mine".into(),
            category: ct_core::EntityCategory::Exchange,
            confidence: ct_core::Confidence::Low,
            note: None,
            source: None,
        })
        .unwrap();
        let written: Vec<_> = std::fs::read_dir(dir.join("labels"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n != "broken.toml" && n.ends_with(".toml"))
            .collect();
        assert_eq!(written.len(), 1, "{written:?}");
    }

    #[test]
    fn damaged_cache_is_moved_aside_but_a_newer_one_is_kept() {
        let dir = temp_dir("cache");
        // Damaged: moved aside, a new cache started.
        let bad = dir.join("bad.sqlite");
        std::fs::write(&bad, b"this is not a database at all, just text....").unwrap();
        let mut warnings = Vec::new();
        assert!(open_cache(&bad, &mut warnings).is_some());
        assert!(warnings[0].contains("damaged"), "{warnings:?}");
        assert!(
            std::fs::read_dir(&dir).unwrap().any(|e| e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("broken-"))
        );
        // Written by a newer version (schema 999): left in place, run without a cache.
        let newer = dir.join("newer.sqlite");
        drop(ct_store::Store::open(&newer).unwrap());
        let mut bytes = std::fs::read(&newer).unwrap();
        bytes[60..64].copy_from_slice(&999u32.to_be_bytes());
        std::fs::write(&newer, &bytes).unwrap();
        let mut warnings = Vec::new();
        assert!(open_cache(&newer, &mut warnings).is_none());
        assert!(warnings[0].contains("newer version"), "{warnings:?}");
        assert_eq!(std::fs::read(&newer).unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }
    use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};

    fn service() -> AppService {
        let t1 = tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 100_010_000)],
            &[(&addr(2), 100_000_000)],
        );
        let t2 = tx(
            &txid(2),
            101,
            &[(&txid(1), 0, &addr(2), 100_000_000)],
            &[(&addr(3), 99_990_000)],
        );
        AppService::with_provider(
            Box::new(MemoryBitcoin::new([t1, t2])),
            ServiceConfig::in_folder(&temp_dir("service")),
            None,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn resolves_queries() {
        let s = service();
        // A Bitcoin transaction the source knows.
        assert!(matches!(
            s.resolve(ResolveRequest { query: format!(" {} ", txid(1).to_uppercase()) }).await.unwrap(),
            ResolveView::Transaction { txid: t, chain: Chain::Bitcoin } if t == txid(1)
        ));
        // 0x + 64 hex: Ethereum.
        assert!(matches!(
            s.resolve(ResolveRequest {
                query: format!("0x{}", "A".repeat(64))
            })
            .await
            .unwrap(),
            ResolveView::Transaction {
                chain: Chain::Ethereum,
                ..
            }
        ));
        // Unknown on Bitcoin, no Tron source in this test: not found.
        assert!(
            s.resolve(ResolveRequest {
                query: "b".repeat(64)
            })
            .await
            .is_err()
        );
        assert!(matches!(
            s.resolve(ResolveRequest {
                query: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".into()
            })
            .await
            .unwrap(),
            ResolveView::Address {
                supported: false,
                ..
            }
        ));
        let err = s
            .resolve(ResolveRequest {
                query: "hello".into(),
            })
            .await
            .unwrap_err();
        assert_eq!(err.kind, ErrorKind::InvalidInput);
        // In plain words, without the address parser's own reason (review 4).
        assert_eq!(err.message, NOT_AN_ID);
        let cut = s
            .resolve(ResolveRequest {
                query: "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfseg".into(),
            })
            .await
            .unwrap_err();
        assert!(!cut.message.contains("bech32"), "{}", cut.message);
        assert!(cut.message.contains("Check that you copied all of it"));
        // About 60,000 addresses: the mining-pool set of 2019 is back from its authors' CC BY release.
        let n = s.status().labelled_addresses;
        assert!(n > 50_000, "{n}");
    }

    /// An account source that cannot be read (its host is down).
    struct Down(Chain);

    #[async_trait::async_trait]
    impl AccountProvider for Down {
        fn name(&self) -> &str {
            "down"
        }
        fn chain(&self) -> Chain {
            self.0
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            Err(self.down())
        }
        async fn account(&self, _: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
            Err(self.down())
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> ct_providers::Result<ct_core::HistoryPage> {
            Err(self.down())
        }
        async fn tx(&self, _: &str) -> ct_providers::Result<ct_core::AccountTx> {
            Err(self.down())
        }
        async fn recent(
            &self,
            _: &Address,
            _: Option<&str>,
        ) -> ct_providers::Result<ct_core::HistoryPage> {
            Err(self.down())
        }
    }

    impl Down {
        fn down(&self) -> ProviderError {
            ProviderError::Unavailable {
                source_name: "down".into(),
                detail: "no answer".into(),
            }
        }
    }

    /// A rollup that cannot be read does not end the search, and is not answered with
    /// "Ethereum has no such transaction" (audit ER-13).
    #[tokio::test]
    async fn resolving_goes_on_past_a_rollup_that_cannot_be_read() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let on = |chain: Chain, txs: Vec<ct_core::AccountTx>| {
            let mut p = MemoryAccount::new(txs);
            p.chain = Some(chain);
            Box::new(p)
        };
        let t = atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
        // Ethereum has none, Arbitrum is down, Base has it: Base.
        let s = service()
            .with_account_provider(on(Chain::Ethereum, vec![]))
            .with_account_provider(Box::new(Down(Chain::Arbitrum)))
            .with_account_provider(on(Chain::Base, vec![t.clone()]));
        assert!(matches!(
            s.resolve(ResolveRequest { query: hash(1) }).await.unwrap(),
            ResolveView::Transaction {
                chain: Chain::Base,
                ..
            }
        ));
        // None of those that answer has it: the failed read is said, with its chain.
        let e = s
            .resolve(ResolveRequest { query: hash(2) })
            .await
            .unwrap_err();
        assert_eq!(e.kind, ErrorKind::Unavailable);
        assert!(e.message.contains("Arbitrum One"), "{e}");
        // Ethereum itself cannot answer: its page says why, as before.
        let s = service()
            .with_account_provider(Box::new(Down(Chain::Ethereum)))
            .with_account_provider(on(Chain::Base, vec![t]));
        assert!(matches!(
            s.resolve(ResolveRequest { query: hash(1) }).await.unwrap(),
            ResolveView::Transaction {
                chain: Chain::Ethereum,
                ..
            }
        ));
    }

    /// A finished trace is shown again from memory when its request comes back; a stopped
    /// one never is, and "Forget my data" empties the list (review 4).
    #[tokio::test]
    async fn a_finished_trace_is_recalled_and_a_stopped_one_is_not() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let p = MemoryAccount::new((1..=6u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(n as u16),
                21_000,
                &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
            )
        }));
        let s = service().with_account_provider(Box::new(p));
        let request = |hops: Option<u32>| AccountTraceRequest {
            more: Vec::new(),
            chain: Chain::Ethereum,
            hash: hash(1),
            to: eth(2).to_string(),
            token: None,
            direction: ct_trace::Direction::Forward,
            max_hops: hops,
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
        assert!(s.account_trace_recall(request(None)).is_none());
        let stop = std::sync::atomic::AtomicBool::new(false);
        s.account_trace_stoppable(
            request(None),
            &mut |_| stop.store(true, std::sync::atomic::Ordering::Relaxed),
            &stop,
        )
        .await
        .unwrap();
        assert!(s.account_trace_recall(request(None)).is_none());

        let go = std::sync::atomic::AtomicBool::new(false);
        let t = s
            .account_trace_stoppable(request(None), &mut |_| {}, &go)
            .await
            .unwrap();
        let again = s.account_trace_recall(request(None)).unwrap();
        assert_eq!(again.generated_at, t.generated_at);
        assert_eq!(
            serde_json::to_value(&again).unwrap(),
            serde_json::to_value(&t).unwrap()
        );
        // Another limit is another trace; so is the same request on Bitcoin's side.
        assert!(s.account_trace_recall(request(Some(2))).is_none());
        // The request as the UI sends it, optional fields left out, is the same request.
        let sent: AccountTraceRequest = serde_json::from_value(serde_json::json!({
            "chain": "ethereum", "hash": hash(1), "to": eth(2).to_string(),
            "direction": "forward", "min_units": "1", "check_addresses": false,
        }))
        .unwrap();
        assert!(s.account_trace_recall(sent).is_some());
        // Only the newest few are held.
        for hops in 1..=recent::MAX_RECENT as u32 {
            s.account_trace_stoppable(request(Some(hops)), &mut |_| {}, &go)
                .await
                .unwrap();
        }
        assert!(s.account_trace_recall(request(None)).is_none());
        assert!(s.account_trace_recall(request(Some(1))).is_some());
        // A result whose facts were checked is not dropped before unchecked ones.
        let checked = s.account_trace_recall(request(Some(1))).unwrap();
        let id = checked.data.as_ref().unwrap().evidence.clone().unwrap();
        s.evidence.set_check(
            &id,
            evidence::CheckTally {
                passed: true,
                confirmed: 1,
                wrong: 0,
                unverified: 0,
                gaps: 0,
                verified_at: 1,
                differs: false,
                quick: false,
                answer_passed: false,
            },
        );
        s.account_trace_stoppable(request(None), &mut |_| {}, &go)
            .await
            .unwrap();
        s.account_trace_stoppable(request(Some(40)), &mut |_| {}, &go)
            .await
            .unwrap();
        assert!(s.account_trace_recall(request(Some(1))).is_some());
        assert!(s.account_trace_recall(request(Some(2))).is_none());
        assert!(s.account_trace_recall(request(Some(3))).is_none());
        assert!(s.account_trace_recall(request(Some(4))).is_some());
        s.data_forget().unwrap();
        assert!(s.account_trace_recall(request(Some(1))).is_none());
    }

    /// A finished trace is still there when the app starts again, with the facts it read; a
    /// file changed by hand is not shown, and "Forget my data" removes the files.
    #[tokio::test]
    async fn a_finished_trace_is_kept_across_a_restart() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let chain = || {
            MemoryAccount::new((1..=6u32).map(|n| {
                atx(
                    n,
                    100 + u64::from(n),
                    0,
                    &eth(n as u16),
                    21_000,
                    &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
                )
            }))
        };
        let dir = tempfile::tempdir().unwrap();
        let start = || {
            AppService::new(ServiceConfig {
                recent: Some(dir.path().join("recent")),
                ..ServiceConfig::in_folder(dir.path())
            })
            .unwrap()
            .with_account_provider(Box::new(chain()))
        };
        let request = |hops: Option<u32>| -> AccountTraceRequest {
            serde_json::from_value(serde_json::json!({
                "chain": "ethereum", "hash": hash(1), "to": eth(2).to_string(),
                "direction": "forward", "min_units": "1", "check_addresses": false,
                "max_hops": hops,
            }))
            .unwrap()
        };
        let go = std::sync::atomic::AtomicBool::new(false);
        let files = || {
            std::fs::read_dir(dir.path().join("recent"))
                .unwrap()
                .count()
        };
        let traced = {
            let s = start();
            for hops in [None, Some(2)] {
                s.account_trace_stoppable(request(hops), &mut |_| {}, &go)
                    .await
                    .unwrap();
            }
            s.account_trace_recall(request(None)).unwrap()
        };
        assert_eq!(files(), 4, "a result and its facts for each");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode();
            assert_eq!(mode(&dir.path().join("recent")) & 0o777, 0o700);
            for f in std::fs::read_dir(dir.path().join("recent")).unwrap() {
                assert_eq!(mode(&f.unwrap().path()) & 0o777, 0o600);
            }
        }
        // Started again: the same result as it was traced, and its facts to verify.
        let s = start();
        let again = s.account_trace_recall(request(None)).unwrap();
        assert_eq!(
            serde_json::to_value(&again).unwrap(),
            serde_json::to_value(&traced).unwrap()
        );
        let id = again.data.as_ref().unwrap().evidence.clone().unwrap();
        assert!(s.evidence.get(&id).is_some());
        assert!(s.account_trace_recall(request(Some(3))).is_none());
        drop(s);
        // One result's amounts changed by hand: it is not shown and its files are gone; the
        // other still is.
        let changed = std::fs::read_dir(dir.path().join("recent"))
            .unwrap()
            .map(|f| f.unwrap().path())
            .find(|p| {
                !p.to_string_lossy().ends_with(".facts.json")
                    && std::fs::read_to_string(p)
                        .unwrap()
                        .contains("\"max_hops\":2")
            })
            .unwrap();
        let mut file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&changed).unwrap()).unwrap();
        let amount = file.pointer_mut("/account/report/seed_amount").unwrap();
        *amount = serde_json::json!(amount.as_str().map(|a| format!("{a}0")));
        std::fs::write(&changed, serde_json::to_vec(&file).unwrap()).unwrap();
        let s = start();
        assert!(s.account_trace_recall(request(Some(2))).is_none());
        assert!(s.account_trace_recall(request(None)).is_some());
        assert_eq!(files(), 2);
        // Forgotten: nothing in memory, nothing on disk, nothing at the next start.
        s.data_forget().unwrap();
        assert!(s.account_trace_recall(request(None)).is_none());
        assert_eq!(files(), 0);
        assert!(start().account_trace_recall(request(None)).is_none());
    }

    /// A stopped account trace keeps the chain tip in the facts it read, the same one its
    /// result shows: without it "Verify facts" could never pass it (audit LA-3).
    #[tokio::test]
    async fn a_stopped_account_trace_keeps_its_tip_with_its_facts() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let p = MemoryAccount::new((1..=6u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(n as u16),
                21_000,
                &[(eth(n as u16), eth(n as u16 + 1), ether(), 10u128.pow(18))],
            )
        }));
        let s = service().with_account_provider(Box::new(p));
        let stop = std::sync::atomic::AtomicBool::new(false);
        let t = s
            .account_trace_stoppable(
                AccountTraceRequest {
                    more: Vec::new(),
                    chain: Chain::Ethereum,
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
                },
                // Stopped as soon as the trace reports progress.
                &mut |_| stop.store(true, std::sync::atomic::Ordering::Relaxed),
                &stop,
            )
            .await
            .unwrap();
        assert!(stop.load(std::sync::atomic::Ordering::Relaxed));
        let d = t.data.as_ref().unwrap();
        assert_eq!(d.tip_height, Some(206));
        let evidence::Evidence::Account { recording } = s
            .evidence
            .get(d.evidence.as_ref().unwrap())
            .unwrap()
            .as_ref()
            .clone()
        else {
            panic!("an account trace keeps account evidence");
        };
        assert_eq!(recording.tip_height, d.tip_height);
    }

    #[tokio::test]
    async fn account_tx_and_trace_views() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash, token};
        let tok = token(500);
        let p = MemoryAccount::new([
            atx(
                1,
                100,
                0,
                &eth(1),
                21_000,
                &[(eth(1), eth(2), tok.clone(), 5_000_000)],
            ),
            atx(
                2,
                101,
                0,
                &eth(2),
                21_000,
                &[(eth(2), eth(3), tok.clone(), 5_000_000)],
            ),
            atx(
                3,
                102,
                0,
                &eth(4),
                0,
                &[(eth(4), eth(5), ether(), 10u128.pow(20))],
            ),
        ]);
        let s = service().with_account_provider(Box::new(p));
        let v = s
            .account_tx(AccountTxRequest {
                chain: Chain::Ethereum,
                hash: hash(1).to_uppercase().replace("0X", "0x"),
            })
            .await
            .unwrap();
        assert_eq!(v.transfers.len(), 1);
        assert_eq!(v.transfers[0].asset.symbol, "TOK");
        let json = serde_json::to_string(&v).unwrap();
        assert!(json.contains("\"amount\":\"5000000\""), "{json}");
        let req = |to: u16, token: Option<String>, tx: u32| AccountTraceRequest {
            more: Vec::new(),
            chain: Chain::Ethereum,
            hash: hash(tx),
            to: eth(to).to_string(),
            token,
            direction: ct_trace::Direction::Forward,
            max_hops: None,
            max_addresses: None,
            max_history: None,
            min_units: Some("1".into()),
            rule: None,
            check_addresses: Some(true),
            share_units: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
        };
        let t = s
            .account_trace(req(2, Some(eth(500).to_string()), 1), &mut |_| {})
            .await
            .unwrap();
        assert_eq!(t.report.seed_amount, 5_000_000);
        assert_eq!(t.report.leads[0].address, Some(eth(3)));
        assert!(!t.graph.edges.is_empty());
        let d = t.data.as_ref().unwrap();
        // The memory source puts its tip 100 blocks past its last transaction.
        assert_eq!((d.chain, d.tip_height), (Chain::Ethereum, Some(202)));
        let json = serde_json::to_value(&t).unwrap();
        let back: AccountTraceView = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), json);
        // 100 ETH in wei does not fit a JavaScript number: written as a string.
        let t = s.account_trace(req(5, None, 3), &mut |_| {}).await.unwrap();
        let json = serde_json::to_string(&t).unwrap();
        assert!(json.contains("\"seed_amount\":\"100000000000000000000\""));
        // Bad input is refused with a clear message.
        let mut bad = req(2, None, 1);
        bad.min_units = Some("0.5".into());
        assert!(s.account_trace(bad, &mut |_| {}).await.is_err());
        let mut tron = req(2, None, 1);
        tron.chain = Chain::Tron;
        let e = s.account_trace(tron, &mut |_| {}).await.unwrap_err();
        assert!(e.message.contains("not available"), "{}", e.message);
        // The address page: newest first, with direction and counterparty, paged.
        let a = s
            .account_address(AccountAddressRequest {
                chain: Chain::Ethereum,
                address: eth(2).to_string().to_uppercase().replace("0X", "0x"),
                cursor: None,
            })
            .await
            .unwrap();
        assert_eq!(a.address, eth(2).to_string());
        assert_eq!(a.native.symbol, "ETH");
        assert_eq!(a.transfers.len(), 2);
        assert_eq!(a.transfers[0].direction, "out");
        assert_eq!(a.transfers[0].counterparty, eth(3).to_string());
        assert_eq!(a.transfers[1].direction, "in");
        assert_eq!(a.transfers[1].counterparty, eth(1).to_string());
        assert!(a.next.is_none());
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"amount\":\"5000000\""), "{json}");
    }

    #[test]
    fn account_trails_are_checked_and_normalised() {
        let h = "AB".repeat(32);
        let t = format!(
            "0x{h} → 0x00000000000000000000000000000000000000AA (USDT) > 0x{h} → 0x0000000000000000000000000000000000000002"
        );
        let n = normalize_account_trail(Chain::Ethereum, &t).unwrap();
        let lower = "ab".repeat(32);
        assert_eq!(
            n,
            format!(
                "0x{lower} → 0x00000000000000000000000000000000000000aa (USDT) > 0x{lower} → 0x0000000000000000000000000000000000000002"
            )
        );
        // A token's symbol is the contract's own text: whatever a trace wrote in its seed
        // continues (audit LA-4).
        for symbol in ["UNI-V2", "?", "USD₮0", "Wrapped Ether", "$PEPE (v2)"] {
            let t = format!("0x{lower} → 0x0000000000000000000000000000000000000002 ({symbol})");
            assert_eq!(normalize_account_trail(Chain::Ethereum, &t).unwrap(), t);
        }
        for bad in [
            "nonsense".to_string(),
            format!("0x{h} → bc1qxyz"),
            format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{202e}b)"),
            format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{200b}b)"),
            format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{7}b)"),
            format!("0x{h} → 0x0000000000000000000000000000000000000002 ()"),
            format!("0x{h} → 0x0000000000000000000000000000000000000002 USDT"),
            format!(
                "0x{h} → 0x0000000000000000000000000000000000000002 ({})",
                "x".repeat(MAX_SEED_SYMBOL + 1)
            ),
            format!("{h} → TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d"),
        ] {
            assert!(
                normalize_account_trail(Chain::Ethereum, &bad).is_err(),
                "{bad}"
            );
        }
        let long = vec![format!("{lower} → TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d"); 30].join(" > ");
        let n = normalize_account_trail(Chain::Tron, &long).unwrap();
        assert_eq!(n.split(" > ").count(), MAX_TRAIL);
    }

    /// A running account trace tells what it reads as each request starts, and that the last
    /// lookups for its result run once the trace itself is done (review 5: a Tron trace's page
    /// looked frozen). The page receives it as `TraceProgress`, without empty fields.
    #[tokio::test]
    async fn an_account_trace_tells_what_it_reads() {
        use ct_trace::Reading;
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let txs = [
            atx(
                1,
                100,
                0,
                &eth(1),
                21_000,
                &[(eth(1), eth(2), ether(), 5_000)],
            ),
            atx(2, 110, 0, &eth(2), 0, &[(eth(2), eth(3), ether(), 5_000)]),
        ];
        let s = service().with_account_provider(Box::new(MemoryAccount::new(txs)));
        let mut seen = Vec::new();
        let view = s
            .account_trace(
                AccountTraceRequest {
                    more: Vec::new(),
                    chain: Chain::Ethereum,
                    hash: hash(1),
                    to: eth(2).to_string(),
                    token: None,
                    direction: ct_trace::Direction::Forward,
                    max_hops: None,
                    max_addresses: None,
                    max_history: None,
                    min_units: Some("1".into()),
                    rule: None,
                    check_addresses: Some(true),
                    share_units: None,
                    mixed_in: None,
                    continued_from: None,
                    as_of_height: None,
                },
                &mut |p| seen.push(p),
            )
            .await
            .unwrap();
        assert!(!view.report.leads.is_empty());
        assert_eq!(
            seen.first().and_then(|p| p.reading.clone()),
            Some(Reading::Transaction { hash: hash(1) })
        );
        assert!(seen.iter().any(|p| matches!(
            &p.reading,
            Some(Reading::History { address, asset, page: 1 })
                if *address == eth(2).as_str() && asset == "ETH"
        )));
        let last = seen.last().unwrap();
        assert_eq!(last.reading, Some(Reading::Finishing));
        assert_eq!((last.pending, last.leads), (0, 1));

        let json =
            serde_json::to_value(views::TraceProgress::new(Some("t1".into()), last)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "id": "t1",
                "txs_examined": last.txs_examined,
                "pending": 0,
                "leads": 1,
                "reading": { "kind": "finishing" },
            })
        );
        let reading = seen
            .iter()
            .find(|p| matches!(p.reading, Some(Reading::History { .. })))
            .unwrap();
        let json = serde_json::to_value(views::TraceProgress::new(None, reading)).unwrap();
        assert_eq!(
            json["reading"],
            serde_json::json!({ "kind": "history", "address": eth(2).as_str(), "asset": "ETH", "page": 1 })
        );
        assert!(json.get("id").is_none() && json.get("checking").is_none());
    }

    /// ADR-0059: an address that begins and ends like one the wallet paid earlier is named on
    /// the wallet's page and on a trace that starts at it, as a fact about the characters and a
    /// Low inference about why; the transactions named are kept with the trace's facts.
    #[tokio::test]
    async fn a_look_alike_address_is_named_on_the_page_and_the_trace() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
        let a = |s: &str| Address::parse(Chain::Ethereum, s).unwrap();
        let real = a("0xabc4567890123456789012345678901234def012");
        let copy = a("0xabc4000000000000000000000000000000def012");
        let txs = [
            atx(
                1,
                100,
                0,
                &eth(1),
                21_000,
                &[(eth(1), real.clone(), ether(), 5_000)],
            ),
            atx(
                2,
                110,
                0,
                &copy,
                21_000,
                &[(copy.clone(), eth(1), ether(), 1)],
            ),
            atx(
                3,
                120,
                0,
                &eth(1),
                21_000,
                &[(eth(1), copy.clone(), ether(), 7_000)],
            ),
            atx(
                4,
                130,
                0,
                &copy,
                21_000,
                &[(copy.clone(), eth(9), ether(), 6_000)],
            ),
        ];
        let s = service().with_account_provider(Box::new(MemoryAccount::new(txs)));
        let page = s
            .account_address(AccountAddressRequest {
                chain: Chain::Ethereum,
                address: eth(1).to_string(),
                cursor: None,
            })
            .await
            .unwrap();
        assert_eq!(page.lookalikes.len(), 1);
        let l = &page.lookalikes[0];
        assert_eq!(
            (l.address.as_str(), l.like.as_str()),
            (copy.as_str(), real.as_str())
        );
        assert_eq!((l.shared_start, l.shared_end, l.paid), (4, 6, 1));
        assert!(l.first_seen.incoming && !l.like_is_wallet);
        assert_eq!(l.first_paid.as_ref().unwrap().tx_hash, hash(3));
        match &l.claim {
            ct_core::Claim::Inference {
                heuristic,
                confidence,
                evidence,
            } => {
                assert_eq!(heuristic, "address.lookalike");
                assert_eq!(*confidence, ct_core::Confidence::Low);
                assert!(evidence[0].contains("first 4 and last 6 characters after \"0x\""));
            }
            other => panic!("{other:?}"),
        }
        // The other wallets' pages name nothing.
        let other = s
            .account_address(AccountAddressRequest {
                chain: Chain::Ethereum,
                address: eth(9).to_string(),
                cursor: None,
            })
            .await
            .unwrap();
        assert!(other.lookalikes.is_empty());

        let req = |tx: u32, to: &Address| AccountTraceRequest {
            more: Vec::new(),
            chain: Chain::Ethereum,
            hash: hash(tx),
            to: to.to_string(),
            token: None,
            direction: ct_trace::Direction::Forward,
            max_hops: None,
            max_addresses: None,
            max_history: None,
            min_units: Some("1".into()),
            rule: None,
            check_addresses: Some(true),
            share_units: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
        };
        let t = s.account_trace(req(3, &copy), &mut |_| {}).await.unwrap();
        let l = t.lookalike.as_ref().expect("the start is a look-alike");
        assert_eq!(l.wallet, eth(1).to_string());
        assert_eq!(
            (l.address.as_str(), l.like.as_str()),
            (copy.as_str(), real.as_str())
        );
        // The payment to the earlier address and the look-alike's first appearance are in
        // the trace's record, where "Verify facts" checks every transaction.
        let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
        let evidence = s.evidence.get(&id).unwrap();
        let evidence::Evidence::Account { recording } = evidence.as_ref() else {
            panic!("an account trace")
        };
        for n in [1, 2, 3] {
            assert!(recording.txs.contains_key(&hash(n)), "transaction {n}");
        }
        // The record is handed out as the evidence file's text (the evidence bundle's
        // facts.json, ADR-0060), and the trace carries the list of its requests: none
        // here, where nothing was read over the network.
        let text = s
            .trace_evidence(VerifyRequest {
                evidence: Some(id.clone()),
                ..VerifyRequest::default()
            })
            .unwrap()
            .text
            .expect("the record is held");
        assert!(matches!(
            evidence::Evidence::from_file(text.as_bytes()),
            Ok(evidence::Evidence::Account { .. })
        ));
        let none = s.trace_evidence(VerifyRequest {
            evidence: Some("e0-0".into()),
            ..VerifyRequest::default()
        });
        assert!(none.unwrap().text.is_none());
        assert!(s.trace_evidence(VerifyRequest::default()).is_err());
        let requests = t.data.as_ref().unwrap().requests.as_ref().unwrap();
        assert!(requests.requests.is_empty() && requests.not_listed == 0);
        // The answers as received are held for the trace (none here: nothing was read over
        // the network); asked for, the ones naming the transactions asked for are handed out,
        // never one holding a key saved in Settings (ADR-0072).
        let answers = |txs: Vec<String>| {
            s.trace_answers(TraceAnswersRequest {
                evidence: id.clone(),
                txs,
            })
            .unwrap()
        };
        let held = answers(vec![t.report.seed_tx.clone()]);
        assert!(held.held && held.answers.is_empty());
        let named = answers::tx_name(&hash(3));
        let body = |text: String| answers::HeldAnswer {
            sha256: ct_providers::sha256_hex(text.as_bytes()),
            host: "h.example".into(),
            body: text.into_bytes(),
            names: vec![named.clone()],
        };
        s.settings
            .update(|x| x.alchemy_key = Some("saved-key-123".into()))
            .unwrap();
        s.evidence.set_answers(
            &id,
            answers::HeldAnswers {
                answers: vec![
                    body(format!(r#"{{"hash":"0x{named}"}}"#)),
                    body(format!(r#"{{"hash":"0x{named}","echo":"saved-key-123"}}"#)),
                ],
                not_kept: 0,
                withheld: 1,
            },
        );
        let got = answers(vec![hash(3).to_uppercase().replace("0X", "0x")]);
        assert_eq!(got.answers.len(), 1);
        assert_eq!(got.withheld, 2);
        assert_eq!(got.answers[0].names, std::slice::from_ref(&named));
        assert_eq!(
            got.answers[0].base64,
            answers::base64(format!(r#"{{"hash":"0x{named}"}}"#).as_bytes())
        );
        assert!(answers(vec![hash(1)]).answers.is_empty());
        assert!(
            !s.trace_answers(TraceAnswersRequest {
                evidence: "e0-0".into(),
                txs: vec![hash(3)],
            })
            .unwrap()
            .held
        );
        s.settings.update(|x| x.alchemy_key = None).unwrap();
        let json = serde_json::to_value(&t).unwrap();
        let back: AccountTraceView = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), json);
        // A trace that starts at the earlier address and one that goes on from another
        // trace say nothing, and nothing is written for them.
        let t = s.account_trace(req(1, &real), &mut |_| {}).await.unwrap();
        assert!(t.lookalike.is_none());
        assert!(!serde_json::to_string(&t).unwrap().contains("lookalike"));
        let mut on = req(3, &copy);
        on.continued_from = Some(format!("{} → {}", hash(1), eth(1)));
        let t = s.account_trace(on, &mut |_| {}).await.unwrap();
        assert!(t.lookalike.is_none());
    }

    #[tokio::test]
    async fn account_address_pages_newest_first() {
        use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};
        let txs = (1..=5u32).map(|n| {
            atx(
                n,
                100 + u64::from(n),
                0,
                &eth(1),
                21_000,
                &[(eth(1), eth(2), ether(), u128::from(n))],
            )
        });
        let s = service().with_account_provider(Box::new(MemoryAccount::new(txs).with_page(2)));
        let req = |cursor: Option<String>| AccountAddressRequest {
            chain: Chain::Ethereum,
            address: eth(2).to_string(),
            cursor,
        };
        let mut seen = Vec::new();
        let mut cursor = None;
        loop {
            let v = s.account_address(req(cursor)).await.unwrap();
            seen.extend(v.transfers.iter().map(|t| t.amount));
            match v.next {
                Some(n) => cursor = Some(n),
                None => break,
            }
        }
        assert_eq!(seen, [5, 4, 3, 2, 1]);
        let bad = s
            .account_address(AccountAddressRequest {
                chain: Chain::Ethereum,
                address: "bc1qnotanethaddress".into(),
                cursor: None,
            })
            .await;
        assert!(bad.is_err());
    }

    #[tokio::test]
    async fn tx_and_trace_views() {
        let s = service();
        let v = s.btc_tx(TxRequest { txid: txid(1) }).await.unwrap();
        assert_eq!(v.outputs.len(), 1);
        assert!(v.outputs[0].spent);
        assert_eq!(v.outputs[0].spent_by.as_deref(), Some(txid(2).as_str()));
        let t = s
            .btc_trace(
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
                },
                &mut |_| {},
            )
            .await
            .unwrap();
        assert_eq!(t.report.leads.len(), 1);
        assert!(t.graph.nodes.len() >= 2);
        // The trace records what it was made with: the chain tip when it finished and the
        // exact label data (each pack's file digest, and one for all of them).
        let d = t.data.as_ref().unwrap();
        assert_eq!(d.chain, Chain::Bitcoin);
        assert_eq!(d.tip_height, Some(101));
        // Its facts are judged against the tip read before its first request (ADR-0088).
        let evidence::Evidence::Bitcoin { recording } = s
            .evidence
            .get(d.evidence.as_ref().unwrap())
            .unwrap()
            .as_ref()
            .clone()
        else {
            panic!("a Bitcoin trace keeps Bitcoin evidence");
        };
        assert_eq!(recording.start_height, Some(101));
        assert_eq!(recording.tip_height, Some(101));
        assert_eq!(d.source, "memory");
        assert!(!d.cached);
        assert_eq!(d.app_version, app_version());
        assert_eq!(d.labels.digest, s.labels().digest());
        assert_eq!(d.labels.digest.len(), 64);
        let builtin = d
            .labels
            .packs
            .iter()
            .find(|p| p.origin == "built-in")
            .unwrap();
        // A built-in pack names its file in data/labels, whose digest it records.
        let file = builtin
            .file
            .as_deref()
            .expect("built-in packs name their file");
        assert!(!file.contains('/') && file.ends_with(".toml"), "{file}");
        let text = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/labels")
                .join(file),
        )
        .unwrap();
        assert_eq!(builtin.digest, ct_labels::sha3_hex(&text));
        assert_eq!(d.labels.packs.len(), s.label_packs().len());
        // A saved trace reads back as it was written.
        let json = serde_json::to_value(&t).unwrap();
        let back: TraceView = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), json);
        // Traces saved before the record existed still read.
        let mut old = json.clone();
        old.as_object_mut().unwrap().remove("data");
        assert!(
            serde_json::from_value::<TraceView>(old)
                .unwrap()
                .data
                .is_none()
        );
        // Continuing an earlier trace follows only its share of the output, and keeps the
        // earlier mixing (amounts stay allocations).
        let share = t.report.seed_amount / 4;
        let c = s
            .btc_trace(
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
                    share_sats: Some(share),
                    mixed_in: Some(txid(9)),
                    continued_from: Some(format!(
                        "{} → 1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
                        txid(7).to_uppercase()
                    )),
                    as_of_height: None,
                },
                &mut |_| {},
            )
            .await
            .unwrap();
        assert_eq!(c.report.seed_amount, share);
        assert_eq!(c.report.accounted(), share);
        assert_eq!(c.report.config.seed_share, Some(share));
        assert!(c.report.leads.iter().all(|l| l.mixed_in == Some(txid(9))));
        assert_eq!(
            c.report.config.continued_from,
            Some(format!("{} → 1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", txid(7)))
        );
        // A chain back to the first trace is kept, each seed checked; very long chains keep
        // the first and the latest.
        assert_eq!(
            normalize_trail(&format!("{}:1 > {}", txid(5).to_uppercase(), txid(7))).unwrap(),
            format!("{}:1 > {}", txid(5), txid(7))
        );
        assert!(normalize_trail(&format!("{} > nope", txid(5))).is_err());
        let long = (0..20)
            .map(|i| format!("{}:{i}", txid(5)))
            .collect::<Vec<_>>();
        let kept = normalize_trail(&long.join(" > ")).unwrap();
        let kept: Vec<&str> = kept.split(" > ").collect();
        assert_eq!(kept.len(), MAX_TRAIL);
        assert_eq!(kept[0], long[0]);
        assert_eq!(kept[MAX_TRAIL - 1], long[19]);
        let bad = s
            .btc_trace(
                TraceRequest {
                    more: Vec::new(),
                    txid: "nope".into(),
                    vout: None,
                    to: None,
                    direction: ct_trace::Direction::Forward,
                    max_hops: None,
                    max_txs: None,
                    min_sats: None,
                    check_addresses: None,
                    share_sats: None,
                    mixed_in: None,
                    continued_from: None,
                    as_of_height: None,
                },
                &mut |_| {},
            )
            .await
            .unwrap_err();
        assert_eq!(bad.kind, ErrorKind::InvalidInput);
    }

    /// Blocking work runs on either kind of runtime and with none.
    #[test]
    fn blocking_work_runs_whatever_the_runtime() {
        assert_eq!(off_the_async_workers(|| 1), 1);
        let single = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        assert_eq!(single.block_on(async { off_the_async_workers(|| 2) }), 2);
        let multi = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .build()
            .unwrap();
        let out = multi.block_on(async {
            tokio::spawn(async { off_the_async_workers(|| 3) })
                .await
                .unwrap()
        });
        assert_eq!(out, 3);
    }

    /// A label is looked up on the chain the trace is on: the same hex address on a rollup
    /// is not Ethereum's party (audit LA-11).
    #[test]
    fn a_label_lookup_with_a_chain_answers_for_that_chain() {
        let dir = tempfile::tempdir().unwrap();
        let hex = "0x00000000000000000000000000000000000000aa";
        std::fs::write(
            dir.path().join("two-chains.toml"),
            format!(
                r#"[pack]
id = "two-chains"
title = "One address on two chains"
source = "test"
licence = "test"
category = "exchange"
confidence = "medium"

[[group]]
entity = "Party on Ethereum"
ethereum = ["{hex}"]

[[group]]
entity = "Party on Base"
base = ["{hex}"]
"#
            ),
        )
        .unwrap();
        let s = AppService::with_provider(
            Box::new(MemoryBitcoin::new([])),
            ServiceConfig {
                extra_labels: Some(dir.path().to_path_buf()),
                ..ServiceConfig::in_folder(&dir.path().join("app"))
            },
            None,
        )
        .unwrap();
        let names = |chain: Option<Chain>| -> Vec<String> {
            s.label_lookup(LabelLookupRequest {
                address: hex.to_uppercase().replace("0X", "0x"),
                chain,
            })
            .unwrap()
            .into_iter()
            .filter(|l| l.pack == "two-chains")
            .map(|l| l.entity)
            .collect()
        };
        assert_eq!(names(Some(Chain::Base)), ["Party on Base"]);
        assert_eq!(names(Some(Chain::Ethereum)), ["Party on Ethereum"]);
        // Without a chain a 0x address is Ethereum's, as before.
        assert_eq!(names(None), ["Party on Ethereum"]);
        assert!(names(Some(Chain::Arbitrum)).is_empty());
        // An address that is not one of the chain named is refused.
        assert!(
            s.label_lookup(LabelLookupRequest {
                address: hex.into(),
                chain: Some(Chain::Tron),
            })
            .is_err()
        );
    }

    /// A label the user adds for a rollup address is stored under that chain, so a trace on
    /// the rollup meets it and Ethereum's address of the same hex does not (audit LA-11).
    #[test]
    fn a_label_added_with_a_chain_is_kept_for_that_chain() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppService::with_provider(
            Box::new(MemoryBitcoin::new([])),
            ServiceConfig::in_folder(dir.path()),
            None,
        )
        .unwrap();
        let hex = "0x00000000000000000000000000000000000000bb";
        let added = s
            .label_add(AddLabelRequest {
                address: hex.into(),
                chain: Some(Chain::Base),
                entity: "Mine on Base".into(),
                category: ct_core::EntityCategory::Exchange,
                confidence: ct_core::Confidence::Low,
                note: None,
                source: None,
            })
            .unwrap();
        assert_eq!(added.len(), 1);
        let on = |chain: Chain| {
            s.label_lookup(LabelLookupRequest {
                address: hex.into(),
                chain: Some(chain),
            })
            .unwrap()
            .into_iter()
            .map(|l| l.entity)
            .collect::<Vec<_>>()
        };
        assert_eq!(on(Chain::Base), ["Mine on Base"]);
        assert!(on(Chain::Ethereum).is_empty());
        let text = std::fs::read_to_string(dir.path().join("labels/user.toml")).unwrap();
        assert!(text.contains("base = ["), "{text}");
        // A chain the address cannot be on is refused, nothing written.
        assert!(
            s.label_add(AddLabelRequest {
                address: hex.into(),
                chain: Some(Chain::Bitcoin),
                entity: "x".into(),
                category: ct_core::EntityCategory::Exchange,
                confidence: ct_core::Confidence::Low,
                note: None,
                source: None,
            })
            .is_err()
        );
    }

    /// "Remove my label" takes away the user's own label only, on its chain; a built-in label at
    /// the same address stays, and a name only a built-in pack gives cannot be removed (review 5,
    /// security m6: there was no way to remove a label short of editing the file).
    #[test]
    fn only_the_users_own_label_can_be_removed() {
        let dir = tempfile::tempdir().unwrap();
        let s = AppService::with_provider(
            Box::new(MemoryBitcoin::new([])),
            ServiceConfig::in_folder(dir.path()),
            None,
        )
        .unwrap();
        // Sanctioned by OFAC (the built-in `ofac-sdn` pack).
        let tron = "TUoixKFaWVsHxGWgnYyMzpkrT22YqU7VvH";
        let names = |labels: Vec<LabelView>| {
            let mut n: Vec<String> = labels.into_iter().map(|l| l.entity).collect();
            n.sort();
            n
        };
        let mine = s
            .label_add(AddLabelRequest {
                address: tron.into(),
                chain: None,
                entity: "My note on it".into(),
                category: ct_core::EntityCategory::Scam,
                confidence: ct_core::Confidence::Low,
                note: None,
                source: None,
            })
            .unwrap();
        assert_eq!(names(mine), ["ISIL KHORASAN", "My note on it"]);
        let remove = |entity: &str| {
            s.label_remove(RemoveLabelRequest {
                address: tron.into(),
                chain: None,
                entity: entity.into(),
            })
        };
        // A built-in label is not the user's to remove.
        let e = remove("ISIL KHORASAN").unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotFound);
        assert!(
            e.message.contains("Built-in labels cannot be removed"),
            "{e}"
        );
        assert_eq!(names(remove("My note on it").unwrap()), ["ISIL KHORASAN"]);
        // Gone after a restart too.
        let again = AppService::with_provider(
            Box::new(MemoryBitcoin::new([])),
            ServiceConfig::in_folder(dir.path()),
            None,
        )
        .unwrap();
        let now = again
            .label_lookup(LabelLookupRequest {
                address: tron.into(),
                chain: None,
            })
            .unwrap();
        assert_eq!(names(now), ["ISIL KHORASAN"]);
        assert_eq!(
            remove("My note on it").unwrap_err().kind,
            ErrorKind::NotFound
        );
    }

    #[test]
    fn user_labels_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let a = Address::parse(Chain::Bitcoin, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap();
        let path = labels::add_user_label(
            dir.path(),
            &a,
            "Genesis",
            ct_core::EntityCategory::Individual,
            ct_core::Confidence::Low,
            Some("note".into()),
            None,
        )
        .unwrap();
        let mut index = LabelIndex::new();
        index.load_dir(path.parent().unwrap()).unwrap();
        assert_eq!(index.lookup(&a).unwrap().entity, "Genesis");
        assert!(
            labels::add_user_label(
                dir.path(),
                &a,
                "x",
                ct_core::EntityCategory::Individual,
                ct_core::Confidence::Certain,
                None,
                None
            )
            .is_err()
        );
    }
}
