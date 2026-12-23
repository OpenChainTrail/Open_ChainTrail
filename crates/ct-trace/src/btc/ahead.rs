//! What a Bitcoin trace will ask its data source for next, told to it while it answers
//! ([`ct_providers::ahead`]). Only a hint: the trace asks for everything it uses itself, in
//! its own order, whether or not it was read ahead, so no result depends on this file.

use ct_core::{Address, AddressSummary, UtxoTx};
use ct_heuristics::btc::deposit::DEPOSIT_MIN_TXS;
use ct_heuristics::btc::service_from_summary;
use ct_providers::ahead::{Expected, Then};

use super::{Coin, Source, Tracer, sanctioned_individual};

/// Coins or sources looked at ahead of the one being followed. More than the questions under
/// way at once, since some of them need none.
const COINS_AHEAD: usize = 16;

/// What the trace reads next at an address, by its activity: where the deposit rule applies.
fn then_page(s: &AddressSummary) -> Then {
    match then_spender(s) {
        Then::Spender if s.tx_count >= DEPOSIT_MIN_TXS => Then::NewestPage,
        then => then,
    }
}

/// The same where it does not.
fn then_spender(s: &AddressSummary) -> Then {
    match service_from_summary(s) {
        Some(_) => Then::Nothing,
        None => Then::Spender,
    }
}

impl Tracer<'_> {
    /// The coin being followed and the largest waiting: what each will need.
    pub(super) fn expect_coins<'c>(
        &mut self,
        now: &'c Coin,
        waiting: impl Iterator<Item = &'c Coin>,
        min_amount: u64,
    ) {
        let mut next: Vec<&Coin> = waiting.filter(|c| c.amount >= min_amount).collect();
        next.sort_by(|a, b| {
            b.amount
                .cmp(&a.amount)
                .then_with(|| (&a.txid, a.vout).cmp(&(&b.txid, b.vout)))
        });
        // No further ahead than the budget still reaches.
        let left = self.config.max_txs.saturating_sub(self.budget_used()) as usize;
        let expected: Vec<Expected> = std::iter::once(now)
            .chain(next)
            .take(COINS_AHEAD)
            .enumerate()
            .filter(|(k, c)| *k < left || c.on_chain)
            .filter_map(|(_, c)| self.expected_of(c))
            .collect();
        self.upcoming = expected.clone();
        self.provider.ahead(expected);
    }

    /// What one coin will need; `None` when it needs nothing.
    fn expected_of(&self, coin: &Coin) -> Option<Expected> {
        let check = match &coin.address {
            Some(a) if !self.exempt(coin) => self.address_to_check(a)?,
            _ => None,
        };
        let deposits = self.config.as_of_height.is_none();
        Some(Expected::Coin {
            txid: coin.txid.clone(),
            vout: coin.vout,
            check,
            // As of an earlier block a spend may not have happened yet.
            follow: coin.depth < self.config.max_hops && self.config.as_of_height.is_none(),
            then: if deposits { then_page } else { then_spender },
        })
    }

    /// The address whose activity will be read: `None` when the coin ends there by what is
    /// known, `Some(None)` when nothing is read about it.
    fn address_to_check(&self, address: &Address) -> Option<Option<Address>> {
        if let Some(l) = self.labels.glance(address) {
            if self.stops_at(&l) {
                return None;
            }
            if !l.category.is_endpoint() || sanctioned_individual(&l) {
                return Some(None);
            }
        }
        if !self.config.check_addresses || self.failed_checks.contains_key(address) {
            return Some(None);
        }
        match self.summaries.get(address) {
            Some(Some(s)) if service_from_summary(s).is_some() => None,
            Some(_) => Some(None),
            None if self.stats.addresses_checked >= self.check_budget() => Some(None),
            None => Some(Some(address.clone())),
        }
    }

    /// Backward: the source being followed and the largest waiting.
    pub(super) fn expect_sources<'s>(
        &mut self,
        now: &'s Source,
        waiting: impl Iterator<Item = &'s Source>,
        min_amount: u64,
    ) {
        let mut next: Vec<(u64, &Source)> = waiting
            .map(|s| (s.amount(), s))
            .filter(|(a, s)| *a >= min_amount && s.depth < self.config.max_hops)
            .collect();
        next.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| x.txid.cmp(&y.txid)));
        let left = self.config.max_txs.saturating_sub(self.budget_used()) as usize;
        let expected: Vec<Expected> = std::iter::once(now)
            .chain(next.into_iter().map(|(_, s)| s))
            .take(COINS_AHEAD)
            .enumerate()
            .filter(|(k, s)| *k < left || s.on_chain)
            .map(|(_, s)| Expected::Tx(s.txid.clone()))
            .collect();
        self.upcoming = expected.clone();
        self.provider.ahead(expected);
    }

    /// Backward: the addresses of a transaction's larger inputs, each checked in turn.
    pub(super) fn expect_inputs(&self, tx: &UtxoTx, shares: &[u64], min_amount: u64) {
        let inputs = tx
            .inputs
            .iter()
            .zip(shares)
            .filter(|(_, share)| **share >= min_amount)
            .filter_map(|(i, _)| i.address.as_ref())
            .filter(|a| !self.start_addresses.contains(*a))
            .filter_map(|a| self.address_to_check(a).flatten())
            .map(Expected::Address);
        self.expect_first(inputs.collect());
    }

    /// The transactions a rule samples, each read in turn, before what waits.
    pub(super) fn expect_samples(&self, txids: &[String]) {
        self.expect_first(txids.iter().cloned().map(Expected::Tx).collect());
    }

    fn expect_first(&self, mut first: Vec<Expected>) {
        first.extend(self.upcoming.iter().cloned());
        self.provider.ahead(first);
    }
}
