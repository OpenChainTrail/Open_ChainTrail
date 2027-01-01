//! The table "Every threshold in one table" of `docs/TRACING.md`, written from the constants the
//! engine decides by. The test fails when the document differs from the code, and when a new
//! numeric constant of the heuristics or the trace engine has no row.
//! `CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds` rewrites the table.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ct_core::claim::{HIGH_SCORE, MEDIUM_SCORE};
use ct_heuristics::account::connect::{CONNECT_GIVER_MAX_PER_DAY, CONNECT_GIVER_MAX_TXS};
use ct_heuristics::account::*;
use ct_heuristics::bridgers::*;
use ct_heuristics::btc::batch_chain::*;
use ct_heuristics::btc::change::*;
use ct_heuristics::btc::change_card::*;
use ct_heuristics::btc::change_home::*;
use ct_heuristics::btc::coinjoin::*;
use ct_heuristics::btc::connect::web::{
    CONNECT_CHANGE_MAX_GROUP, CONNECT_OUT_MAX_MEMBERS, CONNECT_WAY_MAX_COST,
};
use ct_heuristics::btc::connect::*;
use ct_heuristics::btc::deposit::*;
use ct_heuristics::btc::dormancy::*;
use ct_heuristics::btc::payout_chain::*;
use ct_heuristics::btc::service::*;
use ct_heuristics::btc::shape::*;
use ct_heuristics::btc::split::*;
use ct_heuristics::btc::swap_vault::*;
use ct_heuristics::fee_payer::*;
use ct_heuristics::listed_swap::*;
use ct_heuristics::lookalike::*;
use ct_heuristics::own_address::*;
use ct_heuristics::own_wallet::*;
use ct_heuristics::payout_match::*;
use ct_heuristics::pays_into::*;
use ct_heuristics::relay::*;
use ct_heuristics::whose::*;

use crate::account::engine::{
    ACCOUNT_CHECKS_PER_ADDRESS, IN_PART_LIMITS, REPLAYS_PER_ADDRESS, SELF_TRANSFER_ROOM,
};
use crate::account::report::{ADDRESSES_PER_FURTHER_START, AccountTraceConfig};
use crate::account::{MAX_BALANCE_READS, SWAP_DUST_PER_WHOLE};
use crate::btc::change::CHANGE_PAGE;
use crate::btc::*;
use crate::report::{
    MAX_HOPS_BACKWARD, MAX_HOPS_FORWARD, MAX_TXS_BACKWARD, MAX_TXS_FORWARD, SMALL_BRANCHES_LISTED,
    TXS_PER_FURTHER_START,
};
use crate::rules::*;

const BEGIN: &str = "<!-- thresholds: written by a test (CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds); do not edit by hand -->\n";
const END: &str = "<!-- /thresholds -->";

/// The page a limit of the Bitcoin trace is described on; "§4.5" for the account trace's.
const BITCOIN_STEPS: &str = "bitcoin";

struct Row {
    name: &'static str,
    value: String,
    /// The constant's name, or `Type::field` for a trace's default setting.
    constant: &'static str,
    /// A section number of TRACING.md ("3.2") or [`BITCOIN_STEPS`].
    section: &'static str,
}

/// A row of the table: its value is always made from the constant itself.
macro_rules! row {
    ($name:literal, $c:ident, $section:expr) => {
        row!($name, $c, |v| n(v as u64), $section)
    };
    ($name:literal, $c:ident, |$v:ident| $value:expr, $section:expr) => {{
        let $v = $c;
        Row {
            name: $name,
            value: $value,
            constant: stringify!($c),
            section: $section,
        }
    }};
}

#[allow(clippy::too_many_lines, reason = "one table, a row per constant")]
fn groups() -> Vec<(&'static str, Vec<Row>)> {
    let account_default = AccountTraceConfig::default();
    let setting = |name, value, constant, section| Row {
        name,
        value,
        constant,
        section,
    };
    let coin = 100_000_000u64;
    vec![
        (
            "Confidence",
            vec![
                row!(
                    "Lowest score that is High",
                    HIGH_SCORE,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
                row!(
                    "Lowest score that is Medium",
                    MEDIUM_SCORE,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
            ],
        ),
        (
            "Bitcoin: limits of a trace",
            vec![
                row!(
                    "Steps from the start, unless set",
                    MAX_HOPS_FORWARD,
                    BITCOIN_STEPS
                ),
                row!(
                    "Steps from the start of a trace back, unless set",
                    MAX_HOPS_BACKWARD,
                    BITCOIN_STEPS
                ),
                row!(
                    "Transactions read, unless set",
                    MAX_TXS_FORWARD,
                    BITCOIN_STEPS
                ),
                row!(
                    "Transactions read by a trace back, unless set",
                    MAX_TXS_BACKWARD,
                    BITCOIN_STEPS
                ),
                row!(
                    "Transactions more for each payment after the first, traced together",
                    TXS_PER_FURTHER_START,
                    BITCOIN_STEPS
                ),
                setting(
                    "Smallest branch followed, unless set",
                    format!(
                        "{}% of the traced amount, at least {} sats (under {} sats: {}%)",
                        pct(default_min_amount(coin) as f64 * 100.0 / coin as f64),
                        n(default_min_amount(100_000)),
                        n(100_000),
                        pct(default_min_amount(50_000) as f64 * 100.0 / 50_000.0)
                    ),
                    "btc::default_min_amount",
                    BITCOIN_STEPS,
                ),
                row!(
                    "Peel-chain steps followed outside the budget",
                    MAX_CHAIN_TXS,
                    BITCOIN_STEPS
                ),
                row!(
                    "Address look-ups per transaction of the budget",
                    ADDRESS_CHECKS_PER_TX,
                    BITCOIN_STEPS
                ),
                row!(
                    "Branches cut by the budget listed one per coin",
                    MAX_BUDGET_LEADS,
                    BITCOIN_STEPS
                ),
                row!(
                    "Small branches a report lists (accounts too)",
                    SMALL_BRANCHES_LISTED,
                    BITCOIN_STEPS
                ),
                row!(
                    "Starts one trace takes (accounts too)",
                    MAX_STARTS,
                    BITCOIN_STEPS
                ),
            ],
        ),
        (
            "Bitcoin: change detection",
            vec![
                row!(
                    "Weight: address reuse",
                    W_ADDRESS_REUSE,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
                row!(
                    "Weight: script type",
                    W_SCRIPT_TYPE,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
                row!(
                    "Weight: round payment",
                    W_ROUND_PAYMENT,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
                row!(
                    "Weight: optimal change",
                    W_OPTIMAL_CHANGE,
                    |v| format!("{v:.2}"),
                    "3.2"
                ),
                row!(
                    "Trailing zeros (in sats) that make an amount round, at least",
                    ROUND_MIN_ZEROS,
                    "3.2"
                ),
                row!(
                    "Trailing zeros of an amount that is not round, at most",
                    NOT_ROUND_MAX_ZEROS,
                    "3.2"
                ),
            ],
        ),
        (
            "Bitcoin: CoinJoins",
            vec![
                row!(
                    "Whirlpool-style: inputs, at least",
                    WHIRLPOOL_MIN_INPUTS,
                    "3.3"
                ),
                row!(
                    "Whirlpool-style: inputs, at most",
                    WHIRLPOOL_MAX_INPUTS,
                    "3.3"
                ),
                row!(
                    "Whirlpool pool amounts",
                    WHIRLPOOL_POOLS,
                    |v| format!("{} sats", list(&v)),
                    "3.3"
                ),
                row!(
                    "WabiSabi: inputs and outputs, each at least",
                    WABISABI_MIN_IO,
                    "3.3"
                ),
                row!(
                    "WabiSabi: outputs of standard amounts, at least",
                    WABISABI_MIN_STD_SHARE,
                    |v| format!("{}%", pct(v * 100.0)),
                    "3.3"
                ),
                row!(
                    "Smallest standard amount",
                    STANDARD_MIN_SATS,
                    |v| format!("{} sats", n(v)),
                    "3.3"
                ),
                row!(
                    "Generic: equal outputs, at least (Medium)",
                    GENERIC_MIN_EQUAL,
                    "3.3"
                ),
                row!("Generic: equal outputs for High", GENERIC_HIGH_EQUAL, "3.3"),
                row!(
                    "Generic: inputs per equal output, at most",
                    GENERIC_MAX_INPUTS_PER_EQUAL,
                    "3.3"
                ),
                row!("Chip split: equal chips, at least", CHIP_MIN_COUNT, "3.3"),
                row!(
                    "Equal outputs at separate addresses, at least",
                    SEPARATE_OWNERS_PCT,
                    |v| format!("{v}%"),
                    "3.3"
                ),
                row!(
                    "Change matched by amount: tolerance, share of the equal amount",
                    CHANGE_MATCH_TOLERANCE_PCT,
                    |v| format!("{v}%"),
                    "3.3"
                ),
                row!(
                    "Change matched by amount: tolerance if that is more",
                    CHANGE_MATCH_MIN_SATS,
                    |v| format!("{} sats", n(v)),
                    "3.3"
                ),
                row!(
                    "Whirlpool Tx0: premix over the pool amount, at most",
                    TX0_MAX_PREMIX_OVER_POOL_PCT,
                    |v| format!("{v}%"),
                    "3.3"
                ),
                row!(
                    "Whirlpool Tx0: other outputs, at most",
                    TX0_MAX_OTHER_OUTPUTS,
                    "3.3"
                ),
                row!(
                    "Whirlpool Tx0: coordinator's fee, full or with a discount code",
                    TX0_FEE_DIVISORS,
                    |v| v
                        .map(|d| format!("{}%", pct(100.0 / d as f64)))
                        .join(" or "),
                    "3.3"
                ),
                row!(
                    "Whirlpool Tx0: High only before",
                    TX0_COORDINATOR_END,
                    |v| ct_core::time::format_utc(v)[..10].to_string(),
                    "3.3"
                ),
            ],
        ),
        (
            "Bitcoin: services by behaviour",
            vec![
                row!(
                    "Busy address, Medium: transactions, at least",
                    SERVICE_MEDIUM_TXS,
                    "3.3a"
                ),
                row!(
                    "Busy address, Medium: spent outputs, at least",
                    SERVICE_MEDIUM_SPENDS,
                    "3.3a"
                ),
                row!(
                    "Busy address, High: transactions, at least",
                    SERVICE_HIGH_TXS,
                    "3.3a"
                ),
                row!(
                    "Busy address, High: spent outputs, at least",
                    SERVICE_HIGH_SPENDS,
                    "3.3a"
                ),
                row!(
                    "Consolidation, Low: input addresses, at least",
                    CONSOLIDATION_MIN_INPUTS,
                    "3.3a"
                ),
                row!(
                    "Consolidation, Medium: input addresses, at least",
                    CONSOLIDATION_SERVICE_INPUTS,
                    "3.3a"
                ),
                row!(
                    "Input addresses per recipient, with more than two recipients",
                    SPEND_INPUTS_PER_RECIPIENT,
                    "3.3a"
                ),
                row!(
                    "Batch payout, Low: output addresses, at least",
                    BATCH_MIN_OUTPUTS,
                    "3.3a"
                ),
                row!(
                    "Batch payout, Medium: output addresses, at least",
                    BATCH_SERVICE_OUTPUTS,
                    "3.3a"
                ),
                row!(
                    "Batch payout, High: output addresses, at least",
                    BATCH_HIGH_OUTPUTS,
                    "3.3a"
                ),
                row!(
                    "Start address in a named service's sweep: other swept addresses with its label, at least",
                    START_WALLET_LABELLED_MIN,
                    BITCOIN_STEPS
                ),
                row!(
                    "Deposit address named by what is spent with it: other addresses with the service's label, at least",
                    DEPOSIT_NAMED_BY_ADDRESSES,
                    "3.3a"
                ),
                row!(
                    "Deposit address named by a wallet with a High label: payments out that paid it, at least",
                    DEPOSIT_NAMED_BY_SPENDS,
                    "3.3a"
                ),
                row!(
                    "Named from an address spent with it: outputs of one value, fewer than",
                    SAME_WALLET_EQUAL_OUTPUTS,
                    BITCOIN_STEPS
                ),
                row!(
                    "Inputs of a transaction sampled, the largest",
                    SAMPLE_INPUTS,
                    "3.3a"
                ),
                row!(
                    "Old coins: unspent for more than",
                    DORMANT_AFTER_DAYS,
                    |v| format!("{v} days"),
                    "3.3a"
                ),
                row!(
                    "Merged mixed coins: inputs, at least",
                    POSTMIX_MIN_INPUTS,
                    "3.3a"
                ),
                row!(
                    "Merged mixed coins: inputs of standard amounts, at least",
                    POSTMIX_STANDARD_PCT,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "Merged mixed coins: sampled inputs made by CoinJoins, at least",
                    POSTMIX_FROM_COINJOIN_PCT,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "A chosen amount is a multiple of",
                    CHOSEN_AMOUNT_UNIT,
                    |v| format!("{} sats", n(v)),
                    "3.3a"
                ),
                row!(
                    "Regathered coins: sampled inputs funded by one address, at least",
                    REGATHER_MIN_FUNDED,
                    "3.3a"
                ),
                row!(
                    "Regathered coins: the same as a share of the sample, at least",
                    REGATHER_FUNDED_PCT,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "Newly mined coins: transactions sampled, at least",
                    MINED_MIN_SAMPLED,
                    "3.3"
                ),
                row!(
                    "Newly mined coins, High: share of the input value sampled, at least",
                    MINED_HIGH_COVERAGE_PCT,
                    |v| format!("{v}%"),
                    "3.3"
                ),
            ],
        ),
        (
            "Bitcoin: deposit addresses",
            vec![
                row!(
                    "Transactions before its history is read, at least",
                    DEPOSIT_MIN_TXS,
                    "3.3a"
                ),
                row!(
                    "Transactions that make a history page full",
                    DEPOSIT_PAGE_FULL,
                    "3.3a"
                ),
                row!("Payments in, at least", DEPOSIT_MIN_RECEIPTS, "3.3a"),
                row!(
                    "Different sets of senders, at least",
                    DEPOSIT_MIN_SENDER_SETS,
                    "3.3a"
                ),
                row!(
                    "Spends for payments in, at least",
                    DEPOSIT_SPENDS_PER_RECEIPTS,
                    |v| format!("{} for {}", v.0, v.1),
                    "3.3a"
                ),
                row!(
                    "Its coins in one spend, at most",
                    DEPOSIT_MAX_COINS_PER_SPEND,
                    "3.3a"
                ),
                row!(
                    "Other addresses in a shared spend, at least",
                    DEPOSIT_OTHER_INPUTS,
                    "3.3a"
                ),
                row!(
                    "Shared spends among its spends, at least",
                    DEPOSIT_CO_SPENT_PERCENT,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "Swept soon means within",
                    DEPOSIT_SWEPT_WITHIN_DAYS,
                    |v| format!("{v} days"),
                    "3.3a"
                ),
                row!(
                    "Payments swept soon, at least",
                    DEPOSIT_SWEPT_PERCENT,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "Busy address that hands everything on: spent outputs of its transactions, at least",
                    HANDED_ON_SPENT_FROM,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "The same, at most",
                    HANDED_ON_SPENT_TO,
                    |v| format!("{v}%"),
                    "3.3a"
                ),
                row!(
                    "The same: payments out on its newest page, at least",
                    HANDED_ON_MIN_SPENDS,
                    "3.3a"
                ),
                row!(
                    "The same: of them to the company's account at another exchange, at least",
                    HANDED_ON_TO_ACCOUNT,
                    "3.3a"
                ),
                row!(
                    "Busy address swept with others: payments out on its newest page, at least",
                    BUSY_SWEPT_MIN_SPENDS,
                    "3.3a"
                ),
                row!(
                    "Wallet that pays in batches: coins one payment spends, at most",
                    BATCH_RUN_MAX_INPUTS,
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches: addresses one payment pays, change included, at least",
                    BATCH_RUN_MIN_OUTPUTS,
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches: the next payment follows within",
                    BATCH_RUN_WITHIN,
                    |v| format!("{} hours", v / 3_600),
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches: payments read past the first, at most",
                    BATCH_RUN_STEPS,
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches: says nothing where this share of the amounts is equal, at least",
                    BATCH_RUN_EQUAL_PCT,
                    |v| format!("{v}%"),
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches: says nothing where this share of the addresses is of one type, at least",
                    BATCH_RUN_ONE_TYPE_PCT,
                    |v| format!("{v}%"),
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches, named by the payment that ends the run: share the change before it held, at least",
                    BATCH_END_CHANGE_PCT,
                    |v| format!("{v}%"),
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches, named by that payment: it follows within",
                    BATCH_END_WITHIN,
                    |v| format!("{} hours", v / 3_600),
                    "3.4b"
                ),
                row!(
                    "Wallet that pays in batches, not named by that payment: equal outputs in it, at least",
                    BATCH_END_EQUAL_OUTPUTS,
                    "3.4b"
                ),
                row!(
                    "Change that comes home: coins the first payment spends, unless all are of one address, at most",
                    HOME_MAX_INPUTS,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: addresses the first payment pays, at least",
                    HOME_MIN_PAID,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: or it pays one address a whole number of",
                    HOME_ROUND_UNIT,
                    |v| format!("{v} satoshis"),
                    "3.4c"
                ),
                row!(
                    "Change that comes home: and its change then is no whole number of",
                    HOME_ODD_UNIT,
                    |v| format!("{v} satoshis"),
                    "3.4c"
                ),
                row!(
                    "Change that comes home: such payments in a row, at most",
                    HOME_ROUND_RUN,
                    "3.4c"
                ),
                row!(
                    "Change that comes home, told by the fee rate: the next payment's differs by at most",
                    HOME_RATE_PERCENT,
                    |v| format!("{v}%"),
                    "3.4c"
                ),
                row!(
                    "The same: the payment's fee rate, at least",
                    HOME_RATE_LEAST,
                    |v| format!("{v} sat/vB"),
                    "3.4c"
                ),
                row!(
                    "The same: coins in the payment that gathers it, at most",
                    HOME_RATE_GATHERS,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: the change is spent within",
                    HOME_SPENT_WITHIN,
                    |v| format!("{} hours", v / 3_600),
                    "3.4c"
                ),
                row!(
                    "Change that comes home: payments out of the change alone that are followed, at most",
                    HOME_RUN_STEPS,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: payments read that made the other coins, at most",
                    HOME_COINS_READ,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: one of them was made within",
                    HOME_COINS_WITHIN,
                    |v| format!("{} hours", v / 3_600),
                    "3.4c"
                ),
                row!(
                    "Change that comes home: answers read for one payment, at most",
                    HOME_READS,
                    "3.4c"
                ),
                row!(
                    "Change that comes home: payments read in one trace, at most so many times its budget",
                    HOME_BUDGETS,
                    "3.4c"
                ),
                row!(
                    "Swap network's vault: noted payments out, at least",
                    VAULT_MIN_NOTED,
                    "3.8"
                ),
                row!(
                    "Swap network's vault: orders that name one network, at least",
                    VAULT_MIN_ORDERS,
                    "3.8"
                ),
                row!(
                    "Swap network's vault: Maya's among the orders that name either network, at least",
                    VAULT_MAYA_ORDERS_PERCENT,
                    |v| format!("{v}%"),
                    "3.8"
                ),
                row!(
                    "Swap network's vault: a stated block number and the network's own, apart at most",
                    VAULT_CLOCK_WITHIN,
                    |v| format!("{} blocks", n(v)),
                    "3.8"
                ),
            ],
        ),
        (
            "Bitcoin: round shares, peel and payout chains",
            vec![
                row!(
                    "Round share of the coins spent: the output is within",
                    SPLIT_TOLERANCE_MILLIONTHS,
                    |v| format!("{v} millionth of them"),
                    "3.2"
                ),
                row!(
                    "Round share: a multiple of",
                    SPLIT_STEP_PERCENT,
                    |v| format!("{v}%"),
                    "3.2"
                ),
                row!(
                    "Round share: not said where an output is a multiple of",
                    SPLIT_ROUND_SATS,
                    |v| format!("{} BTC", v as f64 / coin as f64),
                    "3.2"
                ),
                row!("Peel step: inputs, at most", PEEL_MAX_INPUTS, "3.4"),
                row!(
                    "Peel step: change is at least this many times the payment",
                    PEEL_CHANGE_MULTIPLE,
                    "3.4"
                ),
                row!(
                    "Payout chain: transactions in a row, at least",
                    PAYOUT_CHAIN_MIN_STEPS,
                    "3.4a"
                ),
                row!(
                    "Payout chain: time between two of them, at most",
                    PAYOUT_CHAIN_MAX_GAP_SECS,
                    |v| format!("{} minutes", v / 60),
                    "3.4a"
                ),
                row!(
                    "Payout chain: fee rates count as one within",
                    PAYOUT_CHAIN_FEE_RATE_PERCENT,
                    |v| format!("{v}%"),
                    "3.4a"
                ),
                row!(
                    "Payout chain: addresses a payment before the run gathers coins of, at least",
                    PAYOUT_CHAIN_JOINED_ADDRESSES,
                    |v| v.to_string(),
                    "3.4a"
                ),
                row!(
                    "Payout chain: share of the traced amount to be said, at least",
                    PAYOUT_CHAIN_MIN_SHARE_PERCENT,
                    |v| format!("{v}%"),
                    "3.4a"
                ),
            ],
        ),
        (
            "Ethereum, its rollups and Tron: limits of a trace",
            vec![
                setting(
                    "Steps from the start, unless set",
                    n(account_default.max_hops.into()),
                    "AccountTraceConfig::max_hops",
                    "4",
                ),
                setting(
                    "Address histories read, unless set",
                    n(account_default.max_addresses.into()),
                    "AccountTraceConfig::max_addresses",
                    "4",
                ),
                row!(
                    "Address histories more for each address paid after the first, traced together",
                    ADDRESSES_PER_FURTHER_START,
                    "4"
                ),
                setting(
                    "Movements read of one address, unless set",
                    n(account_default.max_history.into()),
                    "AccountTraceConfig::max_history",
                    "4",
                ),
                row!(
                    "Transfers past that number a source lists where the history is not read",
                    SELF_TRANSFER_ROOM,
                    "4"
                ),
                row!(
                    "Times that limit an address paid may count for its first movements to be read",
                    IN_PART_LIMITS,
                    "4"
                ),
                setting(
                    "Smallest branch followed, unless set",
                    format!(
                        "{}% of the traced amount",
                        pct(
                            crate::account::engine::default_min_amount(coin.into()) as f64 * 100.0
                                / coin as f64
                        )
                    ),
                    "account::engine::default_min_amount",
                    "4",
                ),
                row!(
                    "Address look-ups per address of the budget",
                    ACCOUNT_CHECKS_PER_ADDRESS,
                    "4.5"
                ),
                row!(
                    "Replays per address of the budget",
                    REPLAYS_PER_ADDRESS,
                    "4.5"
                ),
                row!(
                    "Balance reads to place one address's unlisted ether, at most",
                    MAX_BALANCE_READS,
                    "4.5"
                ),
                row!(
                    "Swap of several assets: a speck, left out, is less of a whole unit than one part in",
                    SWAP_DUST_PER_WHOLE,
                    "4.3"
                ),
            ],
        ),
        (
            "Ethereum, its rollups and Tron: services",
            vec![
                row!(
                    "Busy wallet, Medium: transactions or token transfers, at least",
                    ACCOUNT_SERVICE_MEDIUM,
                    "4"
                ),
                row!(
                    "Busy wallet, High: transactions or token transfers, at least",
                    ACCOUNT_SERVICE_HIGH,
                    "4"
                ),
                row!(
                    "Deposit address: left behind by a sweep, at most",
                    SWEEP_LEFTOVER_PER_MILLE,
                    |v| format!("{}%", pct(v as f64 / 10.0)),
                    "4.1"
                ),
                row!(
                    "Deposit address: ether a sweep may leave for later fees, a whole multiple of",
                    SWEEP_RESERVE_STEP,
                    |v| format!("{} ETH", v as f64 / 1e18),
                    "4.1"
                ),
                row!(
                    "Deposit address: ether left for later fees, at most",
                    SWEEP_RESERVE_MOST,
                    |v| format!("{} ETH", v as f64 / 1e18),
                    "4.1"
                ),
                row!(
                    "Deposit address, High: sweeps, at least",
                    DEPOSIT_HIGH_SWEEPS,
                    "4.1"
                ),
                row!(
                    "Deposit address, High: senders, at least",
                    DEPOSIT_HIGH_SENDERS,
                    "4.1"
                ),
                row!(
                    "Deposit address: collecting wallets without a label, at most",
                    DEPOSIT_MAX_UNLABELLED_COLLECTORS,
                    "4.1"
                ),
                row!(
                    "Deposit contract by its code: contracts seen paying, at least",
                    DEPOSIT_CODE_MIN_PAYING,
                    "4.1a"
                ),
                row!(
                    "Deposit contract by its code: of those, paying one service, at least",
                    DEPOSIT_CODE_SAME_SERVICE_PERCENT,
                    |v| format!("{v}%"),
                    "4.1a"
                ),
                row!(
                    "Deposit contract by its code, Medium: contracts seen paying, at least",
                    DEPOSIT_CODE_MEDIUM_PAYING,
                    "4.1a"
                ),
                row!(
                    "Possibly at an exchange: payments to its listed wallets, at least",
                    PAYS_INTO_MIN_PAYMENTS,
                    "4.7"
                ),
                row!(
                    "Possibly at an exchange: paid to anyone else, at most",
                    PAYS_INTO_ELSEWHERE_DIVISOR,
                    |v| format!("one part in {v}"),
                    "4.7"
                ),
                row!(
                    "Possibly at an exchange: share of the traced amount, at least",
                    PAYS_INTO_MIN_SHARE_PERCENT,
                    |v| format!("{v}%"),
                    "4.7"
                ),
                row!(
                    "Fees paid by a company's wallet: days a loan may lie outside its sightings, at most",
                    FEE_LENDER_GRACE_DAYS,
                    "4.13"
                ),
                row!(
                    "Fees paid by a company's wallet: addresses the end paid, at most",
                    FEE_PAYER_MAX_PAYEES,
                    "4.13"
                ),
                row!(
                    "Fees paid by a company's wallet, High: periods it was seen in, at least",
                    FEE_LENDER_HIGH_PERIODS,
                    "4.13"
                ),
                row!(
                    "Fees paid by a company's wallet: share of the traced amount, at least",
                    FEE_PAYER_MIN_SHARE_PERCENT,
                    |v| format!("{v}%"),
                    "4.13"
                ),
                row!(
                    "Swap service's payout: named at a chance of, at least",
                    PAYOUT_MATCH_CHANCE,
                    |v| format!("{:.0}%", v * 100.0),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: deposit worth, at least",
                    PAYOUT_MATCH_MIN_DOLLARS,
                    |v| format!("${v:.0}"),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: before the deposit, at most",
                    PAYOUT_MATCH_BEFORE,
                    |v| format!("{v:.0} seconds"),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: after the deposit, within",
                    PAYOUT_MATCH_AFTER,
                    |v| format!("{:.0} minutes", v / 60.0),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: after the deposit, within, in bitcoin",
                    PAYOUT_MATCH_AFTER_BITCOIN,
                    |v| format!("{:.0} minutes", v / 60.0),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: payments of its size counted, before and after",
                    PAYOUT_MATCH_AROUND,
                    |v| format!("{:.0} hours", v / 3_600.0),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: looked for from",
                    PAYOUT_MATCH_WAIT_SECS,
                    |v| format!("{} minutes after the deposit", v / 60),
                    "4.10"
                ),
                row!(
                    "Swap service's payout: deposits looked at, at most",
                    PAYOUT_MATCH_MAX_READS,
                    "4.10"
                ),
                row!(
                    "SideShift's list: swap ordered before the payment, at most",
                    PAYOUT_LISTED_BEFORE,
                    |v| format!("{} hours", v / 3_600),
                    "4.11"
                ),
                row!(
                    "SideShift's list: swap ordered after the payment, at most",
                    PAYOUT_LISTED_AFTER,
                    |v| format!("{} minutes", v / 60),
                    "4.11"
                ),
                row!(
                    "SideShift's list: held without a hole after the payment, for",
                    PAYOUT_LISTED_DONE,
                    |v| format!("{} minutes", v / 60),
                    "4.11"
                ),
                row!(
                    "SideShift's list: payment out looked for, within",
                    PAYOUT_LISTED_PAID_WITHIN,
                    |v| format!("{} hours", v / 3_600),
                    "4.11"
                ),
                row!(
                    "SideShift's list: payment out before the payment in, at most",
                    PAYOUT_LISTED_CLOCKS,
                    |v| format!("{v} seconds"),
                    "4.11"
                ),
                row!(
                    "SideShift's list: a Tron amount above the payment, at most",
                    PAYOUT_LISTED_TRON_OVER,
                    |v| format!("{v} base units"),
                    "4.11"
                ),
                row!(
                    "Bridgers: payment out before the payment's block, at most",
                    BRIDGERS_BEFORE,
                    |v| format!("{} hour", v / 3_600),
                    "4.12"
                ),
                row!(
                    "Bridgers: payment out after it, at most",
                    BRIDGERS_AFTER,
                    |v| format!("{} hours", v / 3_600),
                    "4.12"
                ),
                row!(
                    "Bridgers: payment out worth less than the bitcoin, at most",
                    BRIDGERS_LESS_PER_MILLE,
                    |v| format!("{}%", pct(f64::from(v) / 10.0)),
                    "4.12"
                ),
                row!(
                    "Bridgers: payment out worth more than the bitcoin, at most",
                    BRIDGERS_MORE_PER_MILLE,
                    |v| format!("{}%", pct(f64::from(v) / 10.0)),
                    "4.12"
                ),
                row!(
                    "Bridgers, an order on Tron: payment out after it, at most",
                    BRIDGERS_ORDER_AFTER,
                    |v| format!("{} hours", v / 3_600),
                    "4.12"
                ),
                row!(
                    "Bridgers, an order on Tron: payment out under the least it states, at most",
                    BRIDGERS_ORDER_UNDER_PER_MILLE,
                    |v| format!("{}%", pct(f64::from(v) / 10.0)),
                    "4.12"
                ),
                row!(
                    "Bridgers, an order on Tron: payment out over it, at most",
                    BRIDGERS_ORDER_OVER_PER_MILLE,
                    |v| format!("{}%", pct(f64::from(v) / 10.0)),
                    "4.12"
                ),
                row!(
                    "Bridgers, backward: payment in before the payout's block, at most",
                    BRIDGERS_BACK_BEFORE,
                    |v| format!("{} hours", v / 3_600),
                    "4.12"
                ),
                row!(
                    "Bridgers, backward: payment in after it, at most",
                    BRIDGERS_BACK_AFTER,
                    |v| format!("{} minutes", v / 60),
                    "4.12"
                ),
                row!(
                    "Bridgers, backward: the stated amount, to one part in",
                    BRIDGERS_BACK_PART,
                    |v| n(v as u64),
                    "4.12"
                ),
                row!(
                    "Relay: every transaction looked through before the payment's block, paid on Ethereum",
                    RELAY_BEFORE_ETHEREUM,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "Relay: the same, paid on a rollup",
                    RELAY_BEFORE_ROLLUP,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "Relay: after it, where Ethereum is on either side",
                    RELAY_AFTER_ETHEREUM,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "Relay: after it, from a rollup to a rollup",
                    RELAY_AFTER_ROLLUP,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "Relay: what reached the payer's own address, read from before the payment's block",
                    RELAY_OWN_BEFORE,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "Relay: the same, until after it",
                    RELAY_OWN_AFTER,
                    |v| format!("{v} seconds"),
                    "4.14"
                ),
                row!(
                    "The payer's own address on another chain: before the payment, at most",
                    OWN_ADDRESS_BEFORE,
                    |v| format!("{v} seconds"),
                    "4.15"
                ),
                row!(
                    "The same: after it, at most",
                    OWN_ADDRESS_AFTER,
                    |v| format!("{v} seconds"),
                    "4.15"
                ),
                row!(
                    "The same: like receipts counted, either side",
                    OWN_ADDRESS_AROUND,
                    |v| format!("{v} seconds"),
                    "4.15"
                ),
                row!(
                    "The same: what arrived, as a part of what was paid, at least",
                    OWN_ADDRESS_LEAST,
                    |v| format!("{:.0}%", v * 100.0),
                    "4.15"
                ),
                row!(
                    "The same: at most",
                    OWN_ADDRESS_MOST,
                    |v| format!("{:.0}%", v * 100.0),
                    "4.15"
                ),
                row!(
                    "The same: payments worth at least",
                    OWN_ADDRESS_MIN_DOLLARS,
                    |v| format!("${v:.0}"),
                    "4.15"
                ),
                row!(
                    "The same: \"likely\" from a chance of",
                    OWN_ADDRESS_LIKELY,
                    |v| format!("{:.0}%", v * 100.0),
                    "4.15"
                ),
                row!(
                    "The same: \"possibly\" from a chance of",
                    OWN_ADDRESS_POSSIBLY,
                    |v| format!("{:.0}%", v * 100.0),
                    "4.15"
                ),
                row!(
                    "An account without a name: payments read each way, at most",
                    WHOSE_PAYMENTS_READ,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same on Tron, in USDT",
                    WHOSE_PAYMENTS_READ_TRON,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: of a coin paid out, to the one service, at least",
                    WHOSE_TO_SERVICE_PERCENT,
                    |v| format!("{v}%"),
                    "4.16"
                ),
                row!(
                    "The same: of what came in, paid on, at least",
                    WHOSE_PASSED_ON_PERCENT,
                    |v| format!("{v}%"),
                    "4.16"
                ),
                row!(
                    "The same: a dollar token never paid on, at most",
                    WHOSE_LEFT_DOLLARS,
                    |v| format!("${v}"),
                    "4.16"
                ),
                row!(
                    "The same: \"likely\" from payments on of",
                    WHOSE_LIKELY_PAYMENTS,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: a coin may have stayed from payments on",
                    WHOSE_PAYMENTS_DESPITE_STUCK,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: payments of other tokens, at least",
                    WHOSE_TOKEN_PAYMENTS,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: or, where no other named service is paid, at least",
                    WHOSE_TOKEN_PAYMENTS_MANY,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: and of all payments of other tokens then, at least",
                    WHOSE_TOKEN_MANY_PERCENT,
                    |v| format!("{v}%"),
                    "4.16"
                ),
                row!(
                    "The same: contracts it called, asked as tokens, at most",
                    WHOSE_TOKENS_ASKED,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: wallets a customer's deposit address pays, at most",
                    WHOSE_WALLETS_PAID_MOST,
                    |v| v.to_string(),
                    "4.16"
                ),
                row!(
                    "The same: what came in from the service itself, at most",
                    WHOSE_FROM_SERVICE_PERCENT,
                    |v| format!("{v}%"),
                    "4.16"
                ),
                row!(
                    "The same, a company's own wallet: newest payments read, each way",
                    OWN_PAYMENTS_READ,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: addresses that paid it, at least",
                    OWN_PAYERS_LEAST,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: of them asked what else they paid, at most",
                    OWN_PAYERS_ASKED,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: newest payments read of each",
                    OWN_PAYER_PAYMENTS,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: a payer's payment, at least",
                    OWN_LEAST_DOLLARS,
                    |v| format!("${v}"),
                    "4.17"
                ),
                row!(
                    "The same: or in ether, at least",
                    OWN_LEAST_WEI,
                    |v| format!("{} ETH", v as f64 / 1e18),
                    "4.17"
                ),
                row!(
                    "The same: a deposit address pays, at most",
                    OWN_PAYER_PAYS_MOST,
                    |v| format!("{v} addresses"),
                    "4.17"
                ),
                row!(
                    "The same: such payers that also paid the company, at least",
                    OWN_PAYERS_AGREE,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: of all that point to a company, the one, at least",
                    OWN_ONE_COMPANY_PERCENT,
                    |v| format!("{v}%"),
                    "4.17"
                ),
                row!(
                    "The same: money one way only, recipients, at least",
                    OWN_RECIPIENTS_LEAST,
                    |v| v.to_string(),
                    "4.17"
                ),
                row!(
                    "The same: of the worth it paid, to the one exchange, at least",
                    OWN_TO_EXCHANGE_PERCENT,
                    |v| format!("{v}%"),
                    "4.17"
                ),
                row!(
                    "The same: and in dollars, at least",
                    OWN_TO_EXCHANGE_DOLLARS,
                    |v| format!("${v}"),
                    "4.17"
                ),
                row!(
                    "The same: ether weighed beside dollars at",
                    OWN_ETHER_DOLLARS,
                    |v| format!("${v}"),
                    "4.17"
                ),
            ],
        ),
        (
            "Are these wallets connected?",
            vec![
                row!(
                    "Emptied together: into one address within, at most",
                    CONNECT_WINDOW_SECS,
                    |v| format!("{} minutes", v / 60),
                    "3.5"
                ),
                row!(
                    "Emptied together: the share of all payments into that address, at least",
                    CONNECT_WAVE_MIN_SHARE_PCT,
                    |v| format!("{v}%"),
                    "3.5"
                ),
                row!(
                    "Emptied together: possibly a service's, from this many wallets in one go",
                    CONNECT_MANY_EMPTIED,
                    "3.5"
                ),
                row!(
                    "First ether: the giver's transactions or token transfers, at most",
                    CONNECT_GIVER_MAX_TXS,
                    "3.5"
                ),
                row!(
                    "First ether: the giver's transfers a day on its active days, at most",
                    CONNECT_GIVER_MAX_PER_DAY,
                    "3.5"
                ),
                row!(
                    "Quiet address in between: transactions ever, at most",
                    CONNECT_QUIET_MAX_TXS,
                    "3.5"
                ),
                row!(
                    "Purchase: a coin handed on at its own value, at most",
                    CONNECT_CARRIED_MAX_SATS,
                    |v| format!("{} sats", n(v)),
                    "3.5"
                ),
                row!(
                    "Purchase: a larger coin counts too with this many outputs, at least",
                    CONNECT_SALE_MIN_OUTPUTS,
                    "3.5"
                ),
                row!(
                    "Purchase: that sign counts from block",
                    CONNECT_CARRIED_FROM_HEIGHT,
                    "3.5"
                ),
                row!(
                    "CoinJoin of two: looked for among input addresses, at most",
                    CONNECT_ROUND_MAX_ADDRESSES,
                    "3.5"
                ),
                row!(
                    "Looking further out: addresses in one step, at most",
                    CONNECT_OUT_MAX_MEMBERS,
                    "3.5"
                ),
                row!(
                    "Change, points: of the inputs' type",
                    CARD_SAME_TYPE,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: the amount ends in exactly three zeros",
                    CARD_THREE_ZEROS,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: in four zeros or more",
                    CARD_FOUR_ZEROS,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: smaller than every one of several inputs",
                    CARD_BELOW_SMALLEST,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: the last output",
                    CARD_LAST,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: its address never used before",
                    CARD_NEW,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: spent with another version",
                    CARD_OTHER_VERSION,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: with another lock-time habit",
                    CARD_OTHER_LOCK_TIME,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: with another sequence habit",
                    CARD_OTHER_SEQUENCE,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!(
                    "Change, points: with another signature habit",
                    CARD_OTHER_SIGNATURES,
                    |v| format!("{v:+}"),
                    "3.5"
                ),
                row!("Change: the lead needed, in points", CARD_MIN_LEAD, "3.5"),
                row!(
                    "Change: in a trace, the lead that keeps a guess of the signals, in points",
                    CARD_LEAN,
                    "3.2"
                ),
                row!(
                    "Change: an address with this many transactions counts as used, at least",
                    CHANGE_PAGE,
                    "3.2"
                ),
                row!(
                    "Change: the largest group a change link makes",
                    CONNECT_CHANGE_MAX_GROUP,
                    "3.5"
                ),
                row!(
                    "Several steps in a row: chance together, at least",
                    CONNECT_WAY_MAX_COST,
                    |v| format!("{:.2}", (-f64::from(v) / 1e6).exp()),
                    "3.5"
                ),
            ],
        ),
        (
            "Look-alike addresses",
            vec![
                row!(
                    "Characters shared at the end, at least",
                    LOOKALIKE_MIN_END,
                    "4.6"
                ),
                row!(
                    "Characters shared in all, Ethereum and rollups, at least",
                    LOOKALIKE_MIN_SHARED_EVM,
                    "4.6"
                ),
                row!(
                    "Characters shared in all, Tron, at least",
                    LOOKALIKE_MIN_SHARED_TRON,
                    "4.6"
                ),
                row!(
                    "Pages of the payer's activity read at a trace's start, at most",
                    SEED_LOOKALIKE_PAGES,
                    "4.6"
                ),
            ],
        ),
    ]
}

/// 1000 → "1,000".
fn n(v: u64) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 5.0 → "5", 2.5 → "2.5".
fn pct(p: f64) -> String {
    let s = format!("{p:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn list(v: &[u64]) -> String {
    v.iter().map(|x| n(*x)).collect::<Vec<_>>().join("; ")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every public numeric constant a trace is decided by (type, name) with the file that holds it.
fn constants() -> BTreeMap<String, String> {
    let root = repo_root();
    let mut files = vec![root.join("crates/ct-core/src/claim.rs")];
    rust_files(&root.join("crates/ct-heuristics/src"), &mut files);
    rust_files(&root.join("crates/ct-trace/src"), &mut files);
    let mut found = BTreeMap::new();
    for file in files {
        let rel = file.strip_prefix(&root).expect("under the root");
        let rel = rel.to_string_lossy().replace('\\', "/");
        // The in-memory provider the tests use decides nothing.
        if rel == "crates/ct-trace/src/testing.rs" {
            continue;
        }
        for line in std::fs::read_to_string(&file)
            .expect("a source file")
            .lines()
        {
            let Some((name, rest)) = line
                .strip_prefix("pub const ")
                .and_then(|l| l.split_once(": "))
            else {
                continue;
            };
            let kind = rest.trim_start_matches(['[', '(']);
            if ["i32", "u32", "u64", "u128", "usize", "f64"]
                .iter()
                .any(|t| kind.starts_with(t))
            {
                let before = found.insert(name.to_string(), rel.clone());
                assert!(before.is_none(), "{name} is defined twice");
            }
        }
    }
    found
}

/// The link to a section: GitHub's anchor of its heading in TRACING.md.
fn section_link(doc: &str, section: &str) -> String {
    match section {
        BITCOIN_STEPS => "[Bitcoin steps](tracing/EXACT_RULES_BITCOIN.md)".into(),
        "4.5" => "[§4.5](tracing/EXACT_RULES_ACCOUNTS.md)".into(),
        _ => {
            let title = doc
                .lines()
                .filter(|l| l.starts_with('#'))
                .map(|l| l.trim_start_matches('#').trim())
                .find(|t| {
                    t.starts_with(&format!("{section} ")) || t.starts_with(&format!("{section}. "))
                })
                .unwrap_or_else(|| panic!("TRACING.md has no section {section}"));
            let anchor: String = title
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect();
            format!("[§{section}](#{anchor})")
        }
    }
}

fn render(doc: &str) -> String {
    let files = constants();
    let mut left: Vec<&String> = files.keys().collect();
    let mut out =
        String::from("| Threshold | Value | Constant | File | Rule |\n|---|---|---|---|---|\n");
    for (group, rows) in groups() {
        out.push_str(&format!("| **{group}** | | | | |\n"));
        for r in rows {
            let file = match r.constant {
                "TraceConfig::max_hops" | "TraceConfig::max_txs" => "crates/ct-trace/src/report.rs",
                "btc::default_min_amount" => "crates/ct-trace/src/btc.rs",
                "account::engine::default_min_amount" => {
                    "crates/ct-trace/src/account/engine/mod.rs"
                }
                c if c.starts_with("AccountTraceConfig::") => {
                    "crates/ct-trace/src/account/report.rs"
                }
                c => {
                    left.retain(|l| *l != c);
                    files
                        .get(c)
                        .unwrap_or_else(|| panic!("{c} is not found in the sources"))
                }
            };
            let short = file.trim_start_matches("crates/").replace("/src/", "/");
            out.push_str(&format!(
                "| {} | {} | `{}` | [{short}](../{file}) | {} |\n",
                r.name,
                r.value,
                r.constant,
                section_link(doc, r.section)
            ));
        }
    }
    assert!(
        left.is_empty(),
        "constants without a row in thresholds.rs: {left:?}"
    );
    out
}

#[test]
fn the_document_prints_every_threshold_the_code_holds() {
    let path = repo_root().join("docs/TRACING.md");
    // A Windows checkout may turn line ends into CRLF: compare text, not line ends.
    let doc = std::fs::read_to_string(&path)
        .expect("docs/TRACING.md")
        .replace("\r\n", "\n");
    let start = doc.find(BEGIN).expect("the table's first mark") + BEGIN.len();
    let end = start + doc[start..].find(END).expect("the table's last mark");
    let expected = render(&doc);
    if doc[start..end] == expected {
        return;
    }
    if std::env::var("CT_UPDATE_THRESHOLDS").is_ok_and(|v| v == "1") {
        std::fs::write(&path, format!("{}{expected}{}", &doc[..start], &doc[end..]))
            .expect("write docs/TRACING.md");
        return;
    }
    panic!(
        "the threshold table of docs/TRACING.md is not what the code holds \
         (CT_UPDATE_THRESHOLDS=1 cargo test -p ct-trace thresholds writes it). Expected:\n{expected}"
    );
}
