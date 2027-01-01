//! [`CachedAccount`]: a caching wrapper around any [`AccountProvider`] (Ethereum, Tron).

use ct_providers::alchemy::elsewhere::Arrived;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, Chain, FeePage, FreezeList, FreezeState, HistoryPage,
    OwnerRight, SignedTx, TokenBalances,
};
use ct_providers::account::normalize_tx_hash;
use ct_providers::{
    AccountProvider, Moment, Paid, Payments, PaymentsAsked, Prices, Result, TransfersPast,
    redact_ids,
};
use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};

use crate::cached::{CachePolicy, CacheStats};
use crate::error::StoreError;
use crate::store::Store;

/// Blocks behind the tip after which Ethereum data is treated as final (two epochs: blocks
/// are finalised by then).
pub const ETHEREUM_SAFE_DEPTH: u64 = 64;
/// Blocks behind the tip after which Tron data is treated as final (solidified after about
/// 19 blocks).
pub const TRON_SAFE_DEPTH: u64 = 20;
/// Blocks behind the tip after which Arbitrum One data is treated as final: about 30
/// minutes of its quarter-second blocks, by when the batch holding them is on Ethereum and
/// final there.
pub const ARBITRUM_SAFE_DEPTH: u64 = 7_200;
/// Blocks behind the tip after which OP Mainnet and Base data is treated as final: about 30
/// minutes of their 2-second blocks (batches posted to Ethereum and final there).
pub const OP_STACK_SAFE_DEPTH: u64 = 900;
/// How long a fetched tip height is reused for finality decisions.
const TIP_REUSE: Duration = Duration::from_secs(30);

/// How long a transaction that was read waits for the tip, which only says whether it is kept.
const TIP_PATIENCE: Duration = Duration::from_secs(5);

/// The safe confirmation depth of a chain.
pub fn safe_depth(chain: Chain) -> u64 {
    match chain {
        Chain::Tron => TRON_SAFE_DEPTH,
        Chain::Ethereum => ETHEREUM_SAFE_DEPTH,
        Chain::Arbitrum => ARBITRUM_SAFE_DEPTH,
        Chain::Optimism | Chain::Base => OP_STACK_SAFE_DEPTH,
        Chain::Bitcoin => crate::cached::BITCOIN_SAFE_DEPTH,
    }
}

/// A request for the chain's height that every caller waiting for it can drive.
type TipRequest = Shared<BoxFuture<'static, Option<u64>>>;

fn remember(kept: &Mutex<Option<(Instant, u64)>>, tip: u64) {
    if let Ok(mut guard) = kept.lock() {
        *guard = Some((Instant::now(), tip));
    }
}

/// An [`AccountProvider`] that answers from the local [`Store`] when it can and otherwise
/// asks `inner`, saving what it fetched.
///
/// Data deeper than the chain's safe confirmation depth ([`safe_depth`]) below the tip is
/// final and kept forever; everything else expires after [`CachePolicy::volatile_ttl`]:
///
/// - **`tx`**: cached (forever) only once its block is at least the safe depth deep;
///   unconfirmed and recent transactions are fetched again each time.
/// - **`history`**: a page is final (served forever) when another page follows it and its
///   newest movement is at least the safe depth deep (a page ends at its newest movement, so
///   no later block can add to it). The last page and pages near the tip are cached for
///   `volatile_ttl`. A page with no movement is never final.
/// - **`balance_at`**: cached (forever) only once its block is at least the safe depth deep.
/// - **`recent`** and **`account`**: cached for `volatile_ttl` (recent activity and balances
///   change).
/// - **`tip_height`**: never cached; the latest answer is reused to decide finality: for good
///   where it already says yes, for 30 s where it does not. When the tip cannot be fetched nothing is cached as final.
///
/// Keys: the chain (with the answering source for transactions, address facts and first
/// pages), normalised hashes ([`normalize_tx_hash`]) and addresses
/// ([`Address::as_str`]); cursors as given (they carry their source). The cache never makes
/// a request fail: database errors are logged and treated as misses, and errors from
/// `inner` are returned unchanged and never cached.
pub struct CachedAccount<P> {
    inner: Arc<P>,
    store: Store,
    policy: CachePolicy,
    hits: AtomicU64,
    misses: AtomicU64,
    tip: Arc<Mutex<Option<(Instant, u64)>>>,
    /// The request for the tip that runs: several answers that wait for it take one. Each of them drives it, so
    /// a lookup nobody waits for any more (read ahead, never needed) holds up no other, as a lock would.
    asking_tip: Mutex<Option<TipRequest>>,
}

impl<P: AccountProvider + 'static> CachedAccount<P> {
    /// A transaction as kept, else as `ask` gives it (with the hash in its usual form).
    async fn tx_kept_or<F>(
        &self,
        hash: &str,
        ask: impl FnOnce(String) -> F + Send,
    ) -> Result<(AccountTx, String)>
    where
        F: Future<Output = Result<(AccountTx, String)>> + Send,
    {
        let chain = self.inner.chain();
        let hash = normalize_tx_hash(chain, hash)?;
        let own = self.inner.history_source();
        let chain_key = self.source_key();
        let (c, k) = (chain_key.clone(), hash.clone());
        if let Some(tx) = self
            .lookup("tx", move |store| {
                Ok(store.get_acct_tx(&c, &k)?.map(|r| r.value))
            })
            .await
        {
            return Ok((tx, own));
        }
        let (tx, source) = ask(hash.clone()).await?;
        // Kept only under the source that gave it: another provider's answer (a fallback's,
        // while this source did not answer) is served once and asked for again.
        let deep = match &tx.block {
            // The answer is there: it does not wait long for what only decides if it is kept.
            Some(b) if source == own => tokio::time::timeout(TIP_PATIENCE, self.is_deep(b.height))
                .await
                .unwrap_or(false),
            _ => false,
        };
        if deep {
            let t = tx.clone();
            self.save("tx", move |store| store.put_acct_tx(&chain_key, &hash, &t))
                .await;
        }
        Ok((tx, source))
    }

    pub fn new(inner: P, store: Store, policy: CachePolicy) -> Self {
        CachedAccount {
            inner: Arc::new(inner),
            store,
            policy,
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
            tip: Arc::new(Mutex::new(None)),
            asking_tip: Mutex::new(None),
        }
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
        }
    }

    /// The wrapped provider.
    pub fn inner(&self) -> &P {
        &self.inner
    }

    fn chain_key(&self) -> &'static str {
        self.inner.chain().as_str()
    }

    /// The chain and the source answering now: transactions and address facts are kept under
    /// the source that read them, so a source's answers are never served once another reads
    /// the chain (Ethereum has moved between sources, ADR-0023).
    fn source_key(&self) -> String {
        format!("{}@{}", self.chain_key(), self.inner.history_source())
    }

    async fn lookup<T, F>(&self, what: &'static str, read: F) -> Option<T>
    where
        F: FnOnce(&Store) -> std::result::Result<Option<T>, StoreError> + Send + 'static,
        T: Send + 'static,
    {
        let found = self.store.run(read).await.unwrap_or_else(|e| {
            tracing::warn!(what, error = %redact_ids(&e.to_string()), "cache read failed; fetching instead");
            None
        });
        let counter = if found.is_some() {
            &self.hits
        } else {
            &self.misses
        };
        counter.fetch_add(1, Ordering::Relaxed);
        found
    }

    async fn save<F>(&self, what: &'static str, write: F)
    where
        F: FnOnce(&Store) -> std::result::Result<(), StoreError> + Send + 'static,
    {
        if let Err(e) = self.store.run(write).await {
            tracing::warn!(what, error = %redact_ids(&e.to_string()), "cache write failed; result not cached");
        }
    }

    /// The tip height for finality decisions (`None` when it cannot be fetched).
    async fn known_tip(&self) -> Option<u64> {
        if let Some((_, tip)) = (self.remembered_tip()).filter(|(at, _)| at.elapsed() < TIP_REUSE) {
            return Some(tip);
        }
        let asking = {
            let mut running = self.asking_tip.lock().ok()?;
            match running.as_ref().filter(|r| r.peek().is_none()) {
                Some(r) => r.clone(),
                None => running.insert(self.ask_tip()).clone(),
            }
        };
        asking.await
    }

    /// One request for the tip, remembered when it is answered.
    fn ask_tip(&self) -> TipRequest {
        let (inner, kept) = (Arc::clone(&self.inner), Arc::clone(&self.tip));
        async move {
            match inner.tip_height().await {
                Ok(tip) => {
                    remember(&kept, tip);
                    Some(tip)
                }
                Err(e) => {
                    tracing::debug!(error = %e, "tip height unavailable; nothing cached as final");
                    None
                }
            }
        }
        .boxed()
        .shared()
    }

    fn remembered_tip(&self) -> Option<(Instant, u64)> {
        self.tip.lock().ok().and_then(|g| *g)
    }

    fn remember_tip(&self, tip: u64) {
        remember(&self.tip, tip);
    }

    /// Whether data of `height` is deep enough to be final.
    async fn is_deep(&self, height: u64) -> bool {
        let depth = safe_depth(self.inner.chain());
        let deep = |tip: u64| height.saturating_add(depth) <= tip;
        // The chain only grows: what was deep enough under an earlier tip still is.
        if (self.remembered_tip()).is_some_and(|(_, tip)| deep(tip)) {
            return true;
        }
        self.known_tip().await.is_some_and(deep)
    }

    /// Whether a history page can never change (see [`CachedAccount`]).
    async fn page_final(&self, page: &HistoryPage) -> bool {
        if page.next.is_none() {
            return false;
        }
        let newest = page
            .transfers
            .iter()
            .map(|t| t.block_height)
            .chain(page.fees.iter().map(|f| f.block_height))
            .max();
        match newest {
            Some(h) => self.is_deep(h).await,
            None => false,
        }
    }
}

#[async_trait]
impl<P: AccountProvider + 'static> AccountProvider for CachedAccount<P> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn history_source(&self) -> String {
        self.inner.history_source()
    }

    fn chain(&self) -> Chain {
        self.inner.chain()
    }

    async fn tip_height(&self) -> Result<u64> {
        let tip = self.inner.tip_height().await?;
        self.remember_tip(tip);
        Ok(tip)
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        Ok(self.account_sourced(address).await?.0)
    }

    fn account_source(&self) -> String {
        self.inner.account_source()
    }

    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        let (chain, key) = (self.source_key(), address.as_str().to_owned());
        let own = self.inner.account_source();
        let ttl = self.policy.volatile_ttl;
        let (c, k) = (chain.clone(), key.clone());
        if let Some(s) = self
            .lookup("account", move |store| {
                let row = store.get_acct_summary(&c, &k)?;
                Ok(row.filter(|r| r.is_fresh(ttl)).map(|r| r.value))
            })
            .await
        {
            return Ok((s, own));
        }
        let (summary, source) = self.inner.account_sourced(address).await?;
        // Kept only under the source asked first: another provider's answer (a fallback's)
        // is served once and asked for again, so a cached summary always names its source.
        if source == own {
            let s = summary.clone();
            self.save("account", move |store| {
                store.put_acct_summary(&chain, &key, &s)
            })
            .await;
        }
        Ok((summary, source))
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        Ok(self.history_sourced(address, token, cursor).await?.0)
    }

    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        let chain = self.chain_key();
        // Continuation cursors name their source; a first page is kept under the source that
        // starts histories now, so saving or removing a key never serves the other's pages.
        let start = match cursor.map(str::trim) {
            Some(c) => c.to_owned(),
            None => format!("@{}", self.inner.history_source()),
        };
        let key = (
            address.as_str().to_owned(),
            token.map(|t| t.as_str().to_owned()).unwrap_or_default(),
            start,
        );
        let ttl = self.policy.volatile_ttl;
        let k = key.clone();
        if let Some(page) = self
            .lookup("history", move |store| {
                let row = store.get_acct_history(chain, &k.0, &k.1, &k.2)?;
                Ok(row
                    .filter(|(r, is_final)| *is_final || r.is_fresh(ttl))
                    .map(|(r, _)| r.value))
            })
            .await
        {
            return Ok((page, self.inner.history_source()));
        }
        let (page, source) = self.inner.history_sourced(address, token, cursor).await?;
        // Another source's page (one that stood in) is served once and asked for again.
        if source != self.inner.history_source() {
            return Ok((page, source));
        }
        let is_final = self.page_final(&page).await;
        let p = page.clone();
        self.save("history", move |store| {
            store.put_acct_history([chain, &key.0, &key.1, &key.2], &p, is_final)
        })
        .await;
        Ok((page, source))
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        Ok(self.tx_sourced(hash).await?.0)
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        self.tx_kept_or(
            hash,
            |hash| async move { self.inner.tx_sourced(&hash).await },
        )
        .await
    }

    async fn tx_soon(&self, hash: &str) -> Result<(AccountTx, String)> {
        self.tx_kept_or(hash, |hash| async move { self.inner.tx_soon(&hash).await })
            .await
    }

    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        let chain = self.chain_key();
        // Continuation cursors name their source; first pages are kept under it too.
        let key = (
            address.as_str().to_owned(),
            match cursor.map(str::trim) {
                Some(c) if !c.is_empty() => c.to_owned(),
                _ => format!("@{}", self.inner.history_source()),
            },
        );
        let ttl = self.policy.volatile_ttl;
        let k = key.clone();
        if let Some(page) = self
            .lookup("recent", move |store| {
                let row = store.get_acct_recent(chain, &k.0, &k.1)?;
                Ok(row.filter(|r| r.is_fresh(ttl)).map(|r| r.value))
            })
            .await
        {
            return Ok(page);
        }
        let page = self.inner.recent(address, cursor).await?;
        let p = page.clone();
        self.save("recent", move |store| {
            store.put_acct_recent(chain, &key.0, &key.1, &p)
        })
        .await;
        Ok(page)
    }

    /// Current balances change all the time: never cached.
    async fn token_balances(&self, address: &Address) -> Result<TokenBalances> {
        self.inner.token_balances(address).await
    }

    /// One request, and a history grows: never cached (ADR-0118).
    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        self.inner.transfers_past(address, token, n, before).await
    }

    /// The list of the last hours grows: never cached.
    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        self.inner.payments_between(asked).await
    }

    async fn prices_at(&self, time: u64) -> Result<Prices> {
        self.inner.prices_at(time).await
    }

    /// A freeze changes: never cached (ADR-0051).
    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        self.inner.freeze_state(list, holder).await
    }

    /// Never cached: asked once, by the page that compares wallets.
    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        self.inner.signed_by(address).await
    }

    /// Never cached: the newest page changes with any transaction.
    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        self.inner.fee_page(address).await
    }

    /// Never cached: asked once, by the note beside a trace.
    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<ct_core::BridgersOrder>> {
        self.inner.bridgers_orders(hash).await
    }

    /// Never cached, nor what is found with it.
    async fn relay_orders(&self, hash: &str) -> Result<Vec<ct_core::RelayOrder>> {
        self.inner.relay_orders(hash).await
    }

    async fn relay_payouts(&self, asked: &ct_core::RelayAsked) -> Result<Vec<String>> {
        self.inner.relay_payouts(asked).await
    }

    /// Never cached: it can change with any transaction.
    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        self.inner.owner_right(address).await
    }

    /// Never cached: the newest payments change.
    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        self.inner
            .newest_paid(address, out, tokens, rows, inside)
            .await
    }

    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        self.inner.ether_jump(address, at, wanted).await
    }

    /// Never cached, as above.
    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        self.inner.contracts_called(address, rows).await
    }

    /// Never cached: asked only where the same key has a name on another chain.
    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        self.inner.own_signature(address).await
    }

    async fn contract_code(&self, address: &Address) -> Result<Option<String>> {
        self.inner.contract_code(address).await
    }

    /// Kept forever once the block is at least the safe depth deep; never cached otherwise.
    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        let (chain, key) = (self.source_key(), address.as_str().to_owned());
        let (c, k) = (chain.clone(), key.clone());
        if let Some(b) = self
            .lookup("balance", move |store| {
                store.get_acct_balance(&c, &k, block)
            })
            .await
        {
            return Ok(b);
        }
        let balance = self.inner.balance_at(address, block).await?;
        if self.is_deep(block).await {
            self.save("balance", move |store| {
                store.put_acct_balance(&chain, &key, block, balance)
            })
            .await;
        }
        Ok(balance)
    }
}

#[cfg(test)]
mod tests;
