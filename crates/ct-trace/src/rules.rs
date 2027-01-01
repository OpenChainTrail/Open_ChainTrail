//! The rules behind every verdict a trace reports, for "Why am I seeing this?" (ADR-0036
//! stage 4).
//!
//! Each rule says what it detects, how it decides (its thresholds, written from the constants
//! the code uses, so the explanation cannot drift from the code), where `docs/TRACING.md`
//! describes it, and what it does not establish. An inference names its rule by its
//! `heuristic`; a rule whose id is a family (`allocation`) also covers every heuristic that
//! starts with that id and a dot (`allocation.fifo`). Verdicts without a claim of their own
//! have a rule too: change outputs and peel steps on Bitcoin flows, swaps on account flows,
//! on-chain facts and labels.
//!
//! The UI reads them from `app/ui/src/lib/rules.json`, generated from this list; a test fails
//! when the file is out of date (`CT_UPDATE_RULES=1 cargo test -p ct-trace rules` rewrites it).

use std::sync::LazyLock;

use ct_core::Confidence;
use ct_core::claim::{HIGH_SCORE, MEDIUM_SCORE};
use ct_heuristics::account::connect::{CONNECT_GIVER_MAX_PER_DAY, CONNECT_GIVER_MAX_TXS};
use ct_heuristics::account::{
    ACCOUNT_SERVICE_HIGH, ACCOUNT_SERVICE_MEDIUM, DEPOSIT_CODE_MEDIUM_PAYING,
    DEPOSIT_CODE_MIN_PAYING, DEPOSIT_CODE_SAME_SERVICE_PERCENT, DEPOSIT_HIGH_SENDERS,
    DEPOSIT_HIGH_SWEEPS, DEPOSIT_MAX_UNLABELLED_COLLECTORS, SWEEP_LEFTOVER_PER_MILLE,
    SWEEP_RESERVE_MOST, SWEEP_RESERVE_STEP,
};
use ct_heuristics::btc::batch_chain::*;
use ct_heuristics::btc::change::{
    NOT_ROUND_MAX_ZEROS, ROUND_MIN_ZEROS, W_ADDRESS_REUSE, W_OPTIMAL_CHANGE, W_ROUND_PAYMENT,
    W_SCRIPT_TYPE,
};
use ct_heuristics::btc::change_card::*;
use ct_heuristics::btc::change_home::*;
use ct_heuristics::btc::coinjoin::{
    CHANGE_MATCH_MIN_SATS, CHANGE_MATCH_TOLERANCE_PCT, CHIP_MIN_COUNT, GENERIC_HIGH_EQUAL,
    GENERIC_MAX_INPUTS_PER_EQUAL, GENERIC_MIN_EQUAL, SEPARATE_OWNERS_PCT, STANDARD_MIN_SATS,
    TX0_COORDINATOR_END, TX0_FEE_DIVISORS, TX0_MAX_OTHER_OUTPUTS, TX0_MAX_PREMIX_OVER_POOL_PCT,
    WABISABI_MIN_IO, WABISABI_MIN_STD_SHARE, WHIRLPOOL_MAX_INPUTS, WHIRLPOOL_MIN_INPUTS,
    WHIRLPOOL_POOLS,
};
use ct_heuristics::btc::connect::web::CONNECT_CHANGE_MAX_GROUP;
use ct_heuristics::btc::connect::{
    CONNECT_CARRIED_MAX_SATS, CONNECT_MANY_EMPTIED, CONNECT_QUIET_MAX_TXS,
    CONNECT_SALE_MIN_OUTPUTS, CONNECT_WAVE_MIN_SHARE_PCT, CONNECT_WINDOW_SECS,
};
use ct_heuristics::btc::deposit::{
    BUSY_SWEPT_MIN_SPENDS, DEPOSIT_CO_SPENT_PERCENT, DEPOSIT_MAX_COINS_PER_SPEND,
    DEPOSIT_MIN_RECEIPTS, DEPOSIT_MIN_SENDER_SETS, DEPOSIT_MIN_TXS, DEPOSIT_OTHER_INPUTS,
    DEPOSIT_SPENDS_PER_RECEIPTS, DEPOSIT_SWEPT_PERCENT, DEPOSIT_SWEPT_WITHIN_DAYS,
    HANDED_ON_MIN_SPENDS, HANDED_ON_SPENT_FROM, HANDED_ON_SPENT_TO, HANDED_ON_TO_ACCOUNT,
};
use ct_heuristics::btc::dormancy::{DORMANT_AFTER_DAYS, SAMPLE_INPUTS};
use ct_heuristics::btc::payout_chain::{
    PAYOUT_CHAIN_FEE_RATE_PERCENT, PAYOUT_CHAIN_JOINED_ADDRESSES, PAYOUT_CHAIN_MAX_GAP_SECS,
    PAYOUT_CHAIN_MIN_STEPS,
};
use ct_heuristics::btc::service::{
    SERVICE_HIGH_SPENDS, SERVICE_HIGH_TXS, SERVICE_MEDIUM_SPENDS, SERVICE_MEDIUM_TXS,
};
use ct_heuristics::btc::shape::{
    BATCH_HIGH_OUTPUTS, BATCH_MIN_OUTPUTS, BATCH_SERVICE_OUTPUTS, CONSOLIDATION_MIN_INPUTS,
    CONSOLIDATION_SERVICE_INPUTS, PEEL_CHANGE_MULTIPLE, PEEL_MAX_INPUTS,
    SPEND_INPUTS_PER_RECIPIENT,
};
use ct_heuristics::btc::swap_vault::{
    VAULT_CLOCK_WITHIN, VAULT_MAYA_ORDERS_PERCENT, VAULT_MIN_NOTED, VAULT_MIN_ORDERS,
};
use ct_heuristics::fee_payer::{
    FEE_LENDER_GRACE_DAYS, FEE_LENDER_HIGH_PERIODS, FEE_PAYER_HEURISTIC, FEE_PAYER_MAX_PAYEES,
};
use ct_heuristics::listed_swap::{
    PAYOUT_LISTED_AFTER, PAYOUT_LISTED_BEFORE, PAYOUT_LISTED_DONE, PAYOUT_LISTED_HEURISTIC,
    PAYOUT_LISTED_PAID_WITHIN, PAYOUT_LISTED_TRON_OVER,
};
use ct_heuristics::lookalike::{
    LOOKALIKE_MIN_END, LOOKALIKE_MIN_SHARED_EVM, LOOKALIKE_MIN_SHARED_TRON,
};
use ct_heuristics::own_address::{
    OWN_ADDRESS_AFTER, OWN_ADDRESS_AROUND, OWN_ADDRESS_BEFORE, OWN_ADDRESS_HEURISTIC,
    OWN_ADDRESS_LEAST, OWN_ADDRESS_LIKELY, OWN_ADDRESS_MIN_DOLLARS, OWN_ADDRESS_MOST,
    OWN_ADDRESS_POSSIBLY,
};
use ct_heuristics::own_wallet::*;
use ct_heuristics::payout_match::{
    PAYOUT_MATCH_AFTER, PAYOUT_MATCH_AFTER_BITCOIN, PAYOUT_MATCH_AROUND, PAYOUT_MATCH_CHANCE,
    PAYOUT_MATCH_HEURISTIC, PAYOUT_MATCH_MIN_DOLLARS,
};
use ct_heuristics::pays_into::{PAYS_INTO_ELSEWHERE_DIVISOR, PAYS_INTO_MIN_PAYMENTS};
use ct_heuristics::whose::*;
use serde::Serialize;

use crate::account::SWAP_DUST_PER_WHOLE;
use crate::account::report::AccountTraceConfig;
use crate::btc::change::CHANGE_PAGE;
use crate::btc::{
    ADDRESS_CHECKS_PER_TX, CHOSEN_AMOUNT_UNIT, MAX_CHAIN_TXS, MINED_HIGH_COVERAGE_PCT,
    MINED_MIN_SAMPLED, POSTMIX_FROM_COINJOIN_PCT, POSTMIX_MIN_INPUTS, POSTMIX_STANDARD_PCT,
    REGATHER_FUNDED_PCT, REGATHER_MIN_FUNDED,
};
use crate::report::TraceConfig;

/// A payout chain (TRACING.md §3.4a, ADR-0098) is said beside a forward Bitcoin trace only when
/// the ends reached through it hold at least this share of the traced amount
/// (`ct_service::payout_chain`, which uses this constant).
pub const PAYOUT_CHAIN_MIN_SHARE_PERCENT: u64 = 5;

/// "Possibly an address at a named exchange" (TRACING.md §4.7, ADR-0100) is looked for only
/// at a busy end that holds at least this share of the traced amount
/// (`ct_service::pays_into`, which uses this constant). One page is read for each, and by the
/// share alone no trace has more than twenty (ADR-0178: the three largest only, before).
pub const PAYS_INTO_MIN_SHARE_PERCENT: u64 = 5;

/// "Possibly a deposit address, by who pays its fees" (TRACING.md §4.13, ADR-0150) is looked for
/// only at an unnamed end that holds at least this share of the traced amount
/// (`ct_service::fee_payer`, which uses this constant). One page is read for each.
pub const FEE_PAYER_MIN_SHARE_PERCENT: u64 = 5;

/// "Possibly the payment made for it" (TRACING.md §4.10, ADR-0134) is looked for only this long
/// after a payment into a swap service: before, its payout may still be to come, or be missing
/// from a source's list (`ct_service::payout_match`, which uses these constants).
pub const PAYOUT_MATCH_WAIT_SECS: u64 = 3_900;
/// Payments into such a service it is looked for at in one trace, the largest first.
pub const PAYOUT_MATCH_MAX_READS: usize = 3;

/// Pages of the payer's recent activity the service reads for the look-alike check at a
/// trace's start (`ct_service::lookalike`, which uses this constant).
pub const SEED_LOOKALIKE_PAGES: usize = 2;

/// Bitcoin traces.
const BITCOIN: &[&str] = &["bitcoin"];
/// Ethereum, its rollups and Tron.
const ACCOUNT: &[&str] = &["account"];
const BOTH: &[&str] = &["bitcoin", "account"];

#[derive(Debug, Clone, Serialize)]
pub struct Rule {
    /// The claim's heuristic, a family of them (`allocation` for `allocation.fifo`), or a
    /// verdict without a claim of its own (`fact`, `label`, `change`, `peel`, `swap`).
    pub id: &'static str,
    /// Short name, as the UI titles it.
    pub name: &'static str,
    /// `bitcoin`, `account` (Ethereum, its rollups and Tron) or both.
    pub chains: &'static [&'static str],
    /// The section of `docs/TRACING.md` that describes it ("3.2").
    pub section: &'static str,
    /// What it detects.
    pub detects: String,
    /// How it decides: each condition and threshold, with the values the code uses.
    pub thresholds: Vec<String>,
    /// What it does not establish.
    pub limits: String,
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(build);

/// Every rule, in the order the UI lists them.
pub fn rules() -> &'static [Rule] {
    &RULES
}

/// The rule for a claim's heuristic: the rule of that id, else the family it belongs to
/// (`allocation.fifo` → `allocation`).
pub fn rule_for(heuristic: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.id == heuristic).or_else(|| {
        RULES.iter().find(|r| {
            heuristic
                .strip_prefix(r.id)
                .is_some_and(|rest| rest.starts_with('.'))
        })
    })
}

/// 1000 → "1,000".
pub(crate) fn n(v: u64) -> String {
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

/// Sats as BTC: 1_000_000 → "0.01".
fn btc(sats: u64) -> String {
    ct_core::Amount::new(sats as u128, 8).to_string()
}

/// A share of 100 as a percentage: 5.0 → "5", 2.5 → "2.5".
fn pct(p: f64) -> String {
    let s = format!("{p:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Every rule, in the order the UI lists them: what every trace rests on, the ways Bitcoin
/// funds are followed, the services a trace stops at, then amounts and the account chains,
/// then what is only ever "possibly".
fn build() -> Vec<Rule> {
    let stop = TraceConfig::default().stop_confidence;
    let mut rules = foundations(stop);
    rules.extend(bitcoin_paths());
    rules.extend(services());
    rules.extend(batch_wallets());
    rules.push(change_home());
    rules.extend(named_by_others());
    rules.extend(amounts_and_accounts());
    rules.extend(possible_patterns());
    rules.extend(connections());
    rules
}

/// On-chain facts and address labels.
fn foundations(stop: Confidence) -> Vec<Rule> {
    vec![
        Rule {
            id: "fact",
            name: "On-chain fact",
            chains: BOTH,
            section: "6",
            detects: "Read directly from the blockchain: the transactions, their amounts and the addresses they \
                      paid. An amount is a fact only while the traced funds were never mixed with other funds on \
                      the way."
                .into(),
            thresholds: vec![
                "\"Check secondary source\" checks them against independent sources: for Bitcoin the transaction's own \
                 hash, its Merkle proof and its block's proof of work; for Ethereum, its rollups and Tron a \
                 second data source."
                    .into(),
            ],
            limits: "Who controls an address: that is never on the chain, so a fact about funds is not a fact \
                     about people."
                .into(),
        },
        Rule {
            id: "label",
            name: "Address label",
            chains: BOTH,
            section: "2",
            detects: "The address carries a label: OpenChainTrail's own records, a sanctions list or your own \
                      labels name it as a service's or a person's."
                .into(),
            thresholds: vec![
                format!(
                    "It ends the trace when its category is an endpoint (an exchange, mixer, bridge or other \
                     service) and its confidence is at least the trace's stop level ({stop:?} unless the trace \
                     set another)."
                ),
                "Perpetrators' wallets (ransomware, hack, scam, terrorist financing), individuals' wallets and \
                 addresses named in a forfeiture case are followed through, as is the address a trace starts at (on Ethereum, its rollups and \
                 Tron unless it is a contract); sanctioned entities stop the trace, sanctioned individuals do \
                 not."
                    .into(),
                "When several labels exist, the strongest wins; at equal confidence a sanctions label comes \
                 first, then your own."
                    .into(),
            ],
            limits: "That the named party controls the address: a label can be wrong or out of date, and is a \
                     lead to follow up."
                .into(),
        },
    ]
}

/// Bitcoin's change, peel chains and mixes.
fn bitcoin_paths() -> Vec<Rule> {
    let pools = WHIRLPOOL_POOLS
        .iter()
        .map(|p| btc(*p))
        .collect::<Vec<_>>()
        .join(", ");
    let fees = TX0_FEE_DIVISORS
        .iter()
        .map(|d| format!("{}%", pct(100.0 / *d as f64)))
        .collect::<Vec<_>>();
    let coordinator_end = ct_core::time::format_utc(TX0_COORDINATOR_END);
    let coordinator_end = &coordinator_end[..10];
    vec![
        Rule {
            id: "change",
            name: "Change detection",
            chains: BITCOIN,
            section: "3.2",
            detects: "Which output of a payment went back to the sender (its change), so the trace stays with \
                      the same owner."
                .into(),
            thresholds: vec![
                format!("Address reuse (weight {W_ADDRESS_REUSE:.2}): exactly one output pays an input address."),
                format!(
                    "Script type ({W_SCRIPT_TYPE:.2}): all inputs share a script type and exactly one output \
                     has it."
                ),
                format!(
                    "Round payment ({W_ROUND_PAYMENT:.2}): the other outputs are round amounts (at least \
                     {ROUND_MIN_ZEROS} trailing zeros in sats) and this one is not (at most \
                     {NOT_ROUND_MAX_ZEROS})."
                ),
                format!(
                    "Optimal change ({W_OPTIMAL_CHANGE:.2}): exactly one output is smaller than every input \
                     (two or more inputs)."
                ),
                "Signals for the same output add up (one minus the product of their misses); a signal for \
                 another output cancels (best × (1 − runner-up)), so conflicting signals end up Low."
                    .into(),
                format!(
                    "Score {HIGH_SCORE:.2} or more: High; {MEDIUM_SCORE:.2} or more: Medium, followed as the \
                     same owner; lower: Low, not followed as change."
                ),
                format!(
                    "A payment with exactly two outputs is also read by the score card of \"Took the change of its payment\", which \
                     looks at whether each address is new (paid once; {CHANGE_PAGE} or more transactions: not new) and at how each \
                     output was spent. Where it leads by {CARD_MIN_LEAD} points its answer counts, Medium, or High where the \
                     signals above say the same at High. Where it is silent, their answer is Medium at most, and only if the \
                     card leads by {CARD_LEAN} points for the same output at a new address; otherwise it is Low."
                ),
                format!(
                    "In an equal-output CoinJoin with a single equal amount: an input's change is the one \
                     output within {CHANGE_MATCH_TOLERANCE_PCT}% of that amount (or {} sats, if that is more) \
                     of the input's value minus the amount, when no other input matches it too (High).",
                    n(CHANGE_MATCH_MIN_SATS)
                ),
            ],
            limits: "That the output is the sender's: where a label says the money spent is a crime's and one \
                     of two outputs is a round share of it, such as 85%, both may be shares paid to two \
                     parties, and the step says so. The signals are common wallet habits, which a wallet that \
                     avoids them, or a payment that happens to look like change, defeats. Nor who owns either \
                     output."
                .into(),
        },
        Rule {
            id: "peel",
            name: "Peel chain",
            chains: BITCOIN,
            section: "3.4",
            detects: "A large amount repeatedly splitting off a smaller payment and moving the rest on as change."
                .into(),
            thresholds: vec![
                format!(
                    "A step has at most {PEEL_MAX_INPUTS} inputs and two outputs, its change found with at \
                     least Medium confidence and at least {PEEL_CHANGE_MULTIPLE} times the payment."
                ),
                format!(
                    "Steps along the change do not count toward the hop limit and are read outside the \
                     transaction budget, up to {MAX_CHAIN_TXS} per trace."
                ),
            ],
            limits: "Who received the payments peeled off (the same owner can be among them); each step rests \
                     on change detection."
                .into(),
        },
        Rule {
            id: "coinjoin",
            name: "CoinJoin detection",
            chains: BITCOIN,
            section: "3.3",
            detects: "Many people's coins combined into outputs of equal value, so that outputs cannot be linked \
                      to inputs. The trace stops there, as at a mixer."
                .into(),
            thresholds: vec![
                format!(
                    "Whirlpool-style: {WHIRLPOOL_MIN_INPUTS} to {WHIRLPOOL_MAX_INPUTS} inputs and as many \
                     outputs, all equal: High."
                ),
                format!(
                    "WabiSabi (Wasabi 2.x): at least {WABISABI_MIN_IO} inputs and outputs, at least {}% of the \
                     outputs standard denominations (2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ or 5·10ⁿ sats, from {} sats): \
                     High.",
                    pct(WABISABI_MIN_STD_SHARE * 100.0),
                    n(STANDARD_MIN_SATS)
                ),
                format!(
                    "Equal outputs (JoinMarket, Wasabi 1.x): at least {GENERIC_MIN_EQUAL} equal outputs, at \
                     least as many inputs but at most {GENERIC_MAX_INPUTS_PER_EQUAL} per equal output, inputs \
                     from two or more addresses, at most one change per mixed output plus one coordinator \
                     fee (outputs at any repeated value count as mixed): Medium, High with \
                     {GENERIC_HIGH_EQUAL} or more equal outputs."
                ),
                format!(
                    "Chip split (ChipMixer-style): at least {CHIP_MIN_COUNT} outputs of one value 2ᵏ × 0.001 \
                     BTC and at most one small remainder, inputs from two or more addresses: Medium."
                ),
                format!(
                    "In every kind the equal outputs go to separate addresses (at least {SEPARATE_OWNERS_PCT}% \
                     distinct). Batch payouts and consolidations are not CoinJoins. A labelled mixer address \
                     in the transaction names it."
                ),
            ],
            limits: "That the transaction has a CoinJoin's pattern (strong evidence, not proof); not who took \
                     part, and not which output is whose."
                .into(),
        },
        Rule {
            id: "coinjoin.whirlpool_tx0",
            name: "Whirlpool Tx0",
            chains: BITCOIN,
            section: "3.3",
            detects: "One wallet preparing coins for Whirlpool mixes (a Tx0). Forward, its premix outputs are one \
                      mixer lead; its change and fee are followed as usual."
                .into(),
            thresholds: vec![
                format!(
                    "Two or more equal premix outputs to separate addresses, each above a pool amount ({pools} \
                     BTC) by at most {TX0_MAX_PREMIX_OVER_POOL_PCT}% and never exactly it; one OP_RETURN; at \
                     most {TX0_MAX_OTHER_OUTPUTS} other outputs (coordinator fee, change)."
                ),
                format!(
                    "High only when an output equals the coordinator's fee for the pool ({} of the pool, or {} \
                     with a discount code) and it was confirmed before {coordinator_end}, when the Samourai \
                     coordinator was shut down; otherwise Medium, and followed like any transaction.",
                    fees.first().map(String::as_str).unwrap_or_default(),
                    fees.get(1).map(String::as_str).unwrap_or_default()
                ),
            ],
            limits: "That a wallet prepared coins for Whirlpool, not that they were mixed (a mix is recognised \
                     at the mix itself), nor whose wallet it is."
                .into(),
        },
    ]
}

/// The deposit-address rule's other ways, at a busy address.
fn hands_everything_on() -> String {
    let named_by = crate::btc::DEPOSIT_NAMED_BY_ADDRESSES;
    format!(
        "Also a busy address whose newest payments out, at least {HANDED_ON_MIN_SPENDS}, each go on whole \
                     and alone to one company's labelled addresses, {HANDED_ON_TO_ACCOUNT} or more of them to its own \
                     account at another exchange. Asked where its spent outputs are {HANDED_ON_SPENT_FROM}% to \
                     {HANDED_ON_SPENT_TO}% of its transactions; one page read. Or whose newest payments out, at least \
                     {BUSY_SWEPT_MIN_SPENDS}, are sweeps: {DEPOSIT_CO_SPENT_PERCENT}% of them with {DEPOSIT_OTHER_INPUTS} or more \
                     other addresses, none paying it back. Then {named_by} or more labelled addresses of one \
                     company, spent with it in half of them, give the name; where none beside it is labelled, the \
                     company's own wallet they paid does."
    )
}

/// Services told by their behaviour or a wallet's labels, and unconfirmed routes.
fn services() -> Vec<Rule> {
    vec![
        Rule {
            id: "service.busy_address",
            name: "Busy address",
            chains: BITCOIN,
            section: "3.3a",
            detects: "An address that receives and spends constantly, as an exchange's or another service's hot \
                      wallet does. The trace stops there."
                .into(),
            thresholds: vec![
                format!(
                    "At least {} transactions and {} spent outputs: Medium; at least {} and {}: High.",
                    n(SERVICE_MEDIUM_TXS),
                    n(SERVICE_MEDIUM_SPENDS),
                    n(SERVICE_HIGH_TXS),
                    n(SERVICE_HIGH_SPENDS)
                ),
                "Addresses that only receive (donation addresses, dust targets) are not services.".into(),
                format!(
                    "Addresses are checked up to {ADDRESS_CHECKS_PER_TX} per transaction of the trace's \
                     budget; past that only labels are used, and the report says how many were skipped."
                ),
            ],
            limits: "That it is a custodial service, or which one: being busy is a sign, not proof. The counts \
                     cover the address's whole history to date, not only up to the traced transfer, so an address \
                     that became busy later is over-reported."
                .into(),
        },
        Rule {
            id: "service.deposit_address",
            name: "Deposit address",
            chains: BITCOIN,
            section: "3.3a",
            detects: "An address that receives payments from different senders and sends each one on soon, in a \
                      spend of its own together with other addresses' coins: how an exchange sweeps the deposit \
                      addresses it gives its customers. The trace stops there."
                .into(),
            thresholds: vec![
                format!(
                    "Read from the address's newest page of confirmed history (one request), only for an address \
                     with at least {DEPOSIT_MIN_TXS} transactions that is not already a busy wallet, forward and \
                     not as of a block."
                ),
                format!(
                    "At least {DEPOSIT_MIN_RECEIPTS} payments in, from at least {DEPOSIT_MIN_SENDER_SETS} \
                     different sets of senders; at least {} spends for every {} payments; no spend sends change \
                     back to it or takes more than {DEPOSIT_MAX_COINS_PER_SPEND} of its coins.",
                    DEPOSIT_SPENDS_PER_RECEIPTS.0, DEPOSIT_SPENDS_PER_RECEIPTS.1
                ),
                format!(
                    "At least {DEPOSIT_CO_SPENT_PERCENT}% of the spends also spend {DEPOSIT_OTHER_INPUTS} or more \
                     other addresses, and at least {DEPOSIT_SWEPT_PERCENT}% of the payments are swept within \
                     {DEPOSIT_SWEPT_WITHIN_DAYS} days. Medium."
                ),
                format!(
                    "With labels it is named where every spend paid a labelled address of one service, where {} or \
                     more paid one whose label is High and none paid anybody else's, or where at least half of the \
                     spends also spent such addresses, {} different ones or more in all.",
                    crate::btc::DEPOSIT_NAMED_BY_SPENDS,
                    crate::btc::DEPOSIT_NAMED_BY_ADDRESSES
                ),
                hands_everything_on(),
            ],
            limits: "Which exchange it is, where no label says so; and that it is an exchange at \
                     all: someone forwarding each payment on its own within days, with other addresses of theirs, \
                     looks the same. The page is the address's newest history to date, not only up to the traced \
                     transfer."
                .into(),
        },
        Rule {
            id: "service.swap_vault",
            name: "Swap network's vault",
            chains: BITCOIN,
            section: "3.8",
            detects: "An address whose own payments carry the notes THORChain, and the networks built like it, \
                      write into every payment they make: which payment in it answers. Such a network keeps its \
                      bitcoin at a few addresses, its vaults, and changes them every few days. The trace stops \
                      there."
                .into(),
            thresholds: vec![
                format!(
                    "At least {VAULT_MIN_NOTED} payments out noted OUT: or REFUND: on one page of the address's \
                     newest confirmed history, and each of them spends from this address alone. Medium."
                ),
                format!(
                    "The network is named where a payment noted MIGRATE: links the address to a vault a label \
                     names; where such a payment states a block number within {} of the network's own at that time; \
                     or by the swap orders it received: THORChain where at least {VAULT_MIN_ORDERS} name its accounts \
                     and none Maya's, Maya where at least {VAULT_MIN_ORDERS}, and {VAULT_MAYA_ORDERS_PERCENT}% of \
                     those that name either, name Maya's. Not where two of these disagree.",
                    n(VAULT_CLOCK_WITHIN)
                ),
                "Read on the page the deposit-address rule reads, without a request of its own; at a busy \
                 wallet on the page read beside the trace, and then said beside it."
                    .into(),
            ],
            limits: "Anyone could write such notes on purpose. A vault opened a short time ago has made too few \
                     such payments and is not recognised."
                .into(),
        },
        Rule {
            id: "service.busy_wallet",
            name: "Busy wallet",
            chains: ACCOUNT,
            section: "4",
            detects: "An address with a very long history, as an exchange's or another service's hot wallet has. \
                      The trace stops there."
                .into(),
            thresholds: vec![
                format!(
                    "At least {} transactions or token transfers (whichever is larger): Medium; at least {}: \
                     High.",
                    n(ACCOUNT_SERVICE_MEDIUM),
                    n(ACCOUNT_SERVICE_HIGH)
                ),
                format!(
                    "Or more movements of the asset than the trace's history limit ({} unless the trace set \
                     another): Medium. At the address a trace starts at, or a wallet labelled as a \
                     perpetrator's or a person's, that is reported as not followed instead, never as a \
                     service.",
                    n(AccountTraceConfig::default().max_history.into())
                ),
                "Some sources count only so far: such a count is a lower bound, and the evidence says \"at \
                 least\". A wallet labelled as a perpetrator's or a person's, and the address a trace starts \
                 at, are not stopped by the activity count."
                    .into(),
            ],
            limits: "That it is a custodial service, or which one: being busy is a sign, not proof. The counts \
                     cover the address's whole history to date, not only up to the traced transfer, so an address \
                     that became busy later is over-reported."
                .into(),
        },
        Rule {
            id: "service.tx_shape",
            name: "Transaction shape",
            chains: BITCOIN,
            section: "3.3a",
            detects: "A transaction shaped like a service's: many deposit addresses swept together (a \
                      consolidation), or one wallet paying many people at once (a batch payout). The trace \
                      stops there unless the rules below make it the owner's own."
                .into(),
            thresholds: vec![
                format!(
                    "Consolidation (at most two recipients): {CONSOLIDATION_MIN_INPUTS} or more distinct input \
                     addresses is Low (noted, followed), {CONSOLIDATION_SERVICE_INPUTS} or more Medium (stops). \
                     With more recipients, the same when there are at least {SPEND_INPUTS_PER_RECIPIENT} input \
                     addresses per recipient."
                ),
                format!(
                    "Batch payout (many distinct output addresses, fewer inputs): {BATCH_MIN_OUTPUTS} or more \
                     is Low, {BATCH_SERVICE_OUTPUTS} or more Medium, {BATCH_HIGH_OUTPUTS} or more High."
                ),
                format!(
                    "Not a service, followed: a consolidation most of whose {SAMPLE_INPUTS} largest inputs had \
                     been unspent for over {DORMANT_AFTER_DAYS} days (an owner moving old coins)."
                ),
                format!(
                    "Not a service: a consolidation of {POSTMIX_MIN_INPUTS} or more inputs, at least \
                     {POSTMIX_STANDARD_PCT}% of them standard CoinJoin amounts and at least \
                     {POSTMIX_FROM_COINJOIN_PCT}% of the sampled ones made by CoinJoins (one user merging mixed \
                     coins)."
                ),
                format!(
                    "Not a service: a consolidation paying a chosen amount (exactly one of its two outputs is a \
                     multiple of {} BTC) whose sampled inputs were mostly funded by one address (at least \
                     {REGATHER_MIN_FUNDED}, and {REGATHER_FUNDED_PCT}%, of them): one owner regathering coins.",
                    btc(CHOSEN_AMOUNT_UNIT)
                ),
                "Not a service: at least half of the input addresses carry a perpetrator's or a sanctioned \
                 person's label (that wallet's own transaction)."
                    .into(),
                format!(
                    "Forward only: a consolidation of {CONSOLIDATION_MIN_INPUTS} or more input addresses (Low by \
                     shape) with a sanctioned person's labelled addresses among its inputs, but fewer than half of \
                     them, stops as Medium: that person's deposit at a service (labels on)."
                ),
            ],
            limits: "That the transaction looks like a service's, not which service, nor that it is one: a \
                     large owner, or a launderer paying many mules, can look the same."
                .into(),
        },
        Rule {
            id: "service.mining_payout",
            name: "Mining pool payout",
            chains: BITCOIN,
            section: "3.3",
            detects: "Traced back, a batch payout funded by newly mined coins: a mining pool paying its miners."
                .into(),
            thresholds: vec![format!(
                "Its sampled inputs (up to {SAMPLE_INPUTS}, the largest) are all newly mined (coinbase) \
                 outputs, from at least {MINED_MIN_SAMPLED} sampled transactions or as many as the payout has \
                 inputs: High when they hold at least {MINED_HIGH_COVERAGE_PCT}% of the input value, otherwise \
                 Medium."
            )],
            limits: "Which pool, unless a label names it, or which miner's share the traced funds were.".into(),
        },
    ]
}

/// Bitcoin: a wallet that pays many people, batch after batch (ADR-0156).
fn batch_wallets() -> Vec<Rule> {
    vec![
        Rule {
            id: "service.batch_run",
            name: "Wallet that pays many people in batches",
            chains: BITCOIN,
            section: "3.4b",
            detects: "The traced coin was spent by a wallet that pays many people, one small batch after \
                      another, each out of the change of the one before. What it pays belongs to the people \
                      it pays, so the trace stops at the coin. Forward traces only."
                .into(),
            thresholds: vec![
                format!(
                    "A batch: at most {BATCH_RUN_MAX_INPUTS} coins spent, at least {BATCH_RUN_MIN_OUTPUTS} \
                     different addresses paid (its change is one of them), and no CoinJoin."
                ),
                format!(
                    "The next one spends the largest output, which has the address type of a coin spent, \
                     within {} hours, with the same version, the same use of the lock time and the same \
                     sequence number.",
                    BATCH_RUN_WITHIN / 3_600
                ),
                format!(
                    "Together they pay {BATCH_SERVICE_OUTPUTS} different addresses or more, the change left \
                     out, within {BATCH_RUN_STEPS} payments after the first. Always Medium."
                ),
                format!(
                    "Says nothing, and the trace goes on, where {BATCH_RUN_EQUAL_PCT}% or more of the amounts \
                     are equal or {BATCH_RUN_ONE_TYPE_PCT}% or more of the receivers' addresses are of one \
                     type: one person dividing their own money makes such payments too."
                ),
                "Not for the start's own payments, nor for those a label shows to be a perpetrator's or a \
                 listed person's."
                    .into(),
            ],
            limits: "Whose wallet it is, and that a company runs it. One person who pays unequal amounts to \
                     addresses of several types, all their own, looks the same: how many such wallets there \
                     are cannot be counted from the ledger."
                .into(),
        },
        Rule {
            id: "label.batch_run",
            name: "Named from a later coin of a wallet that pays many people",
            chains: BITCOIN,
            section: "3.4b",
            detects: "A wallet that pays many people in batches, as in the rule before, named from a label on \
                      a coin that one of those payments spends."
                .into(),
            thresholds: vec![
                format!(
                    "All labels on the coins those payments spend name one service; two names, a mixer's or a \
                     mining pool's name nobody. Where none has a label, the next payments of the wallet are \
                     read for one, up to {BATCH_RUN_STEPS} after the first in all."
                ),
                format!(
                    "Where they have none either, the payment that ends the run is asked: it spends the last \
                     payment's largest output, which held {BATCH_END_CHANGE_PCT}% or more of what that one paid \
                     out, within {} hours, put together the same way, and gathers it with coins of one service. \
                     Not where it has one output, {BATCH_END_EQUAL_OUTPUTS} equal ones, or signs that several \
                     people built it.",
                    BATCH_END_WITHIN / 3_600
                ),
                "Confidence: the label's, at most Medium.".into(),
            ],
            limits: "It rests on the payments being one wallet's and on the label being right.".into(),
        },
    ]
}

/// Bitcoin: a wallet named by the company its change goes home to (ADR-0181).
fn change_home() -> Rule {
    Rule {
        id: "label.change_home",
        name: "Named by where the wallet's change went",
        chains: BITCOIN,
        section: "3.4c",
        detects: "The traced coin was spent on other people, and the change of that payment went to a new \
                  address. The next payment of the same wallet gathers it with coins of one company, so the \
                  coin was likely paid into an account there. Forward traces only."
            .into(),
        thresholds: vec![
            format!(
                "The coin was at an address of an old type (1… or 3…). The payment that spent it spends coins of \
                 one address or at most {HOME_MAX_INPUTS} coins, and pays {HOME_MIN_PAID} addresses or more, none of them its own."
            ),
            "Or it moves everything into one new address of a newer type, which such a payment then spends alone; \
             or it pays fewer, and also spends the change of such a payment."
                .into(),
            format!(
                "Or it spends one coin on one address, a whole number of {HOME_ROUND_UNIT} satoshis, and the rest, no \
                 whole number of {HOME_ODD_UNIT}, goes to a new address of the coin's own type. Up to {HOME_ROUND_RUN} such \
                 payments in a row are followed until one gathers the rest with coins of one named service."
            ),
            format!(
                "Or it spends one coin on two addresses at {HOME_RATE_LEAST} satoshis per virtual byte or more, and exactly \
                 one of them is new, of the coin's own type, and spent next in a payment put together the same way \
                 whose fee rate differs by {HOME_RATE_PERCENT}% at most. That one is the change; a payment of more than \
                 {HOME_RATE_GATHERS} coins names nobody."
            ),
            format!(
                "Its change is at an address of a newer type (bc1…) that received nothing else, spent within {} \
                 hours by a payment with the same version, the same use of the lock time and the same sequence \
                 number. Up to {HOME_RUN_STEPS} more payments out of the change alone are followed.",
                HOME_SPENT_WITHIN / 3_600
            ),
            "The payment that gathers the change spends coins of one named service, one of them at an address \
             of the deposit's type, and shows no sign that several people built it."
                .into(),
            format!(
                "Of its other coins at addresses of the change's type, up to {HOME_COINS_READ} are looked at: all \
                 come from payments put together the same way, at least one from another payer within {} days, \
                 and no label among their payers names anybody else.",
                HOME_COINS_WITHIN / 86_400
            ),
            format!(
                "At most {HOME_READS} answers are read for a payment; past that it says nothing. Confidence: the \
                 label's, at most Medium."
            ),
        ],
        limits: "Whose account it is; only the company can say. It rests on the payments being one wallet's \
                 and on the labels being right. Not for the start's own coins, nor where a label is already on \
                 the deposit."
            .into(),
    }
}

/// Bitcoin: names worked out from what a labelled address shares with another, and what a
/// transaction not in a block yet leaves open.
fn named_by_others() -> Vec<Rule> {
    vec![
        Rule {
            id: "label.company_key",
            name: "Named by a company's key",
            chains: BITCOIN,
            section: "3.6",
            detects: "A shared-signature address, one that needs several keys to pay out, whose script holds the \
                      key a service puts into all the addresses of this kind it gives out. The script is \
                      shown by the first payment out of the address."
                .into(),
            thresholds: vec![
                "The key is on OpenChainTrail's list: every address seen with it that had a name already was one \
                 service's. The address has as many keys as the service's others, as many must sign, and every \
                 listed key is among them; the script shown gives this very address."
                    .into(),
                "Named by the label of the wallet the list points at. Medium where nobody can pay out of the \
                 address without the service's signature; Low where the other keys are enough, since anybody \
                 can put a public key into an address of their own. Never surer than that label."
                    .into(),
                "The address's own label comes first, unless it is a Low one of a service and this name is \
                 surer."
                    .into(),
            ],
            limits: "That the service holds one of the address's keys: not whose account it is, nor whether the \
                     address is a customer's or the service's own. Ask the service to confirm it."
                .into(),
        },
        Rule {
            id: "label.same_key",
            name: "Named by the same key on another chain",
            chains: BOTH,
            section: "3.7",
            detects: "An address without a label whose private key also runs an address that has one. One key \
                      makes one address on Ethereum and its rollups, one on Tron and several on Bitcoin, all \
                      by fixed recipes: whoever can pay out of one can pay out of the others."
                .into(),
            thresholds: vec![
                "On Bitcoin a payment out of the address shows its public key, and that key gives both this \
                 address and the labelled one."
                    .into(),
                "On Ethereum, its rollups and Tron the two addresses have the same digits, and a transaction \
                 signed with the address's own key shows that a key runs it. A contract has none."
                    .into(),
                "As sure as the other address's label. At most Medium where that one is on Tron: a Tron \
                 account can be handed to another key, and whether it was is not looked at."
                    .into(),
                "Only the label of a service counts. An address's own label comes first, unless it is a Low \
                 one of a service and this name is surer. A private key everybody knows names nothing."
                    .into(),
            ],
            limits: "That one key runs both addresses: not that the label on the other one is right, nor who \
                     else holds a copy of the key."
                .into(),
        },
        Rule {
            id: "label.same_wallet",
            name: "Named from the same wallet",
            chains: BITCOIN,
            section: "2",
            detects: "A service named from a label on another address of the same wallet: found by its \
                      transaction's shape, or an address spent together with a labelled one."
                .into(),
            thresholds: vec![
                "The label is on an input of the same transaction (inputs spent together usually belong to one \
                 wallet) or, for a consolidation, on every address that received the swept funds, all one \
                 service's (then at most Medium)."
                    .into(),
                "Confidence: the lower of the shape's and the label's.".into(),
                "Without such a shape: an ordinary payment spent from several addresses ends the trace when it \
                 pays back to one of them and that one carries the service's label (at most Medium)."
                    .into(),
                format!(
                    "Without such a shape, going forward: another address spent in the same payment carries the \
                     label, no other there names a second service, the payment does not look built by several \
                     people, and fewer than {} of its outputs are of one value. Then at most Medium, and never \
                     for a mixer or a mining pool.",
                    crate::btc::SAME_WALLET_EQUAL_OUTPUTS
                ),
                format!(
                    "A trace forward from an address ends at that address when a payment spends it only when at \
                     least {} of the other addresses spent with it carry one service's label and no label \
                     there names another; otherwise the start's own transactions are followed.",
                    crate::btc::START_WALLET_LABELLED_MIN
                ),
            ],
            limits: "That the named service owns the wallet: inputs spent together usually, not always, share \
                     a wallet, and a label can be wrong."
                .into(),
        },
        Rule {
            id: "label.change_address",
            name: "Spent by the service itself",
            chains: BITCOIN,
            section: "2",
            detects: "A deposit coin that a service spent in one of its own payouts, known by where that \
                      transaction returned its change: to the address a label says is where the service keeps the \
                      change of its payouts. Some services never gather deposits first, so the coin a customer \
                      paid in goes to other customers."
                .into(),
            thresholds: vec![
                "Forward the trace ends at the deposit address, also where it started there; backward it ends at \
                 the payout. What the payout pays belongs to its customer, so it is never followed."
                    .into(),
                "Confidence: the label's where a coin of the change address was spent in the transaction too, \
                 otherwise at most Medium."
                    .into(),
                "Where no label says so but the ledger was counted (27 addresses): the payment must spend the coins \
                 of two addresses or more, pay two outputs, and leave that address less than each coin spent; at \
                 most Medium. Not where it looks like several people's transaction, nor where a coin spent carries \
                 another service's name."
                    .into(),
                "Not where such labels name two services in one transaction, not for a coin at the change address \
                 itself, and, where no coin of that address was spent in it, not where at least half of the input \
                 addresses carry a perpetrator's or a sanctioned person's label."
                    .into(),
            ],
            limits: "That the service made the transaction: anybody can pay an address, and a label can be \
                     wrong. Nor where the customer's money went next: only the service's records, or a public \
                     ledger it keeps, say that."
                .into(),
        },
        Rule {
            id: "service.same_wallet",
            name: "Spent from a busy wallet",
            chains: BITCOIN,
            section: "3.3b",
            detects: "The traced coin was spent together with coins of a busy address, in a payment that also \
                      pays back to that address: the coin was that busy wallet's already, and whoever it pays \
                      is that wallet's payee."
                .into(),
            thresholds: vec![
                "The payment is no CoinJoin, spends coins of at least two addresses, and one of its outputs \
                 goes back to one of them."
                    .into(),
                format!(
                    "That address has at least {} transactions and {} spent outputs. Medium, however busy it is.",
                    n(SERVICE_MEDIUM_TXS),
                    n(SERVICE_MEDIUM_SPENDS)
                ),
                "Not at the start's own wallet, not where labels on the addresses spent name two services, and \
                 not where a sign shows that several people built the payment, as a buyer and a seller do."
                    .into(),
            ],
            limits: "Who runs the wallet. Many payments fit a service's shared wallet and also one busy \
                     person's or company's. A payment that two people built without any of those signs (a \
                     PayJoin, some sales) looks the same."
                .into(),
        },
        Rule {
            id: "unconfirmed",
            name: "Unconfirmed transaction",
            chains: BITCOIN,
            section: "2",
            detects: "A transaction on the route is not in a block yet.".into(),
            thresholds: vec![
                "Funds at rest in it are Medium, not a fact; any lead whose route passes through it is at most \
                 Medium."
                    .into(),
            ],
            limits: "That the transaction will be confirmed as it stands: it can still be replaced or dropped, \
                     and the amounts and where they went with it."
                .into(),
        },
    ]
}

/// Allocation after mixing, and what only the account chains have: swaps, deposit
/// addresses, contracts and unexplained credits.
fn amounts_and_accounts() -> Vec<Rule> {
    vec![
        Rule {
            id: "allocation",
            name: "Allocation after mixing",
            chains: BOTH,
            section: "5",
            detects: "The traced funds were mixed with other funds at an address or in a transaction. From there \
                      on, which payments carried them is decided by the trace's allocation rule."
                .into(),
            thresholds: vec![
                "Pro-rata (the default): each payment carries a proportional share. FIFO: first in, first out. \
                 LIFO: last in, first out. LIBR: the lowest intermediate balance rule. Poison: every payment \
                 counts as wholly traced (an upper bound)."
                    .into(),
                "Bitcoin traces use pro-rata; Ethereum, its rollups and Tron can use any of the five.".into(),
                "Whatever the rule, the part the other funds could not have covered is traced funds: it is \
                 shown as \"at least\", and when it is the whole amount the amount is a fact again. On Bitcoin \
                 none is passed on past a Lightning channel close or a CoinJoin change matched by amount."
                    .into(),
            ],
            limits: "Which coins or units went where after mixing: the chain cannot tell. Another rule can give \
                     other amounts, and Poison overstates on purpose."
                .into(),
        },
        Rule {
            id: "swap",
            name: "Swap",
            chains: ACCOUNT,
            section: "4.3",
            detects: "Traced funds sent to a contract while the same transaction paid the sender another asset: \
                      a swap. The trace continues in the asset received."
                .into(),
            thresholds: vec![
                "The traced share of what was sent is applied to what came back (an allocation, Medium)."
                    .into(),
                format!(
                    "Several assets on one side share the money by worth where that is known without a price: one \
                     asset by amount, the coin and its wrapped form as one, known dollar tokens as a dollar each. \
                     Less than one part in {} of a whole unit gets nothing.",
                    n(SWAP_DUST_PER_WHOLE as u64)
                ),
                "Assets whose worth beside each other is not known share equally; the step says so.".into(),
                "A swap that pays a different address (swap and send) ends at the contract. Wrapping ether \
                 into WETH and unwrapping it are swaps at the WETH contract."
                    .into(),
            ],
            limits: "That the address received another asset in the same transaction, not that those units are \
                     the traced funds: amounts after a swap are allocations."
                .into(),
        },
        Rule {
            id: "account.deposit_address",
            name: "Deposit address",
            chains: ACCOUNT,
            section: "4.1",
            detects: "An address that forwards everything it receives to one service wallet, as a customer's \
                      deposit address at an exchange does. The trace stops there."
                .into(),
            thresholds: vec![
                format!(
                    "Every payment it made in the asset went to one wallet and left at most {}% of the payment \
                     behind, and it received from at least one other address.",
                    pct(SWEEP_LEFTOVER_PER_MILLE as f64 / 10.0)
                ),
                format!(
                    "Ether paid to a wallet with a label may leave more, at most {} ETH, when what stays is a whole \
                     multiple of {} ETH to the last unit and at least one payment that did so was not a round sum \
                     itself: an exchange's automatic sweeps keep such a reserve for fees. Then at most Medium.",
                    SWEEP_RESERVE_MOST as f64 / 1e18,
                    SWEEP_RESERVE_STEP as f64 / 1e18
                ),
                "The wallet it pays is a custodial service by label (exchange, token issuer, swap service, \
                 payment processor, wallet service, gambling, darknet market, sanctioned, unidentified \
                 service), or busy and not a contract. Always paying a DEX pool, bridge, DeFi protocol or mixer \
                 is swapping or bridging, not depositing."
                    .into(),
                format!(
                    "Medium; High with {DEPOSIT_HIGH_SWEEPS} or more sweeps from {DEPOSIT_HIGH_SENDERS} or more \
                     senders, or, for a token, when the address's first native coin (to pay the fee) came from \
                     the collecting wallet itself (gas funding). Named from the collecting wallet's label when \
                     it has one; the confidence is then the lower of the two."
                ),
                format!(
                    "With labels: payments to several wallets still count when every labelled \
                     one names the same service and at most {DEPOSIT_MAX_UNLABELLED_COLLECTORS} has no label. That one \
                     must be busy, paid wholly before or wholly after the labelled ones (the service moved wallets), \
                     and the service must have paid this address's first native coin for fees; then at most Medium."
                ),
                "When the fee payer alone is labelled, its name is given as a possibility in the evidence, \
                 never as the title: a customer's own withdrawal from that service pays a new wallet's first fee \
                 the same way."
                    .into(),
            ],
            limits: "That the address behaves like a deposit address, not whose account it is: the service can be \
                     asked who it belongs to."
                .into(),
        },
        Rule {
            id: "account.deposit_code",
            name: "Deposit contract",
            chains: ACCOUNT,
            section: "4.1a",
            detects: "A contract whose code is the same, byte for byte, as that of the contracts a service gives its \
                      customers as deposit addresses. The trace stops there, also when the contract has paid \
                      nobody yet."
                .into(),
            thresholds: vec![
                format!(
                    "The code is on OpenChainTrail's list: at least {DEPOSIT_CODE_MIN_PAYING} contracts with it were seen \
                     paying, and at least {DEPOSIT_CODE_SAME_SERVICE_PERCENT}% of those paid wallets of one service \
                     (where no label names it: one wallet). Parts of protocols, and code that several services \
                     share, are left out. Ethereum only."
                ),
                format!(
                    "Named by the label of the wallet these contracts pay. Medium when {DEPOSIT_CODE_MEDIUM_PAYING} or \
                     more were seen paying, never High, and never surer than that label. A name below the \
                     trace's stop level is a possibility in the evidence, not the title."
                ),
                "Where no label names that wallet, it is an unidentified service's when the wallet is busy; \
                 otherwise the trace ends at a contract."
                    .into(),
            ],
            limits: "That the contract is one of that service's deposit addresses, by its code: not whose account it \
                     is. Anyone can make a contract with the same code, so ask the service to confirm it."
                .into(),
        },
        Rule {
            id: "account.contract",
            name: "Sent to a contract",
            chains: ACCOUNT,
            section: "4",
            detects: "The address holds contract code: funds sent to it are pooled with other users' funds, so \
                      the trace stops there."
                .into(),
            thresholds: vec![
                "Whether an address holds code is read from the chain. Smart-contract wallets that hold their \
                 owners' funds like a plain address (Safe multisigs: on Ethereum by their code, on Tron by \
                 their contract name) are followed instead."
                    .into(),
            ],
            limits: "Who runs the contract (a verified contract name is a fact about its code, not its \
                     operator), or which of its later payments carried the funds."
                .into(),
        },
        Rule {
            id: "account.unexplained_credit",
            name: "Credit without a transfer",
            chains: ACCOUNT,
            section: "4",
            detects: "Traced back, the address paid out more than its history shows it received, or the payment \
                      itself is not in its history: where those funds came from is not shown as a transfer."
                .into(),
            thresholds: vec![
                "Medium. Staking withdrawals, rewards and some bridge or contract credits do not appear as \
                 transfers in an address's history."
                    .into(),
            ],
            limits: "Where the credit came from: it is not in the history.".into(),
        },
    ]
}

/// What is said as "possibly", beside a trace: it stops no trace and changes no amount or end.
fn possible_patterns() -> Vec<Rule> {
    vec![
        Rule {
            id: "address.lookalike",
            name: "Look-alike address",
            chains: ACCOUNT,
            section: "4.6",
            detects: "Two different addresses among one wallet's counterparties (or the wallet itself and a \
                      counterparty) begin and end with the same characters: the pattern of address poisoning, \
                      where a copy of an address the wallet uses is put into its history to be picked by mistake."
                .into(),
            thresholds: vec![
                format!(
                    "The two share at least their last {LOOKALIKE_MIN_END} characters, and with the shared start at least \
                     {LOOKALIKE_MIN_SHARED_EVM} characters in all on Ethereum and the rollups (counted after 0x; capital and small \
                     letters count as the same) or {LOOKALIKE_MIN_SHARED_TRON} on Tron (counted after the T). The shared \
                     characters are a fact."
                ),
                "The address that appears later among the movements read is reported against the earlier one. \
                 Both first movements and every payment the wallet made to the later address are facts read \
                 from the chain."
                    .into(),
                "That the later address was made to be mistaken for the earlier one is an inference and always \
                 Low: shown as \"possibly\", never followed or acted on by a trace."
                    .into(),
                format!(
                    "On an address's page only the movements listed are compared. On a trace, the payer's most \
                     recent activity is read ({SEED_LOOKALIKE_PAGES} pages at most) and only the address the trace starts at is checked."
                ),
            ],
            limits: "Which of the two is the copy, who made it, or that any payment was a mistake: one owner can \
                     hold two similar addresses, and \"earlier\" is the order among the movements read, not in \
                     the wallet's whole history. Nothing shown does not mean no look-alike exists."
                .into(),
        },
        Rule {
            id: "service.payout_chain",
            name: "Possibly a service's payout chain",
            chains: BITCOIN,
            section: "3.4a",
            detects: "The trace went on from an address through a run of quick payments, each spending one coin \
                      into a payment and its change, all at one fee rate. A swap service's or an exchange's wallet \
                      paying its customers looks like this, and so does one holder paying out in parts by script."
                .into(),
            thresholds: vec![
                format!(
                    "At least {PAYOUT_CHAIN_MIN_STEPS} transactions in a row, each with one input and two outputs that can carry \
                     value, each spending an output of the one before and confirmed at most {} minutes after it, at \
                     its fee rate to within {PAYOUT_CHAIN_FEE_RATE_PERCENT}%. These are facts read from the transactions.",
                    PAYOUT_CHAIN_MAX_GAP_SECS / 60
                ),
                "The transaction that paid the coin the run starts from was made at another fee rate: the hand \
                 that paid in is not, by that sign, the hand that pays out."
                    .into(),
                format!(
                    "Where a payment before the run, made at the run's own fee rate, gathered the coin with coins of \
                     other addresses ({PAYOUT_CHAIN_JOINED_ADDRESSES} or more in all) and each payment from there to the run came \
                     within {} minutes, the paying hand had the coin already then: the last payment before that at another fee \
                     rate is the payment in, and every way on from there is behind the run.",
                    PAYOUT_CHAIN_MAX_GAP_SECS / 60
                ),
                format!(
                    "Said only on a forward trace, and only where the ends reached through the run hold at least \
                     {PAYOUT_CHAIN_MIN_SHARE_PERCENT}% of the traced amount."
                ),
                "That the run is a service's is an inference and always Low: shown as \"possibly\", it stops no \
                 trace and changes no amount or end."
                    .into(),
            ],
            limits: "Whose the run is. If it is a service's, the ends after it are that service's payments to \
                     other people and the address paid just before it is the one to ask about; if it is one \
                     holder's, the ends are where that holder sent the funds. The shape cannot tell which: a \
                     documented thief's own chain shows it too."
                .into(),
        },
        Rule {
            id: "service.pays_into",
            name: "Possibly an address at a named exchange",
            chains: BOTH,
            section: "4.7",
            detects: "The trace ended at a busy wallet no label names, and that wallet's own payments went \
                      to wallets one exchange lists as its own. A deposit address the exchange gave a customer \
                      forwards what it receives like this, and so does one of the exchange's own wallets."
                .into(),
            thresholds: vec![
                "The first page of the wallet's history of the asset that reached it is read (on Bitcoin the newest), and only its \
                 payments out are counted. Payments it received say nothing: an exchange pays its customers \
                 from its wallets too."
                    .into(),
                format!(
                    "At least {PAYS_INTO_MIN_PAYMENTS} of those payments went to wallets known to be the exchange's, and \
                     what was paid to anyone else is at most one part in {PAYS_INTO_ELSEWHERE_DIVISOR} of everything paid out. \
                     These are facts read from the ledger and the label data."
                ),
                "A wallet counts as the exchange's own by a label of an exchange at Medium or above, all such labels naming one \
                 exchange (a wallet number after the name, as in \"Binance 14\", is not part of the name); \
                 an address a label calls a customer's deposit address does not count."
                    .into(),
                "On Bitcoin the newest page of the address's history is read. A payment is an output of a \
                 confirmed transaction that spends from the address, to an address that transaction does \
                 not spend from, and only wallets known to be the exchange's own count, not \
                 its customers' deposit addresses."
                    .into(),
                format!(
                    "Looked for on a forward Tron, Ethereum or Bitcoin trace only (the chains it was measured on), at every \
                     busy end that holds at least {PAYS_INTO_MIN_SHARE_PERCENT}% of the traced amount. On Ethereum only where a token \
                     reached the end: a busy wallet's ether history takes minutes to read."
                ),
                "That the address is held at the exchange is an inference and always Low: shown as \"possibly\", \
                 it stops no trace, changes no amount or end, and the end keeps its own name."
                    .into(),
            ],
            limits: "Whose account the address is, and whether it is the exchange's own wallet, a customer's \
                     deposit address there, or a person's wallet that forwards everything to their account at \
                     the exchange: the ledger shows the same payments for all three, and only the exchange's \
                     records say which. The page read is not among the facts \"Check secondary source\" checks. A busy \
                     wallet without the note was not shown to be anyone else's."
                .into(),
        },
        fees_paid_by_one_companys_wallet(),
        Rule {
            id: PAYOUT_MATCH_HEURISTIC,
            name: "Possibly the payment a swap service made for it",
            chains: BOTH,
            section: "4.10",
            detects: "The trace paid into FixedFloat or SideShift, which take one coin and pay out \
                      another, often on another chain. Of the service's own payments out in the \
                      minutes after, one is worth what the service pays for such a deposit."
                .into(),
            thresholds: vec![
                "The service pays out a fixed share of what came in, less a network fee. Each of its payments \
                 out is compared by what it is worth, at the prices of the minute the deposit was made, and by \
                 how long after the deposit it was made."
                    .into(),
                "A payment went into the service when the address paid sent it on to one of the service's wallets, \
                 or a label names it, or, on Ethereum, its contract has the code of the service's deposit \
                 contracts: then even that is only likely, and the note says so."
                    .into(),
                format!(
                    "Looked at are its payments on Bitcoin, Ethereum and Tron in ether, bitcoin, TRX, USDT and \
                     USDC, up to {:.0} minutes after the deposit, {:.0} for bitcoin.",
                    PAYOUT_MATCH_AFTER / 60.0,
                    PAYOUT_MATCH_AFTER_BITCOIN / 60.0
                ),
                format!(
                    "Against it counts every payment of about that size the service made in the {:.0} hours \
                     before and after: the more there are, the likelier one fits by chance. A chain that could \
                     not be read counts against it too.",
                    PAYOUT_MATCH_AROUND / 3_600.0
                ),
                format!(
                    "One is named only where its chance is {:.0}% or more, for deposits worth ${PAYOUT_MATCH_MIN_DOLLARS:.0} \
                     or more, and only once {} minutes have passed since the deposit. For most deposits none is.",
                    PAYOUT_MATCH_CHANCE * 100.0,
                    PAYOUT_MATCH_WAIT_SECS / 60
                ),
                "That the payment was made for this deposit is an inference and at most Medium: shown as \
                 \"possibly\" with its chance, it changes no amount and no end, and the trace goes on there \
                 only when you ask for it."
                    .into(),
            ],
            limits: "No ledger joins the two payments: only the service's records can confirm it. The rates and \
                     wallets are those of December 2026; if the service changes them, fewer payments are named. \
                     Payments out in other coins or on other chains are not looked at, and where none is named, \
                     none was ruled out. What was read is not among the facts \"Check secondary source\" checks."
                .into(),
        },
        in_the_services_list(),
        at_the_payers_own_address(),
        whose_deposit_address(),
        whose_own_wallet(),
    ]
}

/// The rule behind "Possibly a deposit address of …", said of an end by who pays its fees.
fn fees_paid_by_one_companys_wallet() -> Rule {
    Rule {
        id: FEE_PAYER_HEURISTIC,
        name: "Fees paid by a wallet that serves one company",
        chains: &["account"],
        section: "4.13",
        detects: "A new address on Tron cannot pay fees by itself. Companies lend energy to the addresses they \
                  give to customers, from a wallet of their own. The wallet that lent to this address was seen \
                  lending to one company's addresses and to nobody else's."
            .into(),
        thresholds: vec![
            "The lender is on the built-in list: of the addresses it lent to that pay USDT, at least 95 of 100 \
             paid that company's wallets and nobody else's, over all periods of Tron's blocks read from June 2023 to \
             December 2026 together. The list holds no name: the company is the one the lender's own label names, \
             at Medium or above."
                .into(),
            format!(
                "The loan lies at most {FEE_LENDER_GRACE_DAYS} days before the first or after the last day the lender was \
                 seen so: such wallets are replaced."
            ),
            format!(
                "Nothing is said where lenders of two companies lent to the address, where it paid USDT to an address \
                 labelled as another company's, or where it paid more than {FEE_PAYER_MAX_PAYEES} addresses."
            ),
            format!(
                "High only where the lender was seen in at least {FEE_LENDER_HIGH_PERIODS} periods, and never surer than \
                 the lender's own label."
            ),
            format!(
                "Looked for on a forward Tron trace only, at every end no label names that \
                 holds at least {FEE_PAYER_MIN_SHARE_PERCENT}% of the traced amount, on the newest page of each one's transactions."
            ),
            "Shown as \"possibly\" beside the end: it stops no trace and changes no amount or end.".into(),
        ],
        limits: "Which customer the address was given to: only the company's records say. A company that runs payments \
                 for shops (a payment processor) does the same for theirs, and the shop is not known. Two addresses with the \
                 same lender are not one owner's. An end without this note was not shown to be nobody's: the \
                 wallet that paid its fees may only be missing from the list."
            .into(),
    }
}

/// A payment into a bridge nobody can read, followed to the payer's own address on another chain (ADR-0184).
fn at_the_payers_own_address() -> Rule {
    Rule {
        id: OWN_ADDRESS_HEURISTIC,
        name: "Likely moved on to the payer's own address on another chain",
        chains: &["account"],
        section: "4.15",
        detects: "A trace ends at a bridge, a swap service or a contract whose records OpenChainTrail cannot read. \
                  At about the same time the address that sent the payment got nearly the same worth on another chain."
            .into(),
        thresholds: vec![
            "Payments out of Ethereum, Arbitrum One, OP Mainnet and Base, and what the same address got on the other ones \
             and on BNB Chain, Polygon, Avalanche, Linea, Unichain and Scroll, where one key holds it too. On the last six no trace \
             goes on. Compared are ether, bitcoin and dollar coins; a payment that also bought another coin is left out, and so is an end at an exchange."
                .into(),
            format!(
                "What arrived is worth {:.0}% to {:.0}% of what was paid, at the day's prices, and came at most {} \
                 seconds before the payment or {} minutes after it. What the address's own transactions brought does \
                 not count.",
                OWN_ADDRESS_LEAST * 100.0,
                OWN_ADDRESS_MOST * 100.0,
                OWN_ADDRESS_BEFORE,
                OWN_ADDRESS_AFTER / 60
            ),
            format!(
                "Its chance comes from how much oftener such a receipt follows a payment than precedes one, by the part \
                 that arrived, the time, the sum and the coin. Every other such receipt within {} minutes either side \
                 counts against it.",
                OWN_ADDRESS_AROUND / 60
            ),
            format!(
                "\"Likely\" from a chance of {:.0}% on (Medium), \"possibly\" from {:.0}% (Low), below it nothing. \
                 Payments worth less than ${OWN_ADDRESS_MIN_DOLLARS:.0} are not looked at.",
                OWN_ADDRESS_LIKELY * 100.0,
                OWN_ADDRESS_POSSIBLY * 100.0
            ),
            "It changes no amount and no end. Only a \"likely\" one is followed on by itself, as a trace of its own."
                .into(),
        ],
        limits: "No ledger joins the two payments, so it stays an inference. Money sent to somebody else's address, or to \
                 a chain OpenChainTrail does not read, is not found, and money that only passed through such a chain can be \
                 taken for the payment's. Ether paid by a contract on Arbitrum One, OP Mainnet, Linea, Unichain and Scroll is in no list: for a payment in \
                 ether the jump of the address's balance shows it, for any other it is missed. Where nothing is said, nothing was ruled out. What was read is not among the facts \
                 \"Check secondary source\" checks."
            .into(),
    }
}

/// An account without a name, worked out from its own payments on its page (ADR-0190).
fn whose_deposit_address() -> Rule {
    Rule {
        id: WHOSE_HEURISTIC,
        name: "Whose customer's deposit address it likely is",
        chains: &["account"],
        section: "4.16",
        detects: "The page of an account on Ethereum, Arbitrum One, Base or Tron no label names. All that came in went on to one service's own \
                  wallets, as at a deposit address the service gives a customer."
            .into(),
        thresholds: vec![
            format!(
                "Read are its newest {WHOSE_PAYMENTS_READ} payments each way in ether, USDT and USDC (on Tron {WHOSE_PAYMENTS_READ_TRON}, in USDT). Of each coin paid \
                 out, at least {WHOSE_TO_SERVICE_PERCENT}% went to wallets labelled as that one service's own, and at least \
                 {WHOSE_PASSED_ON_PERCENT}% of what had come in was paid on."
            ),
            format!(
                "A coin never paid on may be {WHOSE_LEFT_DOLLARS} dollars at most, or {} ether, which pays fees; or any sum, \
                 once {WHOSE_PAYMENTS_DESPITE_STUCK} payments went to the service.",
                SWEEP_RESERVE_MOST as f64 / 1e18
            ),
            format!(
                "Where that names none, but on Tron: payments of other tokens whose contract it called itself. {WHOSE_TOKEN_PAYMENTS} or more, \
                 {WHOSE_TO_SERVICE_PERCENT}% of all, went to the one service; or {WHOSE_TOKEN_PAYMENTS_MANY} or more, {WHOSE_TOKEN_MANY_PERCENT}% of \
                 all, and none to another named one."
            ),
            format!(
                "\"Likely\" (Medium) from {WHOSE_LIKELY_PAYMENTS} payments on, or with one into a wallet only deposit addresses \
                 pay (counted over a week); \"possibly\" (Low) with fewer, or where the wallets' own names are only Low. Never surer: it reads less than the deposit \
                 check of a trace."
            ),
            format!(
                "One that pays more than {WHOSE_WALLETS_PAID_MOST} wallets of the service, or got {WHOSE_FROM_SERVICE_PERCENT}% or more of \
                 its money from them, may be the service's own: it is said to be \
                 \"an address of\" it."
            ),
        ],
        limits: "Whose account it is; only the service can say. A company that sends all it earns to its own account at \
                 an exchange looks the same. Contracts are left out, but for a few kinds that can only hand on what they \
                 get. Where nothing is said, the owner is unknown."
            .into(),
    }
}

/// An account without a name that is no deposit address: a company's own wallet (ADR-0197).
fn whose_own_wallet() -> Rule {
    Rule {
        id: OWN_WALLET_HEURISTIC,
        name: "Whose own wallet it likely is",
        chains: &["account"],
        section: "4.17",
        detects: "The page of an account on Ethereum, Arbitrum One or Base no label names. Deposit addresses that pay it also paid one company's \
                  own wallets, or it moves money to and from one exchange's own wallets itself."
            .into(),
        thresholds: vec![
            format!(
                "Read are its newest {OWN_PAYMENTS_READ} payments each way in ether, USDT and USDC and, where \
                 {OWN_PAYERS_LEAST} addresses or more paid it, the newest {OWN_PAYER_PAYMENTS} payments of {OWN_PAYERS_ASKED} of them. \
                 A payer counts from {OWN_LEAST_DOLLARS} dollars or {} ether.",
                OWN_LEAST_WEI as f64 / 1e18
            ),
            format!(
                "By its payers: {OWN_PAYERS_AGREE} or more without a name that pay {OWN_PAYER_PAYS_MOST} addresses at most also paid \
                 that company's own wallets, and they are {OWN_ONE_COMPANY_PERCENT}% of those that paid any company's."
            ),
            format!(
                "By its own payments: {OWN_TO_EXCHANGE_PERCENT}% of the worth and {OWN_TO_EXCHANGE_DOLLARS} dollars or more go to one \
                 exchange's own wallets, {OWN_ONE_COMPANY_PERCENT}% of all it paid to companies; and the exchange pays it too, or two of \
                 its wallets are among {OWN_RECIPIENTS_LEAST} addresses paid. Ether is weighed at {OWN_ETHER_DOLLARS} dollars."
            ),
            "\"Likely\" (Medium). Where the two disagree nothing is said. \"An address of\" where it may be a customer's deposit address \
             as well."
                .into(),
        ],
        limits: "Whose wallet it is; only the company can say. A partner of the company whose money goes the same ways \
                 looks the same. Contracts and swap services are left out. Where nothing is said, the owner is unknown."
            .into(),
    }
}

/// A payment into SideShift found in the list the service publishes itself (ADR-0143): at most
/// Medium, and beside the trace too.
fn in_the_services_list() -> Rule {
    Rule {
        id: PAYOUT_LISTED_HEURISTIC,
        name: "Possibly the swap in the service's own list",
        chains: BOTH,
        section: "4.11",
        detects: "The trace paid into SideShift, which publishes its finished swaps with the exact amounts that \
                  went in and came out. One of them has exactly this payment's amount at that time."
            .into(),
        thresholds: vec![
            "SideShift's list names no address and no transaction, and reaches back an hour or two. OpenChainTrail's \
             project has saved it several times an hour since 24 December 2026."
                .into(),
            format!(
                "The amount must be the same to the last digit, in the same coin on the same chain, and the swap \
                 ordered at most {} hours before the payment's block or {} minutes after it. Where two swaps \
                 fit, none is taken.",
                PAYOUT_LISTED_BEFORE / 3_600,
                PAYOUT_LISTED_AFTER / 60
            ),
            format!(
                "On Tron the listed amount may be up to {PAYOUT_LISTED_TRON_OVER} millionths of a coin more: it \
                 counts what lay at the address before. Every swap within that counts, so two are no answer."
            ),
            format!(
                "The list is used only where nothing is missing from it from the payment up to {} minutes after.",
                PAYOUT_LISTED_DONE / 60
            ),
            format!(
                "The payment out is named where SideShift's known wallet made exactly one payment of the listed \
                 amount in the {} hours after, on Ethereum, Arbitrum, OP Mainnet, Base or Tron. On other chains, \
                 and in bitcoin, only what the list says is shown.",
                PAYOUT_LISTED_PAID_WITHIN / 3_600
            ),
            "That this swap is this payment's is an inference and at most Medium: shown as \"possibly\", it \
             changes no amount and no end, and the trace goes on there only when you ask for it."
                .into(),
        ],
        limits: "The list is SideShift's statement, not a record of a ledger, and only SideShift can confirm whose \
                 swap it was. A swap ordered long before it was paid is not found. What was read is not among the \
                 facts \"Check secondary source\" checks."
            .into(),
    }
}

/// The same on Ethereum and Tron: a key behind two accounts, and a first ether (ADR-0121).
fn connections_of_accounts(same_page: &str) -> Vec<Rule> {
    vec![
        Rule {
            id: "connect.one_key",
            name: "One key signed for them",
            chains: BOTH,
            section: "3.5",
            detects: "On Bitcoin one private key makes several addresses, a form each: a payment out of one shows its \
                      public key, and that key makes the other one too. On Tron an account can hand its signing rights \
                      to another key. The key behind each transaction is read from its signature: one key signed \
                      transactions of both accounts."
                .into(),
            thresholds: vec![
                "On Bitcoin a payment out of one of the two is enough. A key everybody knows shows nothing.".into(),
                "On Tron the newest 200 transactions each account sent are read. One of each account is enough.".into(),
                "There, only transactions with exactly one signature count, and only those that pay, call a contract, or were \
                 signed with the owner's right. A right used only to lend energy or bandwidth is a rental service's."
                    .into(),
                "It is High, and joins the addresses into one group. On Tron the page says that one key signed for them, \
                 never that they have one owner."
                    .into(),
                same_page.into(),
            ],
            limits: "Who held the key, and whether the accounts are one person's: a service holds the keys of many \
                     customers, and a thief can take an owner's rights."
                .into(),
        },
        Rule {
            id: "connect.first_ether",
            name: "Gave the other its first ether",
            chains: ACCOUNT,
            section: "3.5",
            detects: "On Ethereum a new wallet needs ether before it can do anything. One of the two sent the other the \
                      first it ever received."
                .into(),
            thresholds: vec![
                "Only a payment by a transaction counts, not ether a contract sent. Looked for on Ethereum itself, not on \
                 its rollups."
                    .into(),
                format!(
                    "Left out where the giver is a labelled service, has more than {} transactions or token transfers, or \
                     made more than {CONNECT_GIVER_MAX_PER_DAY} a day on the days it did anything: such wallets open \
                     wallets for strangers.",
                    n(CONNECT_GIVER_MAX_TXS)
                ),
                "It is Low and joins nobody.".into(),
                same_page.into(),
            ],
            limits: "How often it is one owner: the estimates for wallets whose owners are not known do not agree, so the page \
                     gives no number. People also open wallets for others."
                .into(),
        },
    ]
}

/// "Are these wallets connected?": what links two addresses, strongest first (ADR-0115).
fn connections() -> Vec<Rule> {
    let same_page = "Said only on the page that compares addresses: it changes no trace.";
    let mut out = connections_of_accounts(same_page);
    out.extend(vec![
        Rule {
            id: "connect.spent_together",
            name: "Spent together",
            chains: BITCOIN,
            section: "3.5",
            detects: "Coins of both addresses were spent in one transaction, which takes the keys of both. Most \
                      often that is one owner."
                .into(),
            thresholds: vec![
                "One transaction is enough to join the two into one group, and is Medium. It is High where a second \
                 transaction says the same of the two: spent together again, emptied together, or handed back."
                    .into(),
                "A CoinJoin is left out: there several people sign one transaction on purpose. So is a small one of its \
                 shape: as many equal outputs as input addresses, and beside them each one's own change; or two equal outputs and two others that two people's coins explain."
                    .into(),
                format!(
                    "A purchase is left out: there the buyer and the seller sign one transaction. It is told by an \
                     input signed for its own part only, as a marketplace's listing is, by an input address that gets back more than it put in, by a data output beginning with SHORD (an order-book trade in tokens), or by a coin of at most {} sats handed on at \
                     exactly its own value to another address, as a collectible is (a larger one too, where at least {CONNECT_SALE_MIN_OUTPUTS} outputs leave room for a price).",
                    n(CONNECT_CARRIED_MAX_SATS)
                ),
                "The deposit two traders lock up together, as on Bisq, is left out: two input addresses, version 1, no \
                 lock time, final sequence numbers, and the first output a script (the older script form only with a \
                 32-byte note beside it), with at most one other output."
                    .into(),
                same_page.into(),
            ],
            limits: "Who the hand is. A service signs for all its customers, so two addresses at one exchange can \
                     belong to two people, and so can wallets whose keys one thief took. Two people who build one \
                     transaction together in a shape not known here, as in a PayJoin or a Lightning channel both pay \
                     into, would be joined wrongly."
                .into(),
        },
        Rule {
            id: "connect.change",
            name: "Took the change of its payment",
            chains: BITCOIN,
            section: "3.5",
            detects: "One address paid somebody, and the other took what was left over. A wallet usually sends its change \
                      to a fresh address of its own."
                .into(),
            thresholds: vec![
                "Looked for in payments with exactly two outputs, to two addresses that are not the payer's, in no CoinJoin, \
                 purchase or deposit of two traders."
                    .into(),
                format!(
                    "Ten facts give each output points: its address was never used before (+{CARD_NEW}), it is of the inputs' \
                     type (+{CARD_SAME_TYPE}), smaller than every one of several inputs (+{CARD_BELOW_SMALLEST}), the last output (+{CARD_LAST}), \
                     a round amount ({CARD_THREE_ZEROS} for three zeros, {CARD_FOUR_ZEROS} for more), and where it was spent again, by a transaction \
                     with another version ({CARD_OTHER_VERSION}), lock time ({CARD_OTHER_LOCK_TIME}), sequence ({CARD_OTHER_SEQUENCE}) or signature habit \
                     ({CARD_OTHER_SIGNATURES})."
                ),
                format!(
                    "One output is said to be the change only where it leads by {CARD_MIN_LEAD} points, 99 to 1 on the payments \
                     they were fitted on, at an address never used before that is no service's. It is Medium."
                ),
                format!(
                    "It never makes a group of more than {CONNECT_CHANGE_MAX_GROUP} addresses, and three such steps in a row are Low."
                ),
                same_page.into(),
            ],
            limits: "That the other output was the payment: about 1 to 2 answers in 100 may be wrong at wallets of up to 20 \
                     addresses, and more at larger ones. A payment to two other \
                     people who both gave fresh addresses can look the same."
                .into(),
        },
        Rule {
            id: "connect.emptied_together",
            name: "Emptied together",
            chains: BITCOIN,
            section: "3.5",
            detects: "Each address sent on everything it spent, with nothing kept back, to one and the same address \
                      in the same hour. A person moving out of several wallets looks like this, and so do two \
                      people a thief told to pay the same address."
                .into(),
            thresholds: vec![
                format!(
                    "Each did so in a transaction of its own with one output, the last at most {} minutes after the first, \
                     and the amounts are not all the same (one amount for all reads as a price).",
                    CONNECT_WINDOW_SECS / 60
                ),
                format!(
                    "The address they went to has at most {CONNECT_QUIET_MAX_TXS} transactions in its whole history and no \
                     label names it: a busy one is a service that many people pay."
                ),
                format!(
                    "Wallets emptied so make up at least {CONNECT_WAVE_MIN_SHARE_PCT}% of all the payments others ever made to \
                     that address: at one that strangers pay now and then, two meet within an hour by chance."
                ),
                "Alone it is Low and joins nobody. It is Medium, and joins two of them, where a second sign says it of the \
                 same two: they were also spent together, one paid the other, one handed its coins back to the other, \
                 or they were emptied together into a second address."
                    .into(),
                format!(
                    "Where {CONNECT_MANY_EMPTIED} wallets or more were emptied in one go, the page says that the one holder is \
                     possibly a service."
                ),
                same_page.into(),
            ],
            limits: "That it was one person: several people who agreed to pay one receiver in the same hour look the \
                     same, and so do the customers of a service that empties their wallets, or the victims of a thief \
                     who does. Who the receiver is, the ledger does not say."
                .into(),
        },
        Rule {
            id: "connect.pass_through",
            name: "Handed back in the same block",
            chains: BITCOIN,
            section: "3.5",
            detects: "One address was used only to take the other's coins and hand them straight back: a stop on the way \
                      that the same wallet made for itself."
                .into(),
            thresholds: vec![
                "Its whole history was read, only the other address ever paid it, and everything went back there in \
                 the block it came in."
                    .into(),
                "It is Medium, and joins the two into one group.".into(),
                same_page.into(),
            ],
            limits: "Few such pairs with a known owner exist to test it on, so it is never High. A service that made \
                     the stop for a customer would look the same."
                .into(),
        },
        Rule {
            id: "connect.paid",
            name: "One paid the other",
            chains: BOTH,
            section: "3.5",
            detects: "Money went from one address to the other, or both ways.".into(),
            thresholds: vec![
                "One payment is enough to be listed. It is Low and joins nothing: people pay other people.".into(),
                "Payments both ways are said, and stay Low.".into(),
                same_page.into(),
            ],
            limits: "That the two have one owner. It shows that they dealt with each other, nothing more.".into(),
        },
        Rule {
            id: "connect.shared_receiver",
            name: "Both paid the same address",
            chains: BOTH,
            section: "3.5",
            detects: "Both addresses paid one and the same quiet address.".into(),
            thresholds: vec![
                format!(
                    "The address they paid has at most {CONNECT_QUIET_MAX_TXS} transactions in its whole history and no \
                     label names it. It is Low and joins nothing."
                ),
                "That one address paid both is not counted at all: where it was measured, that was as common \
                 between strangers as between addresses of one owner."
                    .into(),
                same_page.into(),
            ],
            limits: "That the two have one owner: two customers of one small seller look the same.".into(),
        },
    ]);
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::account::AllocationRule;

    /// Every heuristic id the engines write.
    fn emitted() -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for src in [
            include_str!("btc.rs"),
            include_str!("btc/forward.rs"),
            include_str!("btc/backward.rs"),
            include_str!("account/engine/mod.rs"),
            include_str!("account/engine/backward.rs"),
            include_str!("account/engine/deposit.rs"),
            include_str!("account/engine/finish.rs"),
            include_str!("account/engine/forward.rs"),
            include_str!("account/engine/leads.rs"),
            include_str!("account/engine/reads.rs"),
            include_str!("account/engine/replay.rs"),
            include_str!("account/engine/state.rs"),
        ] {
            for part in src.split("heuristic: ").skip(1) {
                if let Some(rest) = part.strip_prefix('"') {
                    ids.insert(rest[..rest.find('"').unwrap()].to_string());
                } else if let Some(rest) = part.strip_prefix("format!(\"") {
                    // `format!("allocation.{}", rule.as_str())`: the family and each rule.
                    let family = &rest[..rest.find('{').unwrap()];
                    for r in [
                        AllocationRule::ProRata,
                        AllocationRule::Fifo,
                        AllocationRule::Lifo,
                        AllocationRule::Libr,
                        AllocationRule::Poison,
                    ] {
                        ids.insert(format!("{family}{}", r.as_str()));
                    }
                }
            }
        }
        ids
    }

    #[test]
    fn every_heuristic_the_engines_write_has_a_rule() {
        let ids = emitted();
        for expected in [
            "coinjoin",
            "service.tx_shape",
            "account.deposit_address",
            "allocation.pro-rata",
        ] {
            assert!(ids.contains(expected), "{expected} not found in {ids:?}");
        }
        for id in &ids {
            assert!(rule_for(id).is_some(), "no rule for {id}");
        }
        // Change guesses carry `change.*` ids (`ct_core::claim`'s example) and Bitcoin's
        // allocation claims `allocation.pro_rata`.
        assert_eq!(rule_for("change.address_type").unwrap().id, "change");
        assert_eq!(rule_for("allocation.pro_rata").unwrap().id, "allocation");
        assert_eq!(
            rule_for("coinjoin.whirlpool_tx0").unwrap().id,
            "coinjoin.whirlpool_tx0"
        );
        assert!(rule_for("allocationx").is_none());
    }

    #[test]
    fn ids_are_unique_and_sections_exist() {
        let doc = include_str!("../../../docs/TRACING.md");
        let mut seen = BTreeSet::new();
        for r in rules() {
            assert!(seen.insert(r.id), "{} twice", r.id);
            assert!(
                doc.lines()
                    .any(|l| l.starts_with(&format!("## {}. ", r.section))
                        || l.starts_with(&format!("### {} ", r.section))),
                "{}: TRACING.md has no section {}",
                r.id,
                r.section
            );
            assert!(!r.detects.is_empty() && !r.limits.is_empty(), "{}", r.id);
            for t in r.thresholds.iter().chain([&r.detects, &r.limits]) {
                assert!(!t.contains("  "), "{}: double space in {t:?}", r.id);
            }
        }
    }

    #[test]
    fn thresholds_come_from_the_constants() {
        let change = rule_for("change.x").unwrap();
        assert!(
            change.thresholds[0].contains("0.95"),
            "{:?}",
            change.thresholds
        );
        assert!(
            change
                .thresholds
                .iter()
                .any(|t| t.contains("0.85") && t.contains("0.60"))
        );
        let busy = rule_for("service.busy_address").unwrap();
        assert!(busy.thresholds[0].contains("1,000 transactions and 100 spent outputs"));
        let tx0 = rule_for("coinjoin.whirlpool_tx0").unwrap();
        assert!(
            tx0.thresholds[0].contains("0.001, 0.01, 0.05, 0.5 BTC"),
            "{:?}",
            tx0.thresholds
        );
        assert!(
            tx0.thresholds[1].contains("5% of the pool, or 2.5%"),
            "{:?}",
            tx0.thresholds
        );
        assert!(tx0.thresholds[1].contains("2024-04-24"));
        let deposit = rule_for("account.deposit_address").unwrap();
        assert!(deposit.thresholds[0].contains("at most 1% of the payment behind"));
        let shape = rule_for("service.tx_shape").unwrap();
        assert!(
            shape
                .thresholds
                .iter()
                .any(|t| t.contains("multiple of 0.01 BTC"))
        );
        assert_eq!(n(1_000), "1,000");
        assert_eq!(n(100), "100");
        assert_eq!(n(1_234_567), "1,234,567");
    }

    /// The UI's copy (`app/ui/src/lib/rules.json`) is these rules.
    #[test]
    fn rules_file_is_current() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../app/ui/src/lib/rules.json"
        );
        let want = serde_json::json!({
            "note": "Generated from crates/ct-trace/src/rules.rs; do not edit. Regenerate with CT_UPDATE_RULES=1 cargo test -p ct-trace rules",
            "rules": rules(),
        });
        if std::env::var("CT_UPDATE_RULES").is_ok_and(|v| v == "1") {
            let text = serde_json::to_string_pretty(&want).unwrap() + "\n";
            std::fs::write(path, text).unwrap();
            return;
        }
        let have: serde_json::Value = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        assert!(
            have == want,
            "app/ui/src/lib/rules.json is out of date: run CT_UPDATE_RULES=1 cargo test -p ct-trace rules"
        );
    }
}
