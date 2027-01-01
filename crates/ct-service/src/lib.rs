//! The application service: everything the desktop app and `chaintrail serve` can ask for.
//!
//! One method per UI command, each taking a request struct and returning a view struct
//! (`views.rs`). Both front ends call exactly these methods, so they behave identically.

mod accounts;
mod answers;
mod btc;
mod busy_start;
mod case_commands;
pub mod cases;
mod check_time;
pub mod connect;
pub mod error;
pub mod evidence;
pub mod fault;
mod fee_payer;
mod freezes;
mod fsutil;
pub mod keychain;
mod label_commands;
mod label_notes;
pub mod label_update;
pub mod labels;
pub mod logfile;
mod lookalike;
mod payout_chain;
mod payout_match;
mod pays_into;
mod privacy;
pub mod progress;
pub mod quiet;
pub mod recent;
mod remake;
mod requests;
pub mod settings;
mod splits;
mod start_payment;
mod swap_payees;
mod swap_vault;
mod swaps;
mod timestamp;
pub mod update;
mod verify;
pub mod views;
mod waits;
mod watch;
mod whose;
pub mod withdrawal;
mod work;
mod worth;

#[cfg(test)]
mod tests;

pub use error::{ErrorKind, Result, ServiceError, home_path};
pub use fsutil::write_export;
pub use privacy::send_nothing;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, RwLock};

use ct_core::time::format_utc;
use ct_core::{Address, Chain};
use ct_providers::account::normalize_tx_hash;
use ct_providers::{AccountProvider, BitcoinProvider, ProviderError};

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
    /// The keychain the API keys are kept in (ADR-0172): [`keychain::system`] in the programs a
    /// person runs; `None` keeps them in the settings file.
    pub keychain: Option<Arc<dyn keychain::Keychain>>,
    /// The log file the desktop app writes (`chaintrail.log`), emptied by "Forget my data";
    /// `None` when logs go elsewhere (the CLI writes them to the terminal).
    pub log_file: Option<PathBuf>,
    /// Folder of the user's own label packs and downloaded updates; `None` uses `labels` in
    /// the app's data folder.
    pub user_labels: Option<PathBuf>,
    /// Folder of the last finished traces (`recent.rs`); `None` uses `recent` in the app's
    /// data folder, and with `no_cache` nothing is kept on disk at all.
    pub recent: Option<PathBuf>,
    /// The list of watched wallets (ADR-0199); `None` uses `watched.json` in the app's data folder.
    pub watched: Option<PathBuf>,
    /// Folder of the fetched label file (ADR-0130); `None` uses `label-update` in the app's
    /// data folder.
    pub label_update: Option<PathBuf>,
    /// Where new labels come from and whose signature is trusted; `None`: this project's
    /// releases page and the keys of this build.
    pub label_source: Option<label_update::LabelSource>,
    /// Whether this program looks for new labels once a week without being asked
    /// ([`AppService::label_update_if_due`]): the desktop app does.
    pub looks_by_itself: bool,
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
            label_update: Some(dir.join("label-update")),
            watched: Some(dir.join("watched.json")),
            ..ServiceConfig::default()
        }
    }
}

pub struct AppService {
    /// The saved keys could not be read when the program started, and are not in use yet.
    keys_late: AtomicBool,
    provider: Box<dyn BitcoinProvider>,
    /// Ethereum and Tron sources, one per chain.
    accounts: Vec<Box<dyn AccountProvider>>,
    labels: RwLock<Arc<labels::Labels>>,
    /// The fetched label file those stand on, and the looks for a newer one (ADR-0130).
    label_updates: label_update::LabelUpdates,
    config: ServiceConfig,
    cache_path: Option<PathBuf>,
    warnings: RwLock<Vec<String>>,
    cases: Option<cases::CaseStore>,
    /// What this run's traces read, for "Verify facts".
    evidence: evidence::EvidenceStore,
    /// The last finished traces, shown again when their link is reopened (`recent.rs`).
    recent: recent::RecentTraces,
    /// "Forget my data" pressed while work runs (`work.rs`).
    forgets: work::Forgets,
    settings: settings::SettingsStore,
    /// The wallets the person watches (`watch.rs`).
    watch: watch::WatchList,
    /// The saved Alchemy key, read by the Ethereum source for every request (Ethereum comes
    /// from Alchemy, ADR-0023); updated when Settings saves or removes it.
    alchemy_key: Arc<RwLock<Option<String>>>,
    /// Method names for Ethereum transactions (Sourcify, ADR-0024); `None` in tests.
    method_names: Option<Arc<ct_providers::Sourcify>>,
    /// The own records of the services that swap across chains (THORChain, ADR-0104; NEAR
    /// Intents, ADR-0125); `None` in tests unless set.
    swap_records: Option<Arc<swaps::Records>>,
    /// Reads bridge deposits' arrivals on the rollups after an Ethereum trace (ADR-0026);
    /// `None` in tests unless set.
    arrivals: Option<Arc<dyn ct_trace::account::ArrivalReader>>,
    /// Keys the HTTP clients send in a header (TronGrid's, Alchemy's on Tron, FastNEAR's; ADR-0020); every
    /// client the service makes shares them, so a key saved in Settings applies at once.
    host_keys: ct_providers::HostKeys,
    /// The cache, for "Forget my data"; `None` without one.
    store: Option<ct_store::Store>,
    /// Where the cache file is, or would be when it could not be opened: "Forget my data"
    /// deletes the copies of a damaged cache moved aside beside it.
    cache_file: Option<PathBuf>,
}

/// Said when what was pasted is neither a transaction id nor an address of a chain read here.
pub const NOT_AN_ID: &str = "This is not a transaction id or an address OpenChainTrail can read. Check that you copied all of it, with nothing added or cut off. OpenChainTrail reads Bitcoin, Ethereum (with Arbitrum, OP Mainnet and Base) and Tron.";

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
                    "OpenChainTrail is not connecting to anything: {reason}. Until this is put right no lookup is sent (so none goes around a proxy you asked for)."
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
            let p: Box<dyn AccountProvider> = match chain {
                Chain::Ethereum => Box::new(ct_providers::ethereum_with_stand_in(
                    http.clone(),
                    key.clone(),
                )),
                _ => Box::new(
                    ct_providers::evm_provider(chain, http.clone(), key.clone())
                        .expect("an EVM chain"),
                ),
            };
            service = service.with_account_provider(cached(p));
        }
        service.method_names = Some(Arc::new(ct_providers::Sourcify::new(http.clone())));
        service.swap_records = Some(Arc::new(swaps::Records {
            thor: ct_providers::ThorNode::new(http.clone()),
            near: ct_providers::NearLedger::new(http.clone()),
            saved: ct_providers::SavedSwaps::new(http.clone()),
            further: swaps::own_address::further::Further::all(&http, &key),
        }));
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
        let label_updates = label_update::LabelUpdates::open(
            config
                .label_update
                .clone()
                .or_else(label_update::default_folder),
            config.label_source.clone().unwrap_or_default(),
            config.looks_by_itself,
        );
        let (labels, problems) = labels::load_index_from(
            label_updates.in_use().as_deref(),
            user_labels.as_deref(),
            config.extra_labels.as_deref(),
        )?;
        let cases = config
            .cases
            .clone()
            .or_else(|| Some(ct_store::app_data_dir()?.join("cases")))
            .map(cases::CaseStore::new);
        let settings =
            settings::SettingsStore::with_keychain(settings_path(&config), config.keychain.clone());
        // Keys an earlier version saved in the file; where that fails they stay, and Settings says so.
        if let Err(e) = settings.move_keys() {
            tracing::warn!("saved API keys were not moved into the keychain: {e}");
        }
        let saved = settings.load();
        let keys_late = AtomicBool::new(settings.keys_kept().problem.is_some());
        let host_keys = ct_providers::HostKeys::default();
        ct_providers::set_tron_keys(&host_keys, saved.trongrid_key, saved.alchemy_key.clone());
        let alchemy_key = Arc::new(RwLock::new(saved.alchemy_key));
        ct_providers::set_near_key(&host_keys, saved.fastnear_key);
        ct_providers::set_blockscout_key(&host_keys, saved.blockscout_key);
        let watched = config
            .watched
            .clone()
            .or_else(|| Some(ct_store::app_data_dir()?.join("watched.json")));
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
            keys_late,
            alchemy_key,
            method_names: None,
            swap_records: None,
            arrivals: None,
            host_keys,
            provider,
            accounts: Vec::new(),
            labels: RwLock::new(Arc::new(labels)),
            label_updates,
            config,
            warnings: RwLock::new(problems),
            cases,
            evidence,
            recent,
            forgets: work::Forgets::default(),
            settings,
            watch: watch::WatchList::new(watched),
            store: None,
            cache_file: cache_path.clone(),
            cache_path,
        })
    }

    /// Use these labels instead of the ones loaded at start (the names test, ADR-0154).
    pub fn with_label_index(mut self, index: ct_labels::LabelIndex) -> Self {
        self.labels = RwLock::new(Arc::new(labels::Labels { index, file: None }));
        self
    }

    /// A client for the public sources that sends the keys saved in Settings (shared, so a
    /// key saved later applies to it too).
    pub(crate) fn http(&self) -> Result<ct_providers::HttpClient> {
        Ok(ct_providers::http_client_with_keys(self.host_keys.clone())?)
    }

    /// The readers a swap note needs (ADR-0104, ADR-0125): the services' records and this app's
    /// own readers of every chain.
    fn swap_readers<'a>(&'a self, records: &'a swaps::Records) -> swaps::Readers<'a> {
        swaps::Readers {
            thor: &records.thor,
            near: &records.near,
            bitcoin: self.provider.as_ref(),
            accounts: &self.accounts,
            further: &records.further,
        }
    }

    /// The readers a payout match needs (ADR-0134): the same ones.
    fn payout_readers<'a>(
        &'a self,
        stopped: &'a (dyn Fn() -> bool + Sync),
    ) -> payout_match::Readers<'a> {
        payout_match::Readers {
            bitcoin: self.provider.as_ref(),
            accounts: &self.accounts,
            saved: self.swap_records.as_ref().map(|r| &r.saved),
            stopped,
        }
    }

    fn labels(&self) -> Arc<labels::Labels> {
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
        let (labels, problems) = labels::load_index_from(
            self.label_updates.in_use().as_deref(),
            self.user_labels_dir().as_deref(),
            self.config.extra_labels.as_deref(),
        )?;
        *self.labels.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(labels);
        let mut w = self.warnings.write().unwrap_or_else(|e| e.into_inner());
        w.retain(|x| !x.starts_with("label pack "));
        w.extend(problems);
        Ok(())
    }

    pub fn status(&self) -> StatusView {
        let labels = self.labels();
        StatusView {
            version: app_version(),
            build: app_build(),
            provider: self.provider.name().to_string(),
            account_sources: self
                .accounts
                .iter()
                .map(|p| SourceView {
                    chain: p.chain(),
                    name: p.name().to_string(),
                })
                .collect(),
            cache: self.cache_path.as_deref().map(home_path),
            labelled_addresses: labels.len(),
            packs: labels.packs().len(),
            user_labels_dir: self.user_labels_dir().as_deref().map(home_path),
            warnings: self
                .warnings
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        }
    }

    /// Work out whether the user pasted an address or a transaction id, and on which chain.
    /// Bitcoin and Tron transaction ids look alike (64 hex characters): see [`Self::resolve_hex64`].
    pub async fn resolve(&self, req: ResolveRequest) -> Result<ResolveView> {
        let _work = self.work();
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
            return self.resolve_hex64(id).await;
        }
        // In plain words: the parser's own reason ("bech32: decoding segwit address failed")
        // tells a first-time user nothing.
        let address = Address::detect(q).map_err(|_| ServiceError::invalid(NOT_AN_ID))?;
        Ok(ResolveView::Address {
            chain: address.chain(),
            supported: address.chain() == Chain::Bitcoin
                || self.account_provider(address.chain()).is_ok(),
            address: address.to_string(),
        })
    }

    /// Whether `id` is a Bitcoin or a Tron transaction (ADR-0185). Bitcoin is asked first; Tron
    /// as soon as Bitcoin does not have it, cannot answer, or has not answered in
    /// [`BITCOIN_ALONE`]. Whichever has the transaction is the answer: no id is on both.
    async fn resolve_hex64(&self, id: String) -> Result<ResolveView> {
        let found = |chain| {
            Ok(ResolveView::Transaction {
                txid: id.clone(),
                chain,
            })
        };
        let mut bitcoin = std::pin::pin!(ct_providers::one_round(self.provider.tx(&id)));
        let soon = tokio::time::timeout(BITCOIN_ALONE, &mut bitcoin).await.ok();
        if let Some(Ok(_)) = soon {
            return found(Chain::Bitcoin);
        }
        let mut tron = std::pin::pin!(async {
            match self.account_provider(Chain::Tron) {
                Ok(p) => Some(
                    match tokio::time::timeout(TRON_AT_MOST, p.tx_soon(&id)).await {
                        Ok(said) => said.map(|_| ()),
                        Err(_) => Err(ProviderError::NoneAnswered(format!(
                            "no Tron source answered in {} seconds",
                            TRON_AT_MOST.as_secs()
                        ))),
                    },
                ),
                Err(_) => None,
            }
        });
        let (bitcoin, tron) = match soon {
            Some(said) => (said, tron.await),
            None => tokio::select! {
                said = &mut bitcoin => match said {
                    Ok(_) => return found(Chain::Bitcoin),
                    said => (said, tron.await),
                },
                said = &mut tron => match said {
                    Some(Ok(())) => return found(Chain::Tron),
                    said => (bitcoin.await, said),
                },
            },
        };
        let did = |e: ProviderError| match e {
            ProviderError::NoneAnswered(did) => did,
            e => e.to_string(),
        };
        let unavailable = |short: &str, e: ProviderError| {
            // Nothing went out: what to put right in Settings, not "try again".
            if e.never_sent() {
                return Err(e.into());
            }
            let detail = did(e);
            Err(ServiceError::unavailable(format!(
                "{short} not answering right now. Try again in a minute. (Detail: {detail})"
            )))
        };
        match (bitcoin, tron) {
            (Ok(_), _) => found(Chain::Bitcoin),
            (_, Some(Ok(()))) => found(Chain::Tron),
            (Err(ProviderError::NotFound(_)), None | Some(Err(ProviderError::NotFound(_)))) => {
                Err(ServiceError::new(
                    ErrorKind::NotFound,
                    "No Bitcoin or Tron transaction has this id.",
                ))
            }
            // One does not have it, and nobody could say whether the other does: said so,
            // instead of calling the payment not found.
            (Err(ProviderError::NotFound(_)), Some(Err(e))) => {
                unavailable("This payment is not on Bitcoin, and Tron's sources are", e)
            }
            (Err(e), Some(Err(ProviderError::NotFound(_)))) => {
                unavailable("This payment is not on Tron, and Bitcoin's sources are", e)
            }
            (Err(e), Some(Err(_))) if e.never_sent() => Err(e.into()),
            (Err(e), Some(Err(t))) => unavailable(
                "Bitcoin's and Tron's sources are",
                ProviderError::NoneAnswered(format!("{}; Tron: {}", did(e), did(t))),
            ),
            (Err(e), None) => Err(e.into()),
        }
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
}

/// How long Bitcoin is asked alone about an id that could be Tron's. Its sources answer in a
/// third of a second, so that Tron's are not told of most Bitcoin payments looked up.
const BITCOIN_ALONE: std::time::Duration = std::time::Duration::from_secs(1);

/// How long a look-up waits for Tron's sources. The second and the third are asked after five and
/// ten seconds, so each has had its time; their own tries would go on for minutes.
const TRON_AT_MOST: std::time::Duration = std::time::Duration::from_secs(20);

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
            format!("the proxy saved in Settings cannot be used ({why}); save it again in Settings, or remove it, then start OpenChainTrail again")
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
                "The cache was written by a newer version of OpenChainTrail ({e}); running without it. Update OpenChainTrail to use it again."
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

/// The commit this build was compiled from, short, where its build knew it (`build.rs`): printed
/// in reports beside the version, never compared (two builds of one version make the same trace).
pub fn app_build() -> Option<String> {
    Some(env!("CT_COMMIT"))
        .filter(|c| !c.is_empty())
        .map(str::to_string)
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
