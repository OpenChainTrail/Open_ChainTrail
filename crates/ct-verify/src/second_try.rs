//! One second try at the end of a check, for facts left unverified while a source refused for
//! the moment or gave no answer (ADR-0093, addendum of 2026-12-21).
//!
//! The sources are asked through [`Watched`], which counts such failures and changes nothing
//! else: a fact that ends "not verified" while the count rose is held back, and checked again,
//! by the same rules, once, after [`SECOND_TRY_PAUSE`]. What the second try finds is the fact's
//! outcome, whatever it is; a fact that was found wrong is never asked again.

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use ct_core::Chain;
use ct_providers::{ProviderError, Result};
use tokio::time::Instant;

use crate::account::facts::{
    Activity, BurnsAsked, Delivery, FactSource, HistoryFacts, LifeRow, Span, TxFacts, VerifiedName,
};
use crate::btc::source::{Counts, MerkleProof, PageRow, ProofSource, Spend};

/// The pause before the second try. The HTTP client has already tried each request several
/// times, seconds apart: a host that refused all of them needs longer.
pub const SECOND_TRY_PAUSE: Duration = Duration::from_secs(30);

/// Facts in a row whose second try fails the same way before the rest are left as they are: the
/// host is still down, and asking on would only press it.
pub(crate) const GIVE_UP_AFTER: usize = 5;

/// Waits [`SECOND_TRY_PAUSE`], or until `stop` is set.
async fn pause(stop: &AtomicBool) {
    const STEP: Duration = Duration::from_millis(250);
    let mut left = SECOND_TRY_PAUSE;
    while !left.is_zero() && !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(STEP.min(left)).await;
        left = left.saturating_sub(STEP);
    }
}

/// How many requests a source refused for the moment or did not answer, so far.
#[derive(Default)]
pub(crate) struct Failures {
    count: AtomicUsize,
    /// Second tries begun: each lets a source that went quiet be asked again at once.
    tries: AtomicUsize,
}

impl Failures {
    pub(crate) fn count(&self) -> usize {
        self.count.load(Ordering::Relaxed)
    }

    /// Counts one: also where an answer kept from such a failure is used again.
    pub(crate) fn add(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn see<T>(&self, answer: Result<T>) -> Result<T> {
        if answer.as_ref().is_err_and(|e| e.is_transient()) {
            self.add();
        }
        answer
    }

    /// The pause before a second try, then every source may be asked again.
    pub(crate) async fn pause(&self, stop: &AtomicBool) {
        pause(stop).await;
        self.tries.fetch_add(1, Ordering::Relaxed);
    }
}

/// Requests in a row a source fails, each with its own retries, before it counts as quiet: it is
/// left alone for a while, and what only it can say is left for the second try.
const QUIET_AFTER: usize = 3;
/// How long a quiet source is left alone before one request asks whether it is back; twice as long
/// after each that finds it is not, up to [`QUIET_MOST`].
const QUIET_FOR: Duration = Duration::from_secs(30);
const QUIET_MOST: Duration = Duration::from_secs(5 * 60);
/// The longest a check waits for one answer about Bitcoin, the client's retries included: a host
/// that takes requests and says nothing would hold each for more than two minutes.
const LONGEST_ANSWER: Duration = Duration::from_secs(60);

/// Whether a source has gone quiet, so that a check goes on with the others and ends (one host
/// that stopped answering held a check at one fact for more than seven minutes, 2026-12-27).
#[derive(Default)]
struct Quiet {
    /// Failures since the last answer.
    failed: usize,
    /// Not asked before this.
    until: Option<Instant>,
    /// How long it was last left alone.
    lasted: Duration,
    /// The second tries begun when it was last asked.
    tries: usize,
}

impl Quiet {
    /// Whether a request may be sent now. Of the first ones after a quiet spell, one.
    fn may_ask(&mut self, tries: usize) -> bool {
        if self.tries != tries {
            self.tries = tries;
            self.until = self.until.map(|_| Instant::now());
        }
        match self.until {
            Some(until) if until > Instant::now() => false,
            Some(_) => {
                self.until = Some(Instant::now() + LONGEST_ANSWER);
                true
            }
            None => true,
        }
    }

    fn answered(&mut self, failed: bool) {
        if !failed {
            *self = Quiet {
                tries: self.tries,
                ..Quiet::default()
            };
            return;
        }
        self.failed += 1;
        if self.failed >= QUIET_AFTER {
            self.lasted = (self.lasted * 2).clamp(QUIET_FOR, QUIET_MOST);
            self.until = Some(Instant::now() + self.lasted);
        }
    }
}

/// A source asked as it is, its passing failures counted and, where it goes quiet, left alone.
/// Every method of the trait is passed on: one left out would answer "unsupported" in the
/// source's place.
pub(crate) struct Watched<'a, S: ?Sized> {
    source: &'a S,
    failures: &'a Failures,
    counts: bool,
    quiet: Option<Mutex<Quiet>>,
    longest: Option<Duration>,
}

impl<S: ?Sized> Watched<'_, S> {
    async fn ask<T>(&self, name: &str, request: impl Future<Output = Result<T>>) -> Result<T> {
        let answer = self.within(name, request).await;
        if self.counts {
            return self.failures.see(answer);
        }
        answer
    }

    async fn within<T>(&self, name: &str, request: impl Future<Output = Result<T>>) -> Result<T> {
        let silent = |detail: &str| ProviderError::Unavailable {
            source_name: name.to_string(),
            detail: detail.to_string(),
        };
        let Some(quiet) = &self.quiet else {
            return request.await;
        };
        let state = || quiet.lock().unwrap_or_else(PoisonError::into_inner);
        if !state().may_ask(self.failures.tries.load(Ordering::Relaxed)) {
            return Err(silent(
                "it stopped answering during this check. Try again in a few minutes",
            ));
        }
        let answer = match self.longest {
            Some(longest) => tokio::time::timeout(longest, request)
                .await
                .unwrap_or_else(|_| Err(silent("no answer in time. Try again in a minute"))),
            None => request.await,
        };
        state().answered(answer.as_ref().is_err_and(ProviderError::is_transient));
        answer
    }
}

/// `sources`, each watched, and left alone while it is quiet.
pub(crate) fn watch<'a, S: ?Sized>(
    sources: &[&'a S],
    failures: &'a Failures,
) -> Vec<Watched<'a, S>> {
    let watched = |&source| Watched {
        source,
        failures,
        counts: true,
        quiet: Some(Mutex::default()),
        longest: None,
    };
    sources.iter().map(watched).collect()
}

/// `sources`, each answering within [`LONGEST_ANSWER`] or failing, and left alone while it is
/// quiet; nothing is counted.
pub(crate) fn hold<'a, S: ?Sized>(
    sources: &[&'a S],
    failures: &'a Failures,
) -> Vec<Watched<'a, S>> {
    let mut held = watch(sources, failures);
    for w in &mut held {
        w.counts = false;
        w.longest = Some(LONGEST_ANSWER);
    }
    held
}

/// Sources that [`hold`] holds already, their failures counted.
pub(crate) fn count<'a, S: ?Sized>(
    sources: &[&'a S],
    failures: &'a Failures,
) -> Vec<Watched<'a, S>> {
    let mut counted = watch(sources, failures);
    for w in &mut counted {
        w.quiet = None;
    }
    counted
}

#[async_trait]
impl ProofSource for Watched<'_, dyn ProofSource + '_> {
    fn name(&self) -> &str {
        self.source.name()
    }
    async fn tip_height(&self) -> Result<u64> {
        self.ask(self.source.name(), self.source.tip_height()).await
    }
    async fn raw_tx(&self, txid: &str) -> Result<Vec<u8>> {
        self.ask(self.source.name(), self.source.raw_tx(txid)).await
    }
    async fn merkle_proof(&self, txid: &str) -> Result<MerkleProof> {
        self.ask(self.source.name(), self.source.merkle_proof(txid))
            .await
    }
    async fn block_hash_at(&self, height: u64) -> Result<String> {
        self.ask(self.source.name(), self.source.block_hash_at(height))
            .await
    }
    async fn block_header(&self, hash: &str) -> Result<Vec<u8>> {
        self.ask(self.source.name(), self.source.block_header(hash))
            .await
    }
    async fn tx_block(&self, txid: &str) -> Result<Option<(u64, String)>> {
        self.ask(self.source.name(), self.source.tx_block(txid))
            .await
    }
    async fn outspends(&self, txid: &str) -> Result<Vec<Spend>> {
        self.ask(self.source.name(), self.source.outspends(txid))
            .await
    }
    async fn address_counts(&self, address: &str) -> Result<Counts> {
        self.ask(self.source.name(), self.source.address_counts(address))
            .await
    }
    async fn address_page(&self, address: &str, after: Option<&str>) -> Result<Vec<PageRow>> {
        self.ask(self.source.name(), self.source.address_page(address, after))
            .await
    }
}

#[async_trait]
impl FactSource for Watched<'_, dyn FactSource + '_> {
    fn name(&self) -> &str {
        self.source.name()
    }
    fn chain(&self) -> Chain {
        self.source.chain()
    }
    async fn tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>> {
        self.ask(self.source.name(), self.source.tx(hash, block))
            .await
    }
    async fn token_tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>> {
        self.ask(self.source.name(), self.source.token_tx(hash, block))
            .await
    }
    async fn is_contract(&self, address: &str) -> Result<bool> {
        self.ask(self.source.name(), self.source.is_contract(address))
            .await
    }
    async fn history(
        &self,
        address: &str,
        token: Option<&str>,
        span: Span,
    ) -> Result<HistoryFacts> {
        self.ask(
            self.source.name(),
            self.source.history(address, token, span),
        )
        .await
    }
    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        self.ask(self.source.name(), self.source.balance_at(address, block))
            .await
    }
    async fn token_balance_at(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        self.ask(
            self.source.name(),
            self.source.token_balance_at(address, token, block),
        )
        .await
    }
    async fn token_balance_now(&self, address: &str, token: &str) -> Result<u128> {
        let request = self.source.token_balance_now(address, token);
        self.ask(self.source.name(), request).await
    }
    async fn token_life(
        &self,
        address: &str,
        token: &str,
        most: usize,
    ) -> Result<Option<Vec<LifeRow>>> {
        let request = self.source.token_life(address, token, most);
        self.ask(self.source.name(), request).await
    }
    async fn counted_transactions(
        &self,
        address: &str,
        to_block: u64,
        n: usize,
    ) -> Result<Vec<String>> {
        let request = self.source.counted_transactions(address, to_block, n);
        self.ask(self.source.name(), request).await
    }
    async fn nonce_at(&self, address: &str, block: u64) -> Result<u64> {
        self.ask(self.source.name(), self.source.nonce_at(address, block))
            .await
    }
    async fn code_hash(&self, address: &str) -> Result<Option<String>> {
        self.ask(self.source.name(), self.source.code_hash(address))
            .await
    }
    async fn verified_name(&self, address: &str) -> Result<Option<VerifiedName>> {
        self.ask(self.source.name(), self.source.verified_name(address))
            .await
    }
    async fn receipt_logs(&self, hash: &str) -> Result<Vec<serde_json::Value>> {
        self.ask(self.source.name(), self.source.receipt_logs(hash))
            .await
    }
    async fn call_data(&self, hash: &str) -> Result<String> {
        self.ask(self.source.name(), self.source.call_data(hash))
            .await
    }
    async fn bridge_delivery(&self, hash: &str, index: u32) -> Result<Option<Delivery>> {
        self.ask(self.source.name(), self.source.bridge_delivery(hash, index))
            .await
    }
    async fn cctp_burns_like(&self, asked: BurnsAsked<'_>) -> Result<usize> {
        self.ask(self.source.name(), self.source.cctp_burns_like(asked))
            .await
    }
    async fn block_times(
        &self,
        blocks: &std::collections::BTreeSet<u64>,
    ) -> Result<std::collections::BTreeMap<u64, u64>> {
        self.ask(self.source.name(), self.source.block_times(blocks))
            .await
    }
    async fn transfers_at_least(
        &self,
        address: &str,
        token: &str,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        self.ask(
            self.source.name(),
            self.source.transfers_at_least(address, token, n, to_block),
        )
        .await
    }
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        self.ask(self.source.name(), self.source.signer(hash)).await
    }
    async fn fee_loan(&self, hash: &str) -> Result<Option<(String, String)>> {
        self.ask(self.source.name(), self.source.fee_loan(hash))
            .await
    }
    async fn activity_at_least(
        &self,
        address: &str,
        kind: Activity,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        self.ask(
            self.source.name(),
            self.source.activity_at_least(address, kind, n, to_block),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A source that takes every request and answers none while `down`, and counts them.
    #[derive(Default)]
    struct Silent {
        down: AtomicBool,
        asked: AtomicUsize,
    }

    impl Silent {
        async fn tip(&self) -> Result<u64> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            if self.down.load(Ordering::Relaxed) {
                std::future::pending::<()>().await;
            }
            Ok(7)
        }
    }

    fn held(failures: &Failures) -> Watched<'_, Silent> {
        let source: &'static Silent = Box::leak(Box::default());
        hold(&[source], failures).remove(0)
    }

    #[tokio::test(start_paused = true)]
    async fn a_source_that_goes_quiet_does_not_hold_a_check() {
        let failures = Failures::default();
        let w = held(&failures);
        let ask = async || w.ask("s", w.source.tip()).await;
        assert!(ask().await.is_ok());
        w.source.down.store(true, Ordering::Relaxed);
        // Two hundred facts only it can confirm: a few minutes, not two hundred waits.
        let began = Instant::now();
        for _ in 0..200 {
            assert!(ask().await.unwrap_err().is_transient());
        }
        assert!(began.elapsed() <= LONGEST_ANSWER * 3);
        assert_eq!(w.source.asked.load(Ordering::Relaxed), 1 + QUIET_AFTER);
        // Back after a while: the first request asked again finds it, and all go through.
        w.source.down.store(false, Ordering::Relaxed);
        tokio::time::sleep(QUIET_FOR).await;
        for _ in 0..5 {
            assert_eq!(ask().await.unwrap(), 7);
        }
        // One failure between answers makes nobody quiet.
        w.source.down.store(true, Ordering::Relaxed);
        assert!(ask().await.is_err());
        w.source.down.store(false, Ordering::Relaxed);
        assert!(ask().await.is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_second_try_asks_a_quiet_source_at_once_and_only_once() {
        let failures = Failures::default();
        let w = held(&failures);
        let ask = async || w.ask("s", w.source.tip()).await;
        w.source.down.store(true, Ordering::Relaxed);
        let spells = 6;
        for _ in 0..spells {
            for _ in 0..QUIET_AFTER {
                let _ = ask().await;
            }
            tokio::time::sleep(QUIET_MOST).await;
        }
        let _ = ask().await;
        let asked = w.source.asked.load(Ordering::Relaxed);
        assert!(ask().await.is_err());
        assert_eq!(w.source.asked.load(Ordering::Relaxed), asked);
        failures.pause(&AtomicBool::new(false)).await;
        for _ in 0..4 {
            assert!(ask().await.is_err());
        }
        assert_eq!(w.source.asked.load(Ordering::Relaxed), asked + 1);
        w.source.down.store(false, Ordering::Relaxed);
        failures.pause(&AtomicBool::new(false)).await;
        assert!(ask().await.is_ok());
    }
}
