//! Links between a handful of Bitcoin addresses: is one hand behind them?
//! (`docs/TRACING.md` §3.5, ADR-0115).
//!
//! Every link rests on named transactions, which are facts; that two addresses have one owner
//! is an inference and has a level. Which signs count, and how much, was measured on 52 whole
//! days of the chain against labels the rules do not make (ADR-0115): addresses spent
//! together, or emptied into one quiet address within the hour, almost always had one owner;
//! a payment from one to the other, or money from the same payer, said little.
//!
//! Three things look like links and are not: a `CoinJoin`, a purchase of a collectible (buyer
//! and seller sign one transaction), and a busy wallet everybody uses.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, Confidence, UtxoTx};
use serde::{Deserialize, Serialize};

use super::coinjoin::detect_coinjoin;

pub mod web;

/// Two addresses emptied into one address count together within this many seconds.
pub const CONNECT_WINDOW_SECS: u64 = 3600;
/// An address in between says something only when it is quiet: at most this many transactions
/// in its whole history (a busy one is a service many people pay).
pub const CONNECT_QUIET_MAX_TXS: u64 = 200;
/// A coin of at most this many sats that passes at exactly its own value to another address is
/// read as a collectible (an inscription) changing hands.
pub const CONNECT_CARRIED_MAX_SATS: u64 = 10_000;
/// From this block on (14 December 2022, the first inscription): before it a small coin passing
/// at its own value was a small payment, a quarter of all shared spends in 2014.
pub const CONNECT_CARRIED_FROM_HEIGHT: u64 = 767_430;

/// What links two addresses, strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// Coins of both were spent in one transaction: whoever signed held both keys.
    SpentTogether,
    /// Each sent all it spent, with nothing kept back, to the same quiet address within the
    /// hour.
    EmptiedTogether,
    /// One was used only to take the other's coin and hand it back in the same block.
    PassThrough,
    /// Money went from one to the other (or both ways).
    Paid,
    /// Both paid the same quiet address.
    SharedReceiver,
}

impl LinkKind {
    /// The level of "one owner" the sign alone supports.
    pub fn confidence(self) -> Confidence {
        match self {
            LinkKind::SpentTogether => Confidence::High,
            LinkKind::EmptiedTogether | LinkKind::PassThrough => Confidence::Medium,
            LinkKind::Paid | LinkKind::SharedReceiver => Confidence::Low,
        }
    }

    /// The rule behind it (`ct_trace::rules`).
    pub fn heuristic(self) -> &'static str {
        match self {
            LinkKind::SpentTogether => "connect.spent_together",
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
    /// The address both used, where the link goes through one.
    pub via: Option<Address>,
    /// The transactions it rests on, oldest first.
    pub txids: Vec<String>,
    /// Block time of the first of them.
    pub time: u64,
    /// For [`LinkKind::Paid`]: money went both ways.
    pub both_ways: bool,
}

/// Why a transaction several addresses signed is no sign of one owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    CoinJoin,
    /// Buyer and seller in one transaction.
    Trade,
}

/// Whether several parties built `tx` together, so that its inputs say nothing about one owner.
///
/// A trade is told by any of three signs: an input is signed without covering the others, as a
/// marketplace's listing is, for a stranger to complete; an input address gets back more than it put in (the
/// seller's price); or a small coin passes at exactly its own value from one input address to
/// another address (the collectible) while another address's coins pay. The last also covers
/// an owner sending a collectible with the fee from another of their addresses: that link is
/// lost, which is the safe side.
pub fn joint(tx: &UtxoTx) -> Option<JointKind> {
    if detect_coinjoin(tx).is_some() {
        return Some(JointKind::CoinJoin);
    }
    let mut put: BTreeMap<&Address, u64> = BTreeMap::new();
    for i in &tx.inputs {
        if let Some(a) = &i.address {
            *put.entry(a).or_default() += i.value;
        }
    }
    if put.len() < 2 {
        return None;
    }
    if tx.inputs.iter().any(|i| i.signed_alone == Some(true)) {
        return Some(JointKind::Trade);
    }
    if small_coinjoin(tx, &put) {
        return Some(JointKind::CoinJoin);
    }
    let mut got: BTreeMap<&Address, u64> = BTreeMap::new();
    for o in &tx.outputs {
        if let Some(a) = &o.address {
            *got.entry(a).or_default() += o.value;
        }
    }
    if put.iter().any(|(a, v)| got.get(a).is_some_and(|g| g > v)) {
        return Some(JointKind::Trade);
    }
    let carried =
        tx.block
            .as_ref()
            .is_none_or(|b| b.height >= CONNECT_CARRIED_FROM_HEIGHT)
            && tx.inputs.iter().any(|i| {
                i.value <= CONNECT_CARRIED_MAX_SATS
                    && i.address.is_some()
                    && tx.outputs.iter().any(|o| {
                        o.value == i.value && o.address.is_some() && o.address != i.address
                    })
            });
    carried.then_some(JointKind::Trade)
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
/// differ (one amount for all reads as a price paid, not as wallets emptied).
pub fn waves<'a>(to: &Address, txs: impl IntoIterator<Item = &'a UtxoTx>) -> Vec<Wave> {
    let mut all: Vec<Emptied> = txs
        .into_iter()
        .filter_map(emptied)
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
    out.into_iter()
        .filter_map(|mut w| {
            let mut seen = BTreeSet::new();
            w.retain(|e| seen.insert(e.from.clone()));
            let differ = w.iter().any(|e| e.value != w[0].value);
            (w.len() > 1 && differ).then(|| Wave {
                to: to.clone(),
                from: w,
            })
        })
        .collect()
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
                if ours(to) {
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
                if !together.contains(&((**x).clone(), (**y).clone())) {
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
    let mut links: Vec<Link> = out
        .into_iter()
        .map(|((a, b, kind, via), f)| Link {
            a,
            b,
            kind,
            via,
            time: f.txs.first().map_or(0, |t| t.0),
            txids: f.txs.into_iter().map(|t| t.1.to_string()).collect(),
            both_ways: f.both_ways,
        })
        .collect();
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
        for l in links.iter().filter(|l| l.kind.confidence() >= least) {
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
