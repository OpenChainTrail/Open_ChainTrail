//! In-memory account-chain data and builders, for tests of the account engine and anything
//! built on it. Never used with real data.
//!
//! A graph is built by listing transactions: every address's history (oldest first, with
//! the fees it paid) and activity counts are derived from them.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;

use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, Asset, BlockRef, Chain, CodeFamily, FeePayment,
    HistoryPage, Label, LabelLookup, Transfer, TransferKind,
};
use ct_providers::{
    AccountProvider, Moment, Paid, Payment, Payments, PaymentsAsked, Prices, ProviderError,
    TransfersPast,
};

use crate::testing::twin_key;

/// Deterministic Ethereum address number `n`.
pub fn eth(n: u16) -> Address {
    Address::parse(Chain::Ethereum, &format!("0x{n:040x}")).expect("valid test address")
}

/// Deterministic Ethereum transaction hash number `n`.
pub fn hash(n: u32) -> String {
    format!("0x{n:064x}")
}

/// A test token (6 decimals, like USDT) at contract address `n`.
pub fn token(n: u16) -> Asset {
    Asset::token(Chain::Ethereum, eth(n), "TOK", 6)
}

/// ETH.
pub fn ether() -> Asset {
    Asset::native(Chain::Ethereum)
}

/// One transfer for [`atx`]: (from, to, asset, amount).
pub type Move = (Address, Address, Asset, u128);

/// A successful transaction in block `block` at position `tx_index`, sent by `from` (who pays
/// `fee` wei), with `moves` in order. A native move from `from` is the transaction's own
/// value; other native moves are internal transfers.
pub fn atx(
    n: u32,
    block: u64,
    tx_index: u32,
    from: &Address,
    fee: u128,
    moves: &[Move],
) -> AccountTx {
    let time = 1_700_000_000 + block * 12;
    let transfers = moves
        .iter()
        .enumerate()
        .map(|(i, (f, t, asset, amount))| Transfer {
            tx_hash: hash(n),
            index: i as u32,
            block_height: block,
            tx_index,
            time,
            from: f.clone(),
            to: t.clone(),
            asset: asset.clone(),
            amount: ct_core::Amount::new(*amount, asset.decimals),
            kind: match (&asset.contract, f == from && i == 0) {
                (Some(_), _) => TransferKind::Token,
                (None, true) => TransferKind::Native,
                (None, false) => TransferKind::Internal,
            },
        })
        .collect();
    AccountTx {
        chain: Chain::Ethereum,
        hash: hash(n),
        block: Some(BlockRef {
            height: block,
            hash: format!("{block:064x}"),
            time,
        }),
        tx_index,
        from: from.clone(),
        to: moves.first().map(|m| m.1.clone()),
        success: true,
        fee,
        method: None,
        transfers,
        bridge_deposits: None,
        internal_unlisted: false,
    }
}

/// Serves account-chain data from memory.
#[derive(Default)]
pub struct MemoryAccount {
    txs: Vec<AccountTx>,
    contracts: HashSet<Address>,
    names: HashMap<Address, String>,
    /// The hash of a contract's code, where a test gives one.
    codes: HashMap<Address, String>,
    /// Extra activity counts for addresses (busy wallets).
    activity: HashMap<Address, (u64, u64)>,
    failing: HashSet<Address>,
    /// Balances that cannot be read: (address, block).
    failing_balances: HashSet<(Address, u64)>,
    /// Transactions that cannot be read, by their hash.
    failing_txs: HashSet<String>,
    /// Histories report `tx_index` 0, as token transfer lists do (transaction lookups keep it).
    pub histories_without_tx_index: bool,
    /// Histories number token transfers by their place among the address's own transfers in
    /// the transaction (as TronGrid's TRC-20 lists do); transaction lookups keep log indexes.
    pub histories_with_ordinals: bool,
    /// The chain the source says it serves (default Ethereum; addresses stay as built).
    pub chain: Option<Chain>,
    /// History page size.
    pub page: usize,
    /// Native histories leave out internal transfers and report them, summed, as unlisted
    /// ether on their last page (a rollup source without internal transfers, ADR-0026).
    pub unlisted_internal: bool,
    /// Transfers an address's history leaves out (address, transaction hash): a source that
    /// misses one; transaction lookups still show them.
    pub missing: HashSet<(Address, String)>,
    /// Native movements whose other side is not an address (ADR-0039), by address: on the
    /// first page of its native history.
    pub unaddressed: HashMap<Address, Vec<ct_core::UnaddressedNative>>,
    /// Answers [`AccountProvider::transfers_past`].
    pub lists_from_an_offset: bool,
    /// The transactions an address sent, by the key that signed them (Tron).
    pub signed: HashMap<Address, Vec<ct_core::SignedTx>>,
    /// Who holds the owner's right over an address (Tron).
    pub owners: HashMap<Address, ct_core::OwnerRight>,
    /// Who lent an address energy, and whom it paid (Tron, ADR-0150).
    pub fee_pages: HashMap<Address, ct_core::FeePage>,
    /// The swaps transactions paid into Bridgers' contract, by transaction (Tron, ADR-0177).
    pub orders: HashMap<String, Vec<ct_core::BridgersOrder>>,
    /// What the payments into Relay in a transaction state, by its hash (ADR-0180), and the hashes of the
    /// transactions that answer a payment, by its number.
    pub relays: HashMap<String, Vec<ct_core::RelayOrder>>,
    pub relayed: HashMap<String, Vec<String>>,
    /// What the chain's coin was worth, at any time ([`AccountProvider::prices_at`]).
    pub prices: Option<Prices>,
    pub calls: Mutex<HashMap<&'static str, u32>>,
}

impl MemoryAccount {
    pub fn new(txs: impl IntoIterator<Item = AccountTx>) -> Self {
        let mut txs: Vec<AccountTx> = txs.into_iter().collect();
        txs.sort_by_key(|t| (t.block.as_ref().map_or(u64::MAX, |b| b.height), t.tx_index));
        MemoryAccount {
            txs,
            page: 100,
            ..Default::default()
        }
    }

    /// Marks an address as a contract, optionally with a verified name.
    pub fn with_contract(mut self, address: &Address, name: Option<&str>) -> Self {
        self.contracts.insert(address.clone());
        if let Some(n) = name {
            self.names.insert(address.clone(), n.to_string());
        }
        self
    }

    /// Marks an address as a contract whose code has this hash.
    pub fn with_code(mut self, address: &Address, code_hash: &str) -> Self {
        self.contracts.insert(address.clone());
        self.codes.insert(address.clone(), code_hash.to_string());
        self
    }

    /// Gives an address extra activity (transactions, token transfers): a busy wallet.
    pub fn with_activity(mut self, address: &Address, txs: u64, tokens: u64) -> Self {
        self.activity.insert(address.clone(), (txs, tokens));
        self
    }

    /// Lookups of this address fail (data source error).
    pub fn with_failing(mut self, address: &Address) -> Self {
        self.failing.insert(address.clone());
        self
    }

    /// The balance of `address` after `block` cannot be read (data source error).
    pub fn with_failing_balance(mut self, address: &Address, block: u64) -> Self {
        self.failing_balances.insert((address.clone(), block));
        self
    }

    /// The transaction `hash` cannot be read by itself (histories still list its transfers).
    pub fn with_failing_tx(mut self, hash: &str) -> Self {
        self.failing_txs.insert(hash.to_string());
        self
    }

    /// Claims to serve `chain` (to test chain-specific engine rules on the same data).
    pub fn with_chain(mut self, chain: Chain) -> Self {
        self.chain = Some(chain);
        self
    }

    /// Histories leave out where each transaction sits in its block (`tx_index` 0).
    pub fn without_history_tx_index(mut self) -> Self {
        self.histories_without_tx_index = true;
        self
    }

    /// Histories number token transfers per address and transaction (0, 1, …), not by log
    /// index, like TronGrid's TRC-20 lists.
    pub fn with_history_ordinals(mut self) -> Self {
        self.histories_with_ordinals = true;
        self
    }

    /// Native histories leave out internal transfers, reporting them as unlisted ether.
    pub fn without_internal(mut self) -> Self {
        self.unlisted_internal = true;
        self
    }

    /// The native history of `address` states a movement whose other side is not an address
    /// (TRX into or out of a Tron Bancor exchange, ADR-0039).
    pub fn with_unaddressed(mut self, address: &Address, leg: ct_core::UnaddressedNative) -> Self {
        self.unaddressed
            .entry(address.clone())
            .or_default()
            .push(leg);
        self
    }

    /// The history of `address` leaves out its transfers in transaction `tx_hash`.
    pub fn without_history_transfer(mut self, address: &Address, tx_hash: &str) -> Self {
        self.missing.insert((address.clone(), tx_hash.to_string()));
        self
    }

    pub fn with_page(mut self, page: usize) -> Self {
        self.page = page;
        self
    }

    pub fn call_count(&self, method: &str) -> u32 {
        self.calls
            .lock()
            .unwrap()
            .get(method)
            .copied()
            .unwrap_or_default()
    }

    fn count(&self, method: &'static str) {
        *self.calls.lock().unwrap().entry(method).or_default() += 1;
    }

    fn fail(&self, address: &Address) -> Result<(), ProviderError> {
        if self.failing.contains(address) {
            Err(ProviderError::BadResponse {
                source_name: "memory".into(),
                detail: format!("lookup of {address} failed"),
            })
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl AccountProvider for MemoryAccount {
    fn name(&self) -> &str {
        "memory"
    }

    fn chain(&self) -> Chain {
        self.chain.unwrap_or(Chain::Ethereum)
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        Ok(self
            .txs
            .iter()
            .filter_map(|t| t.block.as_ref().map(|b| b.height))
            .max()
            .unwrap_or(0)
            + 100)
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary, ProviderError> {
        self.count("account");
        self.fail(address)?;
        let touching = self
            .txs
            .iter()
            .filter(|t| {
                &t.from == address
                    || t.transfers
                        .iter()
                        .any(|x| &x.from == address || &x.to == address)
            })
            .count() as u64;
        let tokens = self
            .txs
            .iter()
            .flat_map(|t| &t.transfers)
            .filter(|x| x.kind == TransferKind::Token && (&x.from == address || &x.to == address))
            .count() as u64;
        let (extra_txs, extra_tokens) = self.activity.get(address).copied().unwrap_or_default();
        Ok(AccountSummary {
            address: address.clone(),
            is_contract: self.contracts.contains(address),
            contract_name: self.names.get(address).cloned(),
            contract_name_source: None,
            code_hash: self.codes.get(address).cloned(),
            tx_count: touching + extra_txs,
            token_transfer_count: tokens + extra_tokens,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        })
    }

    async fn signed_by(&self, address: &Address) -> Result<Vec<ct_core::SignedTx>, ProviderError> {
        self.fail(address)?;
        Ok(self.signed.get(address).cloned().unwrap_or_default())
    }

    async fn fee_page(&self, address: &Address) -> Result<ct_core::FeePage, ProviderError> {
        self.fail(address)?;
        *self.calls.lock().unwrap().entry("fee_page").or_default() += 1;
        Ok(self.fee_pages.get(address).cloned().unwrap_or_default())
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<ct_core::RelayOrder>, ProviderError> {
        Ok(self.relays.get(hash).cloned().unwrap_or_default())
    }

    async fn relay_payouts(
        &self,
        asked: &ct_core::RelayAsked,
    ) -> Result<Vec<String>, ProviderError> {
        self.count("relay_payouts");
        let there = self.relayed.get(&asked.number).into_iter().flatten();
        let at = |hash: &str| {
            let tx = self.txs.iter().find(|t| t.hash == hash);
            tx.and_then(|t| Some(t.block.as_ref()?.time))
        };
        Ok(there
            .filter(|h| at(h).is_some_and(|t| (asked.from..=asked.to).contains(&t)))
            .filter(|h| {
                let tx = self.txs.iter().find(|t| &t.hash == *h);
                let mut paid = tx.into_iter().flat_map(|t| &t.transfers);
                asked
                    .reached
                    .as_ref()
                    .is_none_or(|a| paid.any(|x| x.to == *a))
            })
            .cloned()
            .collect())
    }

    async fn bridgers_orders(
        &self,
        hash: &str,
    ) -> Result<Vec<ct_core::BridgersOrder>, ProviderError> {
        Ok(self.orders.get(hash).cloned().unwrap_or_default())
    }

    async fn owner_right(
        &self,
        address: &Address,
    ) -> Result<Option<ct_core::OwnerRight>, ProviderError> {
        self.fail(address)?;
        Ok(self.owners.get(address).cloned())
    }

    /// Tron: by the keys it was given. Elsewhere the sender's own key signs.
    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>, ProviderError> {
        self.count("newest_paid");
        self.fail(address)?;
        let mut items: Vec<&Transfer> = (self.txs.iter())
            .filter(|t| t.success)
            .flat_map(|t| &t.transfers)
            .filter(|x| if out { &x.from } else { &x.to } == address)
            .filter(|x| inside || x.kind != TransferKind::Internal)
            .filter(|x| x.asset.contract.as_ref().is_none_or(|c| tokens.contains(c)))
            .collect();
        items.sort_by_key(|t| std::cmp::Reverse(t.position()));
        Ok(items
            .into_iter()
            .take(rows)
            .map(|x| Paid {
                block: x.block_height,
                other: if out { &x.to } else { &x.from }.clone(),
                contract: x.asset.contract.clone(),
                raw: x.amount.raw,
            })
            .collect())
    }

    async fn contracts_called(
        &self,
        address: &Address,
        rows: usize,
    ) -> Result<Vec<Address>, ProviderError> {
        self.count("contracts_called");
        self.fail(address)?;
        let mine = self.txs.iter().rev().filter(|t| t.from == *address);
        Ok(mine
            .take(rows)
            .flat_map(|t| &t.transfers)
            .filter(|x| x.from == *address)
            .filter_map(|x| x.asset.contract.clone())
            .collect())
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>, ProviderError> {
        self.fail(address)?;
        *self
            .calls
            .lock()
            .unwrap()
            .entry("own_signature")
            .or_default() += 1;
        if self.chain() == Chain::Tron {
            let newest = self.signed.get(address).and_then(|s| s.first());
            return Ok(newest
                .filter(|s| s.key == *address)
                .map(|s| s.tx_hash.clone()));
        }
        let sent = self.txs.iter().rev().find(|t| t.from == *address);
        Ok(sent.map(|t| t.hash.clone()))
    }

    async fn contract_code(&self, address: &Address) -> Result<Option<String>, ProviderError> {
        self.fail(address)?;
        Ok(self.codes.get(address).cloned())
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.count("history");
        self.fail(address)?;
        // Every movement of the asset touching the address, with fees for the native coin.
        enum Item {
            T(Transfer),
            F(FeePayment),
        }
        let mut items: Vec<Item> = Vec::new();
        // Net ether of left-out internal transfers, and the last block.
        let (mut hidden, mut last_block) = (0i128, 0u64);
        for t in &self.txs {
            if let Some(b) = &t.block {
                last_block = last_block.max(b.height);
            }
            if token.is_none() && &t.from == address && t.fee > 0 {
                let b = t.block.as_ref().expect("confirmed");
                items.push(Item::F(FeePayment {
                    tx_hash: t.hash.clone(),
                    block_height: b.height,
                    tx_index: t.tx_index,
                    time: b.time,
                    payer: address.clone(),
                    amount: t.fee,
                }));
            }
            if !t.success || self.missing.contains(&(address.clone(), t.hash.clone())) {
                continue;
            }
            let mut ordinal = 0;
            for x in &t.transfers {
                if (&x.from == address || &x.to == address) && x.asset.contract.as_ref() == token {
                    if self.unlisted_internal && x.kind == TransferKind::Internal {
                        let a = x.amount.raw as i128;
                        hidden += if &x.to == address { a } else { 0 };
                        hidden -= if &x.from == address { a } else { 0 };
                        continue;
                    }
                    let mut x = x.clone();
                    if self.histories_with_ordinals && x.kind == TransferKind::Token {
                        x.index = ordinal;
                        ordinal += 1;
                    }
                    items.push(Item::T(x));
                }
            }
        }
        let start: usize = cursor.map(|c| c.parse().expect("cursor")).unwrap_or(0);
        let end = (start + self.page).min(items.len());
        let mut page = HistoryPage {
            next: (end < items.len()).then(|| end.to_string()),
            ..Default::default()
        };
        if start == 0 && token.is_none() {
            page.unaddressed = self.unaddressed.get(address).cloned().unwrap_or_default();
        }
        if page.next.is_none() && hidden != 0 {
            page.unlisted.push(ct_core::UnlistedNative {
                from_block: 0,
                to_block: last_block,
                inflow: hidden > 0,
                amount: hidden.unsigned_abs(),
            });
        }
        for item in items.drain(start..end) {
            match item {
                Item::T(mut t) => {
                    if self.histories_without_tx_index {
                        t.tx_index = 0;
                    }
                    page.transfers.push(t)
                }
                Item::F(mut f) => {
                    if self.histories_without_tx_index {
                        f.tx_index = 0;
                    }
                    page.fees.push(f)
                }
            }
        }
        Ok(page)
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128, ProviderError> {
        self.count("balance_at");
        self.fail(address)?;
        if self.failing_balances.contains(&(address.clone(), block)) {
            return Err(ProviderError::BadResponse {
                source_name: "memory".into(),
                detail: format!("balance of {address} at {block} failed"),
            });
        }
        // Every ether movement up to the block, internal ones included, less the fees paid.
        let mut balance: i128 = 0;
        for t in &self.txs {
            let Some(b) = &t.block else { continue };
            if b.height > block {
                continue;
            }
            if &t.from == address {
                balance -= t.fee as i128;
            }
            if !t.success {
                continue;
            }
            for x in t.transfers.iter().filter(|x| x.asset.contract.is_none()) {
                if &x.to == address {
                    balance += x.amount.raw as i128;
                }
                if &x.from == address {
                    balance -= x.amount.raw as i128;
                }
            }
        }
        u128::try_from(balance).map_err(|_| ProviderError::BadResponse {
            source_name: "memory".into(),
            detail: format!("{address} would hold {balance} wei after block {block}"),
        })
    }

    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>, ProviderError> {
        if !self.lists_from_an_offset {
            return Ok(None);
        }
        self.count("transfers_past");
        self.fail(address)?;
        let mut rows = self.txs.iter().rev().filter(|t| t.success).flat_map(|t| {
            t.transfers
                .iter()
                .filter(|x| {
                    (&x.from == address || &x.to == address)
                        && x.asset.contract.as_ref() == Some(token)
                        && before.is_none_or(|m| x.block_height < m.block_height)
                })
                .map(|x| (t.hash.clone(), x.block_height))
        });
        Ok(rows
            .nth(n as usize)
            .map(|(tx_hash, block_height)| TransfersPast {
                listed: n,
                tx_hash,
                block_height,
                before: before.map(|m| m.block_height),
                source: "memory".into(),
            }))
    }

    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments, ProviderError> {
        self.count("payments_between");
        self.fail(&asked.address)?;
        let paid = self.txs.iter().filter(|t| t.success);
        let mut payments: Vec<Payment> = paid
            .flat_map(|t| &t.transfers)
            .filter(|x| asked.holds(&x.from, &x.to, x.asset.contract.as_ref(), x.time))
            .map(|x| Payment::of(x.clone(), true))
            .collect();
        payments.sort_by_key(|p| p.time);
        Ok(Payments {
            payments,
            complete: true,
        })
    }

    async fn prices_at(&self, _time: u64) -> Result<Prices, ProviderError> {
        self.count("prices_at");
        let none = || ProviderError::Unsupported("no prices".into());
        self.prices.ok_or_else(none)
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx, ProviderError> {
        self.count("tx");
        if self.failing_txs.contains(hash) {
            return Err(ProviderError::Unavailable {
                source_name: "memory".into(),
                detail: format!("lookup of {hash} failed"),
            });
        }
        self.txs
            .iter()
            .find(|t| t.hash == hash)
            .cloned()
            .ok_or_else(|| ProviderError::NotFound(hash.to_string()))
    }

    async fn recent(
        &self,
        address: &Address,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.count("recent");
        self.fail(address)?;
        let mut items: Vec<Transfer> = self
            .txs
            .iter()
            .filter(|t| t.success)
            .flat_map(|t| &t.transfers)
            .filter(|x| &x.from == address || &x.to == address)
            .cloned()
            .collect();
        items.sort_by_key(|t| std::cmp::Reverse(t.position()));
        let start: usize = cursor.map(|c| c.parse().expect("cursor")).unwrap_or(0);
        let end = (start + self.page).min(items.len());
        Ok(HistoryPage {
            unaddressed: Vec::new(),
            next: (end < items.len()).then(|| end.to_string()),
            transfers: items.drain(start.min(end)..end).collect(),
            fees: Vec::new(),
            unlisted: Vec::new(),
            complete_to: None,
        })
    }
}

/// Everything an account trace fetched, so it can be replayed offline (golden tests, bug
/// reports).
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct AccountRecording {
    pub chain: Option<Chain>,
    pub txs: std::collections::BTreeMap<String, AccountTx>,
    /// Keyed by address string.
    pub accounts: std::collections::BTreeMap<String, AccountSummary>,
    /// Keyed by `address|token|cursor` (empty token: native; empty cursor: first page).
    pub history: std::collections::BTreeMap<String, HistoryPage>,
    /// The chain tip when the trace finished (or the block it was traced as of): no history
    /// holds a movement after it. It is later than the histories were read (ADR-0088): one
    /// read to its end is complete up to its last page's `complete_to`. Recordings made
    /// before this was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_height: Option<u64>,
    /// The source the trace's histories were read from (`AccountProvider::history_source`).
    /// Verification checks them against other sources only. Recordings made before this was
    /// kept have none: theirs came from eth.blockscout.com or api.trongrid.io.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_source: Option<String>,
    /// The source the trace's transactions and address facts were read from
    /// (`AccountProvider::name`). Verification checks them against other sources only.
    /// Recordings made before this was kept have none: theirs came from eth.blockscout.com
    /// or api.trongrid.io.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_source: Option<String>,
    /// The source that answered each transaction the trace read (keyed by hash), named as
    /// `AccountProvider::tx_sourced` names it: on Tron another source answers when TronGrid
    /// fails, and "Verify facts" never checks a fact against the source that gave it. `None`
    /// in recordings made before it was kept: there `tx_source` answered, or a
    /// fallback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_sources: Option<std::collections::BTreeMap<String, String>>,
    /// The source that answered each address's facts (keyed by address), as
    /// `AccountProvider::account_sourced` names it (older Tron recordings: Tronscan). `None` in recordings made before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_sources: Option<std::collections::BTreeMap<String, String>>,
    /// Bridge deposits' arrivals read on the chains they went to (ADR-0026), checked there by
    /// "Verify facts".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arrivals: Vec<ct_core::BridgeArrival>,
    /// Payments into Relay with the transactions that answer them (ADR-0180), checked by "Verify facts" on
    /// both chains. They are said beside the trace, which does not rest on them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub relayed: Vec<ct_core::RelayLink>,
    /// Native balances after a block (base units, decimal), keyed by `address|block`: where
    /// the trace placed ether its source does not list (ADR-0026). "Verify facts" reads each
    /// again from a second source.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub balances: std::collections::BTreeMap<String, String>,
    /// Token histories a source said in one request are longer than the trace reads, keyed by
    /// `address|token` (ADR-0118): the trace stopped there without reading them. "Verify
    /// facts" counts the transfers at a second source.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub long_histories: std::collections::BTreeMap<String, TransfersPast>,
    /// Every address the trace looked up in its label index, keyed by address string, and the
    /// answer (the label, or none), so a replay never consults the live packs (TRACING.md §4.5
    /// rule 19). `None` in recordings made before it was kept: those replay with the labels
    /// the caller gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<std::collections::BTreeMap<String, Option<Label>>>,
    /// Every contract code the trace looked up in its label index, keyed by code hash, and the
    /// answer (ADR-0127), as `labels` keeps the addresses. `None` in recordings made before a
    /// trace asked: those replay as they ran, without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codes: Option<std::collections::BTreeMap<String, Option<CodeFamily>>>,
    /// The labels of the accounts on other chains that the trace's own keys would run too
    /// (ADR-0133), keyed by `chain|address`; only those found. An address that
    /// is not here had none, or the trace ran before it asked.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub twins: std::collections::BTreeMap<String, Label>,
    /// The transactions that show which accounts are run by their own keys (ADR-0133), by
    /// account. "Verify facts" reads each again and looks who signed it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub own_keys: std::collections::BTreeMap<String, String>,
    /// The loans a name for an end rests on (ADR-0150), by transaction. "Verify facts" reads
    /// each again.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub fee_loans: std::collections::BTreeMap<String, FeeLoanFact>,
}

/// A loan of energy or bandwidth that a name rests on: who lent, and to whom.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FeeLoanFact {
    pub lender: String,
    pub receiver: String,
}

/// The key of a balance in [`AccountRecording::balances`].
pub fn balance_key(address: &Address, block: u64) -> String {
    format!("{address}|{block}")
}

/// The key of a history in [`AccountRecording::long_histories`].
pub fn long_key(address: &Address, token: &Address) -> String {
    format!("{address}|{token}")
}

fn history_key(address: &Address, token: Option<&Address>, cursor: Option<&str>) -> String {
    format!(
        "{}|{}|{}",
        address,
        token.map(ToString::to_string).unwrap_or_default(),
        cursor.unwrap_or_default()
    )
}

/// Wraps an account source and records every successful answer.
pub struct AccountRecorder<'a> {
    inner: &'a dyn AccountProvider,
    recording: Mutex<AccountRecording>,
    /// Every source that gave a history.
    answered_by: Mutex<BTreeSet<String>>,
}

impl<'a> AccountRecorder<'a> {
    pub fn new(inner: &'a dyn AccountProvider) -> Self {
        AccountRecorder {
            inner,
            answered_by: Mutex::default(),
            recording: Mutex::new(AccountRecording {
                chain: Some(inner.chain()),
                tx_sources: Some(Default::default()),
                account_sources: Some(Default::default()),
                ..Default::default()
            }),
        }
    }

    /// The sources the trace read, the usual one first: one that stood in is named too.
    pub fn read_from(&self) -> String {
        let first = self.inner.name().to_string();
        let mut all = self.answered_by.lock().unwrap().clone();
        let r = self.recording.lock().unwrap();
        all.extend(r.tx_sources.iter().flat_map(|m| m.values().cloned()));
        all.remove(&first);
        std::iter::once(first)
            .chain(all)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// What was recorded. The sources' names are set from the wrapped source unless the
    /// caller set them.
    pub fn into_recording(self) -> AccountRecording {
        let mut r = self.recording.into_inner().unwrap();
        if r.tx_source.is_none() {
            r.tx_source = Some(self.inner.name().to_string());
        }
        if r.history_source.is_none() {
            r.history_source = Some(self.inner.history_source());
        }
        r
    }

    /// `labels` as the trace sees them, every lookup and its answer recorded (with no lookup
    /// at all, the recording still says labels were recorded: none were asked for).
    pub fn labels<'b>(&'b self, labels: &'b dyn LabelLookup) -> RecordedLabels<'b> {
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

/// A label index whose every answer is recorded ([`AccountRecorder::labels`]).
pub struct RecordedLabels<'b> {
    inner: &'b dyn LabelLookup,
    recording: &'b Mutex<AccountRecording>,
}

impl LabelLookup for RecordedLabels<'_> {
    fn lookup(&self, address: &Address) -> Option<Label> {
        let l = self.inner.lookup(address);
        self.recording
            .lock()
            .unwrap()
            .labels
            .get_or_insert_with(Default::default)
            .insert(address.to_string(), l.clone());
        l
    }

    fn glance(&self, address: &Address) -> Option<Label> {
        self.inner.glance(address)
    }

    fn of_twin(&self, twin: &Address) -> Option<Label> {
        let l = self.inner.of_twin(twin)?;
        let mut rec = self.recording.lock().unwrap();
        rec.twins.insert(twin_key(twin), l.clone());
        Some(l)
    }

    fn by_code(&self, chain: Chain, code_hash: &str) -> Option<CodeFamily> {
        let f = self.inner.by_code(chain, code_hash);
        self.recording
            .lock()
            .unwrap()
            .codes
            .get_or_insert_with(Default::default)
            .insert(code_hash.to_string(), f.clone());
        f
    }
}

/// The labels a recording holds ([`AccountReplay::labels`]): recorded answers only, or, for a
/// recording made before labels were kept, the given index.
pub struct ReplayLabels<'b> {
    replay: &'b AccountReplay,
    fallback: &'b dyn LabelLookup,
}

impl LabelLookup for ReplayLabels<'_> {
    fn lookup(&self, address: &Address) -> Option<Label> {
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

    fn glance(&self, address: &Address) -> Option<Label> {
        match &self.replay.recording.labels {
            Some(map) => map.get(address.as_str()).cloned().flatten(),
            None => self.fallback.glance(address),
        }
    }

    fn of_twin(&self, twin: &Address) -> Option<Label> {
        let r = &self.replay.recording;
        match &r.labels {
            Some(_) => r.twins.get(&twin_key(twin)).cloned(),
            None => self.fallback.of_twin(twin),
        }
    }

    fn by_code(&self, chain: Chain, code_hash: &str) -> Option<CodeFamily> {
        let r = &self.replay.recording;
        match (&r.codes, &r.labels) {
            (Some(map), _) => map.get(code_hash).cloned().unwrap_or_else(|| {
                self.replay
                    .misses
                    .lock()
                    .unwrap()
                    .push(format!("contracts with the code {code_hash}"));
                None
            }),
            // A trace that kept its labels and no codes ran before it asked for them.
            (None, Some(_)) => None,
            (None, None) => self.fallback.by_code(chain, code_hash),
        }
    }
}

#[async_trait]
impl AccountProvider for AccountRecorder<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn ahead(&self, expected: Vec<ct_providers::account_ahead::AccountExpected>) {
        self.inner.ahead(expected);
    }

    fn chain(&self) -> Chain {
        self.inner.chain()
    }

    fn history_source(&self) -> String {
        self.inner.history_source()
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        self.inner.tip_height().await
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary, ProviderError> {
        Ok(self.account_sourced(address).await?.0)
    }

    fn account_source(&self) -> String {
        self.inner.account_source()
    }

    async fn account_sourced(
        &self,
        address: &Address,
    ) -> Result<(AccountSummary, String), ProviderError> {
        let (s, by) = self.inner.account_sourced(address).await?;
        let mut r = self.recording.lock().unwrap();
        r.accounts.insert(address.to_string(), s.clone());
        r.account_sources
            .get_or_insert_with(Default::default)
            .insert(address.to_string(), by.clone());
        Ok((s, by))
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        let (page, by) = self.inner.history_sourced(address, token, cursor).await?;
        self.answered_by.lock().unwrap().insert(by);
        self.recording
            .lock()
            .unwrap()
            .history
            .insert(history_key(address, token, cursor), page.clone());
        Ok(page)
    }

    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>, ProviderError> {
        let past = self.inner.transfers_past(address, token, n, before).await?;
        if let Some(p) = &past {
            self.recording
                .lock()
                .unwrap()
                .long_histories
                .insert(long_key(address, token), p.clone());
        }
        Ok(past)
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>, ProviderError> {
        let tx = self.inner.own_signature(address).await?;
        if let Some(tx) = &tx {
            let mut r = self.recording.lock().unwrap();
            r.own_keys.insert(address.to_string(), tx.clone());
        }
        Ok(tx)
    }

    /// Beside the trace: a note keeps the loan it rests on itself ([`AccountRecording::fee_loans`]).
    async fn fee_page(&self, address: &Address) -> Result<ct_core::FeePage, ProviderError> {
        self.inner.fee_page(address).await
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<ct_core::RelayOrder>, ProviderError> {
        self.inner.relay_orders(hash).await
    }

    async fn relay_payouts(
        &self,
        asked: &ct_core::RelayAsked,
    ) -> Result<Vec<String>, ProviderError> {
        self.inner.relay_payouts(asked).await
    }

    async fn bridgers_orders(
        &self,
        hash: &str,
    ) -> Result<Vec<ct_core::BridgersOrder>, ProviderError> {
        self.inner.bridgers_orders(hash).await
    }

    /// Not part of a trace: passed on, never recorded.
    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments, ProviderError> {
        self.inner.payments_between(asked).await
    }

    async fn prices_at(&self, time: u64) -> Result<Prices, ProviderError> {
        self.inner.prices_at(time).await
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx, ProviderError> {
        Ok(self.tx_sourced(hash).await?.0)
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String), ProviderError> {
        let (t, by) = self.inner.tx_sourced(hash).await?;
        let mut r = self.recording.lock().unwrap();
        r.txs.insert(hash.to_string(), t.clone());
        r.tx_sources
            .get_or_insert_with(Default::default)
            .insert(hash.to_string(), by.clone());
        Ok((t, by))
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128, ProviderError> {
        let b = self.inner.balance_at(address, block).await?;
        self.recording
            .lock()
            .unwrap()
            .balances
            .insert(balance_key(address, block), b.to_string());
        Ok(b)
    }

    async fn recent(
        &self,
        address: &Address,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        // Traces never ask for an address's activity; nothing to record.
        self.inner.recent(address, cursor).await
    }
}

/// Serves exactly what an [`AccountRecording`] holds; anything else is "not found".
/// Serves exactly what an [`AccountRecording`] holds; anything else is "not found", and
/// counted ([`AccountReplay::misses`]), since the engine turns some failed reads into a
/// quieter result: a replay test must check that nothing was missing.
pub struct AccountReplay {
    recording: AccountRecording,
    misses: std::sync::Mutex<Vec<String>>,
}

impl AccountReplay {
    pub fn new(recording: AccountRecording) -> Self {
        AccountReplay {
            recording,
            misses: Default::default(),
        }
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
    /// recording made before labels were kept. An address the recording has no answer for is
    /// a miss ([`Self::misses`]) and unlabelled.
    pub fn labels<'b>(&'b self, fallback: &'b dyn LabelLookup) -> ReplayLabels<'b> {
        ReplayLabels {
            replay: self,
            fallback,
        }
    }
}

#[async_trait]
impl AccountProvider for AccountReplay {
    /// The recorded source's name, so texts that name it read as in the live trace; "replay"
    /// for a recording made before it was kept.
    fn name(&self) -> &str {
        self.recording.tx_source.as_deref().unwrap_or("replay")
    }

    fn history_source(&self) -> String {
        self.recording
            .history_source
            .clone()
            .unwrap_or_else(|| self.name().to_string())
    }

    fn chain(&self) -> Chain {
        self.recording.chain.unwrap_or(Chain::Ethereum)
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

    async fn account(&self, address: &Address) -> Result<AccountSummary, ProviderError> {
        self.recording
            .accounts
            .get(address.as_str())
            .cloned()
            .ok_or_else(|| self.missing(format!("address {address}")))
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.recording
            .history
            .get(&history_key(address, token, cursor))
            .cloned()
            .ok_or_else(|| self.missing(format!("history of {address}")))
    }

    /// Only what was recorded; none is no miss: the trace then read the history.
    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>, ProviderError> {
        Ok(self
            .recording
            .long_histories
            .get(&long_key(address, token))
            .filter(|p| p.listed == n && p.before == before.map(|m| m.block_height))
            .cloned())
    }

    /// Only what was recorded; none is no miss: the trace was shown none.
    async fn own_signature(&self, address: &Address) -> Result<Option<String>, ProviderError> {
        Ok(self.recording.own_keys.get(address.as_str()).cloned())
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx, ProviderError> {
        self.recording
            .txs
            .get(hash)
            .cloned()
            .ok_or_else(|| self.missing(format!("transaction {hash}")))
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128, ProviderError> {
        self.recording
            .balances
            .get(&balance_key(address, block))
            .and_then(|b| b.parse().ok())
            .ok_or_else(|| self.missing(format!("balance of {address} at {block}")))
    }

    async fn recent(
        &self,
        address: &Address,
        _cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.misses
            .lock()
            .unwrap()
            .push(format!("recent activity of {address}"));
        Err(ProviderError::Unsupported(
            "a recording holds no address activity".into(),
        ))
    }
}

/// An account source as it stood at a block: history pages hold nothing later, and the
/// history ends there. A trace run `as_of_height` that block reads the same through it, and
/// its recording then holds only what the trace could use, every history complete up to the
/// block (set the recording's tip to it): the short-trace set (ADR-0035) checks no fact
/// later than the trace's block.
pub struct UpTo<'a> {
    inner: &'a dyn AccountProvider,
    block: u64,
}

impl<'a> UpTo<'a> {
    pub fn new(inner: &'a dyn AccountProvider, block: u64) -> Self {
        UpTo { inner, block }
    }
}

#[async_trait]
impl AccountProvider for UpTo<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn chain(&self) -> Chain {
        self.inner.chain()
    }

    fn history_source(&self) -> String {
        self.inner.history_source()
    }

    async fn tip_height(&self) -> Result<u64, ProviderError> {
        Ok(self.inner.tip_height().await?.min(self.block))
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary, ProviderError> {
        self.inner.account(address).await
    }

    fn account_source(&self) -> String {
        self.inner.account_source()
    }

    async fn account_sourced(
        &self,
        address: &Address,
    ) -> Result<(AccountSummary, String), ProviderError> {
        self.inner.account_sourced(address).await
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        let mut page = self.inner.history(address, token, cursor).await?;
        let block = self.block;
        let rows = page.transfers.len() + page.fees.len();
        page.transfers.retain(|t| t.block_height <= block);
        page.fees.retain(|f| f.block_height <= block);
        page.unlisted.retain(|u| u.from_block <= block);
        page.unaddressed.retain(|u| u.block_height <= block);
        // Pages run oldest first and end on whole blocks: once one reaches past the block,
        // the history up to it is complete (its source listed past it, ADR-0088).
        if page.transfers.len() + page.fees.len() < rows {
            page.next = None;
            page.complete_to = Some(block);
        } else {
            page.complete_to = page.complete_to.map(|c| c.min(block));
        }
        Ok(page)
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx, ProviderError> {
        self.inner.tx(hash).await
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String), ProviderError> {
        self.inner.tx_sourced(hash).await
    }

    async fn recent(
        &self,
        address: &Address,
        cursor: Option<&str>,
    ) -> Result<HistoryPage, ProviderError> {
        self.inner.recent(address, cursor).await
    }

    /// Who reads the page leaves out what is later than its block.
    async fn fee_page(&self, address: &Address) -> Result<ct_core::FeePage, ProviderError> {
        self.inner.fee_page(address).await
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<ct_core::RelayOrder>, ProviderError> {
        self.inner.relay_orders(hash).await
    }

    async fn relay_payouts(
        &self,
        asked: &ct_core::RelayAsked,
    ) -> Result<Vec<String>, ProviderError> {
        self.inner.relay_payouts(asked).await
    }

    async fn bridgers_orders(
        &self,
        hash: &str,
    ) -> Result<Vec<ct_core::BridgersOrder>, ProviderError> {
        self.inner.bridgers_orders(hash).await
    }

    /// Which key runs an account does not change with time.
    async fn own_signature(&self, address: &Address) -> Result<Option<String>, ProviderError> {
        self.inner.own_signature(address).await
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128, ProviderError> {
        self.inner.balance_at(address, block).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::{AccountSeed, AccountTraceConfig, trace_account};
    use crate::labels::NoLabels;

    #[tokio::test]
    async fn a_recorded_trace_replays_the_same() {
        let tok = token(500);
        let p = MemoryAccount::new([
            atx(1, 100, 0, &eth(1), 0, &[(eth(1), eth(2), tok.clone(), 100)]),
            atx(2, 101, 0, &eth(2), 0, &[(eth(2), eth(3), tok.clone(), 70)]),
        ]);
        let seed = AccountSeed {
            tx_hash: hash(1),
            to: eth(2),
            token: Some(eth(500)),
            more: Vec::new(),
        };
        let config = AccountTraceConfig {
            min_amount: Some(1),
            ..Default::default()
        };
        let rec = AccountRecorder::new(&p);
        let a = trace_account(&rec, &NoLabels, seed.clone(), config.clone(), &mut |_| {})
            .await
            .unwrap();
        // One source gave it all: it is named once.
        assert_eq!(rec.read_from(), p.name());
        let json = serde_json::to_string(&rec.into_recording()).unwrap();
        let replay = AccountReplay::new(serde_json::from_str(&json).unwrap());
        let b = trace_account(&replay, &NoLabels, seed, config, &mut |_| {})
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_string(&a.leads).unwrap(),
            serde_json::to_string(&b.leads).unwrap()
        );
    }
}
