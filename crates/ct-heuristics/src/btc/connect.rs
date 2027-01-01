//! Links between a handful of Bitcoin addresses: is one hand behind them?
//! (`docs/TRACING.md` §3.5, ADR-0115).
//!
//! Every link rests on named transactions, which are facts; that two addresses have one owner
//! is an inference and has a level. Which signs count, and how much, was measured on 52 whole
//! days of the chain against labels the rules do not make (ADR-0115): addresses spent
//! together, or emptied into one quiet address within the hour, almost always had one owner;
//! a payment from one to the other, or money from the same payer, said little.
//!
//! What looks like a link and is not: a `CoinJoin`, a purchase of a collectible (buyer and
//! seller sign one transaction), the deposit two traders make together, and a busy wallet
//! everybody uses. Two people can still build one transaction in a shape no rule knows, so one
//! shared transaction alone is Medium.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Confidence, ScriptType, UtxoTx};
use serde::{Deserialize, Serialize};

use super::coinjoin::detect_coinjoin;
use crate::one_key;

pub mod web;

/// Two addresses emptied into one address count together within this many seconds.
pub const CONNECT_WINDOW_SECS: u64 = 3600;
/// An address in between says something only when it is quiet: at most this many transactions
/// in its whole history (a busy one is a service many people pay).
pub const CONNECT_QUIET_MAX_TXS: u64 = 200;
/// Wallets emptied into an address together count only where such waves are at least this share
/// (%) of all the payments others ever made to it. An address strangers pay now and then sees two
/// of them within an hour by chance: that was so at 17 of 691 quiet scam and ransom addresses,
/// and at 16 of those it was less than a third of the payments.
pub const CONNECT_WAVE_MIN_SHARE_PCT: usize = 50;
/// From this many wallets emptied in one go, the one hand is possibly a service's (or a thief's)
/// that empties many people's wallets. Chosen, not measured: few people keep so many.
pub const CONNECT_MANY_EMPTIED: usize = 20;
/// A coin of at most this many sats that passes at exactly its own value to another address is
/// read as a collectible (an inscription) changing hands.
pub const CONNECT_CARRIED_MAX_SATS: u64 = 10_000;
/// From this block on (14 December 2022, the first inscription): before it a small coin passing
/// at its own value was a small payment, a quarter of all shared spends in 2014.
pub const CONNECT_CARRIED_FROM_HEIGHT: u64 = 767_430;

/// A larger coin passed on at its own value reads as sold where the transaction has at least
/// this many outputs: the coin, its price and change or a marketplace's fee.
pub const CONNECT_SALE_MIN_OUTPUTS: usize = 3;
/// `SHORD` in hex: how the data of an order-book trade in tokens begins (seen from October 2026).
const ORDER_TRADE_DATA: &str = "53484f5244";
/// A `CoinJoin` of two is looked for among at most this many input addresses (every way to share
/// them out is tried).
pub const CONNECT_ROUND_MAX_ADDRESSES: usize = 12;

/// What links two addresses, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// One key signed transactions of both accounts (Tron), or makes both addresses (Bitcoin).
    OneKey,
    /// Coins of both were spent in one transaction: whoever signed held both keys.
    SpentTogether,
    /// One took the change of a payment the other made (`change_card`).
    Change,
    /// Each sent all it spent, with nothing kept back, to the same quiet address within the
    /// hour.
    EmptiedTogether,
    /// One was used only to take the other's coin and hand it back in the same block.
    PassThrough,
    /// One gave the other its first ether (Ethereum).
    FirstEther,
    /// Money went from one to the other (or both ways).
    Paid,
    /// Both paid the same quiet address.
    SharedReceiver,
}

impl LinkKind {
    /// The level of "one owner" the sign alone supports, seen once ([`Link::confidence`]).
    pub fn confidence(self) -> Confidence {
        match self {
            LinkKind::OneKey => Confidence::High,
            LinkKind::SpentTogether | LinkKind::Change | LinkKind::PassThrough => {
                Confidence::Medium
            }
            LinkKind::EmptiedTogether
            | LinkKind::FirstEther
            | LinkKind::Paid
            | LinkKind::SharedReceiver => Confidence::Low,
        }
    }

    /// The rule behind it (`ct_trace::rules`).
    pub fn heuristic(self) -> &'static str {
        match self {
            LinkKind::OneKey => "connect.one_key",
            LinkKind::FirstEther => "connect.first_ether",
            LinkKind::SpentTogether => "connect.spent_together",
            LinkKind::Change => "connect.change",
            LinkKind::EmptiedTogether => "connect.emptied_together",
            LinkKind::PassThrough => "connect.pass_through",
            LinkKind::Paid => "connect.paid",
            LinkKind::SharedReceiver => "connect.shared_receiver",
        }
    }
}

/// One sign that links `a` and `b` (`a` < `b`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub a: Address,
    pub b: Address,
    pub kind: LinkKind,
    /// The address both used, where the link goes through one; for [`LinkKind::Change`] the one
    /// of the two that took the change.
    pub via: Option<Address>,
    /// The transactions it rests on, oldest first.
    pub txids: Vec<String>,
    /// Block time of the first of them.
    pub time: u64,
    /// For [`LinkKind::Paid`]: money went both ways.
    pub both_ways: bool,
    /// For [`LinkKind::Paid`] where money went one way only: the one of the two that paid.
    pub payer: Option<Address>,
    /// Something else says the same of the two. For [`LinkKind::SpentTogether`]: another
    /// transaction, by this sign, emptied together or handed back. For
    /// [`LinkKind::EmptiedTogether`]: any other sign but a shared receiver, or the same into a
    /// second address.
    pub again: bool,
}

impl Link {
    /// The level of "one owner" it supports: one step more where something else agrees.
    pub fn confidence(&self) -> Confidence {
        match (self.kind, self.again) {
            (LinkKind::SpentTogether, true) => Confidence::High,
            (LinkKind::EmptiedTogether, true) => Confidence::Medium,
            (kind, _) => kind.confidence(),
        }
    }
}

/// Why a transaction several addresses signed is no sign of one owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    CoinJoin,
    /// Buyer and seller in one transaction.
    Trade,
    /// The deposit two traders lock up together, as on Bisq.
    Deposit,
}

/// Whether several parties built `tx` together, so that its inputs say nothing about one owner.
///
/// A trade is told by any of four signs: an input is signed without covering the others, as a
/// marketplace's listing is, for a stranger to complete; an input address gets back more than it put in (the
/// seller's price); or a small coin passes at exactly its own value from one input address to
/// another address (the collectible) while another address's coins pay. The last also covers
/// an owner sending a collectible with the fee from another of their addresses: that link is
/// lost, which is the safe side. A larger coin passed on so counts where there are at least
/// [`CONNECT_SALE_MIN_OUTPUTS`] outputs, room for a price and change. The fourth is a data output
/// that begins with `SHORD`: the buyer spends the seller's one-time order coin beside their own,
/// signed like any other, and pays the price to a third address. A seller who takes an order back
/// writes it too, and that link is lost as well.
pub fn joint(tx: &UtxoTx) -> Option<JointKind> {
    joint_but_for_price(tx).or_else(|| paid_more(tx).then_some(JointKind::Trade))
}

/// [`joint`] without its weakest sign, an input address that gets back more than it put in. A
/// wallet that gathers coins of several addresses and keeps the change at one of them looks the
/// same, so where a payment back is itself what is asked about (TRACING.md §3.3b) that sign
/// cannot tell a sale from the wallet's own change.
pub fn joint_but_for_price(tx: &UtxoTx) -> Option<JointKind> {
    if detect_coinjoin(tx).is_some() {
        return Some(JointKind::CoinJoin);
    }
    let mut put: BTreeMap<&Address, u64> = BTreeMap::new();
    for i in &tx.inputs {
        if let Some(a) = &i.address {
            let sum = put.entry(a).or_default();
            *sum = sum.saturating_add(i.value);
        }
    }
    if put.len() < 2 {
        return None;
    }
    if tx.inputs.iter().any(|i| i.signed_alone == Some(true)) {
        return Some(JointKind::Trade);
    }
    if tx.outputs.iter().any(|o| order_trade(&o.script_pubkey)) {
        return Some(JointKind::Trade);
    }
    if two_traders_deposit(tx, &put) {
        return Some(JointKind::Deposit);
    }
    if small_coinjoin(tx, &put) || round_of_two(tx, &put) {
        return Some(JointKind::CoinJoin);
    }
    let sale = tx.outputs.iter().filter(|o| o.value > 0).count() >= CONNECT_SALE_MIN_OUTPUTS;
    let carried =
        tx.block
            .as_ref()
            .is_none_or(|b| b.height >= CONNECT_CARRIED_FROM_HEIGHT)
            && tx.inputs.iter().any(|i| {
                (sale || i.value <= CONNECT_CARRIED_MAX_SATS)
                    && i.address.is_some()
                    && tx.outputs.iter().any(|o| {
                        o.value == i.value && o.address.is_some() && o.address != i.address
                    })
            });
    carried.then_some(JointKind::Trade)
}

/// Whether an output's script is data that begins with [`ORDER_TRADE_DATA`], whatever the
/// opcode that pushes it.
fn order_trade(script_hex: &str) -> bool {
    let skip = match script_hex.get(..4) {
        Some("6a4c") => 6,
        Some("6a4d") => 8,
        Some(s) if s.starts_with("6a") => 4,
        _ => return false,
    };
    script_hex
        .get(skip..)
        .is_some_and(|data| data.starts_with(ORDER_TRADE_DATA))
}

/// Whether an input address, one of several, gets back more than it put in.
fn paid_more(tx: &UtxoTx) -> bool {
    let mut put: BTreeMap<&Address, u64> = BTreeMap::new();
    for i in &tx.inputs {
        if let Some(a) = &i.address {
            let sum = put.entry(a).or_default();
            *sum = sum.saturating_add(i.value);
        }
    }
    let mut got: BTreeMap<&Address, u64> = BTreeMap::new();
    for o in &tx.outputs {
        if let Some(a) = &o.address {
            let sum = got.entry(a).or_default();
            *sum = sum.saturating_add(o.value);
        }
    }
    put.len() > 1 && put.iter().any(|(a, v)| got.get(a).is_some_and(|g| g > v))
}

/// A `CoinJoin` of a few, too small for [`detect_coinjoin`]: as many equal outputs as input
/// addresses, all to separate addresses, and beside them only what each address put in less
/// that amount, at another address or its own. Up to the whole fee may come off one of them.
fn small_coinjoin(tx: &UtxoTx, put: &BTreeMap<&Address, u64>) -> bool {
    if tx.inputs.iter().any(|i| i.address.is_none()) {
        return false;
    }
    let outs: Vec<_> = tx.outputs.iter().filter(|o| o.value > 0).collect();
    let equal = outs.iter().map(|o| o.value).find(|v| {
        let to: BTreeSet<_> = outs
            .iter()
            .filter(|o| o.value == *v)
            .map(|o| (&o.address, o.address.is_none().then_some(o.index)))
            .collect();
        to.len() == put.len() && outs.iter().filter(|o| o.value == *v).count() == put.len()
    });
    let Some(equal) = equal else {
        return false;
    };
    let mut change: Vec<u64> = outs
        .iter()
        .map(|o| o.value)
        .filter(|v| *v != equal)
        .collect();
    change.sort_unstable();
    let mut left: Vec<u64> = Vec::new();
    for v in put.values() {
        match v.checked_sub(equal) {
            Some(rest) => left.push(rest),
            None => return false,
        }
    }
    left.sort_unstable();
    // The smallest may have kept nothing back: the fee took it.
    let none = left.len().saturating_sub(change.len());
    change.len() <= left.len()
        && !change.is_empty()
        && left[..none].iter().all(|r| *r <= tx.fee)
        && left[none..]
            .iter()
            .zip(&change)
            .all(|(r, c)| c <= r && r - c <= tx.fee)
}

/// The deposit that opens a trade on Bisq: coins of two addresses, one of each trader, locked
/// into one script, first among the outputs. Bisq's software writes it in version 1 with no lock
/// time and final sequence numbers, which few wallets do. Until 2022 a hash of the contract
/// stood behind it (32 bytes in an `OP_RETURN`), without which the older script form (P2SH) is no
/// sign: exchanges' addresses have it too. One trader's change may follow. Whoever moves their
/// own coins of two addresses into such a script the same way is left out with them, which is
/// the safe side.
fn two_traders_deposit(tx: &UtxoTx, put: &BTreeMap<&Address, u64>) -> bool {
    let signed_so = tx.version == 1
        && tx.locktime == 0
        && tx
            .inputs
            .iter()
            .all(|i| i.sequence == u32::MAX && i.address.is_some());
    let contract = tx
        .outputs
        .iter()
        .any(|o| o.script_pubkey.len() == 68 && o.script_pubkey.starts_with("6a20"));
    let mut paid = tx.outputs.iter().filter(|o| o.script_type.is_spendable());
    let locked = paid.next().is_some_and(|o| match o.script_type {
        ScriptType::P2wsh => true,
        ScriptType::P2sh => contract,
        _ => false,
    });
    put.len() == 2 && signed_so && locked && paid.count() <= 1
}

/// A `CoinJoin` of two people who each bring coins of several addresses: two equal outputs to
/// separate addresses, two others, and a way to share out the input addresses so that each
/// side's coins make one of each, up to the fee.
fn round_of_two(tx: &UtxoTx, put: &BTreeMap<&Address, u64>) -> bool {
    if put.len() > CONNECT_ROUND_MAX_ADDRESSES || tx.inputs.iter().any(|i| i.address.is_none()) {
        return false;
    }
    let mut outs: Vec<_> = tx.outputs.iter().filter(|o| o.value > 0).collect();
    outs.sort_by_key(|o| o.value);
    let (equal, one, two) = match outs[..] {
        [a, b, c, d] if a.value == b.value && a.address != b.address => (a.value, c.value, d.value),
        [a, b, c, d] if b.value == c.value && b.address != c.address => (b.value, a.value, d.value),
        [a, b, c, d] if c.value == d.value && c.address != d.address => (c.value, a.value, b.value),
        _ => return false,
    };
    // Wider than an amount, so that no answer, however damaged, overflows a sum.
    let put: Vec<u128> = put.values().map(|v| u128::from(*v)).collect();
    let total: u128 = put.iter().sum();
    let makes = |sum: u128, change: u64| {
        sum.checked_sub(u128::from(equal) + u128::from(change))
            .is_some_and(|left| left <= u128::from(tx.fee))
    };
    (1..(1_u32 << put.len()) - 1).any(|side| {
        let sum: u128 = (0..put.len())
            .filter(|n| side >> n & 1 == 1)
            .map(|n| put[n])
            .sum();
        makes(sum, one) && makes(total - sum, two)
    })
}

/// How another address met `address` in a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Met {
    /// Spent together with it.
    With,
    /// Was paid by it.
    PaidBy,
    /// Paid it.
    Payer,
}

/// The other addresses `address` dealt with in `tx`. None for a transaction several parties
/// built ([`joint`]) and for a coinbase.
pub fn counterparties(address: &Address, tx: &UtxoTx) -> BTreeSet<(Address, Met)> {
    let mut out = BTreeSet::new();
    if tx.is_coinbase() || joint(tx).is_some() {
        return out;
    }
    let ins = tx.input_addresses();
    if ins.contains(&address) {
        for a in &ins {
            out.insert(((*a).clone(), Met::With));
        }
        for a in tx.outputs.iter().filter_map(|o| o.address.as_ref()) {
            if !ins.contains(&a) {
                out.insert((a.clone(), Met::PaidBy));
            }
        }
    } else if tx
        .outputs
        .iter()
        .any(|o| o.address.as_ref() == Some(address))
    {
        for a in ins {
            out.insert((a.clone(), Met::Payer));
        }
    }
    out.retain(|(a, _)| a != address);
    out
}

/// One address sending all it spent in a transaction to one other address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emptied {
    pub from: Address,
    pub to: Address,
    pub txid: String,
    pub time: u64,
    /// Sats that arrived.
    pub value: u64,
}

/// `tx` as one address's coins sent on whole: a single input address and a single output,
/// another address.
pub fn emptied(tx: &UtxoTx) -> Option<Emptied> {
    let time = tx.block.as_ref()?.time;
    let [out] = tx.outputs.as_slice() else {
        return None;
    };
    let to = out.address.as_ref()?;
    let from = tx.inputs.first()?.address.as_ref()?;
    (from != to && tx.inputs.iter().all(|i| i.address.as_ref() == Some(from))).then(|| Emptied {
        from: from.clone(),
        to: to.clone(),
        txid: tx.txid.clone(),
        time,
        value: out.value,
    })
}

/// Addresses emptied into `to` in one go: from the first of them, within
/// [`CONNECT_WINDOW_SECS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wave {
    pub to: Address,
    /// One entry an address, in time order.
    pub from: Vec<Emptied>,
}

/// The waves into `to` among `txs`, in time order, each of two or more addresses whose amounts
/// differ (one amount for all reads as a price paid, not as wallets emptied). None where they
/// are a small part of what others paid into `to` ([`CONNECT_WAVE_MIN_SHARE_PCT`]); `txs` holds
/// its whole history.
pub fn waves<'a>(to: &Address, txs: impl IntoIterator<Item = &'a UtxoTx>) -> Vec<Wave> {
    let paid: Vec<&UtxoTx> = txs
        .into_iter()
        .filter(|t| {
            t.outputs.iter().any(|o| o.address.as_ref() == Some(to))
                && t.inputs.iter().all(|i| i.address.as_ref() != Some(to))
        })
        .collect();
    let mut all: Vec<Emptied> = paid
        .iter()
        .filter_map(|t| emptied(t))
        .filter(|e| e.to == *to)
        .collect();
    all.sort_by(|a, b| (a.time, &a.txid).cmp(&(b.time, &b.txid)));
    all.dedup_by(|a, b| a.txid == b.txid);
    let mut out: Vec<Vec<Emptied>> = Vec::new();
    for e in all {
        match out.last_mut() {
            Some(w) if e.time - w[0].time <= CONNECT_WINDOW_SECS => w.push(e),
            _ => out.push(vec![e]),
        }
    }
    let out: Vec<Wave> = out
        .into_iter()
        .filter_map(|mut w| {
            let mut seen = BTreeSet::new();
            w.retain(|e| seen.insert(e.from.clone()));
            let differ = w.iter().any(|e| e.value != w[0].value);
            (w.len() > 1 && differ).then(|| Wave {
                to: to.clone(),
                from: w,
            })
        })
        .collect();
    let together: usize = out.iter().map(|w| w.from.len()).sum();
    if together * 100 >= paid.len() * CONNECT_WAVE_MIN_SHARE_PCT {
        out
    } else {
        Vec::new()
    }
}

/// What is known of the addresses compared.
#[derive(Debug, Default)]
pub struct Known<'a> {
    /// The addresses to link: those asked about and the quiet ones read between them.
    pub addresses: BTreeSet<Address>,
    /// Of the addresses anything went through, those known to be quiet and no service.
    pub quiet: BTreeSet<Address>,
    /// Addresses whose whole history is in `txs`.
    pub whole: BTreeSet<Address>,
    /// The addresses that took a payment's change, by its id, as the search told them.
    pub change: BTreeMap<String, Address>,
    /// Confirmed transactions by id.
    pub txs: BTreeMap<&'a str, &'a UtxoTx>,
}

type Key = (Address, Address, LinkKind, Option<Address>);

struct Found<'a> {
    txs: BTreeSet<(u64, &'a str)>,
    both_ways: bool,
}

fn add<'a>(
    out: &mut BTreeMap<Key, Found<'a>>,
    (x, y): (&Address, &Address),
    kind: LinkKind,
    via: Option<&Address>,
    txs: impl IntoIterator<Item = (u64, &'a str)>,
) {
    let (a, b) = if x < y { (x, y) } else { (y, x) };
    out.entry((a.clone(), b.clone(), kind, via.cloned()))
        .or_insert_with(|| Found {
            txs: BTreeSet::new(),
            both_ways: false,
        })
        .txs
        .extend(txs);
}

/// `address` was used only to take `other`'s coins and hand them back, each time in the block
/// they came in. `None` when its whole history is not known.
fn passes_through<'a>(
    address: &Address,
    known: &Known<'a>,
) -> Option<(Address, Vec<(u64, &'a str)>)> {
    if !known.whole.contains(address) {
        return None;
    }
    let mut other: Option<&Address> = None;
    let mut used = Vec::new();
    let (mut came, mut went): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
    for (&id, &tx) in &known.txs {
        let ins = tx.input_addresses();
        let spends = ins.contains(&address);
        let paid = tx
            .outputs
            .iter()
            .any(|o| o.address.as_ref() == Some(address));
        if !spends && !paid {
            continue;
        }
        let block = tx.block.as_ref()?;
        let party = if spends {
            if paid || ins.len() != 1 || tx.outputs.len() != 1 {
                return None;
            }
            went.push(block.height);
            tx.outputs[0].address.as_ref()?
        } else {
            if ins.len() != 1 || tx.inputs.iter().any(|i| i.address.is_none()) {
                return None;
            }
            came.push(block.height);
            ins[0]
        };
        if other.is_some_and(|o| o != party) {
            return None;
        }
        other = Some(party);
        used.push((block.time, id));
    }
    came.sort_unstable();
    went.sort_unstable();
    (!came.is_empty() && came == went)
        .then(|| (other.expect("a party for every row").clone(), used))
}

/// Two of `known.addresses` that one key makes, as two forms of one address (`crate::one_key`),
/// with the payment out of either that shows the key. That is arithmetic, so no transaction needs to
/// hold them both; a key everybody knows shows nothing.
fn one_key<'a>(known: &Known<'a>, out: &mut BTreeMap<Key, Found<'a>>) {
    let mut looked = BTreeSet::new();
    for (&id, &tx) in &known.txs {
        let time = tx.block.as_ref().map_or(0, |b| b.time);
        for i in &tx.inputs {
            let Some(a) = i.address.as_ref().filter(|a| known.addresses.contains(*a)) else {
                continue;
            };
            let Some(shown) = i.shown_keys().filter(|s| s.needs == 1) else {
                continue;
            };
            let ([key], true) = (shown.keys.as_slice(), looked.insert(a)) else {
                continue;
            };
            let Some(key) = one_key::Key::parse(key) else {
                continue;
            };
            let forms = key.bitcoin();
            let others: Vec<&Address> = forms
                .iter()
                .filter(|b| *b != a && known.addresses.contains(*b))
                .collect();
            if others.is_empty() || !forms.contains(a) || key.is_no_secret() {
                continue;
            }
            for b in others {
                add(out, (a, b), LinkKind::OneKey, None, [(time, id)]);
            }
        }
    }
}

/// Every link between two of `known.addresses`, strongest kinds first.
pub fn links(known: &Known<'_>) -> Vec<Link> {
    let mut out: BTreeMap<Key, Found<'_>> = BTreeMap::new();
    let ours = |a: &Address| known.addresses.contains(a);
    let mut receivers: BTreeMap<&Address, BTreeMap<&Address, (u64, &str)>> = BTreeMap::new();
    let mut directions: BTreeSet<(Address, Address)> = BTreeSet::new();
    for (&id, &tx) in &known.txs {
        let Some(time) = tx.block.as_ref().map(|b| b.time) else {
            continue;
        };
        if tx.is_coinbase() || joint(tx).is_some() {
            continue;
        }
        let ins = tx.input_addresses();
        let signed: Vec<&Address> = ins.iter().copied().filter(|a| ours(a)).collect();
        for (n, a) in signed.iter().enumerate() {
            for b in &signed[n + 1..] {
                add(
                    &mut out,
                    (a, b),
                    LinkKind::SpentTogether,
                    None,
                    [(time, id)],
                );
            }
            for to in tx.outputs.iter().filter_map(|o| o.address.as_ref()) {
                if ins.contains(&to) {
                    continue;
                }
                if ours(to) && known.change.get(id) == Some(to) {
                    let via = Some(to);
                    add(&mut out, (a, to), LinkKind::Change, via, [(time, id)]);
                } else if ours(to) {
                    directions.insert(((*a).clone(), to.clone()));
                    add(&mut out, (a, to), LinkKind::Paid, None, [(time, id)]);
                }
                if known.quiet.contains(to) {
                    receivers
                        .entry(to)
                        .or_default()
                        .entry(a)
                        .or_insert((time, id));
                }
            }
        }
    }
    for (x, y) in &directions {
        if x < y && directions.contains(&(y.clone(), x.clone())) {
            let key = (x.clone(), y.clone(), LinkKind::Paid, None);
            out.get_mut(&key).expect("a payment each way").both_ways = true;
        }
    }
    for (&to, payers) in &receivers {
        let mut together: BTreeSet<(Address, Address)> = BTreeSet::new();
        for wave in waves(to, known.txs.values().copied()) {
            let ours: Vec<&Emptied> = wave.from.iter().filter(|e| ours(&e.from)).collect();
            for (n, x) in ours.iter().enumerate() {
                for y in &ours[n + 1..] {
                    let ids = [x, y].map(|e| {
                        let (&id, _) = known.txs.get_key_value(e.txid.as_str()).expect("read");
                        (e.time, id)
                    });
                    let pair = if x.from < y.from { (x, y) } else { (y, x) };
                    together.insert((pair.0.from.clone(), pair.1.from.clone()));
                    let kind = LinkKind::EmptiedTogether;
                    add(&mut out, (&x.from, &y.from), kind, Some(to), ids);
                }
            }
        }
        let list: Vec<(&&Address, &(u64, &str))> = payers.iter().collect();
        for (n, (x, t)) in list.iter().enumerate() {
            for (y, u) in &list[n + 1..] {
                // Paid in one transaction by both: that is their being spent together.
                if t.1 != u.1 && !together.contains(&((**x).clone(), (**y).clone())) {
                    add(
                        &mut out,
                        (x, y),
                        LinkKind::SharedReceiver,
                        Some(to),
                        [**t, **u],
                    );
                }
            }
        }
    }
    for a in &known.addresses {
        if let Some((other, txs)) = passes_through(a, known)
            && ours(&other)
        {
            add(&mut out, (a, &other), LinkKind::PassThrough, None, txs);
        }
    }
    one_key(known, &mut out);
    let mut links: Vec<Link> = out
        .into_iter()
        .map(|((a, b, kind, via), f)| Link {
            payer: (kind == LinkKind::Paid && !f.both_ways).then(|| {
                let forward = directions.contains(&(a.clone(), b.clone()));
                if forward { a.clone() } else { b.clone() }
            }),
            a,
            b,
            kind,
            via,
            time: f.txs.first().map_or(0, |t| t.0),
            txids: f.txs.into_iter().map(|t| t.1.to_string()).collect(),
            both_ways: f.both_ways,
            again: false,
        })
        .collect();
    // One shared transaction can be two people's; a second transaction that says the same is
    // what makes it High. (An address is emptied, or hands coins back, by itself: such a
    // transaction is never the shared one.)
    //
    // Emptied together is what two victims of one thief do as well, so by itself it joins
    // nobody. That both paid one address elsewhere does not help: such victims do that, too.
    let mut signs: BTreeMap<(Address, Address), Vec<LinkKind>> = BTreeMap::new();
    for l in &links {
        let pair = (l.a.clone(), l.b.clone());
        signs.entry(pair).or_default().push(l.kind);
    }
    for l in &mut links {
        let kinds = &signs[&(l.a.clone(), l.b.clone())];
        let has = |k: LinkKind| kinds.contains(&k);
        l.again = match l.kind {
            LinkKind::SpentTogether => {
                l.txids.len() > 1 || has(LinkKind::EmptiedTogether) || has(LinkKind::PassThrough)
            }
            LinkKind::EmptiedTogether => {
                has(LinkKind::SpentTogether)
                    || has(LinkKind::PassThrough)
                    || has(LinkKind::Paid)
                    || has(LinkKind::OneKey)
                    || has(LinkKind::Change)
                    || kinds.iter().filter(|k| **k == l.kind).count() > 1
            }
            _ => false,
        };
    }
    links.sort_by(|x, y| (x.kind, &x.a, &x.b, &x.via).cmp(&(y.kind, &y.a, &y.b, &y.via)));
    links
}

/// Addresses that links of Medium or more join, two or more each, with the level of the group:
/// High only when High links alone join all of it.
pub fn groups(
    addresses: &BTreeSet<Address>,
    links: &[Link],
) -> Vec<(BTreeSet<Address>, Confidence)> {
    let joined = |least: Confidence| {
        let mut sets: Vec<BTreeSet<Address>> = addresses
            .iter()
            .map(|a| BTreeSet::from([a.clone()]))
            .collect();
        for l in links.iter().filter(|l| l.confidence() >= least) {
            let at = |sets: &[BTreeSet<Address>], a| sets.iter().position(|s| s.contains(a));
            if let (Some(i), Some(j)) = (at(&sets, &l.a), at(&sets, &l.b))
                && i != j
            {
                let gone = sets.remove(i.max(j));
                sets[i.min(j)].extend(gone);
            }
        }
        sets
    };
    let high = joined(Confidence::High);
    let mut out: Vec<(BTreeSet<Address>, Confidence)> = joined(Confidence::Medium)
        .into_iter()
        .filter(|s| s.len() > 1)
        .map(|s| {
            let level = if high.contains(&s) {
                Confidence::High
            } else {
                Confidence::Medium
            };
            (s, level)
        })
        .collect();
    out.sort_by(|x, y| y.0.len().cmp(&x.0.len()).then_with(|| x.0.cmp(&y.0)));
    out
}

#[cfg(test)]
#[path = "connect/tests.rs"]
mod tests;
