//! Account-chain (Ethereum, Tron) data access, independent of the source.
//!
//! Tracing on an account chain follows an address's own history of one asset in chain
//! order (ADR-0012): the trace engine pages through [`AccountProvider::history`] from the
//! oldest movement, rebuilding the balance so it can tell which outgoing transfers carried
//! the traced funds.

use crate::alchemy::elsewhere::Arrived;
use async_trait::async_trait;
use ct_core::{
    AccountSummary, AccountTx, Address, BridgersOrder, Chain, FeePage, FreezeList, FreezeState,
    HistoryPage, OwnerRight, RelayAsked, RelayOrder, SignedTx, TokenBalances,
};
use std::ops::RangeInclusive;

use crate::between::{Payments, PaymentsAsked};
use crate::error::{ProviderError, Result};
use crate::prices::Prices;
use crate::race::first_answer;

/// Blocks a history page's read height is set back by (ADR-0088): about a minute on each
/// chain, for a source's index that trails the chain it lists. A page is claimed complete only
/// up to the block a minute before the height its reader read before the request.
pub fn listing_margin(chain: Chain) -> u64 {
    match chain {
        // 12 s blocks.
        Chain::Ethereum => 5,
        // About four blocks a second.
        Chain::Arbitrum => 240,
        // 2 s blocks.
        Chain::Optimism | Chain::Base => 30,
        // 3 s blocks.
        Chain::Tron => 20,
        Chain::Bitcoin => 0,
    }
}

/// Where an API key comes from: called for every request (saving or removing it in Settings
/// applies at once); `None` (or empty) means no key.
pub type KeySource = std::sync::Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// Everything the account-chain tracer needs from a data source.
/// A source's own word that an address has more than `listed` transfers of a token: the one it
/// lists after its `listed` newest ones ([`AccountProvider::transfers_past`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TransfersPast {
    /// The newer transfers the source was told to pass over.
    pub listed: u32,
    /// The transaction of the transfer it listed after them, and its block.
    pub tx_hash: String,
    pub block_height: u64,
    /// Only transfers in blocks before this one were listed (`None`: all of them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u64>,
    /// The source that said so.
    pub source: String,
}

/// A block and its time (Unix seconds): sources ask by one or the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub block_height: u64,
    pub time: u64,
}

/// One of the newest payments of an address, as [`AccountProvider::newest_paid`] lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paid {
    /// The height of its block; on Tron the block's time in milliseconds, as the list gives no height. Only to be
    /// compared with another's.
    pub when: u64,
    /// Whom it paid, or who paid it.
    pub other: Address,
    /// The token's contract; `None`: the chain's own coin.
    pub contract: Option<Address>,
    pub raw: u128,
}

#[async_trait]
pub trait AccountProvider: Send + Sync {
    /// Short name for messages and provenance, e.g. "eth-mainnet.g.alchemy.com".
    fn name(&self) -> &str;

    /// The chain this source serves.
    fn chain(&self) -> Chain;

    /// The source that answers a history started now (no cursor). Caches keep first pages
    /// apart by it, so a page of one source is never served where another now reads
    /// histories (Ethereum has moved between sources: Blockscout, then Alchemy, ADR-0023).
    fn history_source(&self) -> String {
        self.name().to_string()
    }

    /// Height of the latest block.
    async fn tip_height(&self) -> Result<u64>;

    /// Facts about an address: contract or not, activity counts, native balance.
    async fn account(&self, address: &Address) -> Result<AccountSummary>;

    /// The source a fresh [`AccountProvider::account`] asks first, named as
    /// [`AccountProvider::name`] names it.
    fn account_source(&self) -> String {
        self.name().to_string()
    }

    /// [`AccountProvider::account`] with the source that answered: "Verify facts" never checks
    /// an address's facts against the source that gave them (a fallback's answer is not the
    /// first provider's). A wrapper must pass this on, never answer with its own name.
    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        Ok((self.account(address).await?, self.name().to_string()))
    }

    /// One page of the address's history of one asset, **oldest first**: transfers of the
    /// native coin (`token: None`; top-level and internal transfers, plus the fees the address
    /// paid) or of one token contract. Pass the previous page's `next` to continue; `None`
    /// starts at the address's first movement. Failed transactions move nothing (only their
    /// fee is reported). Pages are at most a few hundred movements.
    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage>;

    /// [`AccountProvider::history`] with the source that answered: a cache keeps a page only
    /// under the source that gave it.
    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        let page = self.history(address, token, cursor).await?;
        Ok((page, self.history_source()))
    }

    /// A transaction with every value movement in it (native, internal and token transfers).
    async fn tx(&self, hash: &str) -> Result<AccountTx>;

    /// [`AccountProvider::tx`] with the source that answered, named as
    /// [`AccountProvider::history_source`] names it: a cache keeps an answer only under the
    /// source that gave it (a fallback's is not the first provider's).
    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        Ok((self.tx(hash).await?, self.history_source()))
    }

    /// [`AccountProvider::tx_sourced`] for somebody looking at the screen: a source that takes
    /// long (suspended for 30 seconds, say) is not waited out while another one can answer
    /// ([`crate::bitcoin::PATIENCE`]). A trace asks the plain call, whose answer does not hang
    /// on how fast a source is today.
    async fn tx_soon(&self, hash: &str) -> Result<(AccountTx, String)> {
        self.tx_sourced(hash).await
    }

    /// One page of the address's movements of every asset (native, internal and token
    /// transfers), **newest first**, for showing its activity. Pass the previous page's `next`
    /// to continue. Fees are not needed here (leave `fees` empty).
    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage>;

    /// The address's current token balances (ERC-20, TRC-20), in the source's order, zero
    /// balances left out. Spam tokens are included: callers flag look-alikes. Where a source
    /// lists only so many, the answer says so, and an official token is never what is left out.
    /// Sources without this answer `Unsupported`.
    async fn token_balances(&self, address: &Address) -> Result<TokenBalances> {
        Err(ProviderError::Unsupported(format!(
            "{} does not list token balances of {address}",
            self.name()
        )))
    }

    /// The newest transactions the address sent, each with the key that signed it: only those
    /// with one signature that pay, call a contract, or were signed with the owner's right
    /// (Tron, ADR-0121). Sources without signatures answer `Unsupported`.
    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not give the signatures of {address}",
            self.name()
        )))
    }

    /// Who lent the address energy or bandwidth and whom it paid USDT, from the newest page of
    /// its transactions (Tron, ADR-0150). Sources without such loans answer `Unsupported`.
    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        Err(ProviderError::Unsupported(format!(
            "{} does not say who pays the fees of {address}",
            self.name()
        )))
    }

    /// Who holds the owner's right over the address now (Tron, ADR-0142). None: the source says
    /// nothing of it, as for an address not in use yet. Other sources answer `Unsupported`.
    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not say who holds the rights over {address}",
            self.name()
        )))
    }

    /// The newest payments of the chain's own coin and of these tokens `address` made (`out`) or got, newest
    /// first, at most `rows` (1,000 at most): who and how much, and no times, for counting over many
    /// addresses. Payments a contract makes of the chain's own coin are among them only when `inside` asks for
    /// them and the source lists them. On Tron only the tokens are listed, 200 at most of each.
    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        let _ = (out, tokens, rows, inside);
        Err(ProviderError::Unsupported(format!(
            "{} does not list only the payments of {address} one way",
            self.name()
        )))
    }

    /// The first payment of the chain's own coin of `wanted` base units that came to `address` from shortly before
    /// `at` (Unix seconds) to half an hour after, found by the jump of its balance: for ether contracts pay where
    /// no list shows it. `None`: none, or the chain's lists show such payments.
    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        let _ = (at, wanted);
        Err(ProviderError::Unsupported(format!(
            "{} does not follow the balance of {address}",
            self.name()
        )))
    }

    /// The contracts `address` called without sending them coins, in its newest `rows` transactions of its
    /// own (1,000 at most), each once: among them the tokens it moved itself, which a token that only
    /// seems to leave it is not.
    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        let _ = rows;
        Err(ProviderError::Unsupported(format!(
            "{} does not list the calls of {address}",
            self.name()
        )))
    }

    /// The newest transaction the account signed with its own key, where the source shows one:
    /// it proves that a key runs the account, and which. `None` where another key signed the
    /// newest one (a Tron account whose rights were handed out). Ethereum and its rollups know
    /// no other key than the sender's own.
    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        let newest = self.signed_by(address).await?.into_iter().next();
        Ok(newest.filter(|s| s.key == *address).map(|s| s.tx_hash))
    }

    /// Keccak-256 of the contract code the address holds now; `None` for an account without any.
    /// One request. Sources that cannot tell answer `Unsupported`.
    async fn contract_code(&self, address: &Address) -> Result<Option<String>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not read the code of {address}",
            self.name()
        )))
    }

    /// The address's native balance (base units) after block `block`: how unlisted ether
    /// (ADR-0026) is placed in narrower windows. Sources without it answer `Unsupported`.
    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        Err(ProviderError::Unsupported(format!(
            "{} does not read balances at a block ({address}, {block})",
            self.name()
        )))
    }

    /// Whether `address` has more than `n` transfers of `token`, answered by one request: the
    /// transfer the source lists after its `n` newest ones (ADR-0118). With `before`, more than
    /// `n` in earlier blocks than that one, whatever came later (ADR-0158). `None`: it lists no more
    /// than that, or cannot tell so cheaply; the history then has to be read. Never cached:
    /// one request.
    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        let _ = (address, token, n, before);
        Ok(None)
    }

    /// The payments one address made or received between two times, oldest first, without its
    /// history before them ([`crate::between`]). Never cached. Sources without such lists
    /// answer `Unsupported`.
    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        Err(ProviderError::Unsupported(format!(
            "{} does not list the payments of {} between two times",
            self.name(),
            asked.address
        )))
    }

    /// The swaps a transaction paid into Bridgers' contract, as its events state them (Tron, ADR-0177).
    /// Never cached. Sources without a transaction's events answer `Unsupported`.
    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<BridgersOrder>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not give the events of {hash}",
            self.name()
        )))
    }

    /// The payments into Relay's depository a transaction made, as its events state them (Ethereum and the
    /// rollups, ADR-0180). Never cached. Sources without a transaction's events answer `Unsupported`.
    async fn relay_orders(&self, hash: &str) -> Result<Vec<RelayOrder>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not give the events of {hash}",
            self.name()
        )))
    }

    /// The transactions of the seconds asked for, as far as the chain has got, whose call data ends with
    /// a Relay payment's number. Never cached. Sources that do not give
    /// whole blocks answer `Unsupported`.
    async fn relay_payouts(&self, asked: &RelayAsked) -> Result<Vec<String>> {
        Err(ProviderError::Unsupported(format!(
            "{} does not search call data ({})",
            self.name(),
            asked.number
        )))
    }

    /// Whether whoever asks told it to stop ([`Stoppable`]).
    fn stopped(&self) -> bool {
        false
    }

    /// What its caller expects to ask for next, the most likely first, in place of what it said
    /// before. Only a hint: [`crate::account_ahead::AccountReadAhead`] fetches it meanwhile,
    /// every other source leaves it.
    fn ahead(&self, expected: Vec<crate::account_ahead::AccountExpected>) {
        let _ = expected;
    }

    /// What the chain's own coin was worth at `time` (unix seconds), and bitcoin where the chain
    /// trades it ([`crate::prices`]). Never cached. Sources without it answer `Unsupported`.
    async fn prices_at(&self, time: u64) -> Result<Prices> {
        let _ = time;
        Err(crate::prices::unsupported(self.name()))
    }

    /// Whether `holder` is on the issuer's freeze `list` now, read from the token contract
    /// (ADR-0051), with where it was listed when the chain answers historic calls. Never
    /// cached: a freeze changes. Sources without contract calls answer `Unsupported`.
    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        Err(ProviderError::Unsupported(format!(
            "{} does not read {}'s freeze list ({holder})",
            self.name(),
            list.issuer
        )))
    }
}

/// A boxed provider is a provider (so wrappers such as the cache can hold any of them).
#[async_trait]
impl<P: AccountProvider + ?Sized> AccountProvider for Box<P> {
    fn name(&self) -> &str {
        (**self).name()
    }
    fn chain(&self) -> Chain {
        (**self).chain()
    }
    fn history_source(&self) -> String {
        (**self).history_source()
    }
    async fn tip_height(&self) -> Result<u64> {
        (**self).tip_height().await
    }
    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        (**self).account(address).await
    }
    fn account_source(&self) -> String {
        (**self).account_source()
    }
    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        (**self).account_sourced(address).await
    }
    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        (**self).history(address, token, cursor).await
    }
    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        (**self).history_sourced(address, token, cursor).await
    }
    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        (**self).tx(hash).await
    }
    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        (**self).tx_sourced(hash).await
    }
    async fn tx_soon(&self, hash: &str) -> Result<(AccountTx, String)> {
        (**self).tx_soon(hash).await
    }
    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        (**self).recent(address, cursor).await
    }
    async fn token_balances(&self, address: &Address) -> Result<TokenBalances> {
        (**self).token_balances(address).await
    }

    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        (**self).signed_by(address).await
    }

    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        (**self).owner_right(address).await
    }

    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        (**self).fee_page(address).await
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<RelayOrder>> {
        (**self).relay_orders(hash).await
    }

    async fn relay_payouts(&self, asked: &RelayAsked) -> Result<Vec<String>> {
        (**self).relay_payouts(asked).await
    }

    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<BridgersOrder>> {
        (**self).bridgers_orders(hash).await
    }

    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        (**self)
            .newest_paid(address, out, tokens, rows, inside)
            .await
    }

    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        (**self).ether_jump(address, at, wanted).await
    }

    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        (**self).contracts_called(address, rows).await
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        (**self).own_signature(address).await
    }
    async fn contract_code(&self, address: &Address) -> Result<Option<String>> {
        (**self).contract_code(address).await
    }
    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        (**self).balance_at(address, block).await
    }
    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        (**self).transfers_past(address, token, n, before).await
    }
    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        (**self).payments_between(asked).await
    }

    async fn prices_at(&self, time: u64) -> Result<Prices> {
        (**self).prices_at(time).await
    }

    fn stopped(&self) -> bool {
        (**self).stopped()
    }

    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        (**self).freeze_state(list, holder).await
    }
}

/// Validate a transaction hash for `chain` and return it normalised: Ethereum `0x` + 64
/// lowercase hex; Tron 64 lowercase hex (no prefix).
pub fn normalize_tx_hash(chain: Chain, hash: &str) -> Result<String> {
    let t = hash.trim();
    let body = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if body.len() != 64 || !body.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ProviderError::InvalidInput(format!(
            "not a transaction hash (expected 64 hex characters): {hash}"
        )));
    }
    let body = body.to_ascii_lowercase();
    match chain {
        Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base => {
            Ok(format!("0x{body}"))
        }
        Chain::Tron => Ok(body),
        Chain::Bitcoin => Err(ProviderError::InvalidInput(
            "Bitcoin is not an account chain".into(),
        )),
    }
}

/// Fails unless `address` is on `chain`.
pub fn require_chain(chain: Chain, address: &Address) -> Result<()> {
    if address.chain() == chain {
        Ok(())
    } else {
        Err(ProviderError::InvalidInput(format!(
            "{address} is a {} address, not {chain}",
            address.chain()
        )))
    }
}

/// Tries each provider in order, moving on only for failures another source might not have
/// (rate limits, outages, bad responses, a call or cursor the source does not support).
/// "Not found" and invalid input are returned as-is.
///
/// History cursors belong to the source that issued them (each adapter tags its cursors and
/// answers another source's cursor with [`ProviderError::Unsupported`]), so a continuation is
/// answered by the source that started it.
pub struct FallbackAccount {
    providers: Vec<Box<dyn AccountProvider>>,
    /// Until when each provider is skipped after it failed (rate limited, down, blocked).
    cooldown: Vec<std::sync::Mutex<Option<std::time::Instant>>>,
}

impl FallbackAccount {
    /// Panics if `providers` is empty or serves more than one chain.
    pub fn new(providers: Vec<Box<dyn AccountProvider>>) -> Self {
        assert!(!providers.is_empty(), "at least one provider is required");
        let chain = providers[0].chain();
        assert!(
            providers.iter().all(|p| p.chain() == chain),
            "all providers must serve the same chain"
        );
        let cooldown = providers
            .iter()
            .map(|_| std::sync::Mutex::new(None))
            .collect();
        FallbackAccount {
            providers,
            cooldown,
        }
    }

    /// The providers in their order, those cooling down moved to the end: they are tried last, not
    /// skipped, because the others may not offer the call at all (another company's Tron node has no
    /// histories; a rate-limited TronGrid is then still the only source that can answer).
    fn order(&self) -> Vec<usize> {
        let now = std::time::Instant::now();
        let all = 0..self.providers.len();
        let (ready, cooling): (Vec<usize>, Vec<usize>) = all.partition(|&i| {
            self.cooldown[i]
                .lock()
                .map(|c| c.is_none_or(|t| t <= now))
                .unwrap_or(true)
        });
        ready.into_iter().chain(cooling).collect()
    }

    fn failed(&self, i: usize, e: &ProviderError) {
        // A call the source does not offer, or a thing it does not hold, says nothing about its health.
        if matches!(
            e,
            ProviderError::Unsupported(_)
                | ProviderError::NotHeld { .. }
                | ProviderError::BeforeBackup(_)
        ) {
            return;
        }
        self.rest(i);
    }

    fn rest(&self, i: usize) {
        if let Ok(mut c) = self.cooldown[i].lock() {
            *c = Some(std::time::Instant::now() + crate::bitcoin::PROVIDER_COOLDOWN);
        }
    }
}

macro_rules! try_each_account {
    ($self:ident, |$p:ident| $call:expr) => {{
        let mut last_err = None;
        for i in $self.order() {
            let $p = &$self.providers[i];
            match $call.await {
                Ok(v) => return Ok(v),
                Err(e) if e.should_fall_back() => {
                    if !matches!(e, ProviderError::Unsupported(_)) {
                        tracing::warn!(provider = $p.name(), error = %$crate::redact_ids(&e.to_string()), "falling back");
                    }
                    $self.failed(i, &e);
                    if last_err.as_ref().is_none_or(|p: &ProviderError| p.tells() <= e.tells()) {
                        last_err = Some(e);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Err(last_err.expect("providers is non-empty"))
    }};
}

#[async_trait]
impl AccountProvider for FallbackAccount {
    fn name(&self) -> &str {
        self.providers[0].name()
    }

    fn history_source(&self) -> String {
        self.providers[0].history_source()
    }

    fn chain(&self) -> Chain {
        self.providers[0].chain()
    }

    async fn tip_height(&self) -> Result<u64> {
        try_each_account!(self, |p| p.tip_height())
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        try_each_account!(self, |p| p.account(address))
    }

    fn account_source(&self) -> String {
        self.providers[0].account_source()
    }

    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        try_each_account!(self, |p| p.account_sourced(address))
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        try_each_account!(self, |p| p.history(address, token, cursor))
    }

    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        try_each_account!(self, |p| p.history_sourced(address, token, cursor))
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        try_each_account!(self, |p| p.tx(hash))
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        try_each_account!(self, |p| p.tx_sourced(hash))
    }

    async fn tx_soon(&self, hash: &str) -> Result<(AccountTx, String)> {
        first_answer(
            self.order(),
            |i| {
                let (p, hash) = (&self.providers[i], hash.to_owned());
                Box::pin(async move { p.tx_sourced(&hash).await })
            },
            |i, e| match e {
                Some(e) => {
                    if !matches!(e, ProviderError::Unsupported(_)) {
                        tracing::warn!(provider = self.providers[i].name(), error = %crate::redact_ids(&e.to_string()), "falling back");
                    }
                    self.failed(i, e);
                }
                None => self.rest(i),
            },
        )
        .await
    }

    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        try_each_account!(self, |p| p.recent(address, cursor))
    }

    async fn token_balances(&self, address: &Address) -> Result<TokenBalances> {
        try_each_account!(self, |p| p.token_balances(address))
    }

    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        try_each_account!(self, |p| p.signed_by(address))
    }

    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        try_each_account!(self, |p| p.owner_right(address))
    }

    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        try_each_account!(self, |p| p.fee_page(address))
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<RelayOrder>> {
        try_each_account!(self, |p| p.relay_orders(hash))
    }

    async fn relay_payouts(&self, asked: &RelayAsked) -> Result<Vec<String>> {
        try_each_account!(self, |p| p.relay_payouts(asked))
    }

    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<BridgersOrder>> {
        try_each_account!(self, |p| p.bridgers_orders(hash))
    }

    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        try_each_account!(self, |p| p.newest_paid(address, out, tokens, rows, inside))
    }

    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        try_each_account!(self, |p| p.ether_jump(address, at, wanted))
    }

    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        try_each_account!(self, |p| p.contracts_called(address, rows))
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        try_each_account!(self, |p| p.own_signature(address))
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        try_each_account!(self, |p| p.balance_at(address, block))
    }

    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        // Only saves reading: a source that fails is passed over, never waited out.
        for p in &self.providers {
            if let Ok(Some(past)) = p.transfers_past(address, token, n, before).await {
                return Ok(Some(past));
            }
        }
        Ok(None)
    }

    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        try_each_account!(self, |p| p.payments_between(asked))
    }

    async fn prices_at(&self, time: u64) -> Result<Prices> {
        try_each_account!(self, |p| p.prices_at(time))
    }

    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        try_each_account!(self, |p| p.freeze_state(list, holder))
    }
}

/// An account provider that ends every request with [`ProviderError::Cancelled`] once `stop`
/// is set, including requests already in flight: how a running trace is stopped (it then
/// reports what it found so far). The account-chain twin of [`crate::bitcoin::Stoppable`].
pub struct Stoppable<'a> {
    inner: &'a dyn AccountProvider,
    stop: &'a std::sync::atomic::AtomicBool,
}

impl<'a> Stoppable<'a> {
    pub fn new(inner: &'a dyn AccountProvider, stop: &'a std::sync::atomic::AtomicBool) -> Self {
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
impl AccountProvider for Stoppable<'_> {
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
        self.guard(self.inner.tip_height()).await
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        self.guard(self.inner.account(address)).await
    }

    fn account_source(&self) -> String {
        self.inner.account_source()
    }

    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        self.guard(self.inner.account_sourced(address)).await
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        self.guard(self.inner.history(address, token, cursor)).await
    }

    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        self.guard(self.inner.history_sourced(address, token, cursor))
            .await
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        self.guard(self.inner.tx(hash)).await
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        self.guard(self.inner.tx_sourced(hash)).await
    }

    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        self.guard(self.inner.recent(address, cursor)).await
    }

    async fn token_balances(&self, address: &Address) -> Result<TokenBalances> {
        self.guard(self.inner.token_balances(address)).await
    }

    async fn signed_by(&self, address: &Address) -> Result<Vec<SignedTx>> {
        self.guard(self.inner.signed_by(address)).await
    }

    async fn owner_right(&self, address: &Address) -> Result<Option<OwnerRight>> {
        self.guard(self.inner.owner_right(address)).await
    }

    async fn fee_page(&self, address: &Address) -> Result<FeePage> {
        self.guard(self.inner.fee_page(address)).await
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<RelayOrder>> {
        self.guard(self.inner.relay_orders(hash)).await
    }

    async fn relay_payouts(&self, asked: &RelayAsked) -> Result<Vec<String>> {
        self.guard(self.inner.relay_payouts(asked)).await
    }

    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<BridgersOrder>> {
        self.guard(self.inner.bridgers_orders(hash)).await
    }

    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        self.guard(self.inner.newest_paid(address, out, tokens, rows, inside))
            .await
    }

    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        self.guard(self.inner.ether_jump(address, at, wanted)).await
    }

    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        self.guard(self.inner.contracts_called(address, rows)).await
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        self.guard(self.inner.own_signature(address)).await
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        self.guard(self.inner.balance_at(address, block)).await
    }

    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        self.guard(self.inner.transfers_past(address, token, n, before))
            .await
    }

    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        self.guard(self.inner.payments_between(asked)).await
    }

    async fn prices_at(&self, time: u64) -> Result<Prices> {
        self.guard(self.inner.prices_at(time)).await
    }

    fn stopped(&self) -> bool {
        Stoppable::stopped(self)
    }

    async fn freeze_state(&self, list: &FreezeList, holder: &Address) -> Result<FreezeState> {
        self.guard(self.inner.freeze_state(list, holder)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tx_hashes_per_chain() {
        let h = "AB".repeat(32);
        assert_eq!(
            normalize_tx_hash(Chain::Ethereum, &h).unwrap(),
            format!("0x{}", "ab".repeat(32))
        );
        assert_eq!(
            normalize_tx_hash(Chain::Ethereum, &format!("0x{h}")).unwrap(),
            format!("0x{}", "ab".repeat(32))
        );
        assert_eq!(normalize_tx_hash(Chain::Tron, &h).unwrap(), "ab".repeat(32));
        assert!(normalize_tx_hash(Chain::Tron, "0x1234").is_err());
        assert!(normalize_tx_hash(Chain::Bitcoin, &h).is_err());
    }

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    /// Answers `tip_height` with its number or fails as configured; counts calls.
    struct Fake {
        name: &'static str,
        tip: std::result::Result<u64, fn() -> ProviderError>,
        delay: Duration,
        calls: AtomicUsize,
    }

    fn fake(name: &'static str, tip: std::result::Result<u64, fn() -> ProviderError>) -> Arc<Fake> {
        Arc::new(Fake {
            name,
            tip,
            delay: Duration::ZERO,
            calls: AtomicUsize::new(0),
        })
    }

    struct Shared(Arc<Fake>);

    #[async_trait]
    impl AccountProvider for Shared {
        fn name(&self) -> &str {
            self.0.name
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            self.0.calls.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(self.0.delay).await;
            self.0.tip.map_err(|e| e())
        }
        async fn account(&self, _: &Address) -> Result<AccountSummary> {
            Err(ProviderError::NotFound("x".into()))
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
        async fn tx(&self, _: &str) -> Result<AccountTx> {
            Err(ProviderError::NotFound("x".into()))
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
    }

    fn calls(f: &Fake) -> usize {
        f.calls.load(Ordering::SeqCst)
    }

    fn unavailable() -> ProviderError {
        ProviderError::Unavailable {
            source_name: "a".into(),
            detail: "down".into(),
        }
    }

    fn unsupported() -> ProviderError {
        ProviderError::Unsupported("a".into())
    }

    fn not_found() -> ProviderError {
        ProviderError::NotFound("x".into())
    }

    #[tokio::test]
    async fn falls_back_and_cools_down_a_failing_source() {
        let (a, b) = (fake("a", Err(unavailable)), fake("b", Ok(7)));
        let f = FallbackAccount::new(vec![
            Box::new(Shared(a.clone())),
            Box::new(Shared(b.clone())),
        ]);
        assert_eq!(f.tip_height().await.unwrap(), 7);
        assert_eq!(f.tip_height().await.unwrap(), 7);
        // The failing source is skipped while it cools down.
        assert_eq!((calls(&a), calls(&b)), (1, 2));
        assert_eq!(f.name(), "a");
        assert_eq!(f.chain(), Chain::Tron);
    }

    #[tokio::test]
    async fn unsupported_falls_back_without_cooling_down() {
        let (a, b) = (fake("a", Err(unsupported)), fake("b", Ok(7)));
        let f = FallbackAccount::new(vec![
            Box::new(Shared(a.clone())),
            Box::new(Shared(b.clone())),
        ]);
        f.tip_height().await.unwrap();
        f.tip_height().await.unwrap();
        // Asked again: "not supported" says nothing about the source's health.
        assert_eq!((calls(&a), calls(&b)), (2, 2));
    }

    /// Answers `account` (an empty summary) or is unavailable.
    struct Acct(&'static str, bool);

    #[async_trait]
    impl AccountProvider for Acct {
        fn name(&self) -> &str {
            self.0
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            Ok(1)
        }
        async fn account(&self, address: &Address) -> Result<AccountSummary> {
            if !self.1 {
                return Err(unavailable());
            }
            Ok(AccountSummary {
                address: address.clone(),
                is_contract: false,
                contract_name: None,
                contract_name_source: None,
                code_hash: None,
                tx_count: 0,
                token_transfer_count: 0,
                tx_count_at_least: false,
                token_transfer_count_at_least: false,
                balance: 0,
                first_seen: None,
                last_seen: None,
            })
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
        async fn tx(&self, _: &str) -> Result<AccountTx> {
            Err(not_found())
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
    }

    /// Lists payments between two times, or is a source that has no such list.
    struct Lister(bool);

    #[async_trait]
    impl AccountProvider for Lister {
        fn name(&self) -> &str {
            "lister"
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            Ok(1)
        }
        async fn account(&self, _: &Address) -> Result<AccountSummary> {
            Err(not_found())
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
        async fn tx(&self, _: &str) -> Result<AccountTx> {
            Err(not_found())
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
        async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
            if !self.0 {
                return Shared(fake("none", Ok(1))).payments_between(asked).await;
            }
            Ok(Payments {
                payments: Vec::new(),
                complete: true,
            })
        }
        async fn prices_at(&self, time: u64) -> Result<Prices> {
            if !self.0 {
                return Shared(fake("none", Ok(1))).prices_at(time).await;
            }
            let bitcoin = None;
            Ok(Prices { own: 0.27, bitcoin })
        }
    }

    #[tokio::test]
    async fn every_wrapper_passes_on_payments_between_two_times_and_prices() {
        let asked = PaymentsAsked {
            address: Address::parse(Chain::Tron, "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ").unwrap(),
            side: crate::Side::In,
            other: None,
            coins: vec![None],
            from: 1,
            to: 2,
        };
        // A source without such a list says so; the next one that has it is asked.
        let e = Lister(false).payments_between(&asked).await.unwrap_err();
        assert!(matches!(e, ProviderError::Unsupported(_)), "{e}");
        let e = Lister(false).prices_at(1).await.unwrap_err();
        assert!(matches!(e, ProviderError::Unsupported(_)), "{e}");
        let f = FallbackAccount::new(vec![Box::new(Lister(false)), Box::new(Lister(true))]);
        assert!(f.payments_between(&asked).await.unwrap().complete);
        let stop = AtomicBool::new(false);
        let s = Stoppable::new(&f, &stop);
        assert!(s.payments_between(&asked).await.unwrap().complete);
        assert_eq!(s.prices_at(1).await.unwrap().own, 0.27);
        let asker: &dyn AccountProvider = &s;
        assert!(!asker.stopped() && !f.stopped());
        stop.store(true, Ordering::SeqCst);
        assert!(asker.stopped());
        assert!(s.payments_between(&asked).await.is_err());
    }

    /// The source that answered an address's facts is the one named, not the first provider
    /// ("Verify facts" must not check a fallback's answer against itself).
    #[tokio::test]
    async fn account_sourced_names_the_source_that_answered() {
        let a = Address::parse(Chain::Tron, "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ").unwrap();
        let f = FallbackAccount::new(vec![
            Box::new(Acct("grid", true)),
            Box::new(Acct("scan", true)),
        ]);
        assert_eq!(f.account_source(), "grid");
        assert_eq!(f.account_sourced(&a).await.unwrap().1, "grid");
        let f = FallbackAccount::new(vec![
            Box::new(Acct("grid", false)),
            Box::new(Acct("scan", true)),
        ]);
        assert_eq!(f.account_source(), "grid");
        assert_eq!(f.account_sourced(&a).await.unwrap().1, "scan");
        // A wrapper passes the answer's source on.
        let stop = AtomicBool::new(false);
        let s = Stoppable::new(&f, &stop);
        assert_eq!(s.account_sourced(&a).await.unwrap().1, "scan");
        assert_eq!(s.account_source(), "grid");
    }

    /// Fails its first `tip_height`, then answers 7.
    struct Flaky(AtomicUsize);

    #[async_trait]
    impl AccountProvider for Flaky {
        fn name(&self) -> &str {
            "flaky"
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            match self.0.fetch_add(1, Ordering::SeqCst) {
                0 => Err(unavailable()),
                _ => Ok(7),
            }
        }
        async fn account(&self, _: &Address) -> Result<AccountSummary> {
            Err(not_found())
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
        async fn tx(&self, _: &str) -> Result<AccountTx> {
            Err(not_found())
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
    }

    /// TronGrid rate-limited once must still answer history: no other source has any. (A trace once
    /// lost every branch to "not supported" by its stand-in after one TronGrid failure.)
    #[tokio::test]
    async fn a_cooling_source_is_tried_when_the_others_do_not_offer_the_call() {
        let only = fake("node", Err(unsupported));
        let f = FallbackAccount::new(vec![
            Box::new(Flaky(AtomicUsize::new(0))),
            Box::new(Shared(only.clone())),
        ]);
        // The real failure is reported, not the other source's "not supported".
        assert!(matches!(
            f.tip_height().await,
            Err(ProviderError::Unavailable { .. })
        ));
        // Cooling down, but the only source that can answer: tried after the other.
        assert_eq!(f.tip_height().await.unwrap(), 7);
        assert_eq!(calls(&only), 2);
    }

    #[tokio::test]
    async fn not_found_is_returned_as_is() {
        let (a, b) = (fake("a", Err(not_found)), fake("b", Ok(7)));
        let f = FallbackAccount::new(vec![
            Box::new(Shared(a.clone())),
            Box::new(Shared(b.clone())),
        ]);
        assert!(matches!(
            f.tip_height().await,
            Err(ProviderError::NotFound(_))
        ));
        assert_eq!(calls(&b), 0);
    }

    /// Of several failures the one that says most is reported: that a stand-in does not offer the
    /// call, or does not hold the thing, never hides why the main source gave nothing.
    #[tokio::test]
    async fn the_failure_that_says_most_is_reported() {
        fn day_used_up() -> ProviderError {
            ProviderError::DayUsedUp("a".into())
        }
        fn not_held() -> ProviderError {
            ProviderError::NotHeld {
                source_name: "b".into(),
                detail: "x".into(),
            }
        }
        fn key_refused() -> ProviderError {
            ProviderError::Rejected {
                source_name: "a".into(),
                status: 401,
                body: "the saved API key was refused".into(),
            }
        }
        fn before_backup() -> ProviderError {
            ProviderError::BeforeBackup("too old".into())
        }
        type Fails = fn() -> ProviderError;
        let cases: [(&[Fails], Fails); 9] = [
            (&[key_refused, before_backup], key_refused),
            (&[before_backup, key_refused], key_refused),
            (&[before_backup, unavailable], before_backup),
            (&[unavailable, unsupported, not_held], unavailable),
            (&[day_used_up, unsupported, unavailable], day_used_up),
            (&[unsupported, not_held, unsupported], not_held),
            (&[not_held, day_used_up], day_used_up),
            (&[unsupported, unsupported], unsupported),
            (&[day_used_up, not_found], not_found),
        ];
        for (fail, told) in cases {
            let all = fail.iter().map(|e| Shared(fake("s", Err(*e))));
            let f = FallbackAccount::new(all.map(|s| Box::new(s) as _).collect());
            let e = f.tip_height().await.unwrap_err();
            assert_eq!(e.to_string(), told().to_string());
        }
    }

    #[tokio::test]
    async fn stop_ends_a_request_in_flight() {
        let slow = Arc::new(Fake {
            name: "slow",
            tip: Ok(1),
            delay: Duration::from_secs(30),
            calls: AtomicUsize::new(0),
        });
        let inner = Shared(slow);
        let stop = AtomicBool::new(false);
        let p = Stoppable::new(&inner, &stop);
        let start = std::time::Instant::now();
        let (r, ()) = tokio::join!(p.tip_height(), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            stop.store(true, Ordering::Relaxed);
        });
        assert!(matches!(r, Err(ProviderError::Cancelled)), "{r:?}");
        assert!(start.elapsed() < Duration::from_secs(2));
        // Once stopped, nothing more is asked.
        assert!(matches!(
            p.tip_height().await,
            Err(ProviderError::Cancelled)
        ));
    }

    /// Answers `tx` after some seconds; without a transaction, says at once that it offers none.
    struct Slow(&'static str, u64, Option<AccountTx>);

    #[async_trait]
    impl AccountProvider for Slow {
        fn name(&self) -> &str {
            self.0
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            Ok(1)
        }
        async fn account(&self, _: &Address) -> Result<AccountSummary> {
            Err(unsupported())
        }
        async fn history(
            &self,
            _: &Address,
            _: Option<&Address>,
            _: Option<&str>,
        ) -> Result<HistoryPage> {
            Err(unsupported())
        }
        async fn tx(&self, _: &str) -> Result<AccountTx> {
            tokio::time::sleep(std::time::Duration::from_secs(self.1)).await;
            self.2.clone().ok_or_else(unsupported)
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Err(unsupported())
        }
    }

    /// Somebody waiting at the screen is answered by the second source after a few seconds; a
    /// trace waits for the first, whose answers it was measured on.
    #[tokio::test(start_paused = true)]
    async fn a_look_up_does_not_wait_out_a_suspended_source_and_a_trace_does() {
        let tx = AccountTx {
            chain: Chain::Tron,
            hash: "h".into(),
            block: None,
            tx_index: 0,
            from: Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap(),
            to: None,
            success: true,
            fee: 0,
            method: None,
            transfers: Vec::new(),
            bridge_deposits: None,
            internal_unlisted: false,
        };
        let both = || {
            FallbackAccount::new(vec![
                Box::new(Slow("a", 31, Some(tx.clone()))),
                Box::new(Slow("b", 1, Some(tx.clone()))),
            ])
        };
        let start = tokio::time::Instant::now();
        let f = both();
        assert_eq!(f.tx_soon("h").await.unwrap().1, "b");
        assert_eq!(start.elapsed().as_secs(), 6);
        // The next look-up asks the one that answers first.
        assert_eq!(f.tx_soon("h").await.unwrap().1, "b");
        assert_eq!(start.elapsed().as_secs(), 7);
        let start = tokio::time::Instant::now();
        assert_eq!(both().tx_sourced("h").await.unwrap().1, "a");
        assert_eq!(start.elapsed().as_secs(), 31);
        // A stand-in that does not offer it (a node whose key is not set) takes no turn of its own.
        let f = FallbackAccount::new(vec![
            Box::new(Slow("a", 31, Some(tx.clone()))),
            Box::new(Slow("none", 0, None)),
            Box::new(Slow("b", 1, Some(tx.clone()))),
        ]);
        let start = tokio::time::Instant::now();
        assert_eq!(f.tx_soon("h").await.unwrap().1, "b");
        assert_eq!(start.elapsed().as_secs(), 6);
    }
}
