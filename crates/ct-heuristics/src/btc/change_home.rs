//! The change comes home: whose wallet spent a coin, by where its change is gathered
//! (TRACING.md §3.4c, ADR-0180).
//!
//! Some exchanges spend a customer's deposit alone on other customers, so nothing beside the coin
//! names them. The change goes to a new address of a newer type, and the next payment of the same
//! wallet gathers it with the company's other coins. Here is what the payments themselves must
//! look like; the engine reads them and asks the labels.

use std::collections::HashSet;

use ct_core::{Address, OutputSpend, ScriptType, UtxoTx};

use super::batch_chain::{alike, seconds};
use super::connect::joint_but_for_price;
use super::spendable_outputs;

/// A payment that spends coins of several addresses is asked with at most this many coins.
pub const HOME_MAX_INPUTS: usize = 3;
/// That payment pays at least this many different addresses: a company that pays customers, where a
/// person pays one or two.
pub const HOME_MIN_PAID: usize = 5;
/// The change is spent within this many seconds (48 hours).
pub const HOME_SPENT_WITHIN: u64 = 48 * 3_600;
/// Payments the wallet makes out of its change alone that are followed, at most.
pub const HOME_RUN_STEPS: usize = 8;
/// Of the payments that made the coins gathered beside the change, at most this many are read.
pub const HOME_COINS_READ: usize = 8;
/// One of those that count was made within this many seconds before (3 days), as was measured.
pub const HOME_COINS_WITHIN: u64 = 3 * 24 * 3_600;
/// Answers read for one payment, at most.
pub const HOME_READS: usize = 60;

/// Whether an address of this type may be a deposit address the rule names (1… and 3…).
pub fn old_type(t: &ScriptType) -> bool {
    matches!(t, ScriptType::P2pkh | ScriptType::P2sh)
}

fn new_type(t: &ScriptType) -> bool {
    matches!(t, ScriptType::P2wpkh | ScriptType::P2wsh | ScriptType::P2tr)
}

/// How many different addresses `tx` pays.
fn paid(tx: &UtxoTx) -> usize {
    let to: HashSet<&Address> = tx
        .outputs
        .iter()
        .filter_map(|o| o.address.as_ref())
        .collect();
    to.len()
}

/// Whether `tx` pays an address it spends from. Its change is there then, and what it pays a new
/// address is a payment to somebody. (Later payments of a run spend from new addresses, which received
/// nothing else.)
fn change_came_back(tx: &UtxoTx) -> bool {
    let from: HashSet<&Address> = tx.input_addresses().into_iter().collect();
    (tx.outputs.iter()).any(|o| o.address.as_ref().is_some_and(|a| from.contains(a)))
}

/// Whether every coin `tx` spends was at one address.
pub fn spends_one_address(tx: &UtxoTx) -> bool {
    let from: HashSet<Option<&Address>> = tx.inputs.iter().map(|i| i.address.as_ref()).collect();
    from.len() == 1 && !from.contains(&None)
}

/// Whether the rule asks about `tx`, the payment that spent the coin.
pub fn asked(tx: &UtxoTx) -> bool {
    tx.block.is_some()
        && (tx.inputs.len() <= HOME_MAX_INPUTS || spends_one_address(tx))
        && paid(tx) >= HOME_MIN_PAID
        && !change_came_back(tx)
        && joint_but_for_price(tx).is_none()
}

/// An output that may be the change, and the payment that spent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaybeChange {
    pub vout: u32,
    pub address: Address,
    pub script_type: ScriptType,
    pub spent_by: String,
    /// Another such output was spent by the same payment.
    pub together: bool,
}

/// The outputs of `tx` that may be its change, one per payment that spent them, the earliest
/// spent first: of a newer type (`only`, once the wallet's is known), at none of the addresses
/// in `own`, spent within [`HOME_SPENT_WITHIN`].
pub fn maybe_change(
    tx: &UtxoTx,
    spends: &[OutputSpend],
    only: Option<&ScriptType>,
    own: &HashSet<Address>,
) -> Vec<MaybeChange> {
    let Some(made) = tx.block.as_ref().map(|b| b.time) else {
        return Vec::new();
    };
    let mut found: Vec<(u64, MaybeChange)> = Vec::new();
    for o in spendable_outputs(tx) {
        let Some(address) = o.address.as_ref().filter(|a| !own.contains(*a)) else {
            continue;
        };
        let Some(s) = spends.get(o.index as usize).filter(|s| s.spent) else {
            continue;
        };
        let (Some(by), Some(at)) = (&s.spending_txid, &s.block) else {
            continue;
        };
        let wanted = only.map_or(new_type(&o.script_type), |t| *t == o.script_type);
        if wanted && at.time.saturating_sub(made) <= HOME_SPENT_WITHIN {
            found.push((
                at.time,
                MaybeChange {
                    vout: o.index,
                    address: address.clone(),
                    script_type: o.script_type.clone(),
                    spent_by: by.clone(),
                    together: false,
                },
            ));
        }
    }
    found.sort_by_key(|(time, c)| (*time, c.vout));
    let mut out: Vec<MaybeChange> = Vec::new();
    for (_, c) in found {
        match out.iter_mut().find(|k| k.spent_by == c.spent_by) {
            Some(k) => k.together = true,
            None => out.push(c),
        }
    }
    out
}

/// What a payment that spends the change does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// The wallet's next payment, out of its change alone.
    GoesOn,
    /// It gathers the change with other coins: these can say whose wallet it is.
    Gathers,
    /// Another wallet's, or it cannot tell.
    Nothing,
}

/// What `next`, which spent a change of the payment `first` began with, does.
pub fn next(first: &UtxoTx, next: &UtxoTx) -> Next {
    if next.block.is_none() || !alike(first, next) {
        Next::Nothing
    } else if spends_one_address(next) {
        if paid(next) >= 2 {
            Next::GoesOn
        } else {
            Next::Nothing
        }
    } else if joint_but_for_price(next).is_some() {
        Next::Nothing
    } else {
        Next::Gathers
    }
}

/// Of the coins `home` gathers, the payments that made those at addresses of the change's type,
/// in input order, each once, without the wallet's own payments followed so far.
pub fn beside(
    home: &UtxoTx,
    change: &ScriptType,
    own: &HashSet<Address>,
    run: &[String],
) -> Vec<String> {
    let mut made: Vec<String> = Vec::new();
    for i in &home.inputs {
        let there = i.script_type.as_ref() == Some(change)
            && i.address.as_ref().is_some_and(|a| !own.contains(a));
        if let Some(t) = i.prev_txid.as_ref().filter(|_| there)
            && !run.contains(t)
            && !made.contains(t)
        {
            made.push(t.clone());
        }
    }
    made.truncate(HOME_COINS_READ);
    made
}

/// Whether `other`, which made a coin gathered beside the change, was put together like the
/// wallet's payment `first`.
pub fn made_alike(first: &UtxoTx, other: &UtxoTx) -> bool {
    alike(first, other)
}

/// Whether `other` was made recently enough before `home` to count as one more payer.
pub fn counts(other: &UtxoTx, home: &UtxoTx) -> bool {
    seconds(other, home).is_some_and(|s| s <= HOME_COINS_WITHIN)
}
