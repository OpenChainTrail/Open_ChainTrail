//! What the trace's data says about each transaction, taken from every sighting of it.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{AccountTx, FeePayment, Transfer, TransferKind, UnaddressedNative};
use ct_trace::account::testing::AccountRecording;

use crate::account::facts::UnaddressedFact;

use super::histories::History;

/// What the trace's data says about one transaction.
#[derive(Default)]
pub(super) struct Claim<'a> {
    pub(super) tx: Option<&'a AccountTx>,
    pub(super) transfers: Vec<&'a Transfer>,
    pub(super) fees: Vec<&'a FeePayment>,
    /// Native movements without an address on the other side (ADR-0039), with the address
    /// whose history states them.
    pub(super) unaddressed: Vec<(&'a str, &'a UnaddressedNative)>,
}

pub(super) fn unaddressed_fact(address: &str, u: &UnaddressedNative) -> UnaddressedFact {
    UnaddressedFact {
        owner: address.to_string(),
        inflow: u.inflow,
        amount: u.amount,
    }
}

pub(super) fn describe_unaddressed(u: &UnaddressedFact) -> String {
    format!(
        "{} of the native coin {} {} through something that is not an address",
        u.amount,
        if u.inflow { "to" } else { "from" },
        u.owner
    )
}

/// A transfer as content: transaction, kind, sender, receiver, token, amount.
pub(super) type MoveKey = (String, &'static str, String, String, Option<String>, u128);

pub(super) fn kind_name(k: &TransferKind) -> &'static str {
    match k {
        TransferKind::Native => "native",
        TransferKind::Internal => "internal",
        TransferKind::Token => "token",
    }
}

/// A transfer kind from its name in a [`MoveKey`].
pub(super) fn kind_of(name: &str) -> TransferKind {
    match name {
        "native" => TransferKind::Native,
        "internal" => TransferKind::Internal,
        _ => TransferKind::Token,
    }
}

pub(super) fn transfer_key(t: &Transfer) -> MoveKey {
    (
        t.tx_hash.clone(),
        kind_name(&t.kind),
        t.from.to_string(),
        t.to.to_string(),
        t.asset.contract.as_ref().map(|c| c.to_string()),
        t.amount.raw,
    )
}

/// What the trace's data says about each transaction it read, by hash: the transaction read
/// whole, and the transfers, fees and movements without an address that its histories show.
pub(super) fn claims_of(rec: &AccountRecording) -> BTreeMap<String, Claim<'_>> {
    let mut claims: BTreeMap<String, Claim<'_>> = BTreeMap::new();
    for t in rec.txs.values() {
        claims.entry(t.hash.clone()).or_default().tx = Some(t);
    }
    // A transaction's transfers, from every sighting of it: each history the trace read (the
    // same transfer is in the sender's and the receiver's) and the transaction read whole.
    // Sources number transfers within a transaction differently (the reader's token lists
    // carry the log's place in the block, not in the transaction), so a transfer is known by what it moves, not its position: each
    // is claimed as many times as the one sighting showing it most often shows it.
    type Moved = (String, String, u128, String, Option<String>);
    let moved = |t: &Transfer| -> Moved {
        (
            t.from.to_string(),
            t.to.to_string(),
            t.amount.raw,
            format!("{:?}", t.kind),
            t.asset.contract.as_ref().map(|c| c.to_string()),
        )
    };
    let mut sightings: BTreeMap<(String, String), Vec<&Transfer>> = BTreeMap::new();
    for t in rec.txs.values() {
        for x in &t.transfers {
            sightings
                .entry((t.hash.clone(), String::new()))
                .or_default()
                .push(x);
        }
    }
    for (key, page) in &rec.history {
        // One history: the key without its page cursor.
        let history = key.rsplit_once('|').map_or(key.as_str(), |(h, _)| h);
        for t in &page.transfers {
            sightings
                .entry((t.tx_hash.clone(), format!("|{history}")))
                .or_default()
                .push(t);
        }
        for f in &page.fees {
            let c = claims.entry(f.tx_hash.clone()).or_default();
            if !c.fees.contains(&f) {
                c.fees.push(f);
            }
        }
        // Native histories only: the address is the key's first part.
        let address = history.split('|').next().unwrap_or_default();
        for u in &page.unaddressed {
            let c = claims.entry(u.tx_hash.clone()).or_default();
            if !c.unaddressed.iter().any(|(a, x)| *a == address && *x == u) {
                c.unaddressed.push((address, u));
            }
        }
    }
    // Per transaction and transfer, the sighting that shows it most (the transaction read
    // whole first: it carries the source's own positions).
    let mut most: BTreeMap<String, BTreeMap<Moved, Vec<&Transfer>>> = BTreeMap::new();
    for ((hash, _), seen) in &sightings {
        let mut by: BTreeMap<Moved, Vec<&Transfer>> = BTreeMap::new();
        for t in seen {
            by.entry(moved(t)).or_default().push(*t);
        }
        let best = most.entry(hash.clone()).or_default();
        for (k, v) in by {
            if best.get(&k).is_none_or(|b| v.len() > b.len()) {
                best.insert(k, v);
            }
        }
    }
    for (hash, by) in most {
        let c = claims.entry(hash).or_default();
        for v in by.into_values() {
            c.transfers.extend(v);
        }
    }
    claims
}

/// Every token the trace holds a transfer or a history of, by its contract: one whose decimals
/// its reader could read.
pub(super) fn tokens_of(
    claims: &BTreeMap<String, Claim<'_>>,
    read: &[History],
) -> BTreeSet<String> {
    let moved = claims.values().flat_map(|c| &c.transfers);
    moved
        .filter_map(|t| t.asset.contract.as_ref().map(ToString::to_string))
        .chain(read.iter().filter_map(|h| h.token.clone()))
        .collect()
}

/// The block a claim names first (a transfer's, a fee's, a movement's, or the transaction's).
pub(super) fn block_of(claim: &Claim<'_>) -> Option<u64> {
    claim
        .transfers
        .first()
        .map(|t| t.block_height)
        .or_else(|| claim.fees.first().map(|f| f.block_height))
        .or_else(|| claim.unaddressed.first().map(|(_, u)| u.block_height))
        .or_else(|| claim.tx.and_then(|t| t.block.as_ref().map(|b| b.height)))
}
