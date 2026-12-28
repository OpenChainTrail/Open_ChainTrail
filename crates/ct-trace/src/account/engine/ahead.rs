//! What an account trace will ask its data source for next, told to it while it answers
//! ([`ct_providers::account_ahead`]). Only a hint: the trace asks for everything it uses itself,
//! in its own order, whether or not it was read ahead, so no result depends on this file.

use ct_core::AccountSummary;
use ct_providers::account_ahead::AccountExpected;

use super::*;

/// Waiting addresses looked at ahead of the one being read.
const KEYS_AHEAD: usize = 8;
/// Payments of one address looked at ahead of the one being sent on.
const PAYMENTS_AHEAD: usize = 12;

/// Whether a trace reads the history of an address that is this: not a contract's nor a
/// busy wallet's, and not one longer than it reads.
fn is_read(s: &AccountSummary, most: u32) -> bool {
    let most = u64::from(most);
    !s.is_contract
        && service_from_account(s).is_none()
        && s.tx_count <= most
        && s.token_transfer_count <= most
}

impl AccountTracer<'_> {
    /// The waiting keys with the largest traced value: what each will need.
    pub(super) fn expect_keys(&self) {
        self.provider.ahead(self.expected_keys());
    }

    fn expected_keys(&self) -> Vec<AccountExpected> {
        let mut left = self
            .config
            .max_addresses
            .saturating_sub(self.stats.histories);
        let max_hops = self.config.max_hops;
        let mut out = Vec::new();
        for key in self.keys.largest_pending(KEYS_AHEAD) {
            let state = &self.keys[&key];
            if state.terminal.is_some() || state.history.is_some() || is_mint(&key.0) {
                continue;
            }
            let address = key.0.clone();
            if self
                .labels
                .glance(&address)
                .is_some_and(|l| self.stops_at(&l))
            {
                continue;
            }
            let forward = self.config.direction == Direction::Forward;
            let parked = forward && state.colours.iter().all(|c| c.hop >= max_hops);
            let read = left > 0 && !parked;
            let checked = self.summaries.contains_key(&address);
            let checks = self.config.check_addresses
                && (checked || self.stats.addresses_checked < self.check_budget());
            let token = key.1.clone();
            match (checks, read) {
                (true, true) => out.push(AccountExpected::Follow {
                    address,
                    token,
                    then: is_read,
                    most: self.config.max_history,
                }),
                (true, false) => out.push(AccountExpected::Address(address)),
                (false, true) => out.push(AccountExpected::History(address, token)),
                (false, false) => {}
            }
            left = left.saturating_sub(1);
        }
        out
    }

    /// The payments of one address still to be sent on (recipient, transaction), before the
    /// waiting keys: whom each paid, and, at a contract, the transaction (a swap's other side).
    pub(super) fn expect_payments(&self, payments: &[(Address, String)]) {
        let mut out = Vec::new();
        for (to, tx) in payments {
            if out.len() >= PAYMENTS_AHEAD {
                break;
            }
            let ends = self.labels.glance(to).is_some_and(|l| {
                self.stops_at(&l)
                    && !matches!(l.category, EntityCategory::Dex | EntityCategory::Defi)
            });
            if ends || is_mint(to) || !self.config.check_addresses {
                continue;
            }
            match self.summaries.get(to) {
                Some(Ok(s)) if s.is_contract && !contract_wallet(s) => {
                    if !self.txs.contains_key(tx) {
                        out.push(AccountExpected::Tx(tx.clone()));
                    }
                }
                Some(_) => {}
                None => out.push(AccountExpected::Address(to.clone())),
            }
        }
        out.extend(self.expected_keys());
        self.provider.ahead(out);
    }
}
