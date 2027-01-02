//! Trace configuration and results.

use ct_core::{Address, Claim, Confidence, EntityCategory};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// Where did the funds go?
    Forward,
    /// Where did the funds come from?
    Backward,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceConfig {
    pub direction: Direction,
    /// Maximum transactions between the seed and a lead.
    pub max_hops: u32,
    /// Maximum distinct transactions fetched (keeps free APIs happy and runs bounded).
    pub max_txs: u32,
    /// Branches smaller than this (sats) are not followed. `None`: see
    /// [`crate::btc::default_min_amount`] (0.1% of the seed amount, at least 1,000 sats).
    pub min_amount: Option<u64>,
    /// Look up activity of addresses the funds reach, to detect busy service wallets.
    pub check_addresses: bool,
    /// Stop at services detected with at least this confidence.
    pub stop_confidence: Confidence,
    /// Continue an earlier trace: follow only this many sats of the seed output(s), the share
    /// that came from the earlier trace (split pro-rata over several seed outputs).
    #[serde(default)]
    pub seed_share: Option<u64>,
    /// Continue an earlier trace whose funds were already mixed in this transaction: the new
    /// trace's amounts are allocations from the start.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Continue an earlier trace: that trace's seed, kept for the record so exports can be
    /// followed back to it. It does not change what is traced.
    #[serde(default)]
    pub continued_from: Option<String>,
    /// Trace as the chain stood at this block (a saved trace re-run at its recorded tip):
    /// spends in later blocks, or not yet confirmed, are ignored, so a coin spent after it
    /// is at rest. The seed must be confirmed at or below it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_height: Option<u64>,
    /// Peel-chain steps followed outside the transaction budget at most. `None`:
    /// [`crate::btc::MAX_CHAIN_TXS`]. Short traces (ADR-0035) set it small, so a trace that
    /// meets a long peel chain stays short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_chain_steps: Option<u32>,
    /// Name a payment's change by the score card where it can be read (TRACING.md §3.2,
    /// ADR-0123), which reads the two addresses paid and what spent the outputs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub change_card: bool,
    /// Forward: count the receivers of a wallet's payments over a run of them (TRACING.md
    /// §3.4b, ADR-0156), which reads up to [`ct_heuristics::btc::batch_chain::BATCH_RUN_STEPS`]
    /// payments past the one that spent the coin.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub batch_runs: bool,
    /// Forward: name the wallet that spent a coin by the company its change goes home to
    /// (TRACING.md §3.4c, ADR-0181), which reads up to
    /// [`ct_heuristics::btc::change_home::HOME_READS`] answers for a payment.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub change_home: bool,
    /// Forward: labels beside a start address do not end the trace there (TRACING.md §2, ADR-0162):
    /// the person was shown that end and asked to go on through the service.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub past_start: bool,
}

/// Steps a trace forward follows, and transactions it may read, unless set. 200 wallets were traced
/// at 8, 12, 16 and 24 steps: at 12 more of the money reached a named exchange and hardly more of it
/// a wrong one; what 16 added was under the mark set beforehand (ADR-0178, MEASURED.md §4).
pub const MAX_HOPS_FORWARD: u32 = 12;
pub const MAX_TXS_FORWARD: u32 = 150;
/// The same for a trace back: there 12 steps brought too many wrong names for what they found.
pub const MAX_HOPS_BACKWARD: u32 = 8;
pub const MAX_TXS_BACKWARD: u32 = 100;

/// Forward, with the usual limits of that direction. A trace back takes its own
/// ([`TraceConfig::usual_hops`], [`TraceConfig::usual_txs`]).
impl Default for TraceConfig {
    fn default() -> Self {
        TraceConfig {
            direction: Direction::Forward,
            max_hops: MAX_HOPS_FORWARD,
            max_txs: MAX_TXS_FORWARD,
            min_amount: None,
            check_addresses: true,
            stop_confidence: Confidence::Medium,
            seed_share: None,
            mixed_in: None,
            continued_from: None,
            as_of_height: None,
            max_chain_steps: None,
            change_card: false,
            batch_runs: false,
            change_home: false,
            past_start: false,
        }
    }
}

/// Transactions a trace from several payments may read for each payment after the first, beside
/// the budget of a trace from one (ADR-0178): each start's own transaction counts in the budget,
/// so with a hundred payments nothing would be left to follow them with.
pub const TXS_PER_FURTHER_START: u32 = 50;

impl TraceConfig {
    /// The steps a trace in this direction follows, unless set.
    pub fn usual_hops(direction: Direction) -> u32 {
        match direction {
            Direction::Forward => MAX_HOPS_FORWARD,
            Direction::Backward => MAX_HOPS_BACKWARD,
        }
    }

    /// The transaction budget of a trace in this direction from this many starts, unless one is set.
    pub fn usual_txs(direction: Direction, starts: usize) -> u32 {
        let further = u32::try_from(starts.saturating_sub(1)).unwrap_or(u32::MAX);
        let one = match direction {
            Direction::Forward => MAX_TXS_FORWARD,
            Direction::Backward => MAX_TXS_BACKWARD,
        };
        one.saturating_add(further.saturating_mul(TXS_PER_FURTHER_START))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", content = "detail", rename_all = "snake_case")]
pub enum StopReason {
    HopLimit,
    Budget,
    Error(String),
    /// The user stopped the trace before this branch was followed.
    Stopped,
    /// Ether moved at the address that the data source does not list (an account chain
    /// without internal transfers, ADR-0026), or the native coin moved between it and
    /// something that is not an address (a Tron Bancor exchange, ADR-0039): its history
    /// cannot be replayed.
    Unlisted(String),
    /// A trace from several starts (ADR-0095): this part reached a coin or transfer that is
    /// itself a start of the trace, which is traced in full from there. Followed from there,
    /// never twice.
    AtStart,
}

impl StopReason {
    /// The address is too busy to read whole: a limit of the trace, met as it should be, not a
    /// read that failed (a retry gives the same).
    pub fn is_history_limit(&self) -> bool {
        matches!(self, StopReason::Error(e) if e.ends_with(HISTORY_LIMIT_END))
    }
}

/// How the reason of a stop at the history limit ends.
pub(crate) const HISTORY_LIMIT_END: &str = "; raise the history limit";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LeadKind {
    /// Funds reached a labelled or behaviourally detected service, mixer, etc.
    Endpoint,
    /// Funds are sitting unspent.
    AtRest,
    /// Funds were newly mined (backward traces).
    Mined,
    /// Funds were destroyed: sent to the zero address (account-chain forward traces).
    Burned,
    /// Tracing stopped before reaching an endpoint.
    Unexplored { stop: StopReason },
}

/// Where traced funds ended up (forward) or came from (backward).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lead {
    pub kind: LeadKind,
    /// One-line description, e.g. "Likely service: deposit swept with 70 other addresses".
    pub title: String,
    pub category: Option<EntityCategory>,
    pub address: Option<Address>,
    /// The traced address next to this lead on the path: where the funds were just before
    /// reaching it (forward) or just after leaving it (backward). Used to draw the graph.
    #[serde(default)]
    pub via: Option<Address>,
    /// Transaction where the lead was found. For funds at rest and branches not followed:
    /// the transaction that created the coin (`txid:vout`); for endpoints found by an
    /// address: the transaction that paid it (on the route in `path`; an endpoint reached by
    /// several transfers has all of them in the flows); for endpoints found by a
    /// transaction's shape (CoinJoin, service sweep or payout): that transaction.
    pub txid: Option<String>,
    /// Output of `txid` holding the funds, when the lead is one coin (at rest, not followed).
    #[serde(default)]
    pub vout: Option<u32>,
    /// Transaction where the traced funds on the way here were first mixed with other funds.
    /// From there on amounts are a pro-rata share (an allocation under the rule recorded with
    /// the trace, not an on-chain fact). `None`: the amount moved here unmixed.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Traced amount reaching this lead, in base units.
    pub amount: u64,
    /// How much of `amount` is traced funds whatever the allocation: the lower bound
    /// (`docs/TRACING.md` §5). Equal to `amount` when the funds were never mixed; below it
    /// after mixing by at most the other funds that could have reached here (a little after
    /// dust). Backward: `amount` when unmixed, else 0. Missing in reports from before it
    /// existed: 0 (read as no bound).
    #[serde(default)]
    pub certain: u64,
    /// Block time (Unix seconds) when funds first reached it.
    pub first_time: Option<u64>,
    /// Fewest hops from the seed.
    pub hops: u32,
    /// Weakest of the path and the lead's own claim.
    pub confidence: Confidence,
    /// Why we believe what the lead says.
    pub claim: Claim,
    /// Transactions from the seed to the lead (first path found).
    pub path: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum FlowRole {
    /// Believed to stay with the same owner (change output).
    Change {
        confidence: Confidence,
        /// What picked this output: the change signals that voted for it (`TRACING.md`
        /// §3.2), or how a CoinJoin participant's change was matched by amount (§3.3).
        /// Empty in traces saved before it was recorded.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        evidence: Vec<String>,
    },
    /// Went to another party, as far as we can tell.
    Payment,
    /// Backward step: an input that funded the transaction.
    Source,
}

/// One hop of traced value: an edge for the graph view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Flow {
    pub txid: String,
    pub hop: u32,
    pub time: Option<u64>,
    pub from: Option<Address>,
    pub to: Option<Address>,
    /// The coins (`txid:vout`) the funds moved from and to, so outputs without an address
    /// (P2PK, bare multisig) can be followed from one transfer to the next.
    #[serde(default)]
    pub from_coin: Option<String>,
    #[serde(default)]
    pub to_coin: Option<String>,
    // A coin reference without ":vout" stands for a whole transaction (e.g. funds entering a
    // CoinJoin, or leaving a service's payout): the graph draws it as the transaction.
    /// Transaction where the traced funds on this transfer were first mixed with others (its
    /// amount is then a pro-rata share). `None`: unmixed.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Traced amount on this edge (not the full output value), base units.
    pub amount: u64,
    pub role: FlowRole,
    /// The transaction is a peel-chain step.
    pub peel: bool,
    /// Shape of the transaction when notable (e.g. "batch payout to 24 addresses").
    pub note: Option<String>,
}

/// A labelled address the funds passed through without the trace stopping there (label
/// below the stop confidence, or a category that is not an endpoint).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelSeen {
    pub address: Address,
    pub entity: String,
    pub category: EntityCategory,
    pub claim: Claim,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TraceStats {
    pub txs_examined: u32,
    pub addresses_checked: u32,
    /// Traced value spent on fees (forward), and what rounding the pro-rata shares lost (both
    /// directions; backward only rounding, a few base units).
    pub fees: u64,
    /// Traced value in branches below the minimum amount.
    pub below_threshold: u64,
    pub peel_steps: u32,
    pub budget_exhausted: bool,
    /// Address checks that failed (data source error): those branches are "not followed:
    /// data error", never silently treated as plain addresses.
    #[serde(default)]
    pub address_checks_failed: u32,
    /// Address checks skipped because their budget was used up (only labels and checks
    /// already made were used there).
    #[serde(default)]
    pub address_checks_skipped: u32,
    /// Transactions at the start whose inputs could not all be read to check them (their
    /// age, whether they came out of CoinJoins, who funded them): a data source error, or past
    /// the allowance for transactions read only to look at. Nothing at the start is a service
    /// stop, so it is followed anyway, and its edges' note says what could not be checked.
    /// Elsewhere such a failure stops the branch ("not followed"), so it is not counted here.
    #[serde(default)]
    pub start_input_checks_failed: u32,
    /// Transactions fetched to follow peel chains along their change: outside the
    /// transaction budget (up to `MAX_CHAIN_TXS`), included in `txs_examined`.
    #[serde(default)]
    pub chain_txs: u32,
}

/// A branch smaller than the minimum, not followed (`docs/TRACING.md` §1.3). The largest
/// are listed so they can be picked up with their own trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmallBranch {
    /// Forward: the coin (`txid:vout`). Backward: the output of `txid` whose funding was not
    /// followed further back.
    pub txid: String,
    pub vout: Option<u32>,
    pub address: Option<Address>,
    /// Traced amount (sats).
    pub amount: u64,
    pub hop: u32,
    /// Mixing on the way there (amount is then a pro-rata share).
    pub mixed_in: Option<String>,
}

/// How many small branches a report lists (largest first); the rest are only counted.
pub const SMALL_BRANCHES_LISTED: usize = 200;

/// One output of the seed transaction included in the trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedOutput {
    pub txid: String,
    pub vout: u32,
    pub address: Option<Address>,
    /// The output's on-chain value (sats).
    pub amount: u64,
    pub time: Option<u64>,
    /// The part of it that is traced (less than `amount` when continuing with a share; 0 in
    /// reports made before this field existed, where every seed output has 0: then read as
    /// `amount`).
    #[serde(default)]
    pub traced: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceReport {
    pub direction: Direction,
    pub seed: String,
    pub seed_amount: u64,
    /// The outputs the trace started from (forward) or whose funding it traced (backward).
    #[serde(default)]
    pub seed_outputs: Vec<SeedOutput>,
    /// Allocation rule for mixed funds (`docs/TRACING.md` §5).
    pub allocation: String,
    pub min_amount: u64,
    pub config: TraceConfig,
    /// Sorted by amount, largest first.
    pub leads: Vec<Lead>,
    pub flows: Vec<Flow>,
    /// Labelled addresses passed through (not endpoints).
    pub labels_seen: Vec<LabelSeen>,
    pub stats: TraceStats,
    /// The largest branches under the minimum (at most [`SMALL_BRANCHES_LISTED`]).
    #[serde(default)]
    pub small_branches: Vec<SmallBranch>,
}

impl TraceReport {
    /// Amount accounted for by leads, fees and dust. Equals `seed_amount` by construction.
    pub fn accounted(&self) -> u64 {
        let leads = self.leads.iter().map(|l| l.amount);
        leads
            .chain([self.stats.fees, self.stats.below_threshold])
            .fold(0, u64::saturating_add)
    }
}

/// Progress snapshot for UIs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub txs_examined: u32,
    pub pending: usize,
    pub leads: usize,
    /// "Verify facts" only: the kind of fact being checked now (`None` in a trace).
    pub checking: Option<CheckStep>,
    /// Account traces: what is being read now, sent as each request starts, so a page can
    /// show it while a slow request runs (a busy address's history takes many pages:
    /// a count that stays at 0 looks like a hang). `None` in Bitcoin traces and checks.
    pub reading: Option<Reading>,
    /// "Verify facts" only: the time left, in seconds, reckoned from the work done so far and
    /// the work left (ADR-0093). `None` in traces.
    pub seconds_left: Option<u64>,
    /// "Verify facts" only: how much of the work is done, 0 to 100; it never goes back.
    pub percent: Option<u8>,
    /// "Verify facts" only: nothing has moved for a while, because this source has not
    /// answered. The time left is then the last one reckoned while it did.
    pub waiting: Option<Waiting>,
    /// Bitcoin traces only: how many more transactions may be read ([`StillToRead`]).
    pub to_read: Option<StillToRead>,
    /// Account traces only: how many of the wallets reached so far are done.
    pub wallets: Option<WalletsDone>,
}

/// The wallets a running account trace has reached, and how many of them it is done with. Most
/// are settled by a look at how busy they are and never have a history read, so the count of
/// histories alone stood at 1 for a minute while ten wallets were checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalletsDone {
    pub checked: usize,
    pub known: usize,
}

/// What a running Bitcoin trace may still read, at most. A long chain of payments is read
/// outside the limit the user set, under one of its own, so that limit alone is no bound (a
/// page once said "it stops at 100" at 207).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StillToRead {
    /// Under the limit on transactions.
    pub budget: u32,
    /// Along chains of payments, outside it.
    pub chain: u32,
    /// Whether such a chain is being followed now; if not, `chain` is needed only when one
    /// turns up.
    pub on_chain: bool,
}

/// The source a check waits for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// Its name ("TronGrid").
    pub source: String,
    /// Seconds since it was asked.
    pub seconds: u64,
}

/// What a running account trace is reading now: the request that has started and not yet
/// answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reading {
    /// One page of an address's history of an asset, counted from 1 within this reading of
    /// it.
    History {
        address: String,
        /// The asset's symbol, as the trace knows it.
        asset: String,
        page: u32,
        /// Movements read on the pages before this one, and how many are read at most before
        /// the address counts as too busy to follow: what is left is bounded, and a page says so.
        movements: u32,
        most: u32,
    },
    /// One transaction: the seed's, a swap's or a bridge deposit's.
    Transaction { hash: String },
    /// An address's facts: whether it is a contract, how many transactions it has.
    Address { address: String },
    /// An address's native balance at some blocks (to place ether its history does not list,
    /// ADR-0026).
    Balances { address: String },
    /// The trace is done; the last lookups for its result run (bridge arrivals on other
    /// chains, the look-alike check of the start address).
    Finishing,
}

/// The kind of fact "Verify facts" is checking, so a page can say what it waits on: one
/// busy address's activity count can take minutes (ADR-0024: the count is paged through).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStep {
    Transactions,
    Spends,
    Addresses,
    Balances,
    Histories,
    /// The end of the check: facts a source did not answer for are asked once more, after a
    /// pause (ADR-0093).
    SecondTry,
}
