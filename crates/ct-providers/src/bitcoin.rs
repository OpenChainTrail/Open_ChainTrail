//! Bitcoin data access, independent of the source.

use std::collections::HashMap;

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, Chain, OutputSpend, TxHabits, UtxoTx};

use crate::ahead::Expected;
use crate::error::{ProviderError, Result};
use crate::race::{Answer, first_answer};

/// What [`BitcoinProvider::address_start`] read of an address.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AddressStart {
    /// Its activity; `None` when it has more movements than were read.
    pub summary: Option<AddressSummary>,
    /// Transactions read on the way, as [`BitcoinProvider::tx`] gives them.
    pub txs: Vec<UtxoTx>,
}

/// One answer of a [`BitcoinProvider`], for [`BitcoinProvider::held`].
#[derive(Debug, Clone, Copy)]
pub enum Held<'a> {
    Activity(&'a Address),
    /// [`BitcoinProvider::address_uses`].
    Uses(&'a Address),
    Tx(&'a str),
    Outspends(&'a str),
}

/// Everything the Bitcoin tracer needs from a data source.
/// An address's transactions between two times ([`BitcoinProvider::address_txs_between`]).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TxsBetween {
    /// Newest first.
    pub txs: Vec<UtxoTx>,
    /// Whether all of that time was read: `false` when it held more than is read for one
    /// question (the oldest are then missing).
    pub complete: bool,
}

#[async_trait]
pub trait BitcoinProvider: Send + Sync {
    /// Short name for messages and provenance, e.g. "mempool.space".
    fn name(&self) -> &str;

    /// The name of every source an answer can come from, the first one asked first. A wrapper
    /// must pass this on.
    fn sources(&self) -> Vec<String> {
        vec![self.name().to_string()]
    }

    async fn tip_height(&self) -> Result<u64>;

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary>;

    /// An address's activity counts for the busy-wallet check. Counts only grow, so a cached
    /// summary that is some days old is still a safe lower bound (caches keep it longer than
    /// a summary shown as the current balance).
    async fn address_activity(&self, address: &Address) -> Result<AddressSummary> {
        self.address_summary(address).await
    }

    /// An address's activity with its first transactions, in one request where the source has
    /// one: most addresses on a laundering route are used twice, so the page that holds both
    /// movements also says how busy the address is and which transaction spent from it.
    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        Ok(AddressStart {
            summary: Some(self.address_summary(address).await?),
            txs: Vec::new(),
        })
    }

    /// Confirmed transactions for an address, newest first, one page at a time.
    /// Pass the last txid of the previous page to get the next one. An empty page means
    /// there are no more.
    async fn address_txs(&self, address: &Address, after_txid: Option<&str>)
    -> Result<Vec<UtxoTx>>;

    /// An address's confirmed transactions between two times (unix seconds, both included),
    /// newest first, without its history after them ([`crate::between`] is the same on the
    /// other chains). Never cached: a source without it answers `Unsupported`.
    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        let _ = (from, to);
        Err(ProviderError::Unsupported(format!(
            "{} does not list the transactions of {address} between two times",
            self.name()
        )))
    }

    /// When an address was used, as its newest page of [`Self::address_txs`] says: each
    /// transaction's id and block height, in the page's order. For a caller that needs no more
    /// of them, so that what is recorded and checked is no more either (ADR-0123).
    async fn address_uses(&self, address: &Address) -> Result<Vec<(String, u64)>> {
        Ok(uses(&self.address_txs(address, None).await?))
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx>;

    /// How `txid` was put together: for a caller that only compares it with another
    /// transaction, so that no one has to check what its inputs held (ADR-0123).
    async fn habits(&self, txid: &str) -> Result<TxHabits> {
        Ok(TxHabits::from(&self.tx(txid).await?))
    }

    /// Spend status of every output of `txid`, in output order.
    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>>;

    /// Where output `txid:vout` went, when a transaction already read shows it (ADR-0119):
    /// nothing is asked. `None` when none does, which says nothing about the output.
    async fn known_spend(&self, _txid: &str, _vout: u32) -> Option<OutputSpend> {
        None
    }

    /// Whether this answer was read already, so that asking for it sends nothing: a caller that
    /// can use one of several facts takes that one first. `false` where it is not known.
    async fn held(&self, _what: Held<'_>) -> bool {
        false
    }

    /// What the caller expects to ask for next, the most likely first; each call replaces the
    /// one before. Only a hint: [`crate::ahead::ReadAhead`] fetches it meanwhile, every other
    /// source ignores it.
    fn ahead(&self, _expected: Vec<Expected>) {}
}

/// [`BitcoinProvider::address_uses`] of a page of [`BitcoinProvider::address_txs`].
pub fn uses(page: &[UtxoTx]) -> Vec<(String, u64)> {
    let confirmed = |t: &UtxoTx| Some((t.txid.clone(), t.block.as_ref()?.height));
    page.iter().filter_map(confirmed).collect()
}

/// Validate a txid (64 hex chars) and return it lowercased.
pub fn normalize_txid(txid: &str) -> Result<String> {
    let t = txid.trim();
    if t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(t.to_ascii_lowercase())
    } else {
        Err(ProviderError::InvalidInput(format!(
            "not a transaction id (expected 64 hex characters): {txid}"
        )))
    }
}

pub(crate) fn require_bitcoin(address: &Address) -> Result<()> {
    if address.chain() == Chain::Bitcoin {
        Ok(())
    } else {
        Err(ProviderError::InvalidInput(format!(
            "{address} is a {} address, not Bitcoin",
            address.chain()
        )))
    }
}

/// Tries each provider in order, moving on only for failures another source might not have
/// (rate limits, outages, bad responses). "Not found" and invalid input are returned as-is.
/// Where all of them fail for the moment, it goes round them again after each of
/// [`ROUND_PAUSES`], unless somebody waits for the answer ([`one_round`]).
pub struct FallbackBitcoin {
    providers: Vec<Box<dyn BitcoinProvider>>,
    rests: Vec<std::sync::Mutex<Rest>>,
    /// Where each page of a history given so far ended, by address and its last transaction.
    ends: std::sync::Mutex<HashMap<(String, String), PageEnd>>,
    lanes: Vec<Lane>,
    /// The newest tip the first source gave: a source that has not reached it does not share.
    best: std::sync::atomic::AtomicU64,
}

/// A source that takes questions while the one before it has a line (ADR-0187).
#[derive(Debug, Clone, Copy)]
pub struct Share {
    /// The gap its host's client keeps between two requests.
    pub every: std::time::Duration,
    /// Whether its history pages are the first source's, in length and in order.
    pub histories: bool,
}

#[derive(Default)]
struct Lane {
    share: Option<Share>,
    /// When a question asked now would go out.
    free: std::sync::Mutex<Option<std::time::Instant>>,
    /// The tip this source was seen at.
    tip: tokio::sync::Mutex<u64>,
}

/// How much sooner than the first source another one's turn has to come: a question with no line
/// before it, as a look-up's, goes to the first source alone.
const SHARE_AHEAD: std::time::Duration = std::time::Duration::from_millis(500);

/// Who may be asked first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The sources in their order.
    InOrder,
    /// Any that shares.
    Fact,
    /// One that shares histories.
    History,
}

/// Page ends remembered at most; then they are forgotten, and pages go on as the source asked says.
const ENDS_MAX: usize = 2_000;

/// Where a page of an address's history ended. Two sources list one block's transactions in
/// different orders: the page after `t` at one can leave out what `t`'s block holds beyond it at the
/// other. So another source than the page before goes on from the block before, without what was given.
#[derive(Clone)]
struct PageEnd {
    source: usize,
    /// The height of its last transaction.
    height: u64,
    /// What was given of that block.
    given: Vec<String>,
    /// The last transaction before that block; `None` where the history begins with it.
    before: Option<String>,
}

impl PageEnd {
    /// The end of `page`, which `source` gave after the page that ended with `earlier`.
    fn of(source: usize, page: &[UtxoTx], earlier: Option<&PageEnd>) -> Option<PageEnd> {
        let at = |t: &UtxoTx| t.block.as_ref().map(|b| b.height);
        let height = at(page.last()?)?;
        let begins = page.iter().position(|t| at(t) == Some(height))?;
        let same = earlier.filter(|e| begins == 0 && e.height == height);
        let mut given = same.map(|e| e.given.clone()).unwrap_or_default();
        given.extend(page[begins..].iter().map(|t| t.txid.clone()));
        let before = match (begins, same) {
            (0, Some(e)) => e.before.clone(),
            (0, None) => earlier.and_then(|e| e.given.last().cloned()),
            (n, _) => Some(page[n - 1].txid.clone()),
        };
        Some(PageEnd {
            source,
            height,
            given,
            before,
        })
    }

    /// Whether `tx` was on this page or an earlier one.
    fn gave(&self, tx: &UtxoTx) -> bool {
        tx.block.as_ref().is_some_and(|b| {
            b.height > self.height || b.height == self.height && self.given.contains(&tx.txid)
        })
    }

    /// The page after this one, read from `source` (number `i`).
    async fn next_page(
        &self,
        i: usize,
        source: &dyn BitcoinProvider,
        address: &Address,
        last: &str,
    ) -> Result<Vec<UtxoTx>> {
        let mut after = if i == self.source {
            Some(last.to_string())
        } else {
            self.before.clone()
        };
        loop {
            let mut page = source.address_txs(address, after.as_deref()).await?;
            let Some(end) = page.last().map(|t| t.txid.clone()) else {
                return Ok(page);
            };
            page.retain(|t| !self.gave(t));
            if !page.is_empty() {
                return Ok(page);
            }
            if after.as_deref() == Some(end.as_str()) {
                return Err(ProviderError::BadResponse {
                    source_name: source.name().to_string(),
                    detail: "the same page of a history again".into(),
                });
            }
            after = Some(end);
        }
    }
}

/// Until when a provider is skipped after it failed (rate limited, down, blocked), so later
/// requests go straight to the next one instead of waiting for it again.
#[derive(Debug, Clone, Copy, Default)]
struct Rest {
    until: Option<std::time::Instant>,
    /// Failures since its last answer, those during a rest not counted: one spell, one failure.
    spells: u32,
}

/// How long a failing provider is skipped; twice as long each further time it fails without an
/// answer between, up to [`LONGEST_COOLDOWN`].
pub const PROVIDER_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(60);
pub const LONGEST_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// The pauses before the sources are asked again when none of them answered: together as long as
/// a refused request used to try one source alone (47 seconds).
pub const ROUND_PAUSES: [std::time::Duration; 4] = [
    std::time::Duration::from_secs(2),
    std::time::Duration::from_secs(6),
    std::time::Duration::from_secs(14),
    std::time::Duration::from_secs(25),
];

tokio::task_local! {
    static ONE_ROUND: ();
}

/// Runs `work` for somebody who waits for it on the screen: where no Bitcoin source answers, it
/// hears so after each was asked once, and can ask again. A trace goes round them again instead.
pub async fn one_round<F: Future>(work: F) -> F::Output {
    ONE_ROUND.scope((), work).await
}

impl FallbackBitcoin {
    /// Sources asked one after the other, each only while the one before it does not answer.
    pub fn new(providers: Vec<Box<dyn BitcoinProvider>>) -> Self {
        Self::sharing(providers.into_iter().map(|p| (p, None)).collect())
    }

    /// As [`Self::new`]; those with a [`Share`] also take questions while there is a line at the
    /// first one.
    pub fn sharing(sources: Vec<(Box<dyn BitcoinProvider>, Option<Share>)>) -> Self {
        let lane = |share| Lane {
            share,
            ..Lane::default()
        };
        let (providers, lanes): (Vec<_>, Vec<_>) = sources
            .into_iter()
            .map(|(p, share)| (p, lane(share)))
            .unzip();
        assert!(!providers.is_empty(), "at least one provider is required");
        let rests = providers.iter().map(|_| Default::default()).collect();
        FallbackBitcoin {
            providers,
            rests,
            ends: Default::default(),
            lanes,
            best: Default::default(),
        }
    }

    fn rest(&self, i: usize) -> std::sync::MutexGuard<'_, Rest> {
        self.rests[i].lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Providers to try, in order: those not cooling down, then the others, the one whose rest
    /// ends first before the rest: where no other answers, one that failed a while ago may.
    fn order(&self) -> Vec<usize> {
        let now = std::time::Instant::now();
        let mut all: Vec<usize> = (0..self.providers.len()).collect();
        all.sort_by_key(|&i| self.rest(i).until.filter(|t| *t > now));
        all
    }

    /// The source whose turn comes first among those that share this kind of question: the
    /// first one unless another is [`SHARE_AHEAD`] of it. `None` where none shares, or the tip is
    /// not known yet: then they are asked in their order.
    fn soonest(&self, kind: Kind) -> Option<usize> {
        if kind == Kind::InOrder || self.best.load(std::sync::atomic::Ordering::Relaxed) == 0 {
            return None;
        }
        let now = std::time::Instant::now();
        (0..self.lanes.len())
            .filter(|&i| {
                let share = self.lanes[i].share;
                share.is_some_and(|s| s.histories || kind == Kind::Fact) && !self.rests_now(i)
            })
            .min_by_key(|&i| {
                let free = *self.lanes[i].free.lock().unwrap_or_else(|e| e.into_inner());
                let wait = free.map_or_else(Default::default, |f| f.saturating_duration_since(now));
                wait + if i == 0 {
                    Default::default()
                } else {
                    SHARE_AHEAD
                }
            })
    }

    /// Notes that source `i` has one more question in its line.
    fn book(&self, i: usize) {
        if let Some(share) = self.lanes[i].share {
            let now = std::time::Instant::now();
            let mut free = self.lanes[i].free.lock().unwrap_or_else(|e| e.into_inner());
            *free = Some(free.map_or(now, |f| f.max(now)) + share.every);
        }
    }

    /// Fails while source `i` has not reached the newest tip the first source gave: what a trace
    /// reads is at least as new as the tip it began at (ADR-0088).
    async fn caught_up(&self, i: usize) -> Result<()> {
        let mut tip = self.lanes[i].tip.lock().await;
        let best = self.best.load(std::sync::atomic::Ordering::Relaxed);
        if *tip < best {
            self.book(i);
            *tip = self.providers[i].tip_height().await?;
        }
        if *tip < best {
            return Err(ProviderError::Unavailable {
                source_name: self.providers[i].name().to_string(),
                detail: "it has not read the newest block yet".into(),
            });
        }
        Ok(())
    }

    fn rests_now(&self, i: usize) -> bool {
        let until = self.rest(i).until;
        until.is_some_and(|t| t > std::time::Instant::now())
    }

    fn failed(&self, i: usize) {
        let now = std::time::Instant::now();
        let mut rest = self.rest(i);
        if rest.until.is_some_and(|t| t > now) {
            return;
        }
        let long = PROVIDER_COOLDOWN * 2u32.pow(rest.spells.min(8));
        rest.until = Some(now + long.min(LONGEST_COOLDOWN));
        rest.spells += 1;
    }

    fn answered(&self, i: usize) {
        *self.rest(i) = Rest::default();
    }
}

pub use crate::race::PATIENCE;

/// What a source that gave no answer did, for [`none_answered`].
#[derive(Clone, Copy, PartialEq)]
enum Did {
    Nothing,
    Limited,
    Refused,
    Garbled,
}

/// The error where no source answered: what each did. `None` where that is not for the moment, or
/// where the one error says more (a proxy from Settings, which every source is asked through).
fn none_answered(last: &ProviderError, failures: &[(String, Did)]) -> Option<ProviderError> {
    if last.never_sent() || crate::configured_proxy().is_some() {
        return None;
    }
    let did = failures.iter().map(|(name, did)| match did {
        Did::Nothing => format!("{name} did not answer"),
        Did::Limited => format!("{name} takes no more requests from this connection for now"),
        Did::Refused => format!("{name} refused the request"),
        Did::Garbled => format!("{name} gave an answer that could not be read"),
    });
    let mut did = did.collect::<Vec<_>>().join("; ");
    if failures.iter().all(|(_, did)| *did == Did::Nothing) {
        did.push_str("; if other websites do not open either, check your internet connection");
    }
    Some(ProviderError::NoneAnswered(did))
}

impl FallbackBitcoin {
    /// Asks the sources as [`first_answer`] does; one that failed, or let its time pass, is left
    /// alone for [`PROVIDER_COOLDOWN`].
    async fn ask<'a, T: Send>(
        &'a self,
        call: impl Fn(&'a dyn BitcoinProvider) -> Answer<'a, T> + Send + Sync,
    ) -> Result<T> {
        self.ask_from(None, Kind::Fact, |_, p| call(p)).await
    }

    /// [`Self::ask`], the source numbered `first` before the others unless it rests.
    async fn ask_from<'a, T: Send>(
        &'a self,
        first: Option<usize>,
        kind: Kind,
        call: impl Fn(usize, &'a dyn BitcoinProvider) -> Answer<'a, T> + Send + Sync,
    ) -> Result<T> {
        let pauses: &[_] = match ONE_ROUND.try_with(|()| ()) {
            Ok(()) => &[],
            Err(_) => &ROUND_PAUSES,
        };
        let mut pauses = pauses.iter();
        loop {
            let failures = std::sync::Mutex::new(Vec::new());
            let mut order = self.order();
            let pinned = first.filter(|&i| !self.rests_now(i));
            // One that helps the first source out, whose word is checked where it may lag.
            let helper = match pinned {
                Some(_) => None,
                None => self.soonest(kind),
            };
            if let Some(first) = pinned.or(helper) {
                order.sort_by_key(|&i| i != first);
            }
            let helper = helper.filter(|&i| i != 0);
            // Whether any source may answer a little later, whatever the others said.
            let later = std::sync::atomic::AtomicBool::new(false);
            let answer = first_answer(
                order,
                |i| {
                    self.book(i);
                    let answer = call(i, self.providers[i].as_ref());
                    Box::pin(async move {
                        if helper == Some(i) {
                            self.caught_up(i).await?;
                        }
                        let answer = match answer.await {
                            // It may only not have heard of it yet: the others are asked.
                            Err(ProviderError::NotFound(what)) if helper == Some(i) => {
                                Err(ProviderError::NotHeld {
                                    source_name: self.providers[i].name().to_string(),
                                    detail: format!("not found: {what}"),
                                })
                            }
                            answer => answer,
                        };
                        if answer.is_ok() {
                            self.answered(i);
                        }
                        answer
                    })
                },
                |i, e| {
                    let name = self.providers[i].name();
                    if let Some(e) = e {
                        if e.is_transient() {
                            later.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        tracing::warn!(
                            provider = name,
                            error = %crate::redact_ids(&e.to_string()),
                            "falling back"
                        );
                        let did = match e {
                            ProviderError::RateLimited(_) | ProviderError::DayUsedUp(_) => {
                                Did::Limited
                            }
                            ProviderError::Rejected { .. } => Did::Refused,
                            ProviderError::BadResponse { .. } => Did::Garbled,
                            _ => Did::Nothing,
                        };
                        let mut all = failures.lock().unwrap_or_else(|e| e.into_inner());
                        all.push((name.to_string(), did));
                        if matches!(e, ProviderError::NotHeld { .. }) {
                            return;
                        }
                    }
                    self.failed(i);
                },
            )
            .await;
            let Err(e) = answer else { return answer };
            let later = later.into_inner() || e.is_transient();
            if !e.should_fall_back() || !later || e.never_sent() {
                return Err(e);
            }
            let Some(pause) = pauses.next() else {
                let failures = failures.into_inner().unwrap_or_else(|e| e.into_inner());
                return Err(none_answered(&e, &failures).unwrap_or(e));
            };
            tokio::time::sleep(*pause).await;
        }
    }
}

#[async_trait]
impl BitcoinProvider for FallbackBitcoin {
    fn name(&self) -> &str {
        self.providers[0].name()
    }

    fn sources(&self) -> Vec<String> {
        self.providers.iter().flat_map(|p| p.sources()).collect()
    }

    async fn tip_height(&self) -> Result<u64> {
        let tip = (self.ask_from(None, Kind::InOrder, |_, p| p.tip_height())).await?;
        self.best
            .fetch_max(tip, std::sync::atomic::Ordering::Relaxed);
        Ok(tip)
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        self.ask(|p| p.address_summary(address)).await
    }

    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        self.ask_from(None, Kind::History, |_, p| p.address_start(address))
            .await
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>> {
        let ends = || self.ends.lock().unwrap_or_else(|e| e.into_inner());
        let key = |last: &str| (address.to_string(), last.to_string());
        let earlier = after_txid.and_then(|t| ends().get(&key(t)).cloned());
        let first = earlier.as_ref().map(|e| e.source);
        let (i, page) = self
            .ask_from(first, Kind::History, |i, p| {
                let earlier = earlier.clone();
                Box::pin(async move {
                    let page = match (earlier, after_txid) {
                        (Some(end), Some(last)) => end.next_page(i, p, address, last).await,
                        _ => p.address_txs(address, after_txid).await,
                    };
                    Ok((i, page?))
                })
            })
            .await?;
        // After a page whose end is not known, neither is what came before this one.
        if (after_txid.is_none() || earlier.is_some())
            && let Some(end) = PageEnd::of(i, &page, earlier.as_ref())
            && let Some(last) = page.last()
        {
            let mut ends = ends();
            if ends.len() >= ENDS_MAX {
                ends.clear();
            }
            ends.insert(key(&last.txid), end);
        }
        Ok(page)
    }

    /// One source after the other: this takes a source many requests, so none is asked as well
    /// only because the first needs longer than [`PATIENCE`], and none is given up for one
    /// failure on the way.
    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        let mut last = None;
        for i in self.order() {
            let read = self.providers[i].address_txs_between(address, from, to);
            match crate::http::patient(read).await {
                Err(e) if e.should_fall_back() => {
                    if !matches!(e, ProviderError::Unsupported(_)) {
                        self.failed(i);
                    }
                    last = Some(e);
                }
                answer => {
                    if answer.is_ok() {
                        self.answered(i);
                    }
                    return answer;
                }
            }
        }
        Err(last.expect("providers is non-empty"))
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx> {
        self.ask(|p| p.tx(txid)).await
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>> {
        self.ask(|p| p.outspends(txid)).await
    }
}

/// A provider that ends every request with [`ProviderError::Cancelled`] once `stop` is set,
/// including requests already in flight (their retries and fallbacks are dropped at once):
/// how a running trace is stopped (it then reports what it found so far).
pub struct Stoppable<'a> {
    inner: &'a dyn BitcoinProvider,
    stop: &'a std::sync::atomic::AtomicBool,
}

impl<'a> Stoppable<'a> {
    pub fn new(inner: &'a dyn BitcoinProvider, stop: &'a std::sync::atomic::AtomicBool) -> Self {
        Stoppable { inner, stop }
    }

    fn stopped(&self) -> bool {
        self.stop.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Run `call` until it finishes or `stop` is set (checked every 50 ms), whichever is
    /// first. Any error once stopped is reported as `Cancelled`, not as a data error.
    async fn guard<T>(&self, call: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        if self.stopped() {
            return Err(ProviderError::Cancelled);
        }
        let watch = async {
            while !self.stopped() {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        };
        tokio::select! {
            r = call => match r {
                Err(_) if self.stopped() => Err(ProviderError::Cancelled),
                r => r,
            },
            () = watch => Err(ProviderError::Cancelled),
        }
    }
}

#[async_trait]
impl BitcoinProvider for Stoppable<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn sources(&self) -> Vec<String> {
        self.inner.sources()
    }

    async fn tip_height(&self) -> Result<u64> {
        self.guard(self.inner.tip_height()).await
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        self.guard(self.inner.address_summary(address)).await
    }

    async fn address_activity(&self, address: &Address) -> Result<AddressSummary> {
        self.guard(self.inner.address_activity(address)).await
    }

    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        self.guard(self.inner.address_start(address)).await
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>> {
        self.guard(self.inner.address_txs(address, after_txid))
            .await
    }

    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        self.guard(self.inner.address_txs_between(address, from, to))
            .await
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx> {
        self.guard(self.inner.tx(txid)).await
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>> {
        self.guard(self.inner.outspends(txid)).await
    }

    async fn known_spend(&self, txid: &str, vout: u32) -> Option<OutputSpend> {
        self.inner.known_spend(txid, vout).await
    }

    async fn held(&self, what: Held<'_>) -> bool {
        self.inner.held(what).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txid_validation() {
        let t = "F4184FC596403B9D638783CF57ADFE4C75C605F6356FBC91338530E9831E9E16";
        assert_eq!(normalize_txid(t).unwrap(), t.to_ascii_lowercase());
        assert!(normalize_txid("abc").is_err());
        assert!(normalize_txid(&"g".repeat(64)).is_err());
    }

    /// A source whose tip comes after so many seconds, with this answer.
    struct After(u64, Result<u64>, std::sync::atomic::AtomicUsize);

    impl After {
        fn new(seconds: u64, tip: Result<u64>) -> Box<Self> {
            Box::new(After(seconds, tip, Default::default()))
        }
    }

    #[async_trait]
    impl BitcoinProvider for std::sync::Arc<After> {
        fn name(&self) -> &str {
            "after"
        }
        async fn tip_height(&self) -> Result<u64> {
            self.2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            tokio::time::sleep(std::time::Duration::from_secs(self.0)).await;
            match &self.1 {
                Ok(n) => Ok(*n),
                Err(ProviderError::NotFound(w)) => Err(ProviderError::NotFound(w.clone())),
                Err(ProviderError::Rejected { status, .. }) => Err(blocked(*status)),
                Err(ProviderError::Unavailable { detail, .. }) => Err(failed(detail)),
                Err(e) => panic!("{e}"),
            }
        }
        async fn address_summary(&self, _: &Address) -> Result<AddressSummary> {
            unreachable!()
        }
        async fn address_txs(&self, _: &Address, _: Option<&str>) -> Result<Vec<UtxoTx>> {
            unreachable!()
        }
        async fn tx(&self, _: &str) -> Result<UtxoTx> {
            unreachable!()
        }
        async fn outspends(&self, _: &str) -> Result<Vec<OutputSpend>> {
            unreachable!()
        }
    }

    fn failed(detail: &str) -> ProviderError {
        ProviderError::Unavailable {
            source_name: "after".into(),
            detail: detail.into(),
        }
    }

    fn down() -> ProviderError {
        failed("down")
    }

    fn blocked(status: u16) -> ProviderError {
        ProviderError::Rejected {
            source_name: "after".into(),
            status,
            body: String::new(),
        }
    }

    /// The tip two sources give together, after how many seconds, and how often each was asked.
    async fn tip_of(first: Box<After>, second: Box<After>) -> (Result<u64>, u64, [usize; 2]) {
        let (first, second) = (
            std::sync::Arc::<After>::from(first),
            std::sync::Arc::<After>::from(second),
        );
        let both = FallbackBitcoin::new(vec![Box::new(first.clone()), Box::new(second.clone())]);
        let t = tokio::time::Instant::now();
        let tip = both.tip_height().await;
        let asked = |a: &After| a.2.load(std::sync::atomic::Ordering::SeqCst);
        (tip, t.elapsed().as_secs(), [asked(&first), asked(&second)])
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_source_is_not_waited_for_when_the_next_one_answers() {
        let not_found = || Err(ProviderError::NotFound("x".into()));
        // In time: the second source is left alone.
        let (tip, took, asked) = tip_of(After::new(4, Ok(1)), After::new(0, Ok(2))).await;
        assert_eq!((tip.unwrap(), took, asked), (1, 4, [1, 0]));
        // Held back: the second answers, five seconds in.
        let (tip, took, asked) = tip_of(After::new(30, Ok(1)), After::new(1, Ok(2))).await;
        assert_eq!((tip.unwrap(), took, asked), (2, 6, [1, 1]));
        // And is asked first for a while, as after a failure.
        let (first, second) = (
            std::sync::Arc::<After>::from(After::new(30, Ok(1))),
            std::sync::Arc::<After>::from(After::new(1, Ok(2))),
        );
        let both = FallbackBitcoin::new(vec![Box::new(first), Box::new(second)]);
        assert_eq!(both.tip_height().await.unwrap(), 2);
        assert_eq!(both.order(), [1, 0]);
        // Both slow: the first to answer.
        let (tip, took, _) = tip_of(After::new(7, Ok(1)), After::new(30, Ok(2))).await;
        assert_eq!((tip.unwrap(), took), (1, 7));
        // The second does not know it, or is down: the slow one is still waited for.
        for second in [not_found(), Err(down())] {
            let (tip, took, _) = tip_of(After::new(9, Ok(1)), After::new(0, second)).await;
            assert_eq!((tip.unwrap(), took), (1, 9));
        }
        // The first fails: the second at once, as before; its "not found" stands.
        let (tip, took, _) = tip_of(After::new(1, Err(down())), After::new(1, Ok(2))).await;
        assert_eq!((tip.unwrap(), took), (2, 2));
        let (tip, _, _) = tip_of(After::new(9, Err(down())), After::new(0, not_found())).await;
        assert!(matches!(tip, Err(ProviderError::NotFound(_))));
        // A plain "not found" of the first is its answer.
        let (tip, _, asked) = tip_of(After::new(0, not_found()), After::new(0, Ok(2))).await;
        assert!(matches!(tip, Err(ProviderError::NotFound(_))));
        assert_eq!(asked, [1, 0]);
    }

    /// Where no source answers, a trace goes round them again and a look-up says so at once.
    #[tokio::test(start_paused = true)]
    async fn sources_that_all_fail_are_asked_again_for_a_trace_only() {
        let source = || std::sync::Arc::<After>::from(After::new(1, Err(down())));
        let (a, b) = (source(), source());
        let both = FallbackBitcoin::new(vec![Box::new(a.clone()), Box::new(b.clone())]);
        let asked = || {
            let of = |s: &After| s.2.load(std::sync::atomic::Ordering::SeqCst);
            (of(&a), of(&b))
        };
        let t = tokio::time::Instant::now();
        let e = one_round(both.tip_height()).await.unwrap_err();
        assert_eq!((t.elapsed().as_secs(), asked()), (2, (1, 1)));
        let ProviderError::NoneAnswered(did) = e else {
            panic!("{e}")
        };
        assert_eq!(
            did,
            "after did not answer; after did not answer; if other websites do not open either, \
             check your internet connection"
        );
        both.tip_height().await.unwrap_err();
        let pauses: u64 = ROUND_PAUSES.iter().map(|p| p.as_secs()).sum();
        assert_eq!(t.elapsed().as_secs(), 2 + 5 * 2 + pauses);
        assert_eq!(asked(), (6, 6));
    }

    /// One source refuses this connection for good, the other fails for the moment: a trace goes
    /// round again for the second. What no source was sent is not asked again.
    #[tokio::test(start_paused = true)]
    async fn one_source_that_may_answer_later_is_enough_to_ask_again() {
        let blocked = || blocked(403);
        let all = 5;
        let (tip, _, asked) =
            tip_of(After::new(1, Err(down())), After::new(1, Err(blocked()))).await;
        assert!(matches!(tip, Err(ProviderError::NoneAnswered(_))));
        assert_eq!(asked, [all, all]);
        let (_, _, asked) =
            tip_of(After::new(1, Err(blocked())), After::new(1, Err(blocked()))).await;
        assert_eq!(asked, [1, 1]);
        let unsent = || failed("nothing was sent: the proxy");
        let (tip, _, asked) =
            tip_of(After::new(0, Err(unsent())), After::new(0, Err(unsent()))).await;
        assert!(tip.unwrap_err().never_sent());
        assert_eq!(asked, [1, 1]);
    }

    /// A source that keeps failing is left alone longer each time, and a spell counts once.
    #[test]
    fn a_source_that_keeps_failing_rests_longer() {
        let f = FallbackBitcoin::new(vec![Box::new(Hanging), Box::new(Hanging)]);
        let left = || {
            let until = f.rest(0).until.unwrap();
            until.duration_since(std::time::Instant::now()).as_secs() + 1
        };
        for seconds in [60, 120, 240, 300, 300] {
            f.failed(0);
            f.failed(0);
            assert_eq!(left(), seconds);
            f.rest(0).until = Some(std::time::Instant::now());
        }
        f.answered(0);
        f.failed(0);
        assert_eq!(left(), 60);
        // Both rest: the one that is back first is asked first.
        f.rest(1).until = Some(std::time::Instant::now() + PROVIDER_COOLDOWN / 2);
        assert_eq!(f.order(), [1, 0]);
    }

    /// Only where nobody answered at all can it be the person's own connection.
    #[test]
    fn what_each_source_did_is_said() {
        let limited = ProviderError::RateLimited("b".into());
        let said = |did: &[(String, Did)]| none_answered(&limited, did).unwrap().to_string();
        let did = [
            ("a".to_string(), Did::Nothing),
            ("b".to_string(), Did::Limited),
        ];
        assert_eq!(
            said(&did),
            "Bitcoin's sources are not answering right now. Try again in a minute. (Detail: a did \
             not answer; b takes no more requests from this connection for now.)"
        );
        let not_sent = ProviderError::Unavailable {
            source_name: "a".into(),
            detail: "nothing was sent: the proxy".into(),
        };
        assert!(none_answered(&not_sent, &did).is_none());
    }

    /// A history of these blocks, newest first, in pages of three, that fails once told to.
    struct Pages(Vec<(u64, u8)>, std::sync::atomic::AtomicBool);

    #[async_trait]
    impl BitcoinProvider for std::sync::Arc<Pages> {
        fn name(&self) -> &str {
            "pages"
        }
        async fn tip_height(&self) -> Result<u64> {
            unreachable!()
        }
        async fn address_summary(&self, _: &Address) -> Result<AddressSummary> {
            unreachable!()
        }
        async fn address_txs(&self, _: &Address, after: Option<&str>) -> Result<Vec<UtxoTx>> {
            if self.1.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(down());
            }
            let all = || self.0.iter().map(|&(height, id)| in_block(height, id));
            let skip = after.map_or(0, |a| all().position(|t| t.txid == a).unwrap() + 1);
            Ok(all().skip(skip).take(3).collect())
        }
        async fn tx(&self, _: &str) -> Result<UtxoTx> {
            unreachable!()
        }
        async fn outspends(&self, _: &str) -> Result<Vec<OutputSpend>> {
            unreachable!()
        }
    }

    fn in_block(height: u64, id: u8) -> UtxoTx {
        let json = include_str!("../tests/fixtures/esplora/tx_p2pk_block170.json");
        let mut t = crate::esplora::parse_tx_json(json).unwrap();
        t.txid = format!("{id:02x}").repeat(32);
        t.block.as_mut().unwrap().height = height;
        t
    }

    /// Two sources order one block's transactions differently (seen live 2027-01-01): a history read
    /// half from one and half from the other still holds each transaction once.
    #[tokio::test(start_paused = true)]
    async fn a_history_read_from_two_sources_leaves_nothing_out() {
        let a = Address::parse(Chain::Bitcoin, "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S").unwrap();
        for (one, other) in [
            (
                vec![
                    (9, 1),
                    (9, 2),
                    (8, 3),
                    (8, 4),
                    (8, 5),
                    (8, 6),
                    (8, 7),
                    (7, 8),
                ],
                vec![
                    (9, 2),
                    (9, 1),
                    (8, 7),
                    (8, 6),
                    (8, 5),
                    (8, 4),
                    (8, 3),
                    (7, 8),
                ],
            ),
            // One block alone, over several pages.
            (
                (1..9).map(|n| (5, n)).collect(),
                (1..9).rev().map(|n| (5, n)).collect(),
            ),
        ] {
            for fails_after in 1..=3 {
                let [x, y] = [one.clone(), other.clone()]
                    .map(|h: Vec<(u64, u8)>| std::sync::Arc::new(Pages(h, Default::default())));
                let both = FallbackBitcoin::new(vec![Box::new(x.clone()), Box::new(y)]);
                let (mut ids, mut pages) = (Vec::new(), 0);
                loop {
                    let after: Option<&String> = ids.last();
                    let page = both.address_txs(&a, after.map(|t| t.as_str())).await;
                    let page = page.unwrap();
                    if page.is_empty() {
                        break;
                    }
                    ids.extend(page.into_iter().map(|t| t.txid));
                    pages += 1;
                    if pages == fails_after {
                        x.1.store(true, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                ids.sort();
                let whole: Vec<String> = (1..9u8).map(|n| format!("{n:02x}").repeat(32)).collect();
                assert_eq!(ids, whole, "the first failed after {fails_after}");
            }
        }
    }

    /// Answers at once from a tip of its own, and counts what it was asked.
    struct Quick {
        tip: std::sync::atomic::AtomicU64,
        knows: bool,
        asked: std::sync::Mutex<Vec<&'static str>>,
    }

    impl Quick {
        fn new(tip: u64, knows: bool) -> std::sync::Arc<Quick> {
            std::sync::Arc::new(Quick {
                tip: tip.into(),
                knows,
                asked: Default::default(),
            })
        }

        fn was(&self, what: &'static str) -> usize {
            self.asked
                .lock()
                .unwrap()
                .iter()
                .filter(|a| **a == what)
                .count()
        }

        fn note(&self, what: &'static str) {
            self.asked.lock().unwrap().push(what);
        }
    }

    #[async_trait]
    impl BitcoinProvider for std::sync::Arc<Quick> {
        fn name(&self) -> &str {
            "quick"
        }
        async fn tip_height(&self) -> Result<u64> {
            self.note("tip");
            Ok(self.tip.load(std::sync::atomic::Ordering::SeqCst))
        }
        async fn address_summary(&self, _: &Address) -> Result<AddressSummary> {
            unreachable!()
        }
        async fn address_txs(&self, _: &Address, _: Option<&str>) -> Result<Vec<UtxoTx>> {
            self.note("history");
            Ok(Vec::new())
        }
        async fn tx(&self, id: &str) -> Result<UtxoTx> {
            self.note("tx");
            match self.knows {
                true => Ok(in_block(1, 1)),
                false => Err(ProviderError::NotFound(id.into())),
            }
        }
        async fn outspends(&self, _: &str) -> Result<Vec<OutputSpend>> {
            unreachable!()
        }
    }

    /// Three sources: the first, one that does not share, one for facts and one for histories too.
    fn shared(of: [&std::sync::Arc<Quick>; 4]) -> FallbackBitcoin {
        let share = |millis, histories| {
            Some(Share {
                every: std::time::Duration::from_millis(millis),
                histories,
            })
        };
        let shares = [share(250, true), None, share(500, false), share(500, true)];
        let boxed = of.map(|q| Box::new(q.clone()) as Box<dyn BitcoinProvider>);
        FallbackBitcoin::sharing(boxed.into_iter().zip(shares).collect())
    }

    #[tokio::test]
    async fn a_line_at_the_first_source_is_shared() {
        let q = [(); 4].map(|()| Quick::new(9, true));
        let f = shared([&q[0], &q[1], &q[2], &q[3]]);
        let a = Address::parse(Chain::Bitcoin, "12cbQLTFMXRnSzktFkuoG3eHoMeFtpTu3S").unwrap();
        let txs = async |n: usize| {
            let all = (0..n).map(|_| f.tx("x"));
            futures_util::future::try_join_all(all).await.unwrap();
        };
        // No tip read yet (no trace has begun): in their order.
        txs(8).await;
        assert_eq!(q.each_ref().map(|q| q.was("tx")), [8, 0, 0, 0]);
        let f = shared([&q[0], &q[1], &q[2], &q[3]]);
        f.tip_height().await.unwrap();
        // A question alone goes to the first.
        f.tx("x").await.unwrap();
        assert_eq!(q.each_ref().map(|q| q.was("tx")), [9, 0, 0, 0]);
        // A line: shared by pace, never with the second. Each helper's tip is read once.
        let all = (0..16).map(|_| f.tx("x"));
        futures_util::future::try_join_all(all).await.unwrap();
        let [first, second, third, fourth] = q.each_ref().map(|q| q.was("tx"));
        assert_eq!(second, 0);
        assert!(
            first - 9 >= 8 && third >= 3 && fourth >= 3,
            "{first} {third} {fourth}"
        );
        assert_eq!(q.each_ref().map(|q| q.was("tip")), [1, 0, 1, 1]);
        // Histories only where the pages are the first one's.
        let all = (0..16).map(|_| f.address_txs(&a, None));
        futures_util::future::try_join_all(all).await.unwrap();
        let [_, second, third, fourth] = q.each_ref().map(|q| q.was("history"));
        assert!(second == 0 && third == 0 && fourth >= 4, "{fourth}");
    }

    /// A helper that is a block behind, or does not know a transaction, has no say.
    #[tokio::test]
    async fn a_source_that_lags_does_not_share() {
        for helper in [Quick::new(8, true), Quick::new(9, false)] {
            let (first, other) = (Quick::new(9, true), Quick::new(9, true));
            let f = shared([&first, &other, &helper, &helper]);
            f.tip_height().await.unwrap();
            let all = (0..8).map(|_| f.tx("x"));
            futures_util::future::try_join_all(all).await.unwrap();
            assert_eq!(first.was("tx"), 8);
            assert!(helper.was("tip") >= 1);
        }
    }

    /// A data source that never answers in time.
    struct Hanging;

    #[async_trait]
    impl BitcoinProvider for Hanging {
        fn name(&self) -> &str {
            "hanging"
        }
        async fn tip_height(&self) -> Result<u64> {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            Ok(0)
        }
        async fn address_summary(&self, _: &Address) -> Result<AddressSummary> {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            Err(ProviderError::NotFound("x".into()))
        }
        async fn address_txs(&self, _: &Address, _: Option<&str>) -> Result<Vec<UtxoTx>> {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            Ok(Vec::new())
        }
        async fn tx(&self, _: &str) -> Result<UtxoTx> {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            Err(ProviderError::NotFound("x".into()))
        }
        async fn outspends(&self, _: &str) -> Result<Vec<OutputSpend>> {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn stop_ends_a_request_in_flight() {
        let stop = std::sync::atomic::AtomicBool::new(false);
        let p = Stoppable::new(&Hanging, &stop);
        let start = std::time::Instant::now();
        let (r, ()) = tokio::join!(p.tx("a"), async {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        assert!(matches!(r, Err(ProviderError::Cancelled)), "{r:?}");
        assert!(
            start.elapsed() < std::time::Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
    }
}
