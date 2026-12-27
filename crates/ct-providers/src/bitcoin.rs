//! Bitcoin data access, independent of the source.

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, Chain, OutputSpend, TxHabits, UtxoTx};
use futures_util::stream::{FuturesUnordered, StreamExt};

use crate::ahead::Expected;
use crate::error::{ProviderError, Result};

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
pub struct FallbackBitcoin {
    providers: Vec<Box<dyn BitcoinProvider>>,
    /// Until when each provider is skipped after it failed (rate limited, down, blocked), so
    /// later requests go straight to the next one instead of paying its retries again.
    cooldown: Vec<std::sync::Mutex<Option<std::time::Instant>>>,
}

/// How long a failing provider is skipped.
pub const PROVIDER_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(60);

impl FallbackBitcoin {
    pub fn new(providers: Vec<Box<dyn BitcoinProvider>>) -> Self {
        assert!(!providers.is_empty(), "at least one provider is required");
        let cooldown = providers
            .iter()
            .map(|_| std::sync::Mutex::new(None))
            .collect();
        FallbackBitcoin {
            providers,
            cooldown,
        }
    }

    /// Providers to try, in order: those not cooling down; if all are, all of them.
    fn order(&self) -> Vec<usize> {
        let now = std::time::Instant::now();
        let ready: Vec<usize> = (0..self.providers.len())
            .filter(|&i| {
                self.cooldown[i]
                    .lock()
                    .map(|c| c.is_none_or(|t| t <= now))
                    .unwrap_or(true)
            })
            .collect();
        if ready.is_empty() {
            (0..self.providers.len()).collect()
        } else {
            ready
        }
    }

    fn failed(&self, i: usize) {
        if let Ok(mut c) = self.cooldown[i].lock() {
            *c = Some(std::time::Instant::now() + PROVIDER_COOLDOWN);
        }
    }
}

/// How long a source may take before the next one is asked as well. mempool.space now and then
/// holds an answer back for 10 to 30 seconds while the other source gives the same one at once
/// (ADR-0113). Longer than a full line of requests waiting for their turn at one host.
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

type Answer<'a, T> = std::pin::Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

impl FallbackBitcoin {
    /// Asks the first source, and the next one when that fails or lets [`PATIENCE`] pass; the
    /// first answer is taken. A source that let its time pass while another one answered is left
    /// alone for [`PROVIDER_COOLDOWN`], like one that failed: such spells last longer than one
    /// question, and each question after it would wait as long again.
    async fn ask<'a, T: Send>(
        &'a self,
        call: impl Fn(&'a dyn BitcoinProvider) -> Answer<'a, T> + Send,
    ) -> Result<T> {
        let mut left = self.order().into_iter();
        let mut asked = FuturesUnordered::new();
        let mut last_err = None;
        let mut one_more = true;
        let mut slow = Vec::new();
        let mut latest = None;
        loop {
            if one_more && let Some(i) = left.next() {
                latest = Some(i);
                let answer = call(self.providers[i].as_ref());
                asked.push(async move { (i, answer.await) });
            }
            one_more = false;
            if asked.is_empty() {
                return Err(last_err.expect("providers is non-empty"));
            }
            tokio::select! {
                biased;
                Some((i, answer)) = asked.next() => match answer {
                    Ok(v) => {
                        for &s in slow.iter().filter(|s| **s != i) {
                            self.failed(s);
                        }
                        return Ok(v);
                    }
                    Err(e) if e.should_fall_back() => {
                        tracing::warn!(
                            provider = self.providers[i].name(),
                            error = %crate::redact_ids(&e.to_string()),
                            "falling back"
                        );
                        self.failed(i);
                        one_more = asked.is_empty();
                        // An answer such as "not found" says more than a failure after it.
                        if last_err.as_ref().is_none_or(ProviderError::should_fall_back) {
                            last_err = Some(e);
                        }
                    }
                    // "Not found" at the second source while the first is only slow: the
                    // first may know better.
                    Err(e) if asked.is_empty() => return Err(e),
                    Err(e) => last_err = Some(e),
                },
                () = tokio::time::sleep(PATIENCE), if left.len() > 0 => {
                    slow.extend(latest);
                    one_more = true;
                }
            }
        }
    }
}

#[async_trait]
impl BitcoinProvider for FallbackBitcoin {
    fn name(&self) -> &str {
        self.providers[0].name()
    }

    async fn tip_height(&self) -> Result<u64> {
        self.ask(|p| p.tip_height()).await
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        self.ask(|p| p.address_summary(address)).await
    }

    async fn address_start(&self, address: &Address) -> Result<AddressStart> {
        self.ask(|p| p.address_start(address)).await
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>> {
        self.ask(|p| p.address_txs(address, after_txid)).await
    }

    /// One source after the other: this takes a source many requests, so none is asked as well
    /// only because the first needs longer than [`PATIENCE`].
    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        let mut last = None;
        for i in self.order() {
            match self.providers[i]
                .address_txs_between(address, from, to)
                .await
            {
                Err(e) if e.should_fall_back() => {
                    if !matches!(e, ProviderError::Unsupported(_)) {
                        self.failed(i);
                    }
                    last = Some(e);
                }
                answer => return answer,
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
                Err(_) => Err(down()),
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

    fn down() -> ProviderError {
        ProviderError::Unavailable {
            source_name: "after".into(),
            detail: "down".into(),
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
        assert_eq!(both.order(), [1]);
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
