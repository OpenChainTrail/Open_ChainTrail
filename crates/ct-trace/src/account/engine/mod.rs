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
use ct_providers::{AccountProvider, Moment, ProviderError};

use super::allocate::{
    AllocationRule, Bound, Event, allocate, apportion, lower_bounds, mul_div, split,
};
use super::bridge;
use super::deposit_code::deposit_code;
use super::report::{
    AccountFlow, AccountFlowRole, AccountLead, AccountSeed, AccountSmallBranch,
    AccountStartTransfer, AccountTraceConfig, AccountTraceReport, AccountTraceStats, BridgeExit,
    BridgeOutcome, ReadInPart, SwapVia,
};
use super::unlisted;
use crate::btc::{company_title, label_evidence, label_title, sanctioned_individual};
use crate::labels::LabelLookup;
use crate::report::{
    Direction, HISTORY_LIMIT_END, LabelSeen, LeadKind, Progress, Reading, StopReason,
};
use crate::same_key::{account_twin, by_same_key};

mod ahead;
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

/// Default minimum branch, in the asset's base units: 0.1% of the traced amount, never under 1.
pub fn default_min_amount(seed_amount: u128) -> u128 {
    (seed_amount / 1_000).max(1)
}

/// Address lookups allowed per address history of the budget.
pub const ACCOUNT_CHECKS_PER_ADDRESS: u32 = 4;

/// Transfers past `AccountTraceConfig::max_history` a source has to list before a token history
/// is taken as too long without being read (ADR-0118): room for transfers of the address to
/// itself, which a source lists and a history leaves out.
pub const SELF_TRANSFER_ROOM: u32 = 100;

/// How many times `AccountTraceConfig::max_history` an address's token transfers may count for
/// its first movements to be read all the same, where they may show the traced funds leaving
/// again (TRACING.md §4.5 rule 4c). In a longer history the payment is hardly among the first.
pub const IN_PART_LIMITS: u64 = 5;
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

pub(super) fn collects_deposits(c: EntityCategory) -> bool {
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

/// Whether `a` is the zero address: coins from it are newly made, coins to it are gone.
pub fn is_mint(a: &Address) -> bool {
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
    /// The address being worked on, for the count of wallets done.
    working: Option<Address>,
    config: AccountTraceConfig,
    min_amount: u128,
    /// Forward: the seed addresses (one, unless the trace has several starts).
    starts: HashSet<Address>,
    /// A trace from several starts (ADR-0095).
    several: bool,
    /// Several starts: the lead of the traced parts that reached each seed transfer again,
    /// by key and the seed transfer's place among the key's traced inflows (forward) or its
    /// spot among the traced outflows (backward).
    at_start: HashMap<(Key, Spot), usize>,
    /// Forward: the seed's transfers into each start address and the traced share of each
    /// (tx, sender, transfer amount, share), and their token: a start address that is a bridge
    /// reads its record of them (they are not flows of the trace).
    seed_into: (Option<Address>, Vec<(Address, IntoBridge)>),
    keys: Keys,
    summaries: HashMap<Address, Result<AccountSummary, String>>,
    /// What each address asked about is named by its key, where it is (ADR-0133).
    same_key: HashMap<Address, Option<Label>>,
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
    let several = !seed.more.is_empty();
    if several {
        several_allowed(&seed)?;
    }
    let (read, parts) = read_starts(provider, &seed, &config).await?;
    let tx = parts[0].tx.clone();
    let first = &parts[0].transfers[0];
    let seed_asset = first.asset.clone();
    let seed_from = first.from.clone();
    let too_large =
        || ProviderError::InvalidInput("the starts are too large to add up".to_string());
    let total = parts
        .iter()
        .try_fold(0u128, |acc, p| acc.checked_add(p.paid))
        .ok_or_else(too_large)?;
    let seed_amount = parts
        .iter()
        .try_fold(0u128, |acc, p| acc.checked_add(p.traced))
        .ok_or_else(too_large)?;
    let min_amount = match config.min_amount {
        Some(m) if m > seed_amount => {
            return Err(ProviderError::InvalidInput(format!(
                "the minimum branch ({m}) is more than the traced amount ({seed_amount})"
            )));
        }
        Some(m) => m.max(1),
        None => default_min_amount(seed_amount),
    };
    let mut t = AccountTracer {
        provider,
        labels,
        progress,
        // The first progress, once the seed is read, names it: the last request.
        reading: Some(Reading::Transaction {
            hash: parts[parts.len() - 1].tx.hash.clone(),
        }),
        working: None,
        min_amount,
        starts: if config.direction == Direction::Forward {
            parts.iter().map(|p| p.to.clone()).collect()
        } else {
            HashSet::new()
        },
        several,
        at_start: HashMap::new(),
        seed_into: (seed.token.clone(), Vec::new()),
        config,
        keys: Keys::default(),
        summaries: HashMap::new(),
        same_key: HashMap::new(),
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
    for tx in read {
        t.txs.insert(tx.hash.clone(), tx);
        t.stats.requests += 1;
    }
    for part in &parts {
        t.start(part, &seed.token, &seed_asset);
    }
    t.run().await;
    t.finish();
    if t.config.direction == Direction::Forward {
        t.bridge_exits().await;
    }
    let read_in_part = t.histories_in_part();
    Ok(AccountTraceReport {
        read_in_part,
        chain,
        direction: t.config.direction,
        seed: seed_text(several, &seed, &parts, &seed_asset.symbol),
        seed_asset,
        seed_amount,
        seed_tx: tx.hash.clone(),
        seed_from: seed_from.clone(),
        seed_to: seed.to.clone(),
        seed_time: tx.block.as_ref().map(|b| b.time),
        seed_transfer_amount: total,
        starts: start_transfers(several, &parts),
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

/// One start of a trace: its transaction, the address it paid, the transfers that did, their
/// sum, the part of it traced and the mixing point a continuation carries.
struct Part {
    tx: AccountTx,
    to: Address,
    transfers: Vec<ct_core::Transfer>,
    paid: u128,
    traced: u128,
    mixed_in: Option<String>,
}

/// Each start: its transaction, read once, what it paid the address in the asset, and the
/// part of that to trace with its mixing point (a continuation's; else all of it, unmixed).
/// Returns the transactions read, in the order they were, and the starts.
async fn read_starts(
    provider: &dyn AccountProvider,
    seed: &AccountSeed,
    config: &AccountTraceConfig,
) -> Result<(Vec<AccountTx>, Vec<Part>), ProviderError> {
    let mut read: Vec<AccountTx> = Vec::new();
    let mut parts: Vec<Part> = Vec::new();
    let continued = seed.continued(config);
    for ((hash, to), (share, mixed_in)) in seed.starts().into_iter().zip(continued) {
        let tx = match read.iter().find(|t| t.hash == hash) {
            Some(tx) => tx.clone(),
            None => {
                let tx = provider.tx(hash).await?;
                confirmed(&tx, hash, config.as_of_height)?;
                read.push(tx.clone());
                tx
            }
        };
        parts.push(Part::of(
            tx,
            hash,
            to,
            &seed.token,
            provider.chain(),
            share,
            mixed_in,
        )?);
    }
    Ok((read, parts))
}

impl Part {
    /// What `tx` (asked for as `hash`) paid `to` in `token`: all of it, or the `share` a continuation follows.
    fn of(
        tx: AccountTx,
        hash: &str,
        to: &Address,
        token: &Option<Address>,
        chain: ct_core::Chain,
        share: Option<u128>,
        mixed_in: Option<String>,
    ) -> Result<Self, ProviderError> {
        let transfers: Vec<_> = tx
            .transfers
            .iter()
            .filter(|t| t.to == *to && t.asset.contract == *token && t.from != t.to)
            .cloned()
            .collect();
        if transfers.is_empty() {
            return Err(ProviderError::InvalidInput(format!(
                "transaction {hash} paid {to} nothing in {}",
                token
                    .as_ref()
                    .map(|t| format!("token {t}"))
                    .unwrap_or_else(|| chain.native_symbol().into())
            )));
        }
        let paid: u128 = transfers
            .iter()
            .try_fold(0u128, |acc, t| acc.checked_add(t.amount.raw))
            .ok_or_else(|| {
                ProviderError::InvalidInput(format!(
                    "the transfers of {hash} are too large to add up (typical of spam tokens)"
                ))
            })?;
        let traced = match share {
            Some(s) if s > paid => {
                return Err(ProviderError::InvalidInput(format!(
                    "the share to follow ({s}) is more than the transfer ({paid})"
                )));
            }
            // Never read as "all of it": a continuation of nothing has nothing to follow.
            Some(0) => {
                return Err(ProviderError::InvalidInput(
                    "the share to follow is 0: there is nothing to trace".into(),
                ));
            }
            Some(s) => s,
            None => paid,
        };
        Ok(Part {
            tx,
            to: to.clone(),
            transfers,
            paid,
            traced,
            mixed_in,
        })
    }
}

impl AccountTracer<'_> {
    /// Put one start's traced share on its transfers: forward the recipient holds it, backward
    /// the sender's outflows are what is traced back.
    fn start(&mut self, part: &Part, token: &Option<Address>, asset: &Asset) {
        let time = part.tx.block.as_ref().map(|b| b.time);
        let to = &part.to;
        let weights: Vec<u128> = part.transfers.iter().map(|t| t.amount.raw).collect();
        let shares = apportion(part.traced, &weights);
        for (tr, share) in part.transfers.iter().zip(shares) {
            if share == 0 {
                continue;
            }
            if self.config.direction == Direction::Forward {
                self.seed_into.1.push((
                    to.clone(),
                    (
                        tr.tx_hash.clone(),
                        tr.from.clone(),
                        tr.position().index,
                        true,
                        tr.amount.raw,
                        share,
                    ),
                ));
            }
            let colour = Colour {
                pos: tr.position(),
                tx_hash: tr.tx_hash.clone(),
                // The address next to it on the path: forward the sender, backward the
                // recipient (whose funding the sender's outflow is).
                from: Some(match self.config.direction {
                    Direction::Forward => tr.from.clone(),
                    Direction::Backward => tr.to.clone(),
                }),
                time,
                amount: share,
                equiv: share,
                // A continuation of funds already mixed starts as an allocation.
                certain: if part.mixed_in.is_some() { 0 } else { share },
                hop: 0,
                path: vec![tr.tx_hash.clone()],
                mixed_at: part.mixed_in.clone(),
                transfer: tr.amount.raw,
                lookup: true,
                start: true,
            };
            match self.config.direction {
                // Forward: the recipient holds the traced funds.
                Direction::Forward => self.add_colour((to.clone(), token.clone()), asset, colour),
                // Backward: the sender's outflow is what is traced back.
                Direction::Backward => {
                    self.add_target((tr.from.clone(), token.clone()), asset, colour)
                }
            }
        }
    }
}

/// The seed in words: each start's transaction and the address it paid.
fn seed_text(several: bool, seed: &AccountSeed, parts: &[Part], symbol: &str) -> String {
    let one = |hash: &str, to: &Address| format!("{hash} → {to}");
    if several {
        format!(
            "{} starts: {} ({})",
            parts.len(),
            parts
                .iter()
                .map(|p| one(&p.tx.hash, &p.to))
                .collect::<Vec<_>>()
                .join("; "),
            symbol
        )
    } else {
        format!("{} ({})", one(&seed.tx_hash, &seed.to), symbol)
    }
}

/// Of a trace from several starts, each as its report states it.
fn start_transfers(several: bool, parts: &[Part]) -> Vec<AccountStartTransfer> {
    if several {
        parts
            .iter()
            .map(|p| AccountStartTransfer {
                tx: p.tx.hash.clone(),
                from: p.transfers[0].from.clone(),
                to: p.to.clone(),
                time: p.tx.block.as_ref().map(|b| b.time),
                amount: p.paid,
                traced: p.traced,
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// A trace from several starts (ADR-0095) is refused where the rules do not cover it: more
/// than the most a trace takes, or a transaction and address named twice.
fn several_allowed(seed: &AccountSeed) -> Result<(), ProviderError> {
    let refuse = |why: String| Err(ProviderError::InvalidInput(why));
    let starts = seed.starts();
    if starts.len() > crate::btc::MAX_STARTS {
        return refuse(format!(
            "a trace takes at most {} starts: {} were given",
            crate::btc::MAX_STARTS,
            starts.len()
        ));
    }
    let mut seen = HashSet::new();
    for (hash, to) in starts {
        if !seen.insert((hash, to)) {
            return refuse(format!(
                "what transaction {hash} paid {to} is named by two starts: it can start a trace once"
            ));
        }
    }
    Ok(())
}

/// §4.5 rule 1: a seed transaction is in a block (in none, it has moved nothing yet and can
/// still be replaced or dropped; its transfers have no position or time), succeeded, and, as
/// of a block, was in the chain by then.
fn confirmed(tx: &AccountTx, hash: &str, as_of_height: Option<u64>) -> Result<(), ProviderError> {
    let Some(block) = &tx.block else {
        return Err(ProviderError::InvalidInput(match as_of_height {
            Some(h) => format!(
                "transaction {hash} is not confirmed: it is not in the chain as of block {h}"
            ),
            None => format!(
                "transaction {hash} is not confirmed: it is in no block yet, so it has moved nothing and can still be replaced or dropped"
            ),
        }));
    };
    if !tx.success {
        return Err(ProviderError::InvalidInput(format!(
            "transaction {hash} failed: it moved no value"
        )));
    }
    if let Some(h) = as_of_height
        && block.height > h
    {
        return Err(ProviderError::InvalidInput(format!(
            "transaction {hash} is in block {}, after block {h}: it did not exist yet",
            block.height
        )));
    }
    Ok(())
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
        working: None,
        min_amount: 1,
        starts: HashSet::new(),
        several: false,
        at_start: HashMap::new(),
        seed_into: (token.cloned(), Vec::new()),
        config,
        keys: Keys::default(),
        summaries: HashMap::new(),
        same_key: HashMap::new(),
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
        c.amount = c.amount.min(c.transfer);
        c.certain = c.certain.min(c.amount);
        let several = self.several;
        let st = self.state(&key, asset);
        let found = st
            .colours
            .iter()
            .position(|x| x.same_transfer(&c))
            .or_else(|| st.colours.iter().position(|x| x.renumbered(&c)));
        if let Some(i) = found
            && several
            && st.colours[i].start
            && !c.start
        {
            let x = &st.colours[i];
            let spot = (x.pos, x.tx_hash.clone(), x.from.clone());
            let (room, transfer) = (x.transfer.saturating_sub(x.amount), x.transfer);
            let (joins, over) = at_a_start(c, room);
            if let Some(over) = over {
                self.reached_start(key.clone(), spot, transfer, over);
            }
            let Some(joins) = joins else { return };
            c = joins;
        }
        let st = self.state(&key, asset);
        st.pending = st.pending.saturating_add(c.equiv.max(1));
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
        c.amount = c.amount.min(c.transfer);
        c.certain = c.certain.min(c.amount);
        let several = self.several;
        let st = self.state(&key, asset);
        let spot = st
            .targets
            .iter()
            .find(|(_, x)| x.same_transfer(&c))
            .or_else(|| st.targets.iter().find(|(_, x)| x.renumbered(&c)))
            .map(|(k, _)| k.clone());
        if let Some(k) = &spot
            && several
            && !c.start
            && let Some(x) = st.targets.get(k)
            && x.start
        {
            let (room, transfer) = (x.transfer.saturating_sub(x.amount), x.transfer);
            let (joins, over) = at_a_start(c, room);
            if let Some(over) = over {
                self.reached_start(key.clone(), k.clone(), transfer, over);
            }
            let Some(joins) = joins else { return };
            c = joins;
        }
        let st = self.state(&key, asset);
        st.pending = st.pending.saturating_add(c.equiv.max(1));
        match spot {
            Some(k) => st.targets.get_mut(&k).expect("found").join(c),
            None => {
                st.targets
                    .insert((c.pos, c.tx_hash.clone(), c.from.clone()), c);
            }
        }
    }

    /// A trace from several starts (ADR-0095): a traced part reached a transfer that is itself
    /// a start. The start is traced in full from where it begins, so the part ends here, in
    /// one lead per seed transfer, and is never followed twice.
    fn reached_start(&mut self, key: Key, spot: Spot, transfer: u128, c: Colour) {
        if let Some(&i) = self.at_start.get(&(key.clone(), spot.clone())) {
            let lead = &mut self.leads[i];
            lead.amount = lead.amount.saturating_add(c.amount).min(transfer);
            lead.seed_equivalent = lead.seed_equivalent.saturating_add(c.equiv);
            lead.certain = lead.certain.saturating_add(c.certain).min(lead.amount);
            lead.first_time = match (lead.first_time, c.time) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            if c.hop < lead.hops {
                lead.hops = c.hop;
                lead.path = c.path;
                lead.tx_hash = Some(c.tx_hash);
                lead.via = c.from;
            }
            self.note_mixing(i, c.mixed_at);
            return;
        }
        let asset = self
            .keys
            .get(&key)
            .map(|st| st.asset.clone())
            .expect("the start's key is held");
        let claim = amount_claim(&c.mixed_at, self.config.rule);
        self.leads.push(AccountLead {
            kind: LeadKind::Unexplored {
                stop: StopReason::AtStart,
            },
            title: crate::btc::AT_START_TITLE.to_string(),
            category: None,
            address: Some(key.0.clone()),
            via: c.from,
            tx_hash: Some(c.tx_hash),
            asset,
            amount: c.amount,
            seed_equivalent: c.equiv,
            certain: c.certain,
            first_time: c.time,
            hops: c.hop,
            confidence: claim.confidence(),
            claim,
            path: c.path,
            mixed_in: c.mixed_at,
            bridge_exits: Vec::new(),
        });
        self.at_start.insert((key, spot), self.leads.len() - 1);
    }

    async fn run(&mut self) {
        let replay_budget = self
            .config
            .max_addresses
            .saturating_mul(REPLAYS_PER_ADDRESS);
        loop {
            // Largest pending traced value first, so a limited budget goes to the biggest flows.
            let next = self.keys.next_pending();
            self.working = None;
            let Some(key) = next else { break };
            self.tell(None);
            self.expect_keys();
            self.keys[&key].pending = 0;
            self.working = Some(key.0.clone());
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
            percent: None,
            waiting: None,
            to_read: None,
            wallets: Some(self.keys.wallets(self.working.as_ref())),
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

/// A traced part that reaches a seed transfer of a trace from several starts (ADR-0095), whose
/// transfer has `room` left that the start does not trace (none unless the start is a
/// continuation with a share): the part that joins the seed transfer, as any transfer reached
/// again, and the part beyond it, which the start already counts. Amount, seed equivalent and
/// `certain` are split alike, rounded down for the part that joins.
fn at_a_start(c: Colour, room: u128) -> (Option<Colour>, Option<Colour>) {
    let joins = c.amount.min(room);
    if joins == 0 {
        return (None, Some(c));
    }
    if joins == c.amount {
        return (Some(c), None);
    }
    let mut join = c.clone();
    join.amount = joins;
    join.equiv = mul_div(c.equiv, joins, c.amount);
    join.certain = mul_div(c.certain, joins, c.amount);
    let mut over = c;
    over.amount -= join.amount;
    over.equiv -= join.equiv;
    over.certain -= join.certain;
    (Some(join), Some(over))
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

/// The name a contract's verified source code gives it, as evidence.
fn contract_name_evidence(s: &AccountSummary) -> Option<String> {
    let n = s.contract_name.as_ref()?;
    Some(match &s.contract_name_source {
        Some(src) => format!("name in its verified source code: {n} ({src})"),
        None => format!("verified contract name: {n}"),
    })
}

/// A contract nothing says more of. `more`: what else is known of it, after its own facts.
fn contract_endpoint(s: &AccountSummary, more: Vec<String>) -> Terminate {
    let mut evidence = vec![
        "the address holds contract code: funds sent to it are pooled by the contract".to_string(),
    ];
    evidence.extend(contract_name_evidence(s));
    evidence.extend(more);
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
        // mul_div would panic on the zero divisor.
        assert_eq!(given_share(5, 0, 0), 0);
        assert_eq!(given_share(10, 3, 6), 5);
    }
}
