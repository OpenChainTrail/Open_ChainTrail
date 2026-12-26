//! One second try at the end of a check, for facts left unverified while a source refused for
//! the moment or gave no answer (ADR-0093, addendum of 2026-12-21).
//!
//! The sources are asked through [`Watched`], which counts such failures and changes nothing
//! else: a fact that ends "not verified" while the count rose is held back, and checked again,
//! by the same rules, once, after [`SECOND_TRY_PAUSE`]. What the second try finds is the fact's
//! outcome, whatever it is; a fact that was found wrong is never asked again.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use ct_core::Chain;
use ct_providers::Result;

use crate::account::facts::{
    Activity, BurnsAsked, Delivery, FactSource, HistoryFacts, Span, TxFacts, VerifiedName,
};
use crate::btc::source::{Counts, MerkleProof, ProofSource, Spend};

/// The pause before the second try. The HTTP client has already tried each request several
/// times, seconds apart: a host that refused all of them needs longer.
pub const SECOND_TRY_PAUSE: Duration = Duration::from_secs(30);

/// Facts in a row whose second try fails the same way before the rest are left as they are: the
/// host is still down, and asking on would only press it.
pub(crate) const GIVE_UP_AFTER: usize = 5;

/// Waits [`SECOND_TRY_PAUSE`], or until `stop` is set.
pub(crate) async fn pause(stop: &AtomicBool) {
    const STEP: Duration = Duration::from_millis(250);
    let mut left = SECOND_TRY_PAUSE;
    while !left.is_zero() && !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(STEP.min(left)).await;
        left = left.saturating_sub(STEP);
    }
}

/// How many requests a source refused for the moment or did not answer, so far.
#[derive(Default)]
pub(crate) struct Failures(AtomicUsize);

impl Failures {
    pub(crate) fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Counts one: also where an answer kept from such a failure is used again.
    pub(crate) fn add(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn see<T>(&self, answer: Result<T>) -> Result<T> {
        if answer.as_ref().is_err_and(|e| e.is_transient()) {
            self.add();
        }
        answer
    }
}

/// A source asked as it is, its passing failures counted. Every method of the trait is passed
/// on: one left out would answer "unsupported" in the source's place.
pub(crate) struct Watched<'a, S: ?Sized> {
    source: &'a S,
    failures: &'a Failures,
}

/// `sources`, each watched.
pub(crate) fn watch<'a, S: ?Sized>(
    sources: &[&'a S],
    failures: &'a Failures,
) -> Vec<Watched<'a, S>> {
    sources
        .iter()
        .map(|&source| Watched { source, failures })
        .collect()
}

#[async_trait]
impl ProofSource for Watched<'_, dyn ProofSource + '_> {
    fn name(&self) -> &str {
        self.source.name()
    }
    async fn tip_height(&self) -> Result<u64> {
        self.failures.see(self.source.tip_height().await)
    }
    async fn raw_tx(&self, txid: &str) -> Result<Vec<u8>> {
        self.failures.see(self.source.raw_tx(txid).await)
    }
    async fn merkle_proof(&self, txid: &str) -> Result<MerkleProof> {
        self.failures.see(self.source.merkle_proof(txid).await)
    }
    async fn block_hash_at(&self, height: u64) -> Result<String> {
        self.failures.see(self.source.block_hash_at(height).await)
    }
    async fn block_header(&self, hash: &str) -> Result<Vec<u8>> {
        self.failures.see(self.source.block_header(hash).await)
    }
    async fn tx_block(&self, txid: &str) -> Result<Option<(u64, String)>> {
        self.failures.see(self.source.tx_block(txid).await)
    }
    async fn outspends(&self, txid: &str) -> Result<Vec<Spend>> {
        self.failures.see(self.source.outspends(txid).await)
    }
    async fn address_counts(&self, address: &str) -> Result<Counts> {
        self.failures.see(self.source.address_counts(address).await)
    }
    async fn address_page(&self, address: &str, after: Option<&str>) -> Result<Vec<(String, u64)>> {
        self.failures
            .see(self.source.address_page(address, after).await)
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
        self.failures.see(self.source.tx(hash, block).await)
    }
    async fn is_contract(&self, address: &str) -> Result<bool> {
        self.failures.see(self.source.is_contract(address).await)
    }
    async fn history(
        &self,
        address: &str,
        token: Option<&str>,
        span: Span,
    ) -> Result<HistoryFacts> {
        self.failures
            .see(self.source.history(address, token, span).await)
    }
    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        self.failures
            .see(self.source.balance_at(address, block).await)
    }
    async fn token_balance_at(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        self.failures
            .see(self.source.token_balance_at(address, token, block).await)
    }
    async fn nonce_at(&self, address: &str, block: u64) -> Result<u64> {
        self.failures
            .see(self.source.nonce_at(address, block).await)
    }
    async fn code_hash(&self, address: &str) -> Result<Option<String>> {
        self.failures.see(self.source.code_hash(address).await)
    }
    async fn verified_name(&self, address: &str) -> Result<Option<VerifiedName>> {
        self.failures.see(self.source.verified_name(address).await)
    }
    async fn receipt_logs(&self, hash: &str) -> Result<Vec<serde_json::Value>> {
        self.failures.see(self.source.receipt_logs(hash).await)
    }
    async fn bridge_delivery(&self, hash: &str, index: u32) -> Result<Option<Delivery>> {
        self.failures
            .see(self.source.bridge_delivery(hash, index).await)
    }
    async fn cctp_burns_like(&self, asked: BurnsAsked<'_>) -> Result<usize> {
        self.failures.see(self.source.cctp_burns_like(asked).await)
    }
    async fn block_times(
        &self,
        blocks: &std::collections::BTreeSet<u64>,
    ) -> Result<std::collections::BTreeMap<u64, u64>> {
        self.failures.see(self.source.block_times(blocks).await)
    }
    async fn transfers_at_least(
        &self,
        address: &str,
        token: &str,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        self.failures.see(
            self.source
                .transfers_at_least(address, token, n, to_block)
                .await,
        )
    }
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        self.failures.see(self.source.signer(hash).await)
    }
    async fn fee_loan(&self, hash: &str) -> Result<Option<(String, String)>> {
        self.failures.see(self.source.fee_loan(hash).await)
    }
    async fn activity_at_least(
        &self,
        address: &str,
        kind: Activity,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        self.failures.see(
            self.source
                .activity_at_least(address, kind, n, to_block)
                .await,
        )
    }
}
