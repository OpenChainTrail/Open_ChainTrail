//! Which deposit a bridge recorded for a transfer into it (ADR-0025, TRACING.md §2).
//!
//! The deposit transaction's receipt holds the bridge contracts' deposit records
//! (`AccountTx::bridge_deposits`): on Ethereum, deposits into the rollups and Polygon; on a
//! rollup, withdrawals to Ethereum (ADR-0027), matched the same way. A record is this transfer's only when it was made by a
//! contract of the same bridge as the address the funds reached (both labelled, same entity),
//! in the same asset and amount, for the same depositor. Records that name no depositor (Hop,
//! Synapse: ADR-0031, ADR-0032) are paired with transfers by amount, only when the
//! transaction's transfers of that amount into the bridge from outside it are as many as the
//! bridge's records of it and the bridge's contracts are seen to pass on what they took; ether
//! is paired with such records of WETH when the bridge's contracts wrapped it. Wormhole's
//! token bridge (ADR-0033) is paired by its own code: its records that name their caller only
//! with as many of that caller's transfers, and ether with its records of WETH by the split its
//! code makes of the ether it is paid. Anything less certain is said, not guessed: several
//! matching records that differ are ambiguous, none is "not recorded".

mod by_amount;
#[cfg(test)]
mod tests;
mod wormhole;

use ct_core::{
    AccountTx, Address, Asset, BridgeDeposit, Chain, Confidence, EntityCategory, Label, Transfer,
};

use crate::account::report::BridgeOutcome;
use crate::labels::LabelLookup;

use by_amount::Entity;
use wormhole::is_wormhole;

/// The bridge label of `a`, if it has one: a label of category bridge that names its bridge
/// (an entity) and is as strong as the trace's stop confidence, as the lead's label must be
/// (TRACING.md §4.5 rule 24). A weaker one does not make a contract part of the bridge.
pub(super) fn bridge_label(
    labels: &dyn LabelLookup,
    a: &Address,
    stop: Confidence,
) -> Option<Label> {
    labels.lookup(a).filter(|l| {
        l.category == EntityCategory::Bridge && !l.entity.is_empty() && l.claim.confidence() >= stop
    })
}

/// Whether the record names `from` as its depositor: as it is, or (a deposit from Ethereum
/// into Arbitrum or an OP Stack chain) as those chains alias an Ethereum contract. A record
/// that names none could be anyone's: the rule for such records decides (in
/// [`match_deposit`]).
fn by(d: &BridgeDeposit, from: &Address) -> bool {
    let Some(depositor) = &d.depositor else {
        return true;
    };
    depositor == from
        || (d.withdrawal.is_none()
            && !is_wormhole(d)
            && ct_core::l1_to_l2_alias(from).as_deref() == Some(depositor.as_str()))
}

/// Whether two records say the same about a deposit: all but their position in the
/// receipt and what each is known by on the other chain (the transaction it derives there, a
/// withdrawal's id, a Wormhole message's sequence), which identical deposits do not share.
/// Which of them a transfer paid is then not known: the record kept is one of them, and no
/// arrival is read for it (`read_arrivals`).
fn alike(a: &BridgeDeposit, b: &BridgeDeposit) -> bool {
    let key = |d: &BridgeDeposit| {
        let mut k = BridgeDeposit {
            index: 0,
            withdrawal: None,
            arrival: None,
            ..d.clone()
        };
        if let Some(w) = &mut k.wormhole {
            w.sequence = 0;
        }
        if let Some(m) = &mut k.cctp {
            m.nonce = None;
        }
        k
    };
    key(a) == key(b)
}

/// The chain's WETH9, whose wraps the reader lists (`ct_providers::Network::weth9`).
fn weth9(chain: Chain) -> Option<Address> {
    let w = ct_providers::Network::of(chain)?.weth9?;
    Address::parse(chain, w).ok()
}

/// The deposit the bridge recorded for `transfer_amount` of `asset` sent by `from` to
/// `bridge` in `tx`. Bridge labels count only at `stop` confidence or above (the trace's stop
/// confidence).
pub fn match_deposit(
    tx: &AccountTx,
    from: &Address,
    bridge: &Address,
    asset: &Asset,
    transfer_amount: u128,
    labels: &dyn LabelLookup,
    stop: Confidence,
) -> BridgeOutcome {
    let not = |reason: String| BridgeOutcome::NotRecorded { reason };
    if tx.chain != Chain::Ethereum && !Chain::ROLLUPS.contains(&tx.chain) {
        return not(format!(
            "bridge records are not read on {}",
            tx.chain.display_name()
        ));
    }
    let Some(target) = bridge_label(labels, bridge, stop) else {
        let unnamed = labels
            .lookup(bridge)
            .is_some_and(|l| l.category == EntityCategory::Bridge && l.entity.is_empty());
        return not(if unnamed {
            format!(
                "{bridge}'s bridge label names no bridge (its entity is empty): which contracts \
                 are the same bridge, and so which records are its, is not known"
            )
        } else {
            format!("{bridge} is not a labelled bridge")
        });
    };
    let Some(deposits) = &tx.bridge_deposits else {
        return not(
            "the transaction was read without its deposit records (read again to see them)".into(),
        );
    };
    let same =
        |a: &Address| bridge_label(labels, a, stop).is_some_and(|l| l.entity == target.entity);
    let of_bridge: Vec<&BridgeDeposit> = deposits
        .iter()
        .filter(|d| same(&d.contract) && d.relay.as_ref().is_none_or(same))
        .collect();
    let entity = Entity {
        tx,
        name: &target.entity,
        records: &of_bridge,
        same: &same,
    };
    // The transfer paid for the record: its amount, plus the fee the record states; or at
    // least its amount where the bridge's fee is not stated (ADR-0028).
    let mut matching: Vec<&BridgeDeposit> = of_bridge
        .iter()
        .copied()
        .filter(|d| {
            d.token == asset.contract && d.fee.covers(d.amount, transfer_amount) && by(d, from)
        })
        .collect();
    // A record that does not name the depositor (ADR-0031) is paired with a transfer by its
    // amount. The bridge takes each such record's amount (with its stated fee) from its caller
    // in one transfer, in the call that records it. So when the transaction's transfers of
    // that amount of the asset into the bridge from outside it are as many as the bridge's
    // records of it, and the bridge's contracts are seen to pass on what they took (ADR-0032),
    // each record has its own transfer among them, and this transfer, one of them, paid for one
    // of the records: which one, only if they say the same (below).
    if matching.iter().any(|d| d.depositor.is_none()) {
        match entity.by_amount(from, bridge, &asset.contract, transfer_amount) {
            Ok(records) => matching = records,
            Err(reason) => return not(reason),
        }
    }
    // Wormhole's records that name their depositor: by depositor and count (ADR-0033).
    if matching
        .iter()
        .any(|d| is_wormhole(d) && d.depositor.is_some())
    {
        match entity.named(from, bridge, &asset.contract, transfer_amount) {
            Ok(records) => matching = records,
            Err(reason) => return not(reason),
        }
    }
    // Ether into a bridge that records WETH (Synapse): its contract wrapped the ether first
    // (ADR-0032 point 3). Wormhole's token bridge wraps by its own split (ADR-0033).
    let weth = weth9(tx.chain).filter(|_| asset.contract.is_none());
    let mut wrap = None;
    if let Some(weth) = &weth
        && matching.is_empty()
        && of_bridge.iter().any(|d| is_wormhole(d))
    {
        match entity.wormhole_ether(from, bridge, weth, transfer_amount) {
            Ok((records, w)) => {
                matching = records;
                wrap = Some(Box::new(w));
            }
            Err(reason) => return not(reason),
        }
    } else if let Some(weth) = &weth
        && matching.is_empty()
        && of_bridge.iter().any(|d| {
            d.token.as_ref() == Some(weth)
                && d.depositor.is_none()
                && d.fee.covers(d.amount, transfer_amount)
        })
    {
        match entity.wrapped(from, bridge, weth, transfer_amount) {
            Ok((records, w)) => {
                matching = records;
                wrap = Some(Box::new(w));
            }
            Err(reason) => return not(reason),
        }
    }
    // A record that does not state the fee is matched by the depositor alone: only when this
    // is the depositor's one transfer of the asset into the bridge in the transaction, and
    // the one record it could be.
    if matching.iter().any(|d| d.fee.unstated) {
        let into = tx
            .transfers
            .iter()
            .filter(|t| t.asset.contract == asset.contract && t.from == *from && same(&t.to))
            .count();
        if into > 1 || matching.len() > 1 {
            return not(format!(
                "{} recorded {} deposit(s) by this sender without stating its fee, and the \
                 sender made {into} transfer(s) of the asset into it in the transaction: \
                 which record is this transfer's is not shown",
                target.entity,
                matching.len()
            ));
        }
    }
    // A record is one deposit: where the sender made more transfers of this amount into the
    // bridge than its records name (24b counts Wormhole's), which of them they are of is not
    // shown.
    if let Some(d) = matching.first()
        && d.depositor.is_some()
        && !is_wormhole(d)
        && !d.fee.unstated
    {
        let own: Vec<&Transfer> = tx
            .transfers
            .iter()
            .filter(|t| {
                t.asset.contract == asset.contract
                    && t.from == *from
                    && t.amount.raw == transfer_amount
            })
            .collect();
        // Labels are asked only where they can decide it.
        let own = if own.len() > matching.len() {
            own.iter().filter(|t| same(&t.to)).count()
        } else {
            0
        };
        if own > matching.len() {
            return not(format!(
                "{} recorded {} deposit(s) of this amount of the asset naming this sender as its \
                 depositor, and the sender made {own} transfer(s) of that amount into it in the \
                 transaction: which of them a record is of is not shown",
                target.entity,
                matching.len()
            ));
        }
    }
    let Some(first) = matching.first() else {
        let in_asset = |d: &&BridgeDeposit| {
            d.token == asset.contract || (weth.is_some() && d.token.as_ref() == weth.as_ref())
        };
        let entity = &target.entity;
        return not(why_none_matches(
            entity,
            deposits.len(),
            of_bridge.len(),
            of_bridge.iter().any(in_asset),
        ));
    };
    // Records that match the transfer equally are its record only when they say the same
    // (recipient, chain, token, amount, fee, the swap asked there). Which of them it is stays unknown: they differ
    // only in their position and what the other chain knows each by, so no arrival is read
    // for them (`read_arrivals`).
    if matching.iter().any(|d| !alike(d, first)) {
        let mut recipients: Vec<String> = matching.iter().map(|d| d.recipient.clone()).collect();
        recipients.sort();
        recipients.dedup();
        return BridgeOutcome::Ambiguous { recipients };
    }
    // The label of the contract that recorded it says where the bridge leads.
    let recorder = bridge_label(labels, &first.contract, stop).expect("checked above");
    BridgeOutcome::Recorded {
        destination: recorder.entity,
        destination_claim: recorder.claim,
        deposit: Box::new((*first).clone()),
        identical: (matching.len() - 1) as u32,
        wrap,
        passed_on: None,
    }
}

/// Why no deposit record is a transfer's: `all` records in its transaction, `of_bridge` of them
/// made by contracts of the bridge `entity`, some of those of the transfer's asset or not
/// (`in_asset`).
fn why_none_matches(entity: &str, all: usize, of_bridge: usize, in_asset: bool) -> String {
    match (all, of_bridge) {
        (0, _) => "the transaction has no deposit record this app reads (a bridge, a \
                       version of one or a method it does not decode, or not a deposit)"
            .into(),
        (n, 0) => format!(
            "the transaction's {n} deposit record(s) are not by contracts of {}",
            entity
        ),
        (_, n) if !in_asset => format!(
            "{}'s {n} deposit record(s) in the transaction that this app read are all of \
                 another asset than this transfer's: a deposit of funds converted first (a swap) \
                 is not paired with the transfer",
            entity
        ),
        (_, n) => format!(
            "none of {}'s {n} deposit record(s) in the transaction is for this transfer \
                 (asset, amount and depositor)",
            entity
        ),
    }
}
