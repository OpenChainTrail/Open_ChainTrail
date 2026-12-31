//! Account-chain trace configuration and results (ADR-0012).
//!
//! The same concepts as a Bitcoin report: leads, flows, labels passed, accounting. Every
//! amount is in base units of its asset and written in JSON as a decimal string (wei do not
//! fit a JavaScript number). After a swap the traced value is in another asset, so every
//! lead also says how much of the seed amount it stands for (`seed_equivalent`): those add
//! up to the seed amount with fees and small branches.

use ct_core::{Address, Asset, BridgeDeposit, Chain, Claim, Confidence, EntityCategory};
use serde::{Deserialize, Serialize};

use super::allocate::AllocationRule;
use crate::report::{Direction, LabelSeen, LeadKind};

/// `u128` as a decimal string in JSON.
pub mod units {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &u128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u128, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either {
            S(String),
            N(u64),
        }
        match Either::deserialize(d)? {
            Either::S(s) => s.parse().map_err(serde::de::Error::custom),
            Either::N(n) => Ok(n as u128),
        }
    }

    pub mod option {
        use serde::{Deserialize, Deserializer, Serializer};

        pub fn serialize<S: Serializer>(v: &Option<u128>, s: S) -> Result<S::Ok, S::Error> {
            match v {
                Some(v) => s.serialize_str(&v.to_string()),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u128>, D::Error> {
            let v: Option<String> = Option::deserialize(d)?;
            v.map(|s| s.parse().map_err(serde::de::Error::custom))
                .transpose()
        }
    }
}

/// Where an account trace starts: what one transaction paid one address in one asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSeed {
    pub tx_hash: String,
    /// The recipient whose funds are followed (forward) or traced back (backward).
    pub to: Address,
    /// Token contract; `None` for the native coin.
    pub token: Option<Address>,
    /// More starts of the same trace, in the same asset (ADR-0095): with any, the trace has
    /// several starts and one accounting.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<AccountStart>,
}

/// One more start of a trace from several: what a transaction paid an address in the trace's
/// asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountStart {
    pub tx_hash: String,
    pub to: Address,
    /// Continuing an earlier trace from this start: follow only this much of what the
    /// transaction paid the address (the first start's is the settings' `seed_share`).
    #[serde(
        with = "units::option",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub share: Option<u128>,
    /// Continuing an earlier trace whose funds at this start were already mixed in this
    /// transaction (the first start's is the settings' `mixed_in`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixed_in: Option<String>,
}

impl AccountSeed {
    /// Every start, the first one first: transaction and recipient.
    pub fn starts(&self) -> Vec<(&str, &Address)> {
        std::iter::once((self.tx_hash.as_str(), &self.to))
            .chain(self.more.iter().map(|s| (s.tx_hash.as_str(), &s.to)))
            .collect()
    }

    /// Each start's share to follow and mixing point, the first one first: the settings'
    /// for the first, its own for each other.
    pub fn continued(&self, config: &AccountTraceConfig) -> Vec<(Option<u128>, Option<String>)> {
        std::iter::once((config.seed_share, config.mixed_in.clone()))
            .chain(self.more.iter().map(|s| (s.share, s.mixed_in.clone())))
            .collect()
    }

    /// The address histories a trace from these starts reads at most, unless set: more for each
    /// further address they paid. Several payments to one address are one history.
    pub fn usual_addresses(&self) -> u32 {
        let paid: std::collections::HashSet<&Address> =
            self.starts().into_iter().map(|(_, to)| to).collect();
        let further = u32::try_from(paid.len().saturating_sub(1)).unwrap_or(u32::MAX);
        AccountTraceConfig::default()
            .max_addresses
            .saturating_add(further.saturating_mul(ADDRESSES_PER_FURTHER_START))
    }
}

/// Address histories a trace from several payments may read for each address paid after the
/// first, beside the budget of a trace from one (ADR-0178).
pub const ADDRESSES_PER_FURTHER_START: u32 = 15;

/// One start of a trace from several, as on chain (ADR-0095): what the transaction paid the
/// address in the trace's asset (the sum of its transfers), the first of them's sender, and
/// when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountStartTransfer {
    pub tx: String,
    pub from: Address,
    pub to: Address,
    pub time: Option<u64>,
    #[serde(with = "units")]
    pub amount: u128,
    /// The part of it that is traced (less than `amount` when continuing with a share).
    #[serde(with = "units")]
    pub traced: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTraceConfig {
    pub direction: Direction,
    /// Maximum transfers between the seed and a lead.
    pub max_hops: u32,
    /// Maximum addresses whose history is read (each is one or more requests).
    pub max_addresses: u32,
    /// Movements read of one address's history at most; an address with more is a likely
    /// service (busy wallet) and is not followed.
    pub max_history: u32,
    /// Branches worth less than this much of the seed asset are not followed. `None`: 0.1%
    /// of the seed amount.
    #[serde(with = "units::option", default)]
    pub min_amount: Option<u128>,
    /// How traced funds are allocated in addresses that also hold other funds.
    #[serde(default)]
    pub rule: AllocationRule,
    /// Look up addresses the funds reach (contract or not, activity).
    pub check_addresses: bool,
    pub stop_confidence: Confidence,
    /// Continue an earlier trace: follow only this much of the seed transfer.
    #[serde(with = "units::option", default)]
    pub seed_share: Option<u128>,
    /// Continue an earlier trace whose funds were already mixed in this transaction.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Continue an earlier trace: the chain of earlier seeds, for the record.
    #[serde(default)]
    pub continued_from: Option<String>,
    /// Trace as the chain stood at this block (a saved trace re-run at its recorded tip):
    /// movements in later blocks are left out of every history, so funds moved after it
    /// are still held. The seed must be at or below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_height: Option<u64>,
}

impl Default for AccountTraceConfig {
    fn default() -> Self {
        AccountTraceConfig {
            direction: Direction::Forward,
            max_hops: 8,
            max_addresses: 60,
            max_history: 2_000,
            min_amount: None,
            rule: AllocationRule::ProRata,
            check_addresses: true,
            stop_confidence: Confidence::Medium,
            seed_share: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountLead {
    pub kind: LeadKind,
    pub title: String,
    pub category: Option<EntityCategory>,
    pub address: Option<Address>,
    /// The traced address next to this lead on the path (graph drawing).
    #[serde(default)]
    pub via: Option<Address>,
    /// The transfer's transaction that reached the lead (on its first route).
    pub tx_hash: Option<String>,
    pub asset: Asset,
    /// Traced amount in base units of `asset`.
    #[serde(with = "units")]
    pub amount: u128,
    /// How much of the seed amount this lead stands for (in base units of the seed asset);
    /// equal to `amount` unless the funds were swapped on the way.
    #[serde(with = "units")]
    pub seed_equivalent: u128,
    /// How much of `amount` is traced funds whatever the allocation rule: the
    /// rule-independent lower bound (TRACING.md §5). Equal to `amount` when the funds were
    /// never mixed, or mixed only with funds too small to have replaced them (dust); 0 after
    /// a swap. Missing in reports from before it existed: 0.
    #[serde(with = "units", default)]
    pub certain: u128,
    pub first_time: Option<u64>,
    pub hops: u32,
    pub confidence: Confidence,
    pub claim: Claim,
    /// Transactions from the seed to the lead (first route found).
    pub path: Vec<String>,
    /// Transaction where the traced funds on the way were first mixed with other funds (or
    /// swapped): from there on amounts are allocations under the trace's rule.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Forward, at a labelled bridge: each transfer into it on the way here and the deposit
    /// the bridge recorded for it (ADR-0025). Empty elsewhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bridge_exits: Vec<BridgeExit>,
}

/// A transfer into a bridge that carried traced funds, and what the bridge recorded for it
/// on this chain (ADR-0025).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BridgeExit {
    pub tx_hash: String,
    /// Who sent the transfer into the bridge.
    pub from: Address,
    /// The bridge address the transfer reached (the lead's address).
    pub bridge: Address,
    pub asset: Asset,
    /// Traced part of the transfer (base units of `asset`).
    #[serde(with = "units")]
    pub amount: u128,
    /// The whole transfer as on chain.
    #[serde(with = "units")]
    pub transfer_amount: u128,
    pub outcome: BridgeOutcome,
    /// What the chain the recorded deposit went to shows for it (ADR-0026), when it was
    /// looked up there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrival: Option<ct_core::ArrivalOutcome>,
}

/// What the deposit transaction's receipt says about a transfer into a bridge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BridgeOutcome {
    /// Exactly one recipient: the deposit record of this transfer (a fact about what the
    /// contract recorded). `destination` and `destination_claim` are the label of the
    /// contract that recorded it: which chain the bridge leads to is an attribution. The
    /// arrival on that chain is read there (`BridgeExit::arrival`, ADR-0026).
    Recorded {
        destination: String,
        destination_claim: Claim,
        deposit: Box<BridgeDeposit>,
        /// Other deposit records in the transaction that match this transfer equally and say
        /// the same (recipient, chain, token, amount, fee): identical deposits.
        #[serde(default)]
        identical: u32,
        /// The transfer was ether and the record is of WETH: the bridge's contract wrapped it
        /// first (ADR-0032).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wrap: Option<Box<Wrap>>,
        /// The transfer reached another contract, which passed it on into the bridge in the same
        /// transaction (ADR-0117).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        passed_on: Option<PassedOn>,
    },
    /// Several deposit records match the transfer and differ (in recipient, chain, amount or
    /// fee): which one is this transfer's is not known. `recipients`: theirs, each once.
    Ambiguous { recipients: Vec<String> },
    /// No deposit record matches the transfer.
    NotRecorded { reason: String },
}

/// A payment that a contract passed on into Circle's CCTP in the transaction that made it
/// (ADR-0117): the transaction's own transfers show that what was burned came out of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassedOn {
    /// The contract that burned it, as the burn's record names it.
    pub by: Address,
    /// The traced part of what was burned (base units): the payment's traced part, scaled where
    /// the contract burned less than it was paid.
    #[serde(with = "units")]
    pub amount: u128,
}

/// Ether a bridge's contract wrapped as WETH in the deposit transaction before its record of
/// WETH (ADR-0032): WETH9's `Deposit` log crediting the contract, an on-chain fact. That this
/// transfer's ether is what was wrapped is the pairing's inference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrap {
    /// The WETH contract (the chain's WETH9).
    pub weth: Address,
    /// The `Deposit` log's index in the receipt.
    pub index: u32,
    /// The bridge's contract it credited.
    pub credited: Address,
    /// Other wraps of the same amount crediting the bridge's contracts in the transaction:
    /// which of them is this ether's is not known.
    #[serde(default)]
    pub others: u32,
    /// Wormhole (ADR-0033): the part of the ether below Wormhole's units (10^10 wei) that its
    /// token bridge sent back to the sender in the same call, as its code does; listed in the
    /// transaction.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "units::option"
    )]
    pub returned: Option<u128>,
    /// Wormhole: the core contract's message fee at the block (read from it), which the token
    /// bridge passed on to the core out of the ether in the same call.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "units::option"
    )]
    pub message_fee: Option<u128>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum AccountFlowRole {
    /// A transfer carrying traced funds.
    Payment,
    /// Traced funds exchanged for another asset in a swap (the flow is the received asset).
    Swap,
    /// Backward: a transfer that funded the traced funds.
    Source,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountFlow {
    pub tx_hash: String,
    pub hop: u32,
    pub time: Option<u64>,
    pub from: Address,
    pub to: Address,
    pub asset: Asset,
    /// Traced part of the transfer (base units of `asset`).
    #[serde(with = "units")]
    pub amount: u128,
    /// The whole transfer as on chain.
    #[serde(with = "units")]
    pub transfer_amount: u128,
    /// How much of the seed amount the traced part stands for (seed-asset units).
    #[serde(with = "units")]
    pub seed_equivalent: u128,
    /// Part of `amount` that is traced funds whatever the rule (see [`AccountLead::certain`]).
    #[serde(with = "units", default)]
    pub certain: u128,
    pub role: AccountFlowRole,
    pub note: Option<String>,
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Set on both sides of a swap: the contract that swapped (the payment into it and what
    /// came back, or what was given for it backward).
    #[serde(default)]
    pub swap: Option<SwapVia>,
}

/// The contract a swap went through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapVia {
    pub contract: Address,
    /// Its label, or its verified contract name, when known.
    pub name: Option<String>,
    /// On a transfer that stands for an equal share between this many assets, whose worth beside
    /// each other is not known (ADR-0152).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equal: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountTraceStats {
    /// Address histories read.
    pub histories: u32,
    /// History pages and transactions fetched.
    pub requests: u32,
    pub addresses_checked: u32,
    /// Traced value paid as transaction fees (seed-asset units).
    #[serde(with = "units")]
    pub fees: u128,
    /// Traced value in branches below the minimum (seed-asset units).
    #[serde(with = "units")]
    pub below_threshold: u128,
    /// Credits the outflows needed that the histories did not show (rewards, withdrawals):
    /// counted as untraced funds; listed so it is visible.
    pub shortfalls: u32,
    /// Allocation corrections that could not be taken back: what addresses sent on beyond
    /// what their traced inflows carry in the end (a branch already followed got less on a
    /// later replay), so leads + fees + small branches = seed amount + this, exactly (not
    /// under Poison).
    #[serde(with = "units")]
    pub over_allocated: u128,
    pub budget_exhausted: bool,
    /// Swaps decoded: distinct (transaction, address, contract), however many traced parts
    /// passed through each.
    pub swaps: u32,
    /// Addresses whose ether their source does not list (paid by contracts on Arbitrum and
    /// OP Mainnet) was placed by their balance at blocks (ADR-0026): forward, what is none of
    /// the traced funds counts as untraced inflows there; backward, each placed piece is a
    /// source that is not followed.
    #[serde(default)]
    pub unlisted_placed: u32,
}

/// A branch smaller than the minimum, not followed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSmallBranch {
    pub tx_hash: String,
    /// Sender and recipient of the transfer, in both directions (backward, `from` is the
    /// source the branch would continue to).
    pub from: Address,
    pub to: Address,
    pub asset: Asset,
    /// Traced share of the transfer, in `asset`.
    #[serde(with = "units")]
    pub amount: u128,
    /// The same share in the seed asset (what the accounting counts).
    #[serde(with = "units")]
    pub seed_equivalent: u128,
    pub hop: u32,
    /// Set when the share is an allocation (see [`AccountLead::mixed_in`]).
    pub mixed_in: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTraceReport {
    pub chain: Chain,
    pub direction: Direction,
    /// "txhash → address (asset)".
    pub seed: String,
    pub seed_asset: Asset,
    #[serde(with = "units")]
    pub seed_amount: u128,
    /// The seed transfer as on chain: who sent it, when, and its whole amount (the traced
    /// `seed_amount` is less when continuing with a share).
    pub seed_tx: String,
    pub seed_from: Address,
    pub seed_to: Address,
    pub seed_time: Option<u64>,
    #[serde(with = "units")]
    pub seed_transfer_amount: u128,
    /// A trace from several starts (ADR-0095): every start in the order given, the first
    /// included; `seed_tx`, `seed_from`, `seed_to` and `seed_time` are then the first one's
    /// and `seed_transfer_amount` the sum of all. Empty in a trace from one start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<AccountStartTransfer>,
    #[serde(with = "units")]
    pub min_amount: u128,
    pub config: AccountTraceConfig,
    pub allocation: String,
    pub leads: Vec<AccountLead>,
    pub flows: Vec<AccountFlow>,
    pub labels_seen: Vec<LabelSeen>,
    pub stats: AccountTraceStats,
    #[serde(default)]
    pub small_branches: Vec<AccountSmallBranch>,
    /// Addresses with more movements than the trace reads that it followed all the same: the
    /// traced funds had left again within the first of them (TRACING.md §4.5 rule 4c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub read_in_part: Vec<ReadInPart>,
}

/// One history read in part and replayed ([`AccountTraceReport::read_in_part`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadInPart {
    pub address: Address,
    pub asset: Asset,
    /// The movements replayed, oldest first, and the time of the last of them.
    pub movements: u32,
    pub last_time: u64,
    /// The seed equivalent still there after them, counted below the minimum.
    #[serde(with = "units")]
    pub left: u128,
}

impl AccountTraceReport {
    /// Seed-asset units accounted for: leads + fees + small branches (equal to the seed
    /// amount, plus `over_allocated` and except under the Poison rule).
    pub fn accounted(&self) -> u128 {
        // Stops at the largest number (TRACING.md §5.1), never wraps.
        self.leads
            .iter()
            .map(|l| l.seed_equivalent)
            .chain([self.stats.fees, self.stats.below_threshold])
            .fold(0, u128::saturating_add)
    }
}
