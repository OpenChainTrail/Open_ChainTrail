//! Bitcoin tracing.
//!
//! Value is followed largest-first, so a limited budget is spent on the biggest flows.
//! Allocation is pro-rata (`docs/TRACING.md` §5): a transaction's traced share of its
//! inputs is passed to each output in proportion to the output's value. Fees and rounding
//! are recorded, so leads + fees + dust always add up to the seed amount.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use ct_core::{
    Address, AddressSummary, Claim, Confidence, EntityCategory, Label, OutputSpend, ScriptType,
    TxHabits, TxOutput, UtxoTx,
};
use ct_heuristics::btc::coinjoin::is_standard_denomination;
use ct_heuristics::btc::connect::{joint, joint_but_for_price};
use ct_heuristics::btc::deposit::{DEPOSIT_MIN_TXS, DEPOSIT_PAGE_FULL, page_used};
use ct_heuristics::btc::dormancy::SAMPLE_INPUTS;
use ct_heuristics::btc::lightning::ChannelClose;
use ct_heuristics::btc::{
    ChangeGuess, DepositForwarding, Dormancy, SwapVault, TxShape, VaultNetwork, classify,
    deposit_forwarding, dormancy, service_from_summary, swap_vault,
};
use ct_providers::{BitcoinProvider, ProviderError};
use serde::{Deserialize, Serialize};

use ct_core::entity::{CHANGE_COMES_BACK, LISTED_PERSONS_DEPOSIT};

use crate::labels::LabelLookup;
use crate::report::{
    Direction, Flow, LabelSeen, Lead, LeadKind, Progress, SMALL_BRANCHES_LISTED, SeedOutput,
    SmallBranch, StopReason, TraceConfig, TraceReport, TraceStats,
};

mod ahead;
mod backward;
mod batches;
pub mod change;
mod change_home;
mod forward;
mod handed_on;
mod keys;
mod rest_home;

pub use keys::{key_label, key_label_in, key_twins_in};

/// Where a trace starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "seed", rename_all = "snake_case")]
pub enum Seed {
    /// One output of a transaction.
    Output { txid: String, vout: u32 },
    /// The outputs of `txid` paying `address` (e.g. a victim's payment to a scammer).
    Payment { txid: String, address: Address },
    /// The whole transaction: all outputs (forward) or all inputs (backward).
    Tx { txid: String },
    /// Several outputs or payments, of one transaction or of many, traced forward as one
    /// trace with one accounting (ADR-0095). Each start is an `Output` or a `Payment`.
    Several { starts: Vec<Seed> },
}

/// The most starts one trace takes (ADR-0095): each is a transaction read before the trace
/// begins.
pub const MAX_STARTS: usize = 200;

impl Seed {
    /// The seed's transaction; of several starts, the first one's (none: the empty text).
    pub fn txid(&self) -> &str {
        match self {
            Seed::Output { txid, .. } | Seed::Payment { txid, .. } | Seed::Tx { txid } => txid,
            Seed::Several { starts } => starts.first().map(Seed::txid).unwrap_or(""),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Seed::Output { txid, vout } => format!("{txid}:{vout}"),
            Seed::Payment { txid, address } => format!("{txid} → {address}"),
            Seed::Tx { txid } => txid.clone(),
            Seed::Several { starts } => format!(
                "{} starts: {}",
                starts.len(),
                starts
                    .iter()
                    .map(Seed::describe)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        }
    }
}

/// Branches under 0.1% of the traced amount are not followed, and none under 1,000 sats,
/// except for tiny traces (under 100,000 sats), where the floor is 1% of the amount.
pub fn default_min_amount(seed_amount: u64) -> u64 {
    let floor = if seed_amount >= 100_000 {
        1_000
    } else {
        (seed_amount / 100).max(1)
    };
    (seed_amount / 1_000).max(floor)
}

/// Run a trace. Fails only if the seed itself cannot be loaded; later failures become
/// "unexplored" leads.
pub async fn trace_bitcoin(
    provider: &dyn BitcoinProvider,
    labels: &dyn LabelLookup,
    seed: Seed,
    config: TraceConfig,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<TraceReport, ProviderError> {
    let mut t = Tracer::new(provider, labels, &seed, config.clone());
    // Each start with its transaction and the outputs it names (one start, unless several).
    let mut parts: Vec<(UtxoTx, SeedOutputs)> = Vec::new();
    for start in several_starts(&seed, &config)? {
        let tx = t.tx(start.txid()).await?;
        existed_by(&tx, config.as_of_height)?;
        let outputs = seed_outputs(start, &tx)?;
        parts.push((tx, outputs));
    }
    no_start_twice(&parts)?;
    // Backward from a whole transaction, the amount is all it paid out.
    let whole_back = match (config.direction, &seed, parts.first()) {
        (Direction::Backward, Seed::Tx { .. }, Some((tx, _))) => Some(tx.total_out()),
        _ => None,
    };
    let full_amount: u64 = match whole_back {
        Some(v) => v,
        None => parts
            .iter()
            .flat_map(|(_, outs)| outs.iter().map(|(_, _, v)| *v))
            .try_fold(0u64, u64::checked_add)
            .ok_or_else(|| {
                ProviderError::InvalidInput("the starts are too large to add up".into())
            })?,
    };
    let seed_amount = share_to_follow(config.seed_share, full_amount)?;
    // Following only a share of the seed: the rest of it is other funds, so amounts are
    // allocations from the start (named by the earlier trace's mixing if known).
    let carried_mixing = config.mixed_in.clone().or_else(|| {
        (seed_amount < full_amount)
            .then(|| parts.first().map(|(tx, _)| tx.txid.clone()))
            .flatten()
    });
    let all_outputs: SeedOutputs = parts
        .iter()
        .flat_map(|(_, outs)| outs.iter().cloned())
        .collect();
    let traced_values = traced_values(&all_outputs, seed_amount, full_amount);
    let min_amount = config
        .min_amount
        .unwrap_or_else(|| default_min_amount(seed_amount));
    if min_amount > seed_amount {
        return Err(ProviderError::InvalidInput(format!(
            "the minimum branch size ({min_amount} sats) is larger than the amount traced ({seed_amount} sats): nothing would be followed"
        )));
    }
    let mut seed_list: Vec<SeedOutput> = Vec::new();
    for (tx, outs) in &parts {
        for (vout, address, amount) in outs {
            let traced = traced_values[seed_list.len()];
            seed_list.push(SeedOutput {
                txid: tx.txid.clone(),
                vout: *vout,
                address: address.clone(),
                amount: *amount,
                time: block_time(tx),
                traced,
            });
        }
    }

    t.note_start(&parts);
    match config.direction {
        Direction::Forward => {
            let mut coins = Vec::new();
            let mut at = 0;
            for (tx, outs) in &parts {
                for (vout, _, _) in outs {
                    let key = format!("{}:{vout}", tx.txid);
                    if carried_mixing.is_none() {
                        t.pure.insert(key.clone());
                    }
                    t.start_coins.insert(key);
                }
                let values = &traced_values[at..at + outs.len()];
                at += outs.len();
                coins.extend(forward_seeds(tx, outs.clone(), values, &carried_mixing));
            }
            t.forward(coins, min_amount, progress).await;
        }
        Direction::Backward => {
            // One start (several are refused backward, above).
            let (seed_tx, seed_outputs) = parts.first().expect("a trace has a start");
            let source = backward_seed(
                &seed,
                seed_tx,
                seed_outputs,
                &traced_values,
                seed_amount,
                &carried_mixing,
            );
            t.backward(vec![source], min_amount, progress).await;
        }
    }

    let mut leads = std::mem::take(&mut t.leads);
    settle_certain(&mut leads);
    mark_unconfirmed(&mut leads, &t.txs);
    note_mixing_elsewhere(&mut leads, carried_mixing.as_ref());
    leads.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.hops.cmp(&b.hops)));
    Ok(TraceReport {
        direction: config.direction,
        seed: seed.describe(),
        seed_amount,
        seed_outputs: seed_list,
        allocation: "pro_rata".into(),
        min_amount,
        config,
        leads,
        flows: merge_flows(t.flows),
        labels_seen: t.labels_seen,
        stats: t.stats,
        small_branches: {
            let mut b = t.small;
            b.sort_by(|x, y| y.amount.cmp(&x.amount).then(x.hop.cmp(&y.hop)));
            b.truncate(SMALL_BRANCHES_LISTED);
            b
        },
    })
}

/// The seed's traced outputs: index, address and value.
type SeedOutputs = Vec<(u32, Option<Address>, u64)>;

/// The starts of a trace: the seed itself, or each of several (ADR-0095), which are refused
/// where the rules do not cover them: fewer than two or more than [`MAX_STARTS`], a start
/// that is a whole transaction or itself several, a backward trace, a continuation.
fn several_starts<'s>(
    seed: &'s Seed,
    config: &TraceConfig,
) -> Result<Vec<&'s Seed>, ProviderError> {
    let Seed::Several { starts } = seed else {
        return Ok(vec![seed]);
    };
    let refuse = |why: String| Err(ProviderError::InvalidInput(why));
    if starts.len() < 2 {
        return refuse("a trace from several starts needs at least two".into());
    }
    if starts.len() > MAX_STARTS {
        return refuse(format!(
            "a trace takes at most {MAX_STARTS} starts: {} were given",
            starts.len()
        ));
    }
    if starts
        .iter()
        .any(|s| matches!(s, Seed::Tx { .. } | Seed::Several { .. }))
    {
        return refuse(
            "each of several starts is one output or the payment to one address, not a whole transaction".into(),
        );
    }
    if config.direction == Direction::Backward {
        return refuse(
            "a trace from several starts goes forward only: trace each one back on its own".into(),
        );
    }
    if config.seed_share.is_some() || config.mixed_in.is_some() {
        return refuse("a continuation follows one start, not several".into());
    }
    Ok(starts.iter().collect())
}

/// No output is a start twice (two starts naming it, say a payment and one of its outputs):
/// its value would be counted twice.
fn no_start_twice(parts: &[(UtxoTx, SeedOutputs)]) -> Result<(), ProviderError> {
    let mut seen = HashSet::new();
    for (tx, outs) in parts {
        for (vout, _, _) in outs {
            if !seen.insert((tx.txid.as_str(), *vout)) {
                return Err(ProviderError::InvalidInput(format!(
                    "output {}:{vout} is named by two starts: each output can start a trace once",
                    tx.txid
                )));
            }
        }
    }
    Ok(())
}

/// A trace as of a block starts from a transaction that was in the chain by then.
fn existed_by(seed_tx: &UtxoTx, as_of_height: Option<u64>) -> Result<(), ProviderError> {
    let Some(h) = as_of_height else {
        return Ok(());
    };
    match &seed_tx.block {
        Some(b) if b.height <= h => Ok(()),
        Some(b) => Err(ProviderError::InvalidInput(format!(
            "transaction {} is in block {}, after block {h}: it did not exist yet",
            seed_tx.txid, b.height
        ))),
        None => Err(ProviderError::InvalidInput(format!(
            "transaction {} is not confirmed: it is not in the chain as of block {h}",
            seed_tx.txid
        ))),
    }
}

/// The outputs the seed names: the chosen output, those paying the address, or every
/// spendable output with a value for a whole transaction.
fn seed_outputs(seed: &Seed, seed_tx: &UtxoTx) -> Result<SeedOutputs, ProviderError> {
    Ok(match seed {
        Seed::Output { vout, .. } => {
            let o = seed_tx
                .outputs
                .iter()
                .find(|o| o.index == *vout)
                .ok_or_else(|| {
                    ProviderError::InvalidInput(format!(
                        "transaction {} has no output {vout}: its outputs are #0 to #{}",
                        seed_tx.txid,
                        seed_tx.outputs.len().saturating_sub(1)
                    ))
                })?;
            vec![(o.index, o.address.clone(), o.value)]
        }
        Seed::Payment { address, .. } => {
            let outs: Vec<_> = seed_tx
                .outputs
                .iter()
                .filter(|o| o.address.as_ref() == Some(address))
                .map(|o| (o.index, o.address.clone(), o.value))
                .collect();
            if outs.is_empty() {
                return Err(ProviderError::InvalidInput(format!(
                    "transaction {} does not pay {address}",
                    seed_tx.txid
                )));
            }
            outs
        }
        Seed::Tx { .. } => seed_tx
            .outputs
            .iter()
            .filter(|o| o.script_type.is_spendable() && o.value > 0)
            .map(|o| (o.index, o.address.clone(), o.value))
            .collect(),
        // Its starts are read one by one (`several_starts`).
        Seed::Several { .. } => {
            return Err(ProviderError::InvalidInput(
                "each of several starts is one output or the payment to one address".into(),
            ));
        }
    })
}

/// The amount to follow: the whole seed, or the share an earlier trace continues with.
fn share_to_follow(seed_share: Option<u64>, full_amount: u64) -> Result<u64, ProviderError> {
    // Continuing an earlier trace: only its share of the seed is followed. A share larger
    // than the seed means the continuation was set up wrongly: say so, never clip silently.
    if seed_share == Some(0) {
        return Err(ProviderError::InvalidInput(
            "the share to follow is 0 sats: there is nothing to trace".into(),
        ));
    }
    if let Some(share) = seed_share
        && share > full_amount
    {
        return Err(ProviderError::InvalidInput(format!(
            "the share to follow ({share} sats) is larger than the start ({full_amount} sats)"
        )));
    }
    Ok(seed_share.unwrap_or(full_amount))
}

/// The seed outputs' traced amounts: their values, scaled to the share (remainder to the
/// first so they add up exactly).
fn traced_values(seed_outputs: &SeedOutputs, seed_amount: u64, full_amount: u64) -> Vec<u64> {
    let mut v: Vec<u64> = seed_outputs
        .iter()
        .map(|(_, _, value)| {
            (*value as u128 * seed_amount as u128 / full_amount.max(1) as u128) as u64
        })
        .collect();
    // Only a damaged file holds outputs that add up past the largest amount.
    let sum = v.iter().fold(0u64, |sum, part| sum.saturating_add(*part));
    let rest = seed_amount.saturating_sub(sum);
    if let Some(first) = v.first_mut() {
        *first += rest;
    }
    v
}

/// Forward: one coin per seed output, with its traced amount.
fn forward_seeds(
    seed_tx: &UtxoTx,
    seed_outputs: SeedOutputs,
    traced_values: &[u64],
    carried_mixing: &Option<String>,
) -> Vec<Coin> {
    seed_outputs
        .into_iter()
        .zip(traced_values.iter())
        .map(|((vout, address, _), traced)| Coin {
            txid: seed_tx.txid.clone(),
            vout,
            address,
            amount: *traced,
            hop: 0,
            depth: 0,
            on_chain: false,
            time: block_time(seed_tx),
            path: vec![seed_tx.txid.clone()],
            mixed_at: carried_mixing.clone(),
            // A continuation carries no bound from the earlier trace.
            certain: if carried_mixing.is_none() { *traced } else { 0 },
        })
        .collect()
}

/// Backward: the seed transaction as the first source, its traced outputs as receivers.
fn backward_seed(
    seed: &Seed,
    seed_tx: &UtxoTx,
    seed_outputs: &SeedOutputs,
    traced_values: &[u64],
    seed_amount: u64,
    carried_mixing: &Option<String>,
) -> Source {
    // A whole transaction is traced back as one receiver: the transaction itself.
    let receivers = match seed {
        Seed::Tx { .. } => vec![Receiver {
            address: None,
            coin: Some(seed_tx.txid.clone()),
            amount: seed_amount,
        }],
        _ => seed_outputs
            .iter()
            .zip(traced_values.iter())
            .map(|((vout, address, _), traced)| Receiver {
                address: address.clone(),
                coin: Some(format!("{}:{vout}", seed_tx.txid)),
                amount: *traced,
            })
            .collect(),
    };
    Source {
        txid: seed_tx.txid.clone(),
        hop: 0,
        depth: 0,
        on_chain: false,
        receivers,
        path: vec![seed_tx.txid.clone()],
        mixed_at: carried_mixing.clone(),
    }
}

/// Mixed only with funds too small to have replaced any of it (dust): the whole amount is
/// traced funds whatever the allocation, an on-chain fact after all (§5, §6). Only funds at
/// rest and branches not followed, whose claim is about the amount alone; identifications
/// keep their own claim.
fn settle_certain(leads: &mut [Lead]) {
    for l in leads {
        l.certain = l.certain.min(l.amount);
        if l.amount > 0
            && l.certain == l.amount
            && matches!(l.kind, LeadKind::AtRest | LeadKind::Unexplored { .. })
            && matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "allocation.pro_rata")
        {
            l.claim = Claim::Fact;
            l.confidence = Confidence::Certain;
        }
    }
}

/// A route through a transaction that is not confirmed yet can still disappear (replaced or
/// dropped): such leads are at most Medium and say so.
fn mark_unconfirmed(leads: &mut [Lead], txs: &HashMap<String, UtxoTx>) {
    let unconfirmed: HashSet<&str> = txs
        .values()
        .filter(|x| x.block.is_none())
        .map(|x| x.txid.as_str())
        .collect();
    for l in leads {
        let Some(u) = l.path.iter().find(|p| unconfirmed.contains(p.as_str())) else {
            continue;
        };
        let why = format!(
            "transaction {u} on the route is not confirmed yet: it can still be replaced or dropped"
        );
        l.claim = match l.claim.clone() {
            Claim::Fact => Claim::Inference {
                heuristic: "unconfirmed".into(),
                confidence: Confidence::Medium,
                evidence: vec![why],
            },
            Claim::Inference {
                heuristic,
                confidence,
                mut evidence,
            } => {
                // Funds at rest in an unconfirmed coin already name their own transaction;
                // an earlier one on the route is named too (it comes first, §2).
                if heuristic != "unconfirmed" || l.txid.as_deref() != Some(u.as_str()) {
                    evidence.push(why);
                }
                Claim::Inference {
                    heuristic,
                    confidence: confidence.min(Confidence::Medium),
                    evidence,
                }
            }
            // A label is still the label: the title says the route may not hold.
            other => {
                if !l.title.contains("unconfirmed") {
                    l.title
                        .push_str(" (reached through an unconfirmed transaction)");
                }
                other
            }
        };
        l.confidence = l
            .confidence
            .min(l.claim.confidence())
            .min(Confidence::Medium);
    }
}

/// A lead reached by several routes: if the mixing happened on another route than the one
/// shown (the shortest), say so, so its transaction is not looked for on this path.
fn note_mixing_elsewhere(leads: &mut [Lead], carried_mixing: Option<&String>) {
    for l in leads {
        if let (Some(m), Claim::Inference { evidence, .. }) = (&l.mixed_in, &mut l.claim)
            && !l.path.contains(m)
            && l.txid.as_deref() != Some(m.as_str())
            && carried_mixing != Some(m)
        {
            evidence.push(format!(
                "transaction {m} is on another route that also reaches this lead, not on the route shown"
            ));
        }
    }
}

/// A traced amount sitting in one transaction output (forward).
#[derive(Debug, Clone)]
struct Coin {
    txid: String,
    vout: u32,
    address: Option<Address>,
    amount: u64,
    hop: u32,
    /// Hops that count toward `max_hops`: peel-chain steps along the change do not (a
    /// peel chain is one flow, however long).
    depth: u32,
    /// The change of a peel-chain step: where it goes is fetched outside the transaction
    /// budget (up to `MAX_CHAIN_TXS`, or the trace's `max_chain_steps`).
    on_chain: bool,
    time: Option<u64>,
    path: Vec<String>,
    /// First transaction where the traced funds reaching this coin were mixed with others.
    mixed_at: Option<String>,
    /// Part of `amount` that is traced funds whatever the allocation (TRACING.md §5, "The
    /// lower bound on Bitcoin"): `amount` while never mixed, at most `amount`.
    certain: u64,
}

/// Traced funds received by one output, whose origin is followed backward.
#[derive(Debug, Clone)]
struct Receiver {
    address: Option<Address>,
    /// `txid:vout` of that output, or a bare txid when the receiver is a whole transaction
    /// (a backward trace of every input of a transaction).
    coin: Option<String>,
    amount: u64,
}

impl Receiver {
    fn vout(&self) -> Option<u32> {
        self.coin.as_ref()?.rsplit_once(':')?.1.parse().ok()
    }
}

/// A transaction whose inputs funded traced outputs (backward). The outputs it funded are
/// kept apart, so each one is credited only with what it received.
#[derive(Debug, Clone)]
struct Source {
    txid: String,
    hop: u32,
    /// Hops that count toward `max_hops`: steps back through a peel-chain step whose traced
    /// output is its change do not (a peel chain is one flow, however long; as forward).
    depth: u32,
    /// Reached back along a peel chain: this transaction is fetched outside the transaction
    /// budget (up to `MAX_CHAIN_TXS`, or the trace's `max_chain_steps`).
    on_chain: bool,
    receivers: Vec<Receiver>,
    path: Vec<String>,
    /// First transaction (from the seed) where the traced funds were shared with outputs
    /// that are not traced, so amounts became pro-rata shares.
    mixed_at: Option<String>,
}

impl Source {
    fn amount(&self) -> u64 {
        let amounts = self.receivers.iter().map(|r| r.amount);
        amounts.fold(0, u64::saturating_add)
    }
}

struct Tracer<'a> {
    provider: &'a dyn BitcoinProvider,
    labels: &'a dyn LabelLookup,
    config: TraceConfig,
    txs: HashMap<String, UtxoTx>,
    spends: HashMap<String, Vec<OutputSpend>>,
    /// The transactions of which the spend of an output was read, from the list or shown by
    /// an address's page (ADR-0119): the budget rule goes by these.
    spends_read: HashSet<String>,
    summaries: HashMap<Address, Option<AddressSummary>>,
    /// The deposit-forwarding rule's answer per address whose history page was read, with
    /// that page's spends (to name the service they paid).
    deposits: HashMap<Address, Option<(DepositForwarding, Vec<UtxoTx>)>>,
    /// Busy addresses whose history page was read, each with the end it gives (ADR-0195).
    busy_deposits: HashMap<Address, Option<Endpoint>>,
    /// A deposit address's spends on the newest two pages, where the first page's name nobody (ADR-0195).
    deposits_older: HashMap<Address, Vec<UtxoTx>>,
    /// Swap networks' vaults the same page showed (§3.8).
    vaults: HashMap<Address, SwapVault>,
    /// Address checks that failed in this trace, so the same address fails the same way.
    failed_checks: HashMap<Address, StopReason>,
    /// Branches cut by the transaction budget so far.
    budget_branches: u32,
    /// Coins whose whole value is traced funds never mixed with others (forward): only such
    /// inputs count as traced when deciding whether a transaction mixes.
    pure: HashSet<String>,
    /// The service verdict per transaction (decided once: every traced input of a sweep
    /// gets the same answer).
    verdicts: HashMap<String, (Option<Confidence>, Option<String>)>,
    /// Transactions a named or busy wallet made, found by the address they pay back to
    /// ([`Tracer::paid_back`]): that address and the end it is.
    paid_back: HashMap<String, (Address, Endpoint)>,
    /// Each transaction's shape, classified once (a sweep is reached by every input).
    shapes: HashMap<String, TxShape>,
    /// A sample lookup (input ages, CoinJoin or coinbase origins) failed while deciding a
    /// transaction's shape: that decision is not trustworthy.
    sample_failed: Option<StopReason>,
    /// Transactions fetched only to look at, outside the trace's budget (`sample_tx`).
    samples: HashMap<String, UtxoTx>,
    /// What the coins waiting will need, as last told to the data source (`btc/ahead.rs`).
    upcoming: Vec<ct_providers::ahead::Expected>,
    leads: Vec<Lead>,
    lead_index: HashMap<String, usize>,
    flows: Vec<Flow>,
    labels_seen: Vec<LabelSeen>,
    stats: TraceStats,
    /// Address currently being processed; stamped on leads as `via`.
    via: Option<Address>,
    /// Mixing on the way to the coin being processed; stamped on leads as `mixed_in`.
    mixed_in: Option<String>,
    /// Forward: the coin being processed, as (amount, certain part). A lead made from part
    /// of it gets that part less the coin's uncertain part as its `certain` (at least 0).
    sure: Option<(u64, u64)>,
    /// The `certain` part of the next lead, when it is not a part of the coin (a Whirlpool
    /// Tx0's premix outputs: the transaction's own bounds).
    sure_next: Option<u64>,
    /// The trace starts from a whole transaction: its outputs are where the funds went, so
    /// they are checked like any other (an output to an exchange is an endpoint at hop 0).
    whole_tx_seed: bool,
    /// Branches under the minimum, for the report's list of the largest.
    small: Vec<SmallBranch>,
    /// Forward from a chosen output or payment: its address. Funds coming back to it later
    /// (change to itself) do not make it an endpoint either.
    start_addresses: HashSet<Address>,
    /// Forward: the seed coins (`txid:vout`). A traced part that reaches one is counted there
    /// already (ADR-0095); only a trace from several starts can reach one.
    start_coins: HashSet<String>,
    /// What each transaction has passed on so far (cumulative pro-rata shares).
    split: Splits,
    /// The change found per transaction (`btc/change.rs`).
    changes: HashMap<String, Option<ChangeGuess>>,
    /// How transactions were put together that are only compared with a payment (`btc/change.rs`).
    compared: HashMap<String, TxHabits>,
    /// The wallet found behind a payment by its next payments, per payment (`btc/batches.rs`).
    batch_payers: HashMap<String, Option<batches::BatchPayer>>,
    /// The company a payment's change led to, per payment and address type (`btc/change_home.rs`).
    homes: HashMap<(String, ScriptType), Option<change_home::Home>>,
    /// The transactions that rule read, which have an allowance of their own.
    home_txs: HashMap<String, UtxoTx>,
    /// The keys seen in the transactions read, which can name an address (ADR-0132).
    keys: keys::KeyNames,
}

/// Pro-rata shares kept per transaction (TRACING.md §5): each part is the traced amount that
/// has entered so far × its weight ÷ the whole, rounded down, and a later part of a coin
/// passes on only the increase. So the shares depend on the total traced, not on the order
/// or the number of parts the funds arrived in; no part ever exceeds its coin's value; and a
/// transaction whose inputs are all traced passes on exactly its outputs' values. What
/// rounding loses is counted as fees (backward: as rounding, in the same total).
#[derive(Default)]
struct Splits {
    /// Traced amount that entered, by split key.
    entered: HashMap<String, u128>,
    /// Amount passed on so far, by split key and part.
    passed: HashMap<(String, usize), u64>,
    /// Amount lost to rounding (and fees) so far, by split key.
    lost: HashMap<String, u64>,
    /// Sure funds (the `certain` parts of the traced coins) that entered, by split key.
    sure_entered: HashMap<String, u128>,
    /// Lower bound passed on so far, by split key and part.
    sure_passed: HashMap<(String, usize), u64>,
}

impl Splits {
    /// `amount` more traced funds enter split `key` over parts of these `weights` out of
    /// `whole`: the increase of each part, and the change in the split's rounding loss
    /// (old, new) for the fee total.
    fn add(
        &mut self,
        key: &str,
        amount: u64,
        weights: &[u64],
        whole: u128,
    ) -> (Vec<u64>, u64, u64) {
        let whole = whole.max(1);
        let entered = self.entered.entry(key.to_string()).or_default();
        *entered += amount as u128;
        let total = (*entered).min(whole);
        let mut kept = 0u128;
        let incs = weights
            .iter()
            .enumerate()
            .map(|(k, &w)| {
                let now = (total * w as u128 / whole) as u64;
                kept += now as u128;
                let before = self.passed.entry((key.to_string(), k)).or_default();
                let inc = now.saturating_sub(*before);
                *before = (*before).max(now);
                inc
            })
            .collect();
        let entered = self.entered[key];
        let lost = (entered - kept.min(entered)) as u64;
        let old = self.lost.insert(key.to_string(), lost).unwrap_or(0);
        (incs, old, lost)
    }

    /// `sure` more sure funds enter split `key` (call after [`Splits::add`] for the same
    /// coin): the increase of each part's lower bound. Whatever the allocation, the other
    /// funds in the transaction (its inputs less the sure funds) can make up at most that
    /// much of a part, so at least the part's value less them is traced funds; never more
    /// than the part's pro-rata share passed on so far (TRACING.md §5).
    fn add_sure(&mut self, key: &str, sure: u64, values: &[u64], whole: u128) -> Vec<u64> {
        let whole = whole.max(1);
        let entered = self.sure_entered.entry(key.to_string()).or_default();
        *entered += sure as u128;
        let other = whole - (*entered).min(whole);
        values
            .iter()
            .enumerate()
            .map(|(k, &v)| {
                let share = self.passed.get(&(key.to_string(), k)).copied().unwrap_or(0);
                let bound = ((v as u128).saturating_sub(other) as u64).min(share);
                let before = self.sure_passed.entry((key.to_string(), k)).or_default();
                let inc = bound.saturating_sub(*before);
                *before = (*before).max(bound);
                inc
            })
            .collect()
    }
}

/// An end: its title, what kind of holder, and the claim.
type Endpoint = (String, EntityCategory, Claim);

/// A service named through labels on addresses of the same wallet.
struct NamedService {
    label: Label,
    confidence: Confidence,
    evidence: Vec<String>,
}

/// Forward, a start address's own sweep or payout ends the trace at a service when at least
/// this many of the other addresses spent with it carry that service's label (TRACING.md §2).
/// One or two could be another party's inputs in a transaction two parties build together;
/// three of one labelled service's are that service's wallet.
pub const START_WALLET_LABELLED_MIN: usize = 3;

/// A deposit address is named by what was spent with it (ADR-0159) when at least this many
/// different labelled addresses of one service were, over the spends on the page read, and at
/// least half of those spends hold one.
pub const DEPOSIT_NAMED_BY_ADDRESSES: usize = 3;

/// A deposit address is named by a wallet only some of its spends paid (ADR-0195) when at least
/// this many of the spends on the page read paid addresses a High label gives to one service.
pub const DEPOSIT_NAMED_BY_SPENDS: usize = 2;

/// Forward, an address takes a service's name from a labelled address spent with it only when
/// fewer than this many outputs of that payment are of one value (ADR-0140): equal outputs are
/// what people mixing their coins make, and no shape rule finds every such payment.
pub const SAME_WALLET_EQUAL_OUTPUTS: usize = 5;

/// Branches cut by the budget reported one per coin; past this, one per transaction.
pub const MAX_BUDGET_LEADS: u32 = 200;

/// The title of a lead for funds that reached a start of the same trace (ADR-0095).
pub const AT_START_TITLE: &str =
    "Not followed twice: this is a start of the trace, followed from there";

/// Address lookups allowed per transaction of the budget (`max_txs`).
pub const ADDRESS_CHECKS_PER_TX: u32 = 3;
/// A payout is "newly mined coins" at High only when the sampled (coinbase) inputs hold at
/// least this share of its input value; otherwise Medium.
pub const MINED_HIGH_COVERAGE_PCT: u64 = 50;
/// A payout is "newly mined coins" only with at least this many sampled transactions, or
/// as many as it has inputs.
pub const MINED_MIN_SAMPLED: usize = 2;

/// The payments out of `address` among the transactions of its history that the deposit rule reads.
fn spends_of(address: &Address, txs: &[UtxoTx]) -> Vec<UtxoTx> {
    page_used(txs)
        .into_iter()
        .filter(|t| t.input_addresses().contains(&address))
        .cloned()
        .collect()
}

/// A consolidation paying a multiple of this (0.01 BTC) plus change pays a chosen amount:
/// a service sweeping deposits moves everything, less the fee.
pub const CHOSEN_AMOUNT_UNIT: u64 = 1_000_000;
/// Peel-chain steps along the change are followed outside the transaction budget, up to
/// this many per trace: a long chain must not use the budget meant for the payments that
/// peel off it (the cash-out points).
pub const MAX_CHAIN_TXS: u32 = 250;
/// With a chosen amount, at least this many of the sampled inputs funded by one address
/// (and at least `REGATHER_FUNDED_PCT` of them) mean one owner regathering coins it spread
/// out: followed.
pub const REGATHER_MIN_FUNDED: usize = 3;
pub const REGATHER_FUNDED_PCT: usize = 60;
/// Post-mix rule: a consolidation of at least this many inputs, at least
/// `POSTMIX_STANDARD_PCT` of them standard CoinJoin amounts and at least
/// `POSTMIX_FROM_COINJOIN_PCT` of the sampled ones created by CoinJoins, is one user merging
/// mixed coins, not a service.
pub const POSTMIX_MIN_INPUTS: usize = 5;
pub const POSTMIX_STANDARD_PCT: usize = 80;
pub const POSTMIX_FROM_COINJOIN_PCT: usize = 60;

/// A non-coinbase transaction whose outputs exceed its inputs: the data is wrong.
fn inconsistent(tx: &UtxoTx) -> bool {
    !tx.is_coinbase() && tx.total_out() > tx.total_in()
}

/// Why a branch stops after a data source error: the user's Stop, or a data error.
fn stop_reason(e: &ProviderError, what: &str) -> StopReason {
    match e {
        ProviderError::Cancelled => StopReason::Stopped,
        e if what.is_empty() => StopReason::Error(e.to_string()),
        e => StopReason::Error(format!("{what}: {e}")),
    }
}

/// A sanctions-list entry for a person ("SDN uid …; Individual; …" in the OFAC pack): a
/// perpetrator's own wallet, followed through like other perpetrators' wallets (and listed
/// as a labelled address passed through), not an endpoint. Sanctioned entities (exchanges,
/// mixers, markets) still stop the trace.
pub(crate) fn sanctioned_individual(label: &Label) -> bool {
    label.category == EntityCategory::Sanctioned
        && label
            .note
            .as_deref()
            .is_some_and(|n| n.split(';').any(|p| p.trim() == "Individual"))
}

/// A label that says the service returns the change of its own payouts to this address ("…;
/// change address" in a pack's note, the same way as [`sanctioned_individual`] reads one). A
/// service that pays out of its customers' deposit coins themselves, never gathering them
/// first, is known by nothing else on Bitcoin (ADR-0125). A note is a sentence: its full stop
/// is not part of the words.
fn change_address(label: &Label) -> bool {
    label.note.as_deref().is_some_and(|n| {
        n.split(';')
            .any(|p| p.trim().trim_end_matches('.') == "change address")
    })
}

/// A service's label of an address a sanctions list gives for the person paying in (ADR-0165).
fn listed_persons_deposit(label: &Label) -> bool {
    label
        .note
        .as_deref()
        .is_some_and(|n| n.split(';').any(|p| p.trim() == LISTED_PERSONS_DEPOSIT))
}

/// A label of an address the ledger shows a wallet's change coming back to (ADR-0149).
fn change_comes_back(label: &Label) -> bool {
    label
        .note
        .as_deref()
        .is_some_and(|n| n.split(';').any(|p| p.trim() == CHANGE_COMES_BACK))
}

/// Whether `sats` is what a payment of one amount left over: several addresses' coins were spent
/// and each is worth more, so nobody who meant to pay `sats` needed more than one of them.
fn left_over(tx: &UtxoTx, sats: u64) -> bool {
    tx.outputs.len() == 2
        && tx.input_addresses().len() >= 2
        && tx.inputs.iter().all(|i| i.value > sats)
}

pub(crate) fn label_title(label: &Label) -> String {
    titled(label.shown(), label.category)
}

/// The company alone, for a deposit address emptied into its wallet: one emptied into Nexo's
/// account at Kraken is a deposit address of Nexo's (ADR-0196).
pub(crate) fn company_title(label: &Label) -> String {
    titled(&label.entity, label.category)
}

fn titled(name: &str, category: EntityCategory) -> String {
    if name.is_empty() {
        category.as_str().to_string()
    } else {
        format!("{name} ({})", category.as_str())
    }
}

/// The end at an address whose own payments show it is a swap network's vault (TRACING.md §3.8, ADR-0148).
pub fn vault_end(vault: &SwapVault) -> (String, EntityCategory, Claim) {
    (
        vault.title(),
        EntityCategory::Bridge,
        Claim::Inference {
            heuristic: "service.swap_vault".into(),
            confidence: Confidence::Medium,
            evidence: vault.evidence(),
        },
    )
}

/// The title of a lead at an address with this label, which says so where the name is worked
/// out (from the address's key) and not a source's.
fn named_end(label: Label) -> (String, EntityCategory, Claim) {
    let title = label_title(&label);
    let title = match label.claim {
        Claim::Inference { .. } => format!("Likely {title}"),
        _ => title,
    };
    (title, label.category, label.claim)
}

pub(crate) fn label_evidence(label: &Label) -> String {
    // "labelled X by …", or "labelled by …" when the label names no entity.
    let who = if label.entity.is_empty() {
        String::new()
    } else {
        format!(" {}", label.shown())
    };
    match &label.claim {
        Claim::Attribution {
            source, url, as_of, ..
        } => format!(
            "labelled{who} by {source}{}{}",
            as_of
                .as_deref()
                .map(|d| format!(" (as of {d})"))
                .unwrap_or_default(),
            url.as_deref().map(|u| format!(": {u}")).unwrap_or_default()
        ),
        Claim::Inference { evidence, .. } if !evidence.is_empty() => {
            format!("named{who} by its key: {}", evidence.join("; "))
        }
        _ => format!("labelled{who}"),
    }
}

/// The note on an ordinary transaction's transfers: a Lightning channel close (amounts after
/// it are allocations), else what the service checks noted, else its shape when it has one.
fn allocation_note(
    channel: Option<ChannelClose>,
    dormant_note: Option<String>,
    shape: &TxShape,
) -> Option<String> {
    channel
        .map(|c| {
            format!(
                "{}: the channel's balances can include payments made off-chain, so amounts after it are allocations",
                c.describe()
            )
        })
        .or(dormant_note)
        .or_else(|| (shape != &TxShape::Simple).then(|| shape.describe()))
}

fn block_time(tx: &UtxoTx) -> Option<u64> {
    tx.block.as_ref().map(|b| b.time)
}

/// Backward, a lead at a transaction is drawn next to the traced output with the largest
/// amount among those it stands for (the last of equal ones), by that output's address
/// (`docs/TRACING.md` §2, "Exact rules for a Bitcoin trace").
fn largest_receiver_address(receivers: &[Receiver]) -> Option<Address> {
    receivers
        .iter()
        .max_by_key(|r| r.amount)
        .and_then(|r| r.address.clone())
}

/// Work queue: the entry with the largest amount first (ties: lowest key, for
/// determinism). An entry whose amount grew is queued again; outdated heap entries are
/// skipped. (A scan of every entry per pop made large traces quadratic.)
struct Queue<T> {
    items: HashMap<String, T>,
    heap: BinaryHeap<(u64, Reverse<String>)>,
    amount: fn(&T) -> u64,
}

impl<T> Queue<T> {
    fn new(amount: fn(&T) -> u64) -> Self {
        Queue {
            items: HashMap::new(),
            heap: BinaryHeap::new(),
            amount,
        }
    }

    fn len(&self) -> usize {
        self.items.len()
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut T> {
        self.items.get_mut(key)
    }

    /// Everything waiting, in no order.
    fn waiting(&self) -> impl Iterator<Item = &T> {
        self.items.values()
    }

    fn insert(&mut self, key: String, v: T) {
        self.heap.push(((self.amount)(&v), Reverse(key.clone())));
        self.items.insert(key, v);
    }

    /// After an entry's amount changed.
    fn requeue(&mut self, key: &str) {
        if let Some(v) = self.items.get(key) {
            self.heap.push(((self.amount)(v), Reverse(key.to_string())));
        }
    }

    fn pop(&mut self) -> Option<T> {
        while let Some((a, Reverse(k))) = self.heap.pop() {
            if self.items.get(&k).is_some_and(|v| (self.amount)(v) == a) {
                return self.items.remove(&k);
            }
        }
        None
    }
}

/// The transactions a rule samples of `tx`: those that created its largest inputs, each once.
fn sampled_sources(tx: &UtxoTx) -> Vec<String> {
    let mut inputs: Vec<_> = tx.inputs.iter().filter(|i| i.prev_txid.is_some()).collect();
    inputs.sort_by_key(|i| std::cmp::Reverse(i.value));
    let mut prevs: Vec<String> = Vec::new();
    for i in inputs {
        let p = i.prev_txid.clone().expect("filtered");
        if !prevs.contains(&p) {
            prevs.push(p);
        }
        if prevs.len() == SAMPLE_INPUTS {
            break;
        }
    }
    prevs
}

impl<'a> Tracer<'a> {
    /// A tracer with nothing read yet.
    fn new(
        provider: &'a dyn BitcoinProvider,
        labels: &'a dyn LabelLookup,
        seed: &Seed,
        config: TraceConfig,
    ) -> Self {
        Tracer {
            provider,
            labels,
            config,
            txs: HashMap::new(),
            spends: HashMap::new(),
            spends_read: HashSet::new(),
            summaries: HashMap::new(),
            deposits: HashMap::new(),
            deposits_older: HashMap::new(),
            busy_deposits: HashMap::new(),
            vaults: HashMap::new(),
            failed_checks: HashMap::new(),
            budget_branches: 0,
            pure: HashSet::new(),
            verdicts: HashMap::new(),
            paid_back: HashMap::new(),
            sample_failed: None,
            shapes: HashMap::new(),
            samples: HashMap::new(),
            upcoming: Vec::new(),
            leads: Vec::new(),
            lead_index: HashMap::new(),
            flows: Vec::new(),
            labels_seen: Vec::new(),
            stats: TraceStats::default(),
            via: None,
            mixed_in: None,
            sure: None,
            sure_next: None,
            whole_tx_seed: matches!(seed, Seed::Tx { .. }),
            small: Vec::new(),
            start_addresses: HashSet::new(),
            start_coins: HashSet::new(),
            split: Splits::default(),
            changes: HashMap::new(),
            compared: HashMap::new(),
            batch_payers: HashMap::new(),
            homes: HashMap::new(),
            home_txs: HashMap::new(),
            keys: keys::KeyNames::default(),
        }
    }

    /// The start's own addresses, which are never endpoints, and the labels on the start
    /// outputs' addresses, which are reported.
    fn note_start(&mut self, parts: &[(UtxoTx, SeedOutputs)]) {
        // A label on the start address is reported too (it never stops the trace there).
        // Forward from a whole transaction, its outputs are checked as endpoints instead.
        // The start's own addresses are never endpoints: the chosen output's address, or for
        // a whole transaction the sender's (its input addresses: change back to them is
        // theirs).
        self.start_addresses = if self.whole_tx_seed {
            parts
                .iter()
                .flat_map(|(tx, _)| tx.inputs.iter().filter_map(|i| i.address.clone()))
                .collect()
        } else {
            parts
                .iter()
                .flat_map(|(_, outs)| outs.iter().filter_map(|(_, a, _)| a.clone()))
                .collect()
        };
        if self.whole_tx_seed && self.config.direction == Direction::Forward {
            return;
        }
        for (_, outs) in parts {
            for (_, address, _) in outs {
                if let Some(a) = address
                    && let Some(l) = self.label_of(a)
                {
                    self.saw_label(l);
                }
            }
        }
    }

    /// The label of `address`: a source's, or the one its public keys give it.
    fn label_of(&self, address: &Address) -> Option<Label> {
        self.keys.label_of(self.labels, address)
    }

    /// What the label of an address a payment spends says of the wallet that made the payment
    /// ([`Label::of_the_wallet`]).
    fn spender_label(&self, address: &Address) -> Option<Label> {
        self.label_of(address).map(Label::of_the_wallet)
    }

    /// [`Self::label_of`] where the name comes from the address's keys.
    fn label_by_key(&self, address: &Address) -> Option<Label> {
        self.label_of(address)
            .filter(|l| matches!(l.claim, Claim::Inference { .. }))
    }

    async fn tx(&mut self, txid: &str) -> Result<UtxoTx, ProviderError> {
        if let Some(tx) = self.txs.get(txid) {
            return Ok(tx.clone());
        }
        let tx = self.provider.tx(txid).await?;
        self.stats.txs_examined += 1;
        self.keys.note(&tx);
        self.txs.insert(txid.to_string(), tx.clone());
        Ok(tx)
    }

    /// A transaction fetched only to look at (e.g. the age of a consolidation's inputs). It
    /// does not use the trace's transaction budget, which is for following funds; it has
    /// its own allowance of the same size.
    async fn sample_tx(&mut self, txid: &str) -> Option<UtxoTx> {
        if let Some(t) = self.txs.get(txid).or_else(|| self.samples.get(txid)) {
            return Some(t.clone());
        }
        if self.samples.len() as u32 >= self.config.max_txs {
            self.sample_failed.get_or_insert(StopReason::Budget);
            return None;
        }
        match self.provider.tx(txid).await {
            Ok(t) => {
                self.keys.note(&t);
                self.samples.insert(txid.to_string(), t.clone());
                Some(t)
            }
            Err(e) => {
                self.sample_failed
                    .get_or_insert(stop_reason(&e, "could not check this transaction's inputs"));
                None
            }
        }
    }

    /// For a payout: sample the largest inputs' transactions. If every sampled one is a
    /// coinbase (at least two, or all inputs), returns (sampled count, block heights, share
    /// of the input value the sampled inputs hold, in percent).
    async fn mined_inputs(&mut self, tx: &UtxoTx) -> Option<(usize, Vec<String>, u64)> {
        let prevs = sampled_sources(tx);
        let mut blocks = Vec::new();
        let mut sampled = 0;
        for p in &prevs {
            let prev = self.sample_tx(p).await?;
            sampled += 1;
            if !prev.is_coinbase() {
                return None;
            }
            if let Some(b) = &prev.block {
                blocks.push(b.height.to_string());
            }
        }
        let total: u128 = tx.inputs.iter().map(|i| i.value as u128).sum();
        let covered: u128 = tx
            .inputs
            .iter()
            .filter(|i| i.prev_txid.as_ref().is_some_and(|p| prevs.contains(p)))
            .map(|i| i.value as u128)
            .sum();
        let pct = (covered * 100).checked_div(total).unwrap_or(0) as u64;
        (sampled >= MINED_MIN_SAMPLED || sampled == tx.inputs.len())
            .then_some((sampled, blocks, pct))
    }

    fn shape_of(&mut self, tx: &UtxoTx) -> TxShape {
        self.shapes
            .entry(tx.txid.clone())
            .or_insert_with(|| classify(tx))
            .clone()
    }

    fn budget_left(&self, txid: &str) -> bool {
        self.txs.contains_key(txid) || self.budget_used() < self.config.max_txs
    }

    /// Transactions fetched under the budget (not peel-chain steps).
    fn budget_used(&self) -> u32 {
        (self.txs.len() as u32).saturating_sub(self.stats.chain_txs)
    }

    /// Whether where a coin went can be fetched outside the budget: it continues a peel chain
    /// and the chain allowance is not used up.
    fn chain_step(&self, coin: &Coin, txid: &str) -> bool {
        coin.on_chain && !self.txs.contains_key(txid) && self.stats.chain_txs < self.chain_cap()
    }

    /// The most transactions the trace may still read, for its progress line.
    fn still_to_read(&self, on_chain: bool) -> crate::report::StillToRead {
        let budget = self.config.max_txs.saturating_sub(self.budget_used());
        // With the budget used up no new chain can start.
        let chain = if budget > 0 || on_chain {
            self.chain_cap().saturating_sub(self.stats.chain_txs)
        } else {
            0
        };
        crate::report::StillToRead {
            budget,
            chain,
            on_chain,
        }
    }

    /// Peel-chain steps that may be fetched outside the budget.
    fn chain_cap(&self) -> u32 {
        self.config.max_chain_steps.unwrap_or(MAX_CHAIN_TXS)
    }

    /// Where a coin of the walk went. That the walk read it counts where the budget is used up
    /// ([`Self::cut_by_budget`]); what the change card reads for itself does not.
    async fn outspend(&mut self, txid: &str, vout: u32) -> Result<OutputSpend, ProviderError> {
        let s = self.spend_of(txid, vout).await?;
        self.spends_read.insert(txid.to_string());
        Ok(s)
    }

    async fn spend_of(&mut self, txid: &str, vout: u32) -> Result<OutputSpend, ProviderError> {
        // The address's page, read just before, often holds the spending transaction.
        if !self.spends.contains_key(txid)
            && let Some(s) = self.provider.known_spend(txid, vout).await
        {
            return Ok(self.by_then(s));
        }
        (self.spends_of(txid).await?.get(vout as usize))
            .cloned()
            .ok_or_else(|| ProviderError::BadResponse {
                source_name: self.provider.name().to_string(),
                detail: format!("no spend record for {txid}:{vout}"),
            })
    }

    /// What spent each output of `txid`, in output order.
    async fn spends_of(&mut self, txid: &str) -> Result<&[OutputSpend], ProviderError> {
        if !self.spends.contains_key(txid) {
            let s = self.provider.outspends(txid).await?;
            let s = s.into_iter().map(|s| self.by_then(s)).collect();
            self.spends.insert(txid.to_string(), s);
        }
        Ok(&self.spends[txid])
    }

    /// As of a block: a spend in a later block (or not yet confirmed) had not happened.
    fn by_then(&self, s: OutputSpend) -> OutputSpend {
        match self.config.as_of_height {
            Some(h) if s.spent && s.block.as_ref().is_none_or(|b| b.height > h) => OutputSpend {
                spent: false,
                spending_txid: None,
                spending_vin: None,
                block: None,
            },
            _ => s,
        }
    }

    /// Endpoint check for an address: labels first, then behaviour.
    /// `endpoint_for` from what is already known (labels, address checks made earlier in
    /// this trace), without network requests.
    fn known_endpoint(&self, address: &Address) -> Option<(String, EntityCategory, Claim)> {
        if let Some(label) = self.label_of(address) {
            if self.stops_at(&label) {
                return Some(named_end(label));
            }
            // A perpetrator's or a person's labelled wallet is followed through: its
            // activity does not make it a service (a scam address that collected hundreds
            // of victim payments looks "busy").
            if !label.category.is_endpoint() || sanctioned_individual(&label) {
                return None;
            }
        }
        self.summaries.get(address)?;
        (self.busy_deposits.get(address).cloned().flatten())
            .or_else(|| self.busy_wallet(address))
            .or_else(|| self.vault_endpoint(address))
            .or_else(|| self.deposit_endpoint(address))
    }

    /// Whether the deposit-forwarding rule is tried at `address` (§3.3a): forward, not as of
    /// a block (the page is read today, so later activity would decide), at a stop level the
    /// rule reaches, and only when the address's activity shows enough transactions.
    fn deposit_rule_applies(&self, address: &Address) -> bool {
        self.config.direction == Direction::Forward
            && self.config.as_of_height.is_none()
            && self.config.stop_confidence <= Confidence::Medium
            && self
                .summaries
                .get(address)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| s.tx_count >= DEPOSIT_MIN_TXS)
    }

    /// The network whose vault a label says `address` is.
    fn vault_listed(&self, address: &Address) -> Option<VaultNetwork> {
        self.label_of(address)
            .and_then(|l| VaultNetwork::of_label(&l.entity))
    }

    /// The end at a swap network's vault, from a history page already read.
    fn vault_endpoint(&self, address: &Address) -> Option<Endpoint> {
        self.vaults.get(address).map(vault_end)
    }

    /// The deposit-forwarding endpoint from a history page already read.
    fn deposit_endpoint(&self, address: &Address) -> Option<(String, EntityCategory, Claim)> {
        let (d, spends) = self.deposits.get(address)?.as_ref()?;
        let mut evidence = vec![
            d.describe(),
            format!(
                "read from the address's newest {} confirmed transactions to date (from {}), \
                 not only up to this transfer",
                d.page,
                ct_core::time::format_utc(d.oldest_time)[..10].to_string()
            ),
            "the other reading: one owner forwarding each payment on its own within days, \
             together with other addresses of theirs, as a launderer can"
                .into(),
        ];
        let older = || self.named_by_two_pages(self.deposits_older.get(address)?);
        let named = self.sweeper_named(address, spends).or_else(older);
        let (title, category, confidence) = match named {
            Some((l, why)) => {
                evidence.push(why);
                evidence.push(label_evidence(&l));
                (
                    format!("Likely {}: deposit address", company_title(&l)),
                    l.category,
                    l.claim.confidence().min(Confidence::Medium),
                )
            }
            None => (
                "Likely service: deposit address".into(),
                EntityCategory::UnknownService,
                Confidence::Medium,
            ),
        };
        Some((
            title,
            category,
            Claim::Inference {
                heuristic: "service.deposit_address".into(),
                confidence,
                evidence,
            },
        ))
    }

    /// The service that swept the deposit address `addr` in `spends`, with what says so: one
    /// labelled address every spend paid; else labelled addresses of one service, one or more
    /// in every spend; else one service's wallet, surely its own, that two spends or more paid
    /// (ADR-0195); else the labelled addresses of one service spent together with it
    /// (ADR-0159).
    fn sweeper_named(&self, addr: &Address, spends: &[UtxoTx]) -> Option<(Label, String)> {
        if let Some(l) = self.sweep_destination(spends) {
            let why = format!(
                "every spend on the page paid {}, which a label names",
                l.address
            );
            return Some((l, why));
        }
        if let Some((l, n)) = self.sweep_destinations(spends) {
            let why = format!(
                "every spend on the page paid one of {n} addresses that labels give to {}, {} \
                 among them",
                l.entity, l.address
            );
            return Some((l, why));
        }
        (self.paid_own_wallet(spends)).or_else(|| self.spent_together(addr, spends))
    }

    /// The third place of [`Self::sweeper_named`].
    fn paid_own_wallet(&self, spends: &[UtxoTx]) -> Option<(Label, String)> {
        let (l, n) = self.some_sweeps_paid(spends)?;
        let why = format!(
            "{n} of the {} spends on the page paid addresses that labels give to {}, {} among them, \
             and none paid an address labelled as anybody else's",
            spends.len(),
            l.entity,
            l.address
        );
        Some((l, why))
    }

    /// The fourth place of [`Self::sweeper_named`].
    fn spent_together(&self, addr: &Address, spends: &[UtxoTx]) -> Option<(Label, String)> {
        let mut best: Option<Label> = None;
        let mut named = 0;
        let mut others: HashSet<&Address> = HashSet::new();
        for t in spends {
            let Some(l) = self.wallet_named(t, &classify(t), addr) else {
                continue;
            };
            named += 1;
            others.extend(
                t.input_addresses()
                    .into_iter()
                    .filter(|a| *a != addr && self.label_of(a).is_some_and(|x| self.stops_at(&x))),
            );
            match &best {
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                Some(b) if !surer(&l, b) => {}
                _ => best = Some(l),
            }
        }
        let l = best
            .filter(|_| named * 2 >= spends.len() && others.len() >= DEPOSIT_NAMED_BY_ADDRESSES)?;
        let why = format!(
            "{named} of the {} spends on the page also spent addresses that labels give to {}, {} \
             in all, {} among them",
            spends.len(),
            l.entity,
            others.len(),
            l.address
        );
        Some((l, why))
    }

    /// The same third place, over the spends of the address's newest two pages of history.
    fn named_by_two_pages(&self, spends: &[UtxoTx]) -> Option<(Label, String)> {
        let (l, n) = self.some_sweeps_paid(spends)?;
        let why = format!(
            "{n} of the {} spends on the newest two pages of its history paid addresses that labels \
             give to {}, {} among them, and none paid an address labelled as anybody else's",
            spends.len(),
            l.entity,
            l.address
        );
        Some((l, why))
    }

    /// The next page of the history of a deposit address nobody on its first page names, where the
    /// first is full: a service can have changed its wallet since. It counts against the address
    /// checks' budget; not read, the end stays without a name.
    async fn read_older_spends(
        &mut self,
        address: &Address,
        page: Vec<UtxoTx>,
    ) -> Result<(), StopReason> {
        let unnamed = matches!(self.deposits.get(address), Some(Some((_, spends)))
            if self.sweeper_named(address, spends).is_none());
        let Some(last) = page
            .last()
            .filter(|_| unnamed && page.len() >= DEPOSIT_PAGE_FULL)
        else {
            return Ok(());
        };
        if self.stats.addresses_checked >= self.check_budget() {
            self.stats.address_checks_skipped += 1;
            return Ok(());
        }
        self.stats.addresses_checked += 1;
        match self.provider.address_txs(address, Some(&last.txid)).await {
            Ok(next) => {
                let both: Vec<UtxoTx> = page.into_iter().chain(next).collect();
                let spends = spends_of(address, &both);
                self.deposits_older.insert(address.clone(), spends);
            }
            Err(e) => {
                let stop = stop_reason(&e, "address history could not be read");
                if matches!(stop, StopReason::Stopped) {
                    return Err(stop);
                }
                self.stats.address_checks_failed += 1;
            }
        }
        Ok(())
    }

    /// The one service whose wallet, by a High label, [`DEPOSIT_NAMED_BY_SPENDS`] or more of `spends`
    /// paid, and how many did. A service that gathers into several wallets has some nobody named:
    /// those do not hinder. `None` where a label of any level gives an address paid to another.
    fn some_sweeps_paid(&self, spends: &[UtxoTx]) -> Option<(Label, usize)> {
        let mut best: Option<Label> = None;
        let mut paid_it = 0;
        let mut names: HashSet<String> = HashSet::new();
        for t in spends {
            let mut here = false;
            for l in (t.outputs.iter()).filter_map(|o| self.label_of(o.address.as_ref()?)) {
                names.insert(l.entity.to_ascii_lowercase());
                if l.claim.confidence() < Confidence::High
                    || !self.stops_at(&l)
                    || sanctioned_individual(&l)
                {
                    continue;
                }
                here = true;
                if best.as_ref().is_none_or(|b| surer(&l, b)) {
                    best = Some(l);
                }
            }
            paid_it += usize::from(here);
        }
        best.filter(|_| paid_it >= DEPOSIT_NAMED_BY_SPENDS && names.len() == 1)
            .map(|l| (l, paid_it))
    }

    /// The one service labels give an address of in every one of `spends`' outputs, by its surest
    /// label, and how many of its addresses they paid. `None` where two are named.
    fn sweep_destinations(&self, spends: &[UtxoTx]) -> Option<(Label, usize)> {
        let mut best: Option<Label> = None;
        let mut paid: HashSet<&Address> = HashSet::new();
        for t in spends {
            let mut here = false;
            for a in t.outputs.iter().filter_map(|o| o.address.as_ref()) {
                let Some(l) = self
                    .label_of(a)
                    .filter(|l| self.stops_at(l) && !sanctioned_individual(l))
                else {
                    continue;
                };
                here = true;
                paid.insert(a);
                match &best {
                    Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                    Some(b) if !surer(&l, b) => {}
                    _ => best = Some(l),
                }
            }
            if !here {
                return None;
            }
        }
        best.map(|l| (l, paid.len()))
    }

    /// A labelled service (one the trace stops at) that every one of `spends` paid; of
    /// several, the most confident, then the first address as text.
    fn sweep_destination(&self, spends: &[UtxoTx]) -> Option<Label> {
        let mut common: Option<HashSet<&Address>> = None;
        for t in spends {
            let here: HashSet<&Address> = t
                .outputs
                .iter()
                .filter_map(|o| o.address.as_ref())
                .collect();
            common = Some(match common {
                None => here,
                Some(c) => c.intersection(&here).copied().collect(),
            });
        }
        let mut found: Vec<Label> = common?
            .into_iter()
            .filter_map(|a| self.label_of(a))
            .filter(|l| self.stops_at(l) && !sanctioned_individual(l))
            .collect();
        found.sort_by(|a, b| {
            b.claim
                .confidence()
                .cmp(&a.claim.confidence())
                .then(a.address.as_str().cmp(b.address.as_str()))
        });
        found.into_iter().next()
    }

    /// `Err`: the address could not be checked (or the trace was stopped); the branch is then
    /// "not followed", never silently treated as a plain address.
    async fn endpoint_for(
        &mut self,
        address: &Address,
    ) -> Result<Option<(String, EntityCategory, Claim)>, StopReason> {
        if let Some(label) = self.label_of(address) {
            if self.stops_at(&label) {
                return Ok(Some(named_end(label)));
            }
            // Followed through whatever its activity (see `known_endpoint`).
            let follow = !label.category.is_endpoint() || sanctioned_individual(&label);
            self.saw_label(label);
            if follow {
                return Ok(None);
            }
        }
        if !self.config.check_addresses {
            return Ok(None);
        }
        if !self.read_activity(address).await? {
            return Ok(self.known_endpoint(address));
        }
        let Some(busy) = self.busy_wallet(address) else {
            if !self.deposit_rule_applies(address) {
                return Ok(None);
            }
            if !self.deposits.contains_key(address) {
                // One page of history; it counts against the address checks' budget. Past
                // it the rule is not tried at this address in this trace (counted once).
                if self.stats.addresses_checked >= self.check_budget() {
                    self.stats.address_checks_skipped += 1;
                    self.deposits.insert(address.clone(), None);
                    return Ok(None);
                }
                self.stats.addresses_checked += 1;
                match self.provider.address_txs(address, None).await {
                    Ok(page) => {
                        page.iter().for_each(|t| self.keys.note(t));
                        let listed = |a: &Address| self.vault_listed(a);
                        if let Some(v) = swap_vault(address, &page, &listed) {
                            self.vaults.insert(address.clone(), v);
                        }
                        let found = deposit_forwarding(address, &page)
                            .map(|d| (d, spends_of(address, &page)));
                        self.deposits.insert(address.clone(), found);
                        self.read_older_spends(address, page).await?;
                    }
                    Err(e) => {
                        let stop = stop_reason(&e, "address history could not be read");
                        if !matches!(stop, StopReason::Stopped) {
                            self.stats.address_checks_failed += 1;
                        }
                        self.failed_checks.insert(address.clone(), stop.clone());
                        return Err(stop);
                    }
                }
            }
            // The page shows the address's own payments out, and with them its keys.
            return Ok(match self.label_by_key(address) {
                Some(l) if self.stops_at(&l) => Some(named_end(l)),
                _ => self
                    .vault_endpoint(address)
                    .or_else(|| self.deposit_endpoint(address)),
            });
        };
        Ok(self.busy_deposit(address).await?.or(Some(busy)))
    }

    /// The activity of `address`, read once in a trace; false when the allowance for such
    /// lookups is used up: a trace through huge fan-outs must not turn into tens of
    /// thousands of them. Past it, only what is known is used.
    async fn read_activity(&mut self, address: &Address) -> Result<bool, StopReason> {
        if let Some(e) = self.failed_checks.get(address) {
            return Err(e.clone());
        }
        if self.summaries.contains_key(address) {
            return Ok(true);
        }
        if self.stats.addresses_checked >= self.check_budget() {
            self.stats.address_checks_skipped += 1;
            return Ok(false);
        }
        self.stats.addresses_checked += 1;
        match self.provider.address_activity(address).await {
            Ok(s) => {
                self.summaries.insert(address.clone(), Some(s));
                Ok(true)
            }
            Err(e) => {
                let stop = stop_reason(&e, "address check failed");
                if !matches!(stop, StopReason::Stopped) {
                    self.stats.address_checks_failed += 1;
                }
                self.failed_checks.insert(address.clone(), stop.clone());
                Err(stop)
            }
        }
    }

    /// The end a busy wallet's activity makes it, from the activity already read.
    fn busy_wallet(&self, address: &Address) -> Option<Endpoint> {
        let hint = self
            .summaries
            .get(address)?
            .as_ref()
            .and_then(service_from_summary)
            .filter(|h| h.confidence >= self.config.stop_confidence)?;
        Some((
            "Likely service (busy wallet)".into(),
            hint.category,
            Claim::Inference {
                heuristic: "service.busy_address".into(),
                confidence: hint.confidence,
                evidence: hint.evidence,
            },
        ))
    }

    /// Whether the wallet that made an ordinary transaction is one a trace stops at, told by
    /// an address it pays back to (TRACING.md §3.3b, ADR-0139): among the addresses it was
    /// spent from, one that the transaction also pays, and that a label names as a service or
    /// whose activity shows a busy wallet. Addresses spent together belong to one wallet, so
    /// the coin was already that wallet's before this payment, and whoever it pays is that
    /// wallet's payee, not the traced person's. Nothing where labels on the addresses spent
    /// name two services, or where a sign says several people built the transaction (a sale). `Err`: an address could not be checked.
    async fn paid_back(
        &mut self,
        tx: &UtxoTx,
        shape: &TxShape,
    ) -> Result<Option<Confidence>, StopReason> {
        if matches!(shape, TxShape::WhirlpoolTx0(_)) {
            return Ok(None);
        }
        let inputs = tx.input_addresses();
        // A buyer's and a seller's coins in one transaction, or two traders', are not one wallet's.
        if inputs.len() < 2 || joint_but_for_price(tx).is_some() {
            return Ok(None);
        }
        let mut back: Vec<Address> = Vec::new();
        for o in &tx.outputs {
            if let Some(a) = &o.address
                && inputs.contains(&a)
                && !back.contains(a)
            {
                back.push(a.clone());
            }
        }
        let mut named: Option<String> = None;
        for l in inputs.iter().filter_map(|a| self.spender_label(a)) {
            if l.category == EntityCategory::Sanctioned || !self.stops_at(&l) {
                continue;
            }
            match &named {
                Some(n) if !n.eq_ignore_ascii_case(&l.entity) => return Ok(None),
                _ => named = Some(l.entity),
            }
        }
        for a in back {
            // A sanctions list's label can be the listed company's account at another one: it
            // says who used the address, not whose wallet spent it.
            let listed = self
                .label_of(&a)
                .is_some_and(|l| l.category == EntityCategory::Sanctioned && self.stops_at(&l));
            let end = if !listed {
                self.service_wallet(&a).await?
            } else if self.config.check_addresses {
                self.read_activity(&a).await?;
                self.busy_wallet(&a)
            } else {
                None
            };
            if let Some(end) = end {
                let level = end.2.confidence().min(Confidence::Medium);
                self.paid_back.insert(tx.txid.clone(), (a, end));
                return Ok((level >= self.config.stop_confidence).then_some(level));
            }
        }
        Ok(None)
    }

    /// The lead's words for a transaction [`Tracer::paid_back`] found a named or busy wallet
    /// behind: whose it likely is, and why.
    fn paid_back_end(&self, txid: &str, conf: Confidence) -> Option<Endpoint> {
        let (address, (_, category, claim)) = self.paid_back.get(txid)?;
        let mut evidence = vec![
            format!(
                "{address} was spent together with the traced funds in this transaction, which also pays back to it"
            ),
            "inputs spent together (outside CoinJoins) usually belong to one wallet".into(),
        ];
        let label = self
            .spender_label(address)
            .filter(|l| self.stops_at(l) && l.category != EntityCategory::Sanctioned);
        let (title, heuristic) = match &label {
            Some(l) => {
                evidence.push(label_evidence(l));
                (
                    format!("Likely {}: spent from the same wallet", label_title(l)),
                    "label.same_wallet",
                )
            }
            None => {
                if let Claim::Inference { evidence: busy, .. } = claim {
                    evidence.extend(busy.iter().cloned());
                }
                (
                    "Likely service: spent from the same wallet as a busy address".to_string(),
                    "service.same_wallet",
                )
            }
        };
        Some((
            title,
            label.as_ref().map_or(*category, |l| l.category),
            Claim::Inference {
                heuristic: heuristic.into(),
                confidence: conf,
                evidence,
            },
        ))
    }

    /// The end `address` is by its label or its activity (no deposit-forwarding check).
    async fn service_wallet(&mut self, address: &Address) -> Result<Option<Endpoint>, StopReason> {
        if let Some(label) = self.label_of(address) {
            if self.stops_at(&label) {
                return Ok(Some(named_end(label)));
            }
            if !label.category.is_endpoint() || sanctioned_individual(&label) {
                return Ok(None);
            }
        }
        if !self.config.check_addresses {
            return Ok(None);
        }
        self.read_activity(address).await?;
        Ok(self.busy_wallet(address))
    }

    /// For a consolidation, sample the largest inputs' ages. Mostly long-dormant inputs mean
    /// an owner gathering old coins, not a service sweeping fresh deposits.
    async fn consolidation_dormancy(&mut self, tx: &UtxoTx) -> Option<Dormancy> {
        let spend_time = tx.block.as_ref()?.time;
        let prevs = sampled_sources(tx);
        self.expect_samples(&prevs);
        let mut created = Vec::new();
        for p in prevs {
            if let Some(prev) = self.sample_tx(&p).await
                && let Some(b) = prev.block
            {
                created.push(b.time);
            }
        }
        dormancy(spend_time, &created)
    }

    /// Whether a consolidation merges coins fresh out of CoinJoins: most inputs use standard
    /// CoinJoin amounts and most sampled inputs were created by CoinJoin transactions.
    /// Returns (standard inputs, sampled inputs from CoinJoins, inputs sampled).
    async fn postmix_evidence(&mut self, tx: &UtxoTx) -> Option<(usize, usize, usize)> {
        let standard = tx
            .inputs
            .iter()
            .filter(|i| is_standard_denomination(i.value))
            .count();
        if tx.inputs.len() < POSTMIX_MIN_INPUTS
            || standard * 100 < tx.inputs.len() * POSTMIX_STANDARD_PCT
        {
            return None;
        }
        let prevs = sampled_sources(tx);
        let mut sampled = 0;
        let mut from_coinjoins = 0;
        self.expect_samples(&prevs);
        for p in prevs {
            if let Some(prev) = self.sample_tx(&p).await {
                sampled += 1;
                if matches!(classify(&prev), TxShape::CoinJoin(_)) {
                    from_coinjoins += 1;
                }
            }
        }
        (sampled >= 2 && from_coinjoins * 100 >= sampled * POSTMIX_FROM_COINJOIN_PCT).then_some((
            standard,
            from_coinjoins,
            sampled,
        ))
    }

    /// The service confidence of a transaction shape, unless it is a consolidation of
    /// long-dormant coins. Returns the confidence (if it still counts as a service) and a
    /// note explaining a downgrade.
    async fn service_shape(
        &mut self,
        tx: &UtxoTx,
        shape: &TxShape,
    ) -> (Option<Confidence>, Option<String>) {
        let Some(conf) = shape
            .service_confidence()
            .filter(|c| *c >= self.config.stop_confidence)
        else {
            return (None, None);
        };
        // Coins straight out of CoinJoins (standard amounts, created by CoinJoin rounds)
        // swept together: one user merging their mixed coins, where the trail continues,
        // not a service sweeping deposits. Round amounts alone are not enough: ordinary
        // deposits are often round too.
        if matches!(shape, TxShape::Consolidation { .. })
            && let Some((standard, from_coinjoins, sampled)) = self.postmix_evidence(tx).await
        {
            return (
                None,
                Some(format!(
                    "{}; {standard} of {} inputs are standard CoinJoin amounts and {from_coinjoins} of {sampled} sampled inputs came out of CoinJoins: treated as one user merging mixed coins, not a service",
                    shape.describe(),
                    tx.inputs.len()
                )),
            );
        }
        if matches!(shape, TxShape::Consolidation { .. })
            && let Some(d) = self.consolidation_dormancy(tx).await
            && d.mostly_dormant()
        {
            return (
                None,
                Some(format!(
                    "{}; {}: treated as the owner consolidating old coins, not a service sweep",
                    shape.describe(),
                    d.describe()
                )),
            );
        }
        if matches!(shape, TxShape::Consolidation { .. })
            && let Some(note) = self.regathered(tx, shape).await
        {
            return (None, Some(note));
        }
        (Some(conf), None)
    }

    /// Perpetrators' or persons' labelled addresses among the inputs: the strongest such
    /// label, how many distinct input addresses carry one, and how many there are. When they
    /// are at least half, the transaction is that wallet's own (a sweep of victims'
    /// payments, say), not a service; a few among many are customers' deposits at a service
    /// (OFAC lists persons' exchange deposit addresses too).
    fn perpetrator_inputs(&self, tx: &UtxoTx) -> Option<(Label, usize, usize)> {
        let addrs = tx.input_addresses();
        let labelled: Vec<Label> = addrs
            .iter()
            .filter_map(|a| self.label_of(a))
            .filter(|l| {
                (!l.category.is_endpoint() || sanctioned_individual(l))
                    && l.claim.confidence() >= self.config.stop_confidence
            })
            .collect();
        let n = labelled.len();
        let best = labelled.into_iter().max_by_key(|l| l.claim.confidence())?;
        Some((best, n, addrs.len()))
    }

    /// One owner regathering coins it spread out (seen in the 2018 Lazarus laundering: 79
    /// addresses, each funded by one withdrawal from the same wallet, paying exactly
    /// 3,800 BTC plus change): a consolidation paying a chosen amount with change whose
    /// sampled inputs were mostly funded by one address. Returns the note.
    async fn regathered(&mut self, tx: &UtxoTx, shape: &TxShape) -> Option<String> {
        let outputs: Vec<_> = tx
            .outputs
            .iter()
            .filter(|o| o.script_type.is_spendable())
            .collect();
        if outputs.len() != 2 {
            return None;
        }
        let round: Vec<_> = outputs
            .iter()
            .filter(|o| o.value > 0 && o.value % CHOSEN_AMOUNT_UNIT == 0)
            .collect();
        let [paid] = round.as_slice() else {
            return None;
        };
        let own: HashSet<&Address> = tx.input_addresses().into_iter().collect();
        let prevs = sampled_sources(tx);
        self.expect_samples(&prevs);
        let mut funders: HashMap<Address, usize> = HashMap::new();
        let mut sampled = 0;
        for p in &prevs {
            let prev = self.sample_tx(p).await?;
            sampled += 1;
            for a in prev.input_addresses() {
                if !own.contains(a) {
                    *funders.entry(a.clone()).or_default() += 1;
                }
            }
        }
        let (funder, n) = funders
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
        if n < REGATHER_MIN_FUNDED || n * 100 < sampled * REGATHER_FUNDED_PCT {
            return None;
        }
        let amount = ct_core::Amount::new(paid.value as u128, 8);
        Some(format!(
            "{}; it pays a chosen amount ({amount} BTC) plus change, and {n} of {sampled} sampled inputs were funded by one address ({funder}): likely one owner gathering coins it had spread out, not a service sweeping deposits (a sweep moves everything, less the fee); followed. If it is a service paying out, the {amount} BTC went to its customer",
            shape.describe()
        ))
    }

    /// Whether a transaction is a service, decided once for all its traced inputs. Exempt
    /// when the trace starts there or an input is the start's own address; followed through
    /// when an input is a labelled perpetrator's. `Err`: a sample lookup failed.
    async fn verdict(
        &mut self,
        tx: &UtxoTx,
        shape: &TxShape,
        start: bool,
    ) -> Result<(Option<Confidence>, Option<String>), StopReason> {
        if let Some(v) = self.verdicts.get(&tx.txid) {
            return Ok(v.clone());
        }
        let start = start
            || tx.inputs.iter().any(|i| {
                i.address
                    .as_ref()
                    .is_some_and(|a| self.start_addresses.contains(a))
            });
        // Forward, the start's own sweep or payout is a service stop after all where labels
        // name the wallet that made it (§2).
        let start = start
            && !(self.config.direction == Direction::Forward
                && self.start_wallet_named(tx).is_some());
        let labelled = self.perpetrator_inputs(tx);
        // A person's listed address swept with 20 or more others (a few among many): their
        // account at a service, even below the usual 50 addresses. So is one that goes by the
        // service's label already, however many (ADR-0165).
        let deposit = !start
            && tx.input_addresses().iter().any(|a| {
                self.label_of(a)
                    .is_some_and(|l| self.stops_at(&l) && listed_persons_deposit(&l))
            });
        let raised;
        let shape = match (shape, &labelled) {
            (
                TxShape::Consolidation {
                    distinct_inputs,
                    confidence: Confidence::Low,
                    recipients,
                },
                labelled,
            ) if deposit
                || (!start
                    && labelled
                        .as_ref()
                        .is_some_and(|(l, n, d)| sanctioned_individual(l) && n * 2 < *d)) =>
            {
                raised = TxShape::Consolidation {
                    distinct_inputs: *distinct_inputs,
                    confidence: Confidence::Medium,
                    recipients: *recipients,
                };
                &raised
            }
            _ => shape,
        };
        self.sample_failed = None;
        let mut v = at_start(start, self.service_shape(tx, shape).await, shape);
        if let Some(stop) = self.sample_failed.take() {
            if !start {
                return Err(stop);
            }
            // Nothing is a service stop at the start, so a sample that could not be read
            // does not stop it either; the report still says what could not be checked.
            v.1 = self.unchecked_at_start(v.1.take(), &stop, shape);
        }
        if v.0.is_none() && !start {
            v.0 = self.paid_back(tx, shape).await?;
        }
        if v.0.is_some()
            && let Some((l, n, d)) = labelled
            && n * 2 >= d
        {
            v = (
                None,
                Some(format!(
                    "{}: {n} of its {d} input addresses are labelled {} ({}), so this is that wallet's own transaction, not a service; followed",
                    shape.describe(),
                    l.entity,
                    l.category.as_str()
                )),
            );
            self.saw_label(l);
        }
        self.verdicts.insert(tx.txid.clone(), v.clone());
        Ok(v)
    }

    /// At the start, a sample that could not be read does not stop the branch (nothing there
    /// is a service stop), but it is never silent: the transaction is counted and its edges'
    /// note says what could not be checked. A stop by the user is not a data error.
    fn unchecked_at_start(
        &mut self,
        note: Option<String>,
        stop: &StopReason,
        shape: &TxShape,
    ) -> Option<String> {
        let why = match stop {
            StopReason::Stopped => return note,
            StopReason::Budget => "past the allowance for transactions read only to look at, as many as the transaction budget".to_string(),
            StopReason::Error(e) => e.clone(),
            other => format!("{other:?}"),
        };
        self.stats.start_input_checks_failed += 1;
        Some(format!(
            "{}; its inputs could not all be checked (their age, whether they came out of CoinJoins, who funded them): {why}",
            note.unwrap_or_else(|| shape.describe())
        ))
    }

    /// Address lookups allowed in one trace: a few per transaction fetched.
    fn check_budget(&self) -> u32 {
        self.config
            .max_txs
            .saturating_mul(ADDRESS_CHECKS_PER_TX)
            .max(50)
    }

    /// The coin the user chose to trace from (not every output of a whole-transaction seed).
    fn is_start(&self, hop: u32) -> bool {
        hop == 0 && !self.whole_tx_seed
    }

    /// Forward: a coin at the start (or back at the start address) is never an endpoint and
    /// its sweep is not a service stop: the user chose to trace from there.
    fn exempt(&self, coin: &Coin) -> bool {
        self.is_start(coin.hop)
            || coin
                .address
                .as_ref()
                .is_some_and(|a| self.start_addresses.contains(a))
    }

    fn stops_at(&self, label: &Label) -> bool {
        label.category.is_endpoint()
            && !sanctioned_individual(label)
            && label.claim.confidence() >= self.config.stop_confidence
    }

    fn saw_label(&mut self, label: Label) {
        if !self.labels_seen.iter().any(|l| l.address == label.address) {
            self.labels_seen.push(LabelSeen {
                entity: label.shown().to_string(),
                address: label.address,
                category: label.category,
                claim: label.claim,
            });
        }
    }

    /// The service whose labels name the wallet that spent a start address in `tx`: at least
    /// [`START_WALLET_LABELLED_MIN`] of the *other* addresses spent with it carry a label the
    /// trace stops at, and every such label on those others names one service.
    /// Then "its owner gathering funds" is not a second reading any more: the owner would
    /// hold the labelled addresses too. `None` for a transaction that spends no start address,
    /// and where the person asked to go on past this end ([`TraceConfig::past_start`]).
    fn start_wallet_named(&self, tx: &UtxoTx) -> Option<Label> {
        let addrs = tx.input_addresses();
        if self.config.past_start || !addrs.iter().any(|a| self.start_addresses.contains(a)) {
            return None;
        }
        let mut others = 0;
        let mut best: Option<Label> = None;
        for a in addrs {
            // Its own label neither names nor hinders, one company under two spellings included.
            if self.start_addresses.contains(a) {
                continue;
            }
            let Some(l) = self.spender_label(a).filter(|l| self.stops_at(l)) else {
                continue;
            };
            others += 1;
            match &best {
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                Some(b) if b.claim.confidence() >= l.claim.confidence() => {}
                _ => best = Some(l),
            }
        }
        best.filter(|_| others >= START_WALLET_LABELLED_MIN)
    }

    /// The label naming the service whose wallet holds `addr`, from the other addresses spent
    /// with it in `tx`, paid back to or not (TRACING.md §3.3b, ADR-0140). `None` where a label is
    /// one followed through or can stand on other people's addresses, where labels name two
    /// services, and where several parties may have built the payment. A payment that spends a
    /// start address needs what its sweep needs ([`Tracer::start_wallet_named`], ADR-0162), and
    /// the start's own label then neither names nor hinders: a listed person's deposit address
    /// is still the service's.
    fn wallet_named(&self, tx: &UtxoTx, shape: &TxShape, addr: &Address) -> Option<Label> {
        let inputs = tx.input_addresses();
        let at_start = inputs.iter().any(|a| self.start_addresses.contains(a));
        if at_start && self.start_wallet_named(tx).is_none() {
            return None;
        }
        let mut best: Option<Label> = None;
        for a in inputs {
            if self.start_addresses.contains(a) {
                continue;
            }
            let label = self.spender_label(a);
            let Some(l) = label.filter(|l| l.claim.confidence() >= self.config.stop_confidence)
            else {
                continue;
            };
            let others = matches!(
                l.category,
                EntityCategory::Mixer | EntityCategory::MiningPool | EntityCategory::Sanctioned
            );
            if others || !self.stops_at(&l) {
                return None;
            }
            match &best {
                _ if a == addr => {}
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                Some(b) if b.claim.confidence() > l.claim.confidence() => {}
                _ => best = Some(l),
            }
        }
        let best = best.filter(|_| Confidence::Medium >= self.config.stop_confidence)?;
        let mut values: HashMap<u64, usize> = HashMap::new();
        for o in &tx.outputs {
            *values.entry(o.value).or_default() += 1;
        }
        let several = values.values().any(|n| *n >= SAME_WALLET_EQUAL_OUTPUTS)
            || matches!(shape, TxShape::WhirlpoolTx0(_))
            || joint(tx).is_some();
        (!several).then_some(best)
    }

    /// The service that made `tx`, known by where the transaction's change went (ADR-0125): an
    /// output pays an address a label says is where that service keeps the change of its own
    /// payouts. Every coin spent there was then in the service's wallet, whoever's deposit it
    /// had been, and what the transaction pays is somebody else's money: following the coin
    /// into it, or back out of it, would follow a stranger. High only where a coin of the
    /// change address was spent in it too; else at most Medium, because anybody can pay an
    /// address. `None` where such labels name two services, or where at least half of the
    /// input addresses are a perpetrator's or a listed person's own.
    fn change_to_service(&self, tx: &UtxoTx) -> Option<NamedService> {
        let mut best: Option<Label> = None;
        // Where only counting says so, a payment to the address must have the form that was
        // counted, not look like several people's transaction, and spend nothing that a label
        // gives another name (ADR-0149).
        let counted = |o: &TxOutput, l: &Label| {
            change_comes_back(l)
                && l.category != EntityCategory::Sanctioned
                && left_over(tx, o.value)
                && joint_but_for_price(tx).is_none()
                && !(tx.input_addresses().into_iter())
                    .filter_map(|a| self.labels.lookup(a).map(Label::of_the_wallet))
                    .any(|i| self.stops_at(&i) && !i.entity.eq_ignore_ascii_case(&l.entity))
        };
        for l in tx
            .outputs
            .iter()
            .filter_map(|o| Some((o, self.labels.lookup(o.address.as_ref()?)?)))
            .filter(|(o, l)| (change_address(l) || counted(o, l)) && self.stops_at(l))
            .map(|(_, l)| l)
        {
            match &best {
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                Some(b) if b.claim.confidence() >= l.claim.confidence() => {}
                _ => best = Some(l),
            }
        }
        let label = best?;
        let spent_too = tx.input_addresses().contains(&&label.address);
        if !spent_too
            && self
                .perpetrator_inputs(tx)
                .is_some_and(|(_, n, d)| n * 2 >= d)
        {
            return None;
        }
        let mut evidence = vec![
            format!(
                "this transaction returned its change to {}, where the service keeps the change of \
                 the payouts it makes",
                label.address
            ),
            label_evidence(&label),
        ];
        let mut confidence = label.claim.confidence();
        if !change_address(&label) {
            evidence.push(
                "counted on the ledger: what the service's own payments leave over goes to that \
                 address, and no payer of another name was seen leaving anything there; this one \
                 left it less than any coin it spent, as change does"
                    .into(),
            );
            confidence = confidence.min(Confidence::Medium);
        }
        if spent_too {
            evidence.push("a coin of that address was spent in it too".into());
        } else {
            confidence = confidence.min(Confidence::Medium);
        }
        (confidence >= self.config.stop_confidence).then_some(NamedService {
            label,
            confidence,
            evidence,
        })
    }

    /// Name the wallet behind a service-shaped transaction from labels on its inputs (all
    /// inputs of a non-CoinJoin transaction belong to one wallet) or, for consolidations,
    /// on every address that received the swept funds (weaker: capped at Medium).
    fn name_service(&self, tx: &UtxoTx, check_outputs: bool) -> Option<NamedService> {
        // Where labels of other addresses end the trace at its own start, they name the end too:
        // the start's own label neither names nor hinders.
        let at_start = (self.config.direction == Direction::Forward)
            .then(|| self.start_wallet_named(tx))
            .flatten();
        let best_input = at_start.or_else(|| {
            tx.input_addresses()
                .into_iter()
                .filter_map(|a| self.spender_label(a))
                .filter(|l| self.stops_at(l))
                // A sanctioned customer's deposit address does not name the service it is swept by.
                .max_by_key(|l| {
                    (
                        l.category != EntityCategory::Sanctioned,
                        l.claim.confidence(),
                    )
                })
        });
        if let Some(label) = best_input {
            let confidence = label.claim.confidence();
            let evidence = vec![
                format!(
                    "{} was spent together with the traced funds in this transaction",
                    label.address
                ),
                label_evidence(&label),
                "inputs spent together (outside CoinJoins) usually belong to one wallet".into(),
            ];
            return Some(NamedService {
                label,
                confidence,
                evidence,
            });
        }
        if !check_outputs {
            return None;
        }
        // Every place the funds went, but for the wallet's own addresses, must carry the same
        // service's name: one labelled payee among several is a payee, not the wallet.
        let own = tx.input_addresses();
        let mut label: Option<Label> = None;
        let went = tx.outputs.iter().filter(|o| o.script_type.is_spendable());
        for o in went.filter(|o| !o.address.as_ref().is_some_and(|a| own.contains(&a))) {
            let l = self
                .label_of(o.address.as_ref()?)
                .filter(|l| self.stops_at(l))?;
            match &label {
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                // As sure as the least sure of them.
                Some(b) if b.claim.confidence() <= l.claim.confidence() => {}
                _ => label = Some(l),
            }
        }
        let label = label?;
        let confidence = label.claim.confidence().min(Confidence::Medium);
        let evidence = vec![
            format!("the swept funds went to {}", label.address),
            label_evidence(&label),
        ];
        Some(NamedService {
            label,
            confidence,
            evidence,
        })
    }

    /// For a CoinJoin, a labelled mixer address among its inputs or outputs (e.g. a
    /// coordinator fee address) names the mixer: the most confident with a name, then the first.
    fn name_mixer(&self, tx: &UtxoTx) -> Option<Label> {
        tx.inputs
            .iter()
            .filter_map(|i| i.address.as_ref())
            .chain(tx.outputs.iter().filter_map(|o| o.address.as_ref()))
            .filter_map(|a| self.label_of(a))
            .filter(|l| l.category == EntityCategory::Mixer && self.stops_at(l))
            .filter(|l| !l.entity.trim().is_empty())
            .reduce(|a, b| {
                if b.claim.confidence() > a.claim.confidence() {
                    b
                } else {
                    a
                }
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn add_lead(
        &mut self,
        kind: LeadKind,
        title: String,
        category: Option<EntityCategory>,
        address: Option<Address>,
        txid: Option<String>,
        vout: Option<u32>,
        amount: u64,
        time: Option<u64>,
        hops: u32,
        claim: Claim,
        path: &[String],
    ) {
        let tag = match &kind {
            LeadKind::Endpoint => "endpoint".to_string(),
            LeadKind::AtRest => "at_rest".to_string(),
            LeadKind::Mined => "mined".to_string(),
            LeadKind::Burned => "burned".to_string(),
            LeadKind::Unexplored { stop } => format!("unexplored:{stop:?}"),
        };
        let place = match (&address, &txid) {
            (Some(a), _) => a.to_string(),
            (None, Some(t)) => t.clone(),
            (None, None) => String::new(),
        };
        // Branches not followed and funds at rest stay one lead per coin, so each can be
        // picked up (or frozen) exactly.
        let coin = match (&kind, &txid, vout) {
            (LeadKind::Unexplored { .. } | LeadKind::AtRest, Some(t), Some(v)) => {
                format!("{t}:{v}")
            }
            _ => String::new(),
        };
        let key = format!("{tag}|{place}|{title}|{coin}");
        let mixed_in = self.mixed_in.clone();
        // The part of this amount that is traced funds whatever the allocation (§5): a part
        // of the coin being followed holds at least that part less the coin's uncertain part;
        // backward there is no bound (all of an unmixed amount, none of a mixed one).
        let certain = match (self.sure_next.take(), self.sure) {
            (Some(c), _) => c,
            (None, Some((a, c))) => amount.saturating_sub(a.saturating_sub(c)),
            (None, None) if mixed_in.is_none() => amount,
            (None, None) => 0,
        }
        .min(amount);
        if let Some(&i) = self.lead_index.get(&key) {
            let lead = &mut self.leads[i];
            lead.certain = (lead.certain + certain).min(lead.amount + amount);
            if lead.mixed_in.is_none() && mixed_in.is_some() {
                lead.mixed_in = mixed_in.clone();
                lead.claim = allocation_claim(lead.claim.clone(), mixed_in.as_deref());
                lead.confidence = lead.confidence.min(lead.claim.confidence());
            }
            lead.amount += amount;
            // Hops, path and transaction always describe the same (shortest) route; every
            // transfer into the lead is in the flows.
            if hops < lead.hops {
                lead.hops = hops;
                lead.path = path.to_vec();
                if txid.is_some() {
                    lead.txid = txid;
                }
                lead.via = self.via.clone();
            }
            lead.first_time = match (lead.first_time, time) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            return;
        }
        let claim = allocation_claim(claim, mixed_in.as_deref());
        self.lead_index.insert(key, self.leads.len());
        self.leads.push(Lead {
            kind,
            title,
            category,
            address,
            via: self.via.clone(),
            txid,
            vout,
            mixed_in,
            amount,
            certain,
            first_time: time,
            hops,
            // Paths are on-chain facts under the allocation rule, so the lead's confidence
            // is its own claim's.
            confidence: claim.confidence(),
            claim,
            path: path.to_vec(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn unexplored(
        &mut self,
        stop: StopReason,
        address: Option<Address>,
        txid: &str,
        vout: Option<u32>,
        amount: u64,
        time: Option<u64>,
        hop: u32,
        path: &[String],
    ) {
        let title = match &stop {
            StopReason::HopLimit => "Not followed: hop limit reached".to_string(),
            StopReason::Budget => "Not followed: transaction budget used up".to_string(),
            StopReason::Error(e) => format!("Not followed: data error ({e})"),
            StopReason::Stopped => "Not followed: trace stopped by you".to_string(),
            StopReason::Unlisted(e) => format!("Not followed: {e}"),
            StopReason::AtStart => AT_START_TITLE.to_string(),
        };
        // Past many branches cut by the budget, they are reported per transaction (thousands
        // of one-coin leads help no one); the coins are still in the flows.
        let (address, vout) = if stop == StopReason::Budget {
            self.stats.budget_exhausted = true;
            self.budget_branches += 1;
            if self.budget_branches > MAX_BUDGET_LEADS {
                (None, None)
            } else {
                (address, vout)
            }
        } else {
            (address, vout)
        };
        self.add_lead(
            LeadKind::Unexplored { stop },
            title,
            None,
            address,
            Some(txid.to_string()),
            vout,
            amount,
            time,
            hop,
            Claim::Fact,
            path,
        );
    }
}

/// After the traced funds were mixed with other funds, a lead's amount is a pro-rata share:
/// an allocation under the trace's rule, not an on-chain fact (`docs/TRACING.md` §5–6). An
/// on-chain fact ("funds at rest here") becomes an inference about the amount; an inference
/// keeps its confidence and gains the allocation in its evidence. Labels are unchanged (the
/// lead's `mixed_in` marks the amount).
fn allocation_claim(claim: Claim, mixed_in: Option<&str>) -> Claim {
    let Some(txid) = mixed_in else {
        return claim;
    };
    let why = format!(
        "the traced funds were mixed with other funds in transaction {txid}; from there on amounts are their pro-rata share (other allocation rules can give different amounts)"
    );
    match claim {
        Claim::Fact => Claim::Inference {
            heuristic: "allocation.pro_rata".into(),
            confidence: Confidence::Medium,
            evidence: vec![why],
        },
        Claim::Inference {
            heuristic,
            confidence,
            mut evidence,
        } => {
            if !evidence.contains(&why) {
                evidence.push(why);
            }
            Claim::Inference {
                heuristic,
                confidence,
                evidence,
            }
        }
        other => other,
    }
}

/// The same transfer recorded in parts (a coin reached again after it was followed) becomes
/// one flow with the total, in the order first seen.
fn merge_flows(flows: Vec<Flow>) -> Vec<Flow> {
    let mut out: Vec<Flow> = Vec::with_capacity(flows.len());
    let mut at: HashMap<String, usize> = HashMap::new();
    for f in flows {
        let key = format!(
            "{}|{:?}|{:?}|{:?}|{:?}|{}|{:?}",
            f.txid, f.from_coin, f.to_coin, f.from, f.to, f.hop, f.mixed_in
        );
        match at.get(&key) {
            Some(&i) => out[i].amount += f.amount,
            None => {
                at.insert(key, out.len());
                out.push(f);
            }
        }
    }
    out
}

/// Whether label `a` is the one to name a service by, rather than `b`: the more confident, then
/// the first address as text.
fn surer(a: &Label, b: &Label) -> bool {
    let (x, y) = (a.claim.confidence(), b.claim.confidence());
    x > y || (x == y && a.address.as_str() < b.address.as_str())
}

/// Forward, the start address being swept with many others does not stop the trace: it may
/// be a service sweeping deposits (then the start address is a deposit address there), or
/// its owner gathering funds, e.g. a scammer sweeping victims' payments. The note says so.
fn at_start(
    start: bool,
    verdict: (Option<Confidence>, Option<String>),
    shape: &TxShape,
) -> (Option<Confidence>, Option<String>) {
    match verdict {
        (Some(_), note) if start => (
            None,
            note.or_else(|| {
                Some(match shape {
                    TxShape::BatchPayout { .. } => format!(
                        "{}: the start address paid out in a batch, either as a service paying customers or as its owner splitting funds; followed because the trace starts here",
                        shape.describe()
                    ),
                    _ => format!(
                        "{}: the start address was swept with others, either by a service (then it is a deposit address there) or by its owner gathering funds; followed because the trace starts here",
                        shape.describe()
                    ),
                })
            }),
        ),
        v => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_evidence_without_an_entity_has_no_double_space() {
        let mut l = Label {
            address: Address::parse(ct_core::Chain::Ethereum, &format!("0x{:040x}", 1)).unwrap(),
            entity: String::new(),
            category: EntityCategory::Exchange,
            claim: Claim::Attribution {
                source: "pack".into(),
                confidence: Confidence::High,
                as_of: Some("2026-01-01".into()),
                url: Some("https://example.org".into()),
            },
            note: None,
        };
        assert_eq!(
            label_evidence(&l),
            "labelled by pack (as of 2026-01-01): https://example.org"
        );
        l.entity = "X".into();
        assert_eq!(
            label_evidence(&l),
            "labelled X by pack (as of 2026-01-01): https://example.org"
        );
        l.note = Some("X's account at Y; it collects customers' deposits".into());
        assert_eq!(label_title(&l), "X's account at Y (exchange)");
        assert_eq!(company_title(&l), "X (exchange)");
        assert!(label_evidence(&l).starts_with("labelled X's account at Y by pack"));
    }

    #[test]
    fn stop_reasons() {
        let plain = stop_reason(&ProviderError::NotFound("tx".into()), "");
        assert!(matches!(plain, StopReason::Error(e) if e.contains("not found")));
        let named = stop_reason(&ProviderError::NotFound("a".into()), "address check failed");
        assert!(matches!(named, StopReason::Error(e) if e.starts_with("address check failed")));
        assert_eq!(
            stop_reason(&ProviderError::Cancelled, ""),
            StopReason::Stopped
        );
    }
}
