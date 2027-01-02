//! For this folder's tests: a second source that knows balances, nonces and counts by block,
//! and the trace data to check against it.

use std::collections::BTreeMap;

use async_trait::async_trait;
use ct_core::{
    AccountSummary, Address, Amount, Asset, Chain, FeePayment, HistoryPage, Transfer, TransferKind,
};
use ct_providers::{ProviderError, Result};
use ct_trace::account::testing::AccountRecording;

use crate::account::facts::{Activity, FactSource, HistoryFacts, Move, Sees, Span, TxFacts};

pub(super) const A: &str = "0x00000000000000000000000000000000000000a1";
pub(super) const B: &str = "0x00000000000000000000000000000000000000b2";
pub(super) const C: &str = "0x00000000000000000000000000000000000000c3";
pub(super) const TOKEN: &str = "0x00000000000000000000000000000000000000ee";
pub(super) const ZERO: &str = "0x0000000000000000000000000000000000000000";

/// What it knows is what a test puts in; anything else is `Unsupported`, as from a source
/// that cannot read it.
#[derive(Default)]
pub(super) struct Ledger {
    /// Ethereum unless said.
    pub(super) on: Option<Chain>,
    /// The balance from a block on, by address and token (empty: native).
    pub(super) balances: BTreeMap<(String, String), BTreeMap<u64, u128>>,
    pub(super) nonces: BTreeMap<u64, u64>,
    /// Transactions, and token transfers.
    pub(super) counts: Option<(u64, u64)>,
    pub(super) txs: BTreeMap<String, TxFacts>,
    /// Who signed a transaction, by its hash.
    pub(super) signers: BTreeMap<String, String>,
    /// Who lent energy to whom, by the loan's transaction.
    pub(super) loans: BTreeMap<String, (String, String)>,
    /// What it answers when asked for a history.
    pub(super) listed: Option<HistoryFacts>,
}

impl Ledger {
    /// The balance of `address` is `amount` from the end of `block` on.
    pub(super) fn balance(mut self, address: &str, token: &str, block: u64, amount: u128) -> Self {
        self.balances
            .entry((address.into(), token.into()))
            .or_default()
            .insert(block, amount);
        self
    }

    pub(super) fn nonce(mut self, block: u64, n: u64) -> Self {
        self.nonces.insert(block, n);
        self
    }

    fn balance_of(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        self.balances
            .get(&(address.into(), token.into()))
            .and_then(|by| by.range(..=block).next_back())
            .map(|(_, x)| *x)
            .ok_or_else(|| ProviderError::Unsupported("ledger: balances".into()))
    }
}

#[async_trait]
impl FactSource for Ledger {
    fn name(&self) -> &str {
        "ledger"
    }
    fn chain(&self) -> Chain {
        self.on.unwrap_or(Chain::Ethereum)
    }
    async fn tx(&self, hash: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
        Ok(self.txs.get(hash).cloned())
    }
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        Ok(self.signers.get(hash).cloned())
    }
    async fn fee_loan(&self, hash: &str) -> Result<Option<(String, String)>> {
        Ok(self.loans.get(hash).cloned())
    }
    async fn is_contract(&self, _: &str) -> Result<bool> {
        Ok(false)
    }
    async fn history(&self, _: &str, _: Option<&str>, _: Span) -> Result<HistoryFacts> {
        self.listed
            .clone()
            .ok_or_else(|| ProviderError::Unsupported("ledger: histories".into()))
    }
    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        self.balance_of(address, "", block)
    }
    async fn token_balance_at(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        self.balance_of(address, token, block)
    }
    async fn nonce_at(&self, _: &str, block: u64) -> Result<u64> {
        self.nonces
            .range(..=block)
            .next_back()
            .map(|(_, n)| *n)
            .ok_or_else(|| ProviderError::Unsupported("ledger: nonces".into()))
    }
    async fn activity_at_least(&self, _: &str, kind: Activity, n: u64, _: u64) -> Result<bool> {
        let (txs, tokens) = self
            .counts
            .ok_or_else(|| ProviderError::Unsupported("ledger: counts".into()))?;
        Ok(match kind {
            Activity::Transactions => txs >= n,
            Activity::TokenTransfers => tokens >= n,
        })
    }
}

pub(super) fn addr(s: &str) -> Address {
    Address::parse(Chain::Ethereum, s).unwrap()
}

pub(super) fn hash(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(32))
}

/// A transfer of kind `kind` in transaction `n`; a token one moves [`TOKEN`].
pub(super) fn transfer(
    n: u8,
    kind: TransferKind,
    from: &str,
    to: &str,
    amount: u128,
    block: u64,
) -> Transfer {
    Transfer {
        tx_hash: hash(n),
        index: u32::from(n),
        block_height: block,
        tx_index: 1,
        time: 1_700_000_000 + block,
        from: addr(from),
        to: addr(to),
        asset: Asset {
            chain: Chain::Ethereum,
            symbol: "X".into(),
            decimals: 6,
            contract: (kind == TransferKind::Token).then(|| addr(TOKEN)),
        },
        amount: Amount {
            raw: amount,
            decimals: 6,
        },
        kind,
    }
}

/// The transfer as a source states it.
pub(super) fn moved(t: &Transfer) -> Move {
    Move {
        kind: t.kind,
        from: t.from.to_string(),
        to: t.to.to_string(),
        token: t.asset.contract.as_ref().map(|c| c.to_string()),
        amount: t.amount.raw,
    }
}

/// A transaction A sent in block 15 as a source that sees every kind reads it.
pub(super) fn facts(moves: Vec<Move>, fee: u128) -> TxFacts {
    TxFacts {
        block_height: 15,
        time: None,
        tx_index: None,
        success: true,
        from: Some(A.into()),
        fee: Some(fee),
        moves,
        sees: SEES_ALL,
        delivered: Vec::new(),
        deposits: None,
        unaddressed: None,
    }
}

pub(super) const SEES_ALL: Sees = Sees {
    native: true,
    internal: true,
    token: true,
};

pub(super) fn fee(n: u8, payer: &str, amount: u128, block: u64) -> FeePayment {
    FeePayment {
        tx_hash: hash(n),
        block_height: block,
        tx_index: 1,
        time: 1_700_000_000 + block,
        payer: addr(payer),
        amount,
    }
}

/// A trace that read `address`'s history of `token` (empty: native), one page of it.
pub(super) fn read(
    address: &str,
    token: &str,
    cursor: &str,
    page: HistoryPage,
) -> AccountRecording {
    let mut rec = AccountRecording {
        chain: Some(Chain::Ethereum),
        ..Default::default()
    };
    rec.history
        .insert(format!("{address}|{token}|{cursor}"), page);
    rec
}

pub(super) fn page(transfers: Vec<Transfer>, fees: Vec<FeePayment>) -> HistoryPage {
    HistoryPage {
        unaddressed: Vec::new(),
        transfers,
        fees,
        next: None,
        unlisted: Vec::new(),
        complete_to: None,
    }
}

pub(super) fn summary(tx_count: u64, token_transfer_count: u64) -> AccountSummary {
    AccountSummary {
        address: addr(A),
        is_contract: false,
        contract_name: None,
        contract_name_source: None,
        code_hash: None,
        tx_count,
        token_transfer_count,
        tx_count_at_least: false,
        token_transfer_count_at_least: false,
        balance: 0,
        first_seen: None,
        last_seen: None,
    }
}
