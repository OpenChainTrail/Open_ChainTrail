//! What a second source says a transaction did, in a form every account-chain source can
//! give, and the interface of such a source.

use async_trait::async_trait;
use ct_core::{Chain, TransferKind};
use ct_providers::{ProviderError, Result};

/// One value movement: who paid whom, which asset, how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub kind: TransferKind,
    pub from: String,
    pub to: String,
    /// Token contract; `None` for the native coin.
    pub token: Option<String>,
    pub amount: u128,
}

/// Which kinds of movement a source can see in a transaction (a node without traces sees
/// no internal transfers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sees {
    pub native: bool,
    pub internal: bool,
    pub token: bool,
}

impl Sees {
    pub fn kind(&self, k: &TransferKind) -> bool {
        match k {
            TransferKind::Native => self.native,
            TransferKind::Internal => self.internal,
            TransferKind::Token => self.token,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TxFacts {
    pub block_height: u64,
    /// Unix seconds.
    pub time: Option<u64>,
    pub tx_index: Option<u32>,
    pub success: bool,
    /// The sender: the fee payer.
    pub from: Option<String>,
    /// Native base units.
    pub fee: Option<u128>,
    pub moves: Vec<Move>,
    pub sees: Sees,
    /// Internal transfers a source that does not see them confirms by an event the paying
    /// contract emits in the call that pays (OP Stack's L2 standard bridge,
    /// `ETHBridgeFinalized`; ADR-0026). They confirm a claimed transfer only: a history that
    /// does not list internal transfers is not expected to hold them.
    pub delivered: Vec<Move>,
    /// Bridge deposits the receipt records (ADR-0025), when this source reads them.
    pub deposits: Option<Vec<DepositFact>>,
    /// The native coin the transaction moved between its sender and something that is not
    /// an address (a Tron Bancor exchange's pool, ADR-0039), when this source reads it.
    pub unaddressed: Option<Vec<UnaddressedFact>>,
}

/// The native coin moved between an address and something that is not an address (a Tron
/// Bancor exchange's pool, ADR-0039), as a source reads it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UnaddressedFact {
    pub owner: String,
    /// `true`: it reached `owner`.
    pub inflow: bool,
    pub amount: u128,
}

/// A bridge deposit as a source reads it from the receipt's events (ADR-0025). Addresses are
/// lowercase `0x` hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DepositFact {
    pub index: u32,
    pub contract: String,
    pub relay: Option<String>,
    /// `None` where the record names no depositor (Hop, ADR-0031).
    pub depositor: Option<String>,
    pub recipient: String,
    pub token: Option<String>,
    pub remote_token: Option<String>,
    pub amount: u128,
    /// The fee the record states, beyond `amount` (ADR-0028).
    pub fee: Option<u128>,
    /// The bridge took a fee its record does not state (ADR-0028).
    pub fee_unstated: bool,
    /// Where the record says the unused fee is refunded on the other chain.
    pub refund_to: Option<String>,
    /// A withdrawal from a rollup: what Ethereum knows it by (ADR-0027).
    pub withdrawal: Option<WithdrawalFact>,
    /// The chain the record names by id, where one bridge serves several (ZKsync, ADR-0030).
    pub chain_id: Option<u64>,
    /// The chain's contract whose request names the recipient, as Ethereum's Bridgehub names it
    /// for `chain_id` at the deposit's block (ADR-0030).
    pub chain_contract: Option<String>,
    /// The record is Synapse's `TokenDepositAndSwap` (ADR-0032).
    pub asks_swap: bool,
    /// The swap the record asks for on the other chain (Synapse's `TokenDepositAndSwap`, Hop's
    /// minimum and deadline; ADR-0032).
    pub swap: Option<SwapFact>,
    /// `chain_id` is in Wormhole's own numbering, not EIP-155's (ADR-0033).
    pub wormhole_numbering: bool,
    /// What a Wormhole record states in Wormhole's own terms (ADR-0033).
    pub wormhole: Option<WormholeFact>,
    /// What Circle's CCTP message of a burn says beyond the fields above (ADR-0117); its
    /// `chain_id` is then in Circle's own numbering.
    pub cctp: Option<CctpFact>,
}

impl DepositFact {
    /// Whether two CCTP burns' messages say the same: all but the finality asked for, which a
    /// mint's record does not name, and where and when they were recorded.
    pub(crate) fn says_what(&self, d: &DepositFact) -> bool {
        let key = |d: &DepositFact| {
            let mut k = d.clone();
            k.index = 0;
            if let Some(c) = &mut k.cctp {
                (c.min_finality, c.time) = (0, 0);
            }
            k
        };
        self.cctp.is_some() && key(self) == key(d)
    }
}

/// A CCTP burn's message as a source reads it (ADR-0117): version, number (version 1),
/// Circle's number of the burn's chain, the largest fee, the finality asked for, the length and
/// keccak256 of the bytes carried, and the burn's block time.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CctpFact {
    pub version: u8,
    pub nonce: Option<u64>,
    pub from_domain: u32,
    pub max_fee: u128,
    pub min_finality: u32,
    pub hook: Option<(u64, String)>,
    pub time: u64,
}

/// A CCTP mint as a source reads it, with the message it was made for (ADR-0117).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MintFact {
    pub to_domain: u32,
    pub version: u8,
    pub nonce: String,
    pub from_domain: u32,
    pub token: String,
    pub recipient: String,
    pub amount: u128,
    pub depositor: String,
    pub max_fee: u128,
    pub fee: u128,
    pub hook: Option<(u64, String)>,
    /// What was minted to the recipient.
    pub minted: u128,
}

impl MintFact {
    /// Whether the message is the burn `d`'s: it says what the burn's record says.
    pub(crate) fn is_of(&self, d: &DepositFact) -> bool {
        let Some(c) = &d.cctp else {
            return false;
        };
        (self.version, self.from_domain) == (c.version, c.from_domain)
            && c.nonce.is_none_or(|n| n.to_string() == self.nonce)
            && d.chain_id == Some(u64::from(self.to_domain))
            && d.token.as_deref() == Some(self.token.as_str())
            && d.depositor.as_deref() == Some(self.depositor.as_str())
            && d.recipient == self.recipient
            && d.amount == self.amount
            && (c.max_fee, &c.hook) == (self.max_fee, &self.hook)
    }
}

/// Which CCTP burns to count: those saying what `burn` says, from about a day before its block
/// `block` to the time `until`.
#[derive(Debug, Clone, Copy)]
pub struct BurnsAsked<'a> {
    pub burn: &'a DepositFact,
    pub block: u64,
    pub until: u64,
}

/// A Wormhole message as a source reads it (ADR-0033): its sequence, whether it is a
/// `TransferWithPayload`, its amounts in Wormhole's units, the token's decimals that scaled
/// them, a wrapped token's home (chain, lowercase `0x` 32-byte word), the payload's length and
/// keccak256, and the core's message fee at the block.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WormholeFact {
    pub sequence: u64,
    pub with_payload: bool,
    pub amount: u128,
    pub fee: u128,
    pub decimals: u8,
    pub origin: Option<(u16, String)>,
    pub payload: Option<(u64, String)>,
    pub message_fee: Option<u128>,
}

/// A swap a deposit's record asks for: the pool's token indexes (Synapse), the least it is to
/// give and its deadline as recorded (decimal strings of 256-bit words).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SwapFact {
    pub indexes: Option<[u8; 2]>,
    pub min_out: String,
    pub deadline: String,
}

/// What Ethereum's portal or outbox knows a withdrawal by (ADR-0027): lowercase `0x` hex.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WithdrawalFact {
    pub contract: String,
    pub id: String,
    pub message: Option<String>,
}

/// A range of blocks, both ends included. The times (Unix seconds) are those of the two end
/// blocks when known; a source that filters by time uses them, or looks them up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub from_block: u64,
    pub to_block: u64,
    pub from_time: Option<u64>,
    pub to_time: Option<u64>,
}

/// One movement of an address's history, as a source lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub tx_hash: String,
    pub block: u64,
    /// The block's time as the list gives it (Unix seconds), when it gives one: a row the trace
    /// read is confirmed by a list only where the list states its time too (ADR-0093).
    pub time: Option<u64>,
    pub m: Move,
}

/// One transfer of a token in a wallet's whole list of it, which states a time but no block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeRow {
    pub tx_hash: String,
    /// Unix seconds.
    pub time: u64,
    pub m: Move,
}

/// A fee an address paid (native histories), as a source lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedFee {
    pub tx_hash: String,
    pub block: u64,
    /// The block's time as the list gives it (Unix seconds), when it gives one.
    pub time: Option<u64>,
    pub amount: u128,
}

/// Every movement of one address in one asset within a span, as a source lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryFacts {
    /// Movements from or to the address, of the kinds in `sees`, in the span only.
    pub moves: Vec<Listed>,
    /// Native histories: the native coin moved between the address and something that is
    /// not an address (ADR-0039), by transaction and block, when the source lists it.
    pub unaddressed: Vec<(String, u64, UnaddressedFact)>,
    /// Fees the address paid (native histories, when `sees_fees`).
    pub fees: Vec<ListedFee>,
    pub sees: Sees,
    pub sees_fees: bool,
}

/// What the busy-wallet check counts (`ct_heuristics::account::service_from_account`: the
/// larger of the two).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// Transactions sent by or to the address.
    Transactions,
    /// Token transfers in or out.
    TokenTransfers,
}

/// A contract's verified source as a name source keeps it (Sourcify, ADR-0024).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedName {
    /// The name in the verified source.
    pub name: String,
    /// Keccak-256 of the chain code the source was matched to (`0x` + 64 hex digits).
    pub code_hash: String,
    /// Where the name comes from (`sourcify.dev`).
    pub source: String,
}

#[async_trait]
pub trait FactSource: Send + Sync {
    fn name(&self) -> &str;
    fn chain(&self) -> Chain;
    /// The transaction as this source sees it. `Ok(None)` only when the source can tell the
    /// transaction is not on its chain (`block`: the block the trace's data names), never
    /// because its history does not reach that far (that is an error).
    async fn tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>>;
    /// The same for a claim of token transfers alone: a source may leave out what the coin itself
    /// did, and says so (`sees`), where that spares it a request.
    async fn token_tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>> {
        self.tx(hash, block).await
    }
    /// Whether the address holds contract code now.
    async fn is_contract(&self, address: &str) -> Result<bool>;
    /// Every movement of `address` in `token` (`None`: the native coin, with its internal
    /// transfers and the fees it paid) within `span`. `Unsupported` from a source that cannot
    /// list histories; an error, never a short list, when it cannot list all of it.
    async fn history(
        &self,
        address: &str,
        token: Option<&str>,
        span: Span,
    ) -> Result<HistoryFacts> {
        let _ = (address, token, span);
        Err(ProviderError::Unsupported(format!(
            "{}: address histories",
            self.name()
        )))
    }
    /// The native balance of `address` at the end of block `block` (archive state).
    /// `Unsupported` from a source that cannot read past balances.
    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        let _ = (address, block);
        Err(ProviderError::Unsupported(format!(
            "{}: balances",
            self.name()
        )))
    }
    /// The balance of `address` in `token` at the end of block `block` (its contract's
    /// `balanceOf`, archive state).
    async fn token_balance_at(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        let _ = (address, token, block);
        Err(ProviderError::Unsupported(format!(
            "{}: token balances",
            self.name()
        )))
    }
    /// What `token`'s contract says `address` holds now (Tron, whose nodes keep no past token
    /// balances; ADR-0179).
    async fn token_balance_now(&self, address: &str, token: &str) -> Result<u128> {
        let _ = (address, token);
        Err(ProviderError::Unsupported(format!(
            "{}: token balances",
            self.name()
        )))
    }
    /// Every transfer of `token` from or to `address` there ever was, as this source lists them;
    /// `None` where there are more than `most` (ADR-0179).
    async fn token_life(
        &self,
        address: &str,
        token: &str,
        most: usize,
    ) -> Result<Option<Vec<LifeRow>>> {
        let _ = (address, token, most);
        Err(ProviderError::Unsupported(format!(
            "{}: whole lists of a token",
            self.name()
        )))
    }
    /// Up to `n` of the transactions this source counted for `address` up to `to_block`
    /// ([`FactSource::activity_at_least`]), drawn from all of them (ADR-0179).
    async fn counted_transactions(
        &self,
        address: &str,
        to_block: u64,
        n: usize,
    ) -> Result<Vec<String>> {
        let _ = (address, to_block, n);
        Err(ProviderError::Unsupported(format!(
            "{}: the transactions counted",
            self.name()
        )))
    }
    /// How many transactions `address` had sent by the end of block `block` (its nonce).
    async fn nonce_at(&self, address: &str, block: u64) -> Result<u64> {
        let _ = (address, block);
        Err(ProviderError::Unsupported(format!(
            "{}: nonces",
            self.name()
        )))
    }
    /// Keccak-256 of the address's code now (`None`: no contract code). `Unsupported` from a
    /// source that cannot read code.
    async fn code_hash(&self, address: &str) -> Result<Option<String>> {
        let _ = address;
        Err(ProviderError::Unsupported(format!(
            "{}: contract code",
            self.name()
        )))
    }
    /// The verified source of the contract at `address`, when this source can look names up
    /// (`None`: no verified source for it).
    async fn verified_name(&self, address: &str) -> Result<Option<VerifiedName>> {
        let _ = address;
        Err(ProviderError::Unsupported(format!(
            "{}: contract names",
            self.name()
        )))
    }
    /// What the event at log `index` of transaction `hash` records as delivered when it is an
    /// OP Stack L2 standard bridge's `ETHBridgeFinalized` or `ERC20BridgeFinalized` (ADR-0026);
    /// `None` when that log is not one.
    /// The logs of transaction `hash`'s receipt (ADR-0027: a withdrawal's finalization on
    /// Ethereum, read by the verifier's own decoder). `Unavailable` when there is no receipt.
    async fn receipt_logs(&self, hash: &str) -> Result<Vec<serde_json::Value>> {
        let _ = hash;
        Err(ProviderError::Unsupported(format!(
            "{}: receipt logs",
            self.name()
        )))
    }
    /// The call data of transaction `hash`, lowercase hex as the node writes it (ADR-0180).
    async fn call_data(&self, hash: &str) -> Result<String> {
        let _ = hash;
        Err(ProviderError::Unsupported(format!(
            "{}: call data",
            self.name()
        )))
    }
    async fn bridge_delivery(&self, hash: &str, index: u32) -> Result<Option<Delivery>> {
        let _ = (hash, index);
        Err(ProviderError::Unsupported(format!(
            "{}: bridge deliveries",
            self.name()
        )))
    }
    /// How many CCTP burns on this chain say what `asked.burn` says, itself included
    /// (ADR-0117), from the messenger's own events. `Unsupported` from a source that cannot
    /// search them.
    async fn cctp_burns_like(&self, asked: BurnsAsked<'_>) -> Result<usize> {
        let _ = asked;
        Err(ProviderError::Unsupported(format!(
            "{}: CCTP burns",
            self.name()
        )))
    }
    /// The time (Unix seconds) of each of `blocks`, as this source reads it from the chain's
    /// own block headers (ADR-0093): every block asked for, or an error. `Unsupported` from a
    /// source that cannot date blocks.
    async fn block_times(
        &self,
        blocks: &std::collections::BTreeSet<u64>,
    ) -> Result<std::collections::BTreeMap<u64, u64>> {
        let _ = blocks;
        Err(ProviderError::Unsupported(format!(
            "{}: block times",
            self.name()
        )))
    }
    /// Whether `address` had at least `n` transfers of `token` with somebody else (none to
    /// itself) up to block `to_block` (included; ADR-0118). `Unsupported` from a source that
    /// cannot count them.
    async fn transfers_at_least(
        &self,
        address: &str,
        token: &str,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        let _ = (address, token, n, to_block);
        Err(ProviderError::Unsupported(format!(
            "{}: counts of one token's transfers",
            self.name()
        )))
    }
    /// The account whose own key signed transaction `hash` (ADR-0133): on Tron the one the
    /// signature is made with, whoever sent the transaction. `None`: no such transaction, or
    /// nobody signed it. `Unsupported` from a source that does not show it.
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        let _ = hash;
        Err(ProviderError::Unsupported(format!(
            "{}: signatures",
            self.name()
        )))
    }
    /// Who lent energy or bandwidth to whom in transaction `hash` (Tron, ADR-0150): the lender
    /// and the receiver. `None`: no such transaction, it failed, or it is no loan.
    /// `Unsupported` from a source that does not show it.
    async fn fee_loan(&self, hash: &str) -> Result<Option<(String, String)>> {
        let _ = hash;
        Err(ProviderError::Unsupported(format!(
            "{}: loans of energy",
            self.name()
        )))
    }
    /// Whether `address` had at least `n` movements of this kind up to block `to_block`
    /// (included). `Unsupported` from a source that cannot count.
    async fn activity_at_least(
        &self,
        address: &str,
        kind: Activity,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        let _ = (address, kind, n, to_block);
        Err(ProviderError::Unsupported(format!(
            "{}: activity counts",
            self.name()
        )))
    }
}

/// A delivery an OP Stack L2 standard bridge's event records. Addresses lowercase `0x` hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub to: String,
    pub amount: u128,
    /// The token there; `None` for ether.
    pub token: Option<String>,
}

/// The last 20 bytes of a 32-byte hex word (an indexed address topic).
pub(crate) fn word_address(word: &str) -> Option<[u8; 20]> {
    let w = word.trim_start_matches("0x");
    // ASCII first: a multi-byte character across the cut would panic the slice.
    if w.len() != 64 || !w.is_ascii() || !w[..24].bytes().all(|b| b == b'0') {
        return None;
    }
    hex::decode(&w[24..]).ok()?.try_into().ok()
}

/// A hex number (with or without one `0x`) as u128: a node's quantity (`0x0` is zero) or a
/// 32-byte data word (all zeros is zero). `None` without a digit (`0x`, an empty text: a quantity
/// has at least one), with anything but hex digits (a sign, a second `0x`), or if it does not fit.
pub(crate) fn hex_u128(s: &str) -> Option<u128> {
    let s = s.strip_prefix("0x").unwrap_or(s);
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let s = s.trim_start_matches('0');
    if s.is_empty() {
        return Some(0);
    }
    if s.len() > 32 {
        return None;
    }
    u128::from_str_radix(s, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_topic_word_is_an_address_only_with_12_zero_high_bytes() {
        let tail = "5e903981f9c8fce6c2c48214e3c8056de91c291b";
        let a = word_address(&format!("0x{}{tail}", "0".repeat(24))).unwrap();
        assert_eq!(hex::encode(a), tail);
        assert_eq!(word_address(&format!("0x1{}{tail}", "0".repeat(23))), None);
        assert_eq!(word_address(&format!("0x{tail}")), None);
        // 64 bytes with a two-byte character across byte 24: refused, no panic.
        assert_eq!(word_address(&format!("0x0{}0", "é".repeat(31))), None);
    }

    #[test]
    fn a_hex_number_reads_zero_as_zero_and_nothing_as_no_number() {
        // A node's quantities and a data word, with and without the prefix (Tron's have none).
        assert_eq!(hex_u128("0x0"), Some(0));
        assert_eq!(hex_u128("0"), Some(0));
        assert_eq!(hex_u128("0x00"), Some(0));
        assert_eq!(hex_u128(&format!("0x{}", "0".repeat(64))), Some(0));
        assert_eq!(hex_u128(&"0".repeat(64)), Some(0));
        assert_eq!(hex_u128("0x1"), Some(1));
        assert_eq!(hex_u128("0x0a"), Some(10));
        assert_eq!(hex_u128("FF"), Some(255));
        assert_eq!(hex_u128(&format!("0x{}1f", "0".repeat(62))), Some(31));
        // No digit is no number: never a zero the node did not state.
        assert_eq!(hex_u128("0x"), None);
        assert_eq!(hex_u128(""), None);
        // Hex digits only, one prefix.
        assert_eq!(hex_u128("0x+5"), None);
        assert_eq!(hex_u128("+5"), None);
        assert_eq!(hex_u128("0x0x5"), None);
        assert_eq!(hex_u128("0x5 "), None);
        assert_eq!(hex_u128("0xzz"), None);
        assert_eq!(hex_u128("0x00g"), None);
        // 128 bits fit, one more does not, however many zeros lead.
        assert_eq!(hex_u128(&format!("0x{}", "f".repeat(32))), Some(u128::MAX));
        assert_eq!(
            hex_u128(&format!("0x{}{}", "0".repeat(32), "f".repeat(32))),
            Some(u128::MAX)
        );
        assert_eq!(hex_u128(&format!("0x1{}", "0".repeat(32))), None);
        assert_eq!(
            hex_u128(&format!("0x{}1{}", "0".repeat(31), "0".repeat(32))),
            None
        );
    }

    /// A source that reads transactions only: every other reading is `Unsupported`, never a
    /// made-up zero.
    struct Bare;

    #[async_trait]
    impl FactSource for Bare {
        fn name(&self) -> &str {
            "bare"
        }
        fn chain(&self) -> Chain {
            Chain::Ethereum
        }
        async fn tx(&self, _: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
            Ok(None)
        }
        async fn is_contract(&self, _: &str) -> Result<bool> {
            Ok(false)
        }
    }

    #[tokio::test]
    async fn a_source_that_cannot_read_something_says_so() {
        let s = Bare;
        let unsupported = |r: Result<()>| matches!(r, Err(ProviderError::Unsupported(_)));
        let span = Span {
            from_block: 1,
            to_block: 2,
            from_time: None,
            to_time: None,
        };
        assert!(unsupported(s.history("0x1", None, span).await.map(|_| ())));
        assert!(unsupported(s.balance_at("0x1", 5).await.map(|_| ())));
        assert!(unsupported(
            s.token_balance_at("0x1", "0x2", 5).await.map(|_| ())
        ));
        assert!(unsupported(s.nonce_at("0x1", 5).await.map(|_| ())));
        assert!(unsupported(s.code_hash("0x1").await.map(|_| ())));
        assert!(unsupported(s.verified_name("0x1").await.map(|_| ())));
        assert!(unsupported(s.receipt_logs("0x1").await.map(|_| ())));
        assert!(unsupported(s.bridge_delivery("0x1", 0).await.map(|_| ())));
        assert!(unsupported(
            s.transfers_at_least("0x1", "0x2", 1, 5).await.map(|_| ())
        ));
        assert!(unsupported(
            s.activity_at_least("0x1", Activity::Transactions, 1, 5)
                .await
                .map(|_| ())
        ));
    }
}
