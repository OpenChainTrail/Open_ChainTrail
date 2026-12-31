//! ChainTrail domain model.
//!
//! Pure types with no I/O. Every other crate converts its data into these types.
//! See `docs/ARCHITECTURE.md` for how they fit together.

pub mod address;
pub mod amount;
pub mod asset;
pub mod bridge;
pub mod bridgers;
pub mod chain;
pub mod claim;
pub mod entity;
pub mod intents;
pub mod relay;
pub mod swap;
pub mod swap_list;
pub mod text;
pub mod time;
pub mod transfer;
pub mod utxo;

pub use address::{Address, AddressError, BitcoinAddressKind};
pub use amount::Amount;
pub use asset::{Asset, FreezeList, FreezeListing, FreezeState};
pub use bridge::{
    ArrivalOutcome, ArrivalRef, BridgeArrival, BridgeDeposit, BridgeProtocol, CCTP_DOMAINS,
    CCTP_READ, CctpMessage, CctpMint, ChainNumbering, DepositFee, HOP_CHAINS, SwapAsk, ToChain,
    WORMHOLE_CHAINS, WithdrawalRef, WormholeMessage, WormholeOrigin, WormholePayload,
    ZKSYNC_CHAINS, cctp_chain, cctp_domain, l1_to_l2_alias, to_chain_name, word_decimal,
    zksync_chain_name,
};
pub use bridgers::{
    BRIDGERS, BRIDGERS_PAID_AT, BRIDGERS_PAYS_FROM, BRIDGERS_TRON, BridgersCoin, BridgersNote,
    BridgersOrder, bridgers_note, bridgers_order, bridgers_order_payers, bridgers_payer,
    decimal_units,
};
pub use chain::Chain;
pub use claim::{Claim, Confidence};
pub use entity::{CodeFamily, EntityCategory, KeyFamily, Label, LabelLookup};
pub use intents::{
    INTENTS_OLD_TREASURY_BTC, INTENTS_SETTLEMENT, INTENTS_TREASURY_EVM, INTENTS_TREASURY_TRON,
    IntentsCoin, IntentsCredit, IntentsMove, IntentsOut, IntentsRecord, IntentsRun, IntentsTo,
    IntentsWay, NEAR_INTENTS, follow_intents, hot_address, intents_chain, intents_chain_name,
    intents_coin, intents_payer, intents_symbol, intents_tokens,
};
pub use relay::{
    RELAY, RELAY_DEPOSITORY, RelayAsked, RelayLink, RelayOrder, relay_answers, relay_order,
};
pub use swap::{
    MemoAnswer, SwapLeg, SwapOut, SwapRecord, THOR_DECIMALS, is_swap_memo, memo_answer,
    op_return_text, swap_asset, swap_chain, swap_chain_name, swap_tx_id,
};
pub use swap_list::{ListedCoin, ListedSwap, SavedSwapList};
pub use transfer::{
    AccountSummary, AccountTx, ChainPosition, FeeLoan, FeePage, FeePayment, HistoryPage,
    MethodBasis, MethodName, OwnerRight, SignedTx, TokenBalance, TokenBalances, Transfer,
    TransferKind, UnaddressedNative, UnlistedNative,
};
pub use utxo::{
    AddressSummary, BlockRef, MAX_SATS, OutputSpend, ScriptType, ShownKeys, SignatureKind,
    TxHabits, TxInput, TxOutput, UtxoTx,
};
