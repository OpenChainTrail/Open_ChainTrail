//! The account-chain trace engine (ADR-0012, TRACING.md §4–5).
//!
//! Forward: traced funds reach an address (a *colour* marks each traced inflow); its history
//! of the asset is replayed under the allocation rule, and the traced part of every
//! outgoing transfer is followed to its recipient. When more traced funds reach an address
//! that was already replayed, it is replayed again and only the increase on each outflow is
//! followed. Backward: every inflow of an address is its own colour; the replay tells which
//! inflows funded the traced outflow, and each is followed back to its sender.

use std::collections::{BTreeMap, HashMap, HashSet};

use ct_core::{
    AccountSummary, AccountTx, Address, Asset, ChainPosition, Claim, Confidence, EntityCategory,
    Label, UnaddressedNative, UnlistedNative,
};
use ct_heuristics::account::{
    DEPOSIT_HIGH_SENDERS, DEPOSIT_HIGH_SWEEPS, DEPOSIT_MAX_UNLABELLED_COLLECTORS, Move,
    contract_wallet, deposit_pattern, service_from_account, sweep_test,
};
use ct_providers::{AccountProvider, ProviderError};

use super::allocate::{
    AllocationRule, Bound, Event, allocate, apportion, lower_bounds, mul_div, split,
};
use super::bridge;
use super::report::{
    AccountFlow, AccountFlowRole, AccountLead, AccountSeed, AccountSmallBranch, AccountTraceConfig,
    AccountTraceReport, AccountTraceStats, BridgeExit, BridgeOutcome, SwapVia,
};
use super::unlisted;
use crate::btc::{label_evidence, label_title, sanctioned_individual};
use crate::labels::LabelLookup;
use crate::report::{Direction, LabelSeen, LeadKind, Progress, Reading, StopReason};

mod backward;
mod deposit;
mod finish;
mod forward;
mod leads;
mod reads;
mod replay;
mod state;

use replay::*;
use state::*;

/// An address and an asset (`None`: the native coin; else the token contract).
type Key = (Address, Option<Address>);

/// One movement of a key known across work steps: its position, transaction and the address
/// on its other side (none for a fee). Two transfers of one transaction can share a position
/// when different histories numbered them (Tron), never also their other side.
type Spot = (ChainPosition, String, Option<Address>);

/// Address lookups allowed per address history of the budget.
pub const ACCOUNT_CHECKS_PER_ADDRESS: u32 = 4;
/// Replays of addresses allowed per address of the budget (traced funds can come back to an
/// address several times; past this, what is left is "not followed: budget").
pub const REPLAYS_PER_ADDRESS: u32 = 8;

/// Addresses that issue or burn tokens (mint from / burn to): Ethereum's zero address and
/// Tron's "black hole".
/// Kinds of service that give each customer deposit addresses and sweep them.
/// ADR-0053: what a deposit address's fee payer's label suggests, stated as a hint.
fn fee_payer_hint(l: &Label) -> String {
    format!(
        "possibly a deposit address of {}: not named, since a customer's own withdrawal from {} pays a new wallet's first fee the same way",
        label_title(l),
        if l.entity.trim().is_empty() {
            "that service"
        } else {
            l.entity.trim()
        }
    )
}

fn collects_deposits(c: EntityCategory) -> bool {
    matches!(
        c,
        EntityCategory::Exchange
            | EntityCategory::TokenIssuer
            | EntityCategory::SwapService
            | EntityCategory::PaymentProcessor
            | EntityCategory::WalletService
            | EntityCategory::Gambling
            | EntityCategory::Darknet
            | EntityCategory::Sanctioned
            | EntityCategory::UnknownService
    )
}

/// Sum that stops at `u128::MAX` (TRACING.md §5.1): amounts of spam tokens near 2^128 never
/// overflow a total of the trace.
fn sat_sum(v: impl IntoIterator<Item = u128>) -> u128 {
    v.into_iter().fold(0, u128::saturating_add)
}

/// "block a" or "blocks a to b".
fn blocks_text(from: u64, to: u64) -> String {
    if from == to {
        format!("block {from}")
    } else {
        format!("blocks {from} to {to}")
    }
}

fn is_mint(a: &Address) -> bool {
    a.as_str() == "0x0000000000000000000000000000000000000000"
        || a.as_str() == "T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb"
}

/// A transfer into a bridge that carried traced funds: transaction, sender, the transfer's
/// index and whether the transaction lookup numbered it (else a history did), the transfer's
/// amount and its traced share.
type IntoBridge = (String, Address, u32, bool, u128, u128);

pub struct AccountTracer<'a> {
    provider: &'a dyn AccountProvider,
    labels: &'a dyn LabelLookup,
    /// Told what is read as each request starts ([`Reading`]), and the counts.
    progress: &'a mut (dyn FnMut(Progress) + Send),
    /// The last [`Reading`] told, repeated with new counts until the next request.
    reading: Option<Reading>,
    config: AccountTraceConfig,
    min_amount: u128,
    start: Option<Address>,
    /// Forward: the seed's transfers into the start address and the traced share of each
    /// (tx, sender, transfer amount, share), and their token: a start address that is a bridge
    /// reads its record of them (they are not flows of the trace).
    seed_into: (Option<Address>, Vec<IntoBridge>),
    keys: Keys,
    summaries: HashMap<Address, Result<AccountSummary, String>>,
    /// Facts read only to place unlisted ether (TRACING.md §4.5 rule 13 e): kept apart from
    /// `summaries`, so they never decide an address check (with checks off, or past the
    /// check budget, an address has no facts for the checks whatever placing read).
    placement_facts: HashMap<Address, Result<AccountSummary, String>>,
    txs: HashMap<String, AccountTx>,
    leads: Vec<AccountLead>,
    flows: Vec<AccountFlow>,
    /// For each flow (same order): the index of its transfer and whether the transaction
    /// lookup numbered it (else a history did), so bridge exits know each transfer.
    flow_spots: Vec<(u32, bool)>,
    labels_seen: Vec<LabelSeen>,
    small: Vec<AccountSmallBranch>,
    stats: AccountTraceStats,
    replays: u32,
    /// Swaps counted in `stats.swaps`: (transaction, address that swapped, contract). Funds
    /// that come back and are replayed through the same swap are not a second swap.
    swapped: HashSet<(String, Address, Address)>,
    /// Addresses whose unlisted ether was placed by balance (`stats.unlisted_placed`).
    placed: HashSet<Address>,
}

/// Trace an account-chain transfer forward or backward.
pub async fn trace_account(
    provider: &dyn AccountProvider,
    labels: &dyn LabelLookup,
    seed: AccountSeed,
    config: AccountTraceConfig,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Result<AccountTraceReport, ProviderError> {
    let chain = provider.chain();
    let tx = provider.tx(&seed.tx_hash).await?;
    // §4.5 rule 1: a transaction in no block has moved nothing yet (sources report it as not
    // succeeded) and can still be replaced or dropped; its transfers have no position or time.
    let Some(block) = &tx.block else {
        return Err(ProviderError::InvalidInput(match config.as_of_height {
            Some(h) => format!(
                "transaction {} is not confirmed: it is not in the chain as of block {h}",
                seed.tx_hash
            ),
            None => format!(
                "transaction {} is not confirmed: it is in no block yet, so it has moved nothing and can still be replaced or dropped",
                seed.tx_hash
            ),
        }));
    };
    if !tx.success {
        return Err(ProviderError::InvalidInput(format!(
            "transaction {} failed: it moved no value",
            seed.tx_hash
        )));
    }
    if let Some(h) = config.as_of_height
        && block.height > h
    {
        return Err(ProviderError::InvalidInput(format!(
            "transaction {} is in block {}, after block {h}: it did not exist yet",
            seed.tx_hash, block.height
        )));
    }
    let seed_transfers: Vec<_> = tx
        .transfers
        .iter()
        .filter(|t| t.to == seed.to && t.asset.contract == seed.token && t.from != t.to)
        .cloned()
        .collect();
    let Some(first) = seed_transfers.first() else {
        return Err(ProviderError::InvalidInput(format!(
            "transaction {} paid {} nothing in {}",
            seed.tx_hash,
            seed.to,
            seed.token
                .as_ref()
                .map(|t| format!("token {t}"))
                .unwrap_or_else(|| chain.native_symbol().into())
        )));
    };
    let seed_asset = first.asset.clone();
    let seed_from = first.from.clone();
    let total: u128 = seed_transfers
        .iter()
        .try_fold(0u128, |acc, t| acc.checked_add(t.amount.raw))
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!(
                "the transfers of {} are too large to add up (typical of spam tokens)",
                seed.tx_hash
            ))
        })?;
    let seed_amount = match config.seed_share {
        Some(s) if s > total => {
            return Err(ProviderError::InvalidInput(format!(
                "the share to follow ({s}) is more than the transfer ({total})"
            )));
        }
        // Never read as "all of it": a continuation of nothing has nothing to follow.
        Some(0) => {
            return Err(ProviderError::InvalidInput(
                "the share to follow is 0: there is nothing to trace".into(),
            ));
        }
        Some(s) => s,
        None => total,
    };
    let min_amount = match config.min_amount {
        Some(m) if m > seed_amount => {
            return Err(ProviderError::InvalidInput(format!(
                "the minimum branch ({m}) is more than the traced amount ({seed_amount})"
            )));
        }
        Some(m) => m.max(1),
        None => (seed_amount / 1_000).max(1),
    };
    let mut t = AccountTracer {
        provider,
        labels,
        progress,
        // The first progress, once the seed is read, names it: the last request.
        reading: Some(Reading::Transaction {
            hash: seed.tx_hash.clone(),
        }),
        min_amount,
        start: (config.direction == Direction::Forward).then(|| seed.to.clone()),
        seed_into: (seed.token.clone(), Vec::new()),
        config,
        keys: Keys::default(),
        summaries: HashMap::new(),
        placement_facts: HashMap::new(),
        txs: HashMap::new(),
        leads: Vec::new(),
        flows: Vec::new(),
        flow_spots: Vec::new(),
        labels_seen: Vec::new(),
        small: Vec::new(),
        swapped: HashSet::new(),
        placed: HashSet::new(),
        stats: AccountTraceStats::default(),
        replays: 0,
    };
    t.txs.insert(tx.hash.clone(), tx.clone());
    t.stats.requests += 1;
    let time = tx.block.as_ref().map(|b| b.time);
    let weights: Vec<u128> = seed_transfers.iter().map(|t| t.amount.raw).collect();
    let shares = apportion(seed_amount, &weights);
    for (tr, share) in seed_transfers.iter().zip(shares) {
        if share == 0 {
            continue;
        }
        if t.config.direction == Direction::Forward {
            t.seed_into.1.push((
                tr.tx_hash.clone(),
                tr.from.clone(),
                tr.position().index,
                true,
                tr.amount.raw,
                share,
            ));
        }
        let colour = Colour {
            pos: tr.position(),
            tx_hash: tr.tx_hash.clone(),
            // The address next to it on the path: forward the sender, backward the recipient
            // (whose funding the sender's outflow is).
            from: Some(match t.config.direction {
                Direction::Forward => tr.from.clone(),
                Direction::Backward => tr.to.clone(),
            }),
            time,
            amount: share,
            equiv: share,
            // A continuation of funds already mixed starts as an allocation.
            certain: if t.config.mixed_in.is_some() {
                0
            } else {
                share
            },
            hop: 0,
            path: vec![tr.tx_hash.clone()],
            mixed_at: t.config.mixed_in.clone(),
            transfer: tr.amount.raw,
            lookup: true,
        };
        match t.config.direction {
            // Forward: the recipient holds the traced funds.
            Direction::Forward => {
                t.add_colour((seed.to.clone(), seed.token.clone()), &seed_asset, colour)
            }
            // Backward: the sender's outflow is what is traced back.
            Direction::Backward => {
                t.add_target((tr.from.clone(), seed.token.clone()), &seed_asset, colour)
            }
        }
    }
    t.run().await;
    t.finish();
    if t.config.direction == Direction::Forward {
        t.bridge_exits().await;
    }
    let seed_text = format!("{} → {} ({})", seed.tx_hash, seed.to, seed_asset.symbol);
    Ok(AccountTraceReport {
        chain,
        direction: t.config.direction,
        seed: seed_text,
        seed_asset,
        seed_amount,
        seed_tx: tx.hash.clone(),
        seed_from: seed_from.clone(),
        seed_to: seed.to.clone(),
        seed_time: tx.block.as_ref().map(|b| b.time),
        seed_transfer_amount: total,
        min_amount,
        allocation: t.config.rule.as_str().to_string(),
        config: t.config,
        leads: t.leads,
        flows: t.flows,
        labels_seen: t.labels_seen,
        stats: t.stats,
        small_branches: t.small,
    })
}

/// What the deposit check (TRACING.md §4.5 rule 15) says of one address and asset, run alone:
/// for measuring the rule on addresses whose owner is known (ADR-0053), never by a trace.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DepositProbe {
    /// `deposit`, or why not: `history_too_long`, `history_error`, `no_payment`,
    /// `not_deposit` (the check said no).
    pub outcome: String,
    /// The address's history of the asset (movements, fees left out).
    pub movements: usize,
    /// Distinct recipients of its payments, in order of first payment.
    pub recipients: Vec<Address>,
    pub title: Option<String>,
    pub category: Option<EntityCategory>,
    pub confidence: Option<Confidence>,
    pub evidence: Vec<String>,
}

/// Runs the deposit check on `address`'s history of `token` (`None`: the native coin) as a
/// forward trace that reached it would (not as the seed address), with `config`'s limits,
/// labels and as-of block.
pub async fn deposit_probe(
    provider: &dyn AccountProvider,
    labels: &dyn LabelLookup,
    address: &Address,
    token: Option<&Address>,
    config: AccountTraceConfig,
) -> DepositProbe {
    let mut quiet = |_: Progress| {};
    let mut t = AccountTracer {
        provider,
        labels,
        progress: &mut quiet,
        reading: None,
        min_amount: 1,
        start: None,
        seed_into: (token.cloned(), Vec::new()),
        config,
        keys: Keys::default(),
        summaries: HashMap::new(),
        placement_facts: HashMap::new(),
        txs: HashMap::new(),
        leads: Vec::new(),
        flows: Vec::new(),
        flow_spots: Vec::new(),
        labels_seen: Vec::new(),
        small: Vec::new(),
        swapped: HashSet::new(),
        placed: HashSet::new(),
        stats: AccountTraceStats::default(),
        replays: 0,
    };
    let key: Key = (address.clone(), token.cloned());
    let mut probe = DepositProbe {
        outcome: String::new(),
        movements: 0,
        recipients: Vec::new(),
        title: None,
        category: None,
        confidence: None,
        evidence: Vec::new(),
    };
    let history = match t.history(&key).await {
        Ok(h) => h.events,
        Err(None) => {
            probe.outcome = "history_too_long".into();
            return probe;
        }
        Err(Some(e)) => {
            probe.outcome = "history_error".into();
            probe.evidence.push(e);
            return probe;
        }
    };
    probe.movements = history
        .iter()
        .filter(|e| !matches!(e.kind, HKind::Fee))
        .count();
    for e in &history {
        if let HKind::Out(to) = &e.kind
            && !probe.recipients.contains(to)
        {
            probe.recipients.push(to.clone());
        }
    }
    if probe.recipients.is_empty() {
        probe.outcome = "no_payment".into();
        return probe;
    }
    match t.deposit_check(&key, &history).await {
        Some(Terminate::Endpoint {
            title,
            category,
            claim,
        }) => {
            probe.outcome = "deposit".into();
            probe.title = Some(title);
            probe.category = Some(category);
            probe.confidence = Some(claim.confidence());
            if let Claim::Inference { evidence, .. } = claim {
                probe.evidence = evidence;
            }
        }
        _ => probe.outcome = "not_deposit".into(),
    }
    probe
}

impl<'a> AccountTracer<'a> {
    fn state(&mut self, key: &Key, asset: &Asset) -> &mut KeyState {
        self.keys.hold(key, asset)
    }

    /// Traced funds arrive at a key (forward). The same transfer reached again joins the
    /// traced inflow it already is, also when another source numbered it (TRACING.md §4.5).
    fn add_colour(&mut self, key: Key, asset: &Asset, mut c: Colour) {
        let st = self.state(&key, asset);
        st.pending = st.pending.saturating_add(c.equiv.max(1));
        c.amount = c.amount.min(c.transfer);
        c.certain = c.certain.min(c.amount);
        let found = st
            .colours
            .iter()
            .position(|x| x.same_transfer(&c))
            .or_else(|| st.colours.iter().position(|x| x.renumbered(&c)));
        match found {
            Some(i) => st.colours[i].join(c),
            None => st.colours.push(c),
        }
    }

    /// An outflow whose funding is traced back (backward). The same transfer reached again is
    /// the same target, also under another position (a transaction lookup gives the
    /// transaction's place in its block, token histories do not) or another index (Tron): it
    /// keeps the position it was first reached with.
    fn add_target(&mut self, key: Key, asset: &Asset, mut c: Colour) {
        let st = self.state(&key, asset);
        st.pending = st.pending.saturating_add(c.equiv.max(1));
        c.amount = c.amount.min(c.transfer);
        c.certain = c.certain.min(c.amount);
        let spot = st
            .targets
            .iter()
            .find(|(_, x)| x.same_transfer(&c))
            .or_else(|| st.targets.iter().find(|(_, x)| x.renumbered(&c)))
            .map(|(k, _)| k.clone());
        match spot {
            Some(k) => st.targets.get_mut(&k).expect("found").join(c),
            None => {
                st.targets
                    .insert((c.pos, c.tx_hash.clone(), c.from.clone()), c);
            }
        }
    }

    async fn run(&mut self) {
        let replay_budget = self
            .config
            .max_addresses
            .saturating_mul(REPLAYS_PER_ADDRESS);
        loop {
            // Largest pending traced value first, so a limited budget goes to the biggest flows.
            let next = self.keys.next_pending();
            let Some(key) = next else { break };
            self.tell(None);
            self.keys[&key].pending = 0;
            if self.replays >= replay_budget {
                self.stats.budget_exhausted = true;
                self.terminate(&key, Terminate::Unexplored(StopReason::Budget));
                continue;
            }
            self.replays += 1;
            match self.config.direction {
                Direction::Forward => self.forward(&key).await,
                Direction::Backward => self.backward(&key).await,
            }
        }
    }

    /// Tells the page the counts, and what is read now: `Some` as a request starts (it stays
    /// the reading until the next one), `None` to repeat the last with new counts.
    fn tell(&mut self, reading: Option<Reading>) {
        if reading.is_some() {
            self.reading = reading;
        }
        let p = Progress {
            txs_examined: self.stats.histories,
            pending: self.keys.pending(),
            leads: self.leads.len(),
            checking: None,
            reading: self.reading.clone(),
            seconds_left: None,
        };
        (self.progress)(p);
    }
}

/// The part of one traced payment that came from one piece of unlisted ether.
struct UnlistedLead<'a> {
    piece: &'a UnlistedNative,
    amount: u128,
    equiv: u128,
    certain: u128,
    mixed_at: Option<String>,
}

/// How a key ends.
enum Terminate {
    Endpoint {
        title: String,
        category: EntityCategory,
        claim: Claim,
    },
    /// Backward: where funds were created (newly issued tokens).
    Origin {
        title: String,
        claim: Claim,
    },
    /// Forward: funds destroyed (sent to the zero address). A fact; nobody holds them.
    Burned {
        title: String,
    },
    Unexplored(StopReason),
    /// More funds reached a key that already ended: add them to its lead.
    Absorb,
}

/// The claim about an amount on a branch not followed: a fact unless the funds were mixed.
fn amount_claim(mixed_in: &Option<String>, rule: AllocationRule) -> Claim {
    match mixed_in {
        None => Claim::Fact,
        Some(m) => Claim::Inference {
            heuristic: format!("allocation.{}", rule.as_str()),
            confidence: Confidence::Medium,
            evidence: vec![format!(
                "the traced funds were mixed with other funds (mixing point: transaction {m}); amounts are their share under the {} rule",
                rule.as_str()
            )],
        },
    }
}

/// The claim about funds at rest: a fact unless the funds were mixed, whether when the lead
/// was made or at a later step.
fn rest_claim(mixed_in: &Option<String>, rule: AllocationRule) -> Claim {
    match mixed_in {
        None => Claim::Fact,
        Some(m) => Claim::Inference {
            heuristic: format!("allocation.{}", rule.as_str()),
            confidence: Confidence::Medium,
            evidence: vec![format!(
                "the traced funds were mixed with other funds (mixing point: transaction {m}); the amount still held is their share under the {} rule",
                rule.as_str()
            )],
        },
    }
}

/// Backward through a swap: the part of what the recipient `given` that stands for the
/// `traced` amount of the `received` funds. `received` is 0 only when no amount is traced
/// (only the seed equivalent grew) and the lookup lists no transfer of the key's asset to the
/// recipient: then no amount is traced back either (0, as 0 × given / anything), only the
/// seed-equivalent share, instead of a division by zero.
fn given_share(given: u128, traced: u128, received: u128) -> u128 {
    if received == 0 {
        0
    } else {
        mul_div(given, traced, received)
    }
}

fn contract_endpoint(s: &AccountSummary) -> Terminate {
    let mut evidence = vec![
        "the address holds contract code: funds sent to it are pooled by the contract".to_string(),
    ];
    if let Some(n) = &s.contract_name {
        evidence.push(match &s.contract_name_source {
            Some(src) => format!("name in its verified source code: {n} ({src})"),
            None => format!("verified contract name: {n}"),
        });
    }
    Terminate::Endpoint {
        title: match &s.contract_name {
            Some(n) => format!("Sent to a contract: {n} (not identified)"),
            None => "Sent to a contract (not identified)".to_string(),
        },
        category: EntityCategory::UnknownService,
        claim: Claim::Inference {
            heuristic: "account.contract".into(),
            confidence: Confidence::High,
            evidence,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_share_of_nothing_received_is_zero() {
        // Review item 6: mul_div would panic on the zero divisor.
        assert_eq!(given_share(5, 0, 0), 0);
        assert_eq!(given_share(10, 3, 6), 5);
    }
}
