//! One transaction as the trace states it against what one source reads of it: block, time and
//! position, result, sender and fee, deposits, transfers, and the histories that must hold them.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Transfer, TransferKind};

use crate::account::eth::ZERO_ADDRESS;
use crate::account::facts::{DepositFact, Move, TxFacts, UnaddressedFact};

use super::balances::wrap_as_minted;
use super::claims::{Claim, MoveKey, describe_unaddressed, kind_name, unaddressed_fact};
use super::deposits::{deposit_fact, describe_deposit};
use super::histories::History;

pub(super) fn describe(
    kind: &TransferKind,
    from: &str,
    to: &str,
    token: Option<&str>,
    amount: u128,
) -> String {
    let k = kind_name(kind);
    format!(
        "{k} {from} → {to} {amount}{}",
        token.map(|t| format!(" of {t}")).unwrap_or_default()
    )
}

/// How one source's view compares with the claim.
#[derive(Default)]
pub(super) struct Compared {
    pub(super) wrong: Vec<String>,
    /// Which claimed transfers the source confirms.
    pub(super) confirmed: Vec<bool>,
    /// What a history read to its end lacks where an older recording cannot tell whether it
    /// arrived before the trace read it (ADR-0088).
    pub(super) unsure: Vec<String>,
    /// Transfers the trace's reading leaves out, of tokens the trace holds nowhere.
    pub(super) left_out: Vec<String>,
}

/// One source's view against the claim. `tokens`: every token the trace holds a transfer or a
/// history of.
pub(super) fn compare(
    hash: &str,
    claim: &Claim<'_>,
    f: &TxFacts,
    histories: &[History],
    tokens: &BTreeSet<String>,
) -> Compared {
    let mut wrong = Vec::new();
    let mut unsure = Vec::new();
    compare_place(claim, f, &mut wrong);
    compare_tx(claim, f, &mut wrong);
    compare_deposits(claim, f, &mut wrong);
    compare_unaddressed(hash, claim, f, histories, &mut wrong, &mut unsure);
    compare_fees(claim, f, &mut wrong);
    let confirmed = compare_transfers(claim, f, &mut wrong);
    let left_out = compare_whole(claim, f, tokens, &mut wrong);
    compare_histories(hash, f, histories, &mut wrong, &mut unsure);
    Compared {
        wrong,
        confirmed,
        unsure,
        left_out,
    }
}

/// Where a history lacks what a transaction moved: wrong when the block is one it holds
/// every movement of; in an older recording, after the last one it holds but before the tip
/// it recorded, not verified (when it arrived cannot be told); after the block it was read
/// to, nothing (it arrived after the trace read the history).
fn lacking<'v>(
    h: &History,
    block: u64,
    wrong: &'v mut Vec<String>,
    unsure: &'v mut Vec<String>,
) -> Option<&'v mut Vec<String>> {
    if h.covers(block) {
        Some(wrong)
    } else if h.unsure(block) {
        Some(unsure)
    } else {
        None
    }
}

/// Words for what an older recording's history lacks after the last block it holds.
fn unsure_text(h: &History, what: &str, block: u64) -> String {
    format!(
        "the history of {} read by the trace lacks {what}, in block {block}: after the last movement it holds (block {}) and before the tip the trace recorded as it ended; this recording was made before OpenChainTrail kept how far each history was read, so whether it arrived before the trace read the address cannot be told",
        h.address, h.reach
    )
}

/// The block, time and position in its block that every sighting of the transaction gives.
fn compare_place(claim: &Claim<'_>, f: &TxFacts, wrong: &mut Vec<String>) {
    let heights = claim
        .transfers
        .iter()
        .map(|t| t.block_height)
        .chain(claim.fees.iter().map(|x| x.block_height))
        .chain(claim.unaddressed.iter().map(|(_, u)| u.block_height))
        .chain(claim.tx.and_then(|t| t.block.as_ref().map(|b| b.height)));
    for h in heights.collect::<BTreeSet<_>>() {
        if h != f.block_height {
            wrong.push(format!("block {h} (source: {})", f.block_height));
        }
    }
    if let Some(time) = f.time {
        let times = claim
            .transfers
            .iter()
            .map(|t| t.time)
            .chain(claim.fees.iter().map(|x| x.time))
            .chain(claim.unaddressed.iter().map(|(_, u)| u.time))
            .chain(claim.tx.and_then(|t| t.block.as_ref().map(|b| b.time)));
        for t in times.collect::<BTreeSet<_>>() {
            if t != time {
                wrong.push(format!("time {t} (source: {time})"));
            }
        }
    }
    if let Some(ix) = f.tx_index {
        // 0 means the trace's source did not give a position.
        let positions = claim
            .transfers
            .iter()
            .map(|t| t.tx_index)
            .chain(claim.fees.iter().map(|x| x.tx_index))
            .chain(claim.tx.map(|t| t.tx_index))
            .filter(|p| *p != 0);
        for p in positions.collect::<BTreeSet<_>>() {
            if p != ix {
                wrong.push(format!("position {p} in its block (source: {ix})"));
            }
        }
    }
}

/// The transaction read whole: its result, sender and fee.
fn compare_tx(claim: &Claim<'_>, f: &TxFacts, wrong: &mut Vec<String>) {
    let Some(t) = claim.tx else {
        return;
    };
    if t.success != f.success {
        wrong.push(format!("success {} (source: {})", t.success, f.success));
    }
    if f.from.as_deref().is_some_and(|x| x != t.from.as_str()) {
        wrong.push(format!(
            "sent by {} (source: {})",
            t.from,
            f.from.as_deref().unwrap_or("?")
        ));
    }
    if f.fee.is_some_and(|fee| fee != t.fee) {
        wrong.push(format!(
            "fee {} (source: {})",
            t.fee,
            f.fee.unwrap_or_default()
        ));
    }
}

/// The bridge deposits the trace read for the transaction (ADR-0025): exactly those the
/// source reads from the receipt, none missing (a deposit not seen would make another look
/// like the only one) and none extra.
fn compare_deposits(claim: &Claim<'_>, f: &TxFacts, wrong: &mut Vec<String>) {
    let (Some(t), Some(source)) = (claim.tx, &f.deposits) else {
        return;
    };
    let Some(read) = &t.bridge_deposits else {
        return;
    };
    let ours: Vec<DepositFact> = read.iter().map(deposit_fact).collect();
    for d in &ours {
        if !source.contains(d) {
            wrong.push(format!(
                "records {} (source: no such deposit)",
                describe_deposit(d)
            ));
        }
    }
    for d in source {
        if !ours.contains(d) {
            wrong.push(format!(
                "the trace's reading lacks {} that the receipt records",
                describe_deposit(d)
            ));
        }
    }
    // As many times each: pairing counts records (ADR-0031, ADR-0033), so one read twice is
    // wrong too.
    let mut times: BTreeMap<&DepositFact, (usize, usize)> = BTreeMap::new();
    for d in &ours {
        times.entry(d).or_default().0 += 1;
    }
    for d in source {
        times.entry(d).or_default().1 += 1;
    }
    for (d, (n, m)) in times {
        if n > 0 && m > 0 && n != m {
            wrong.push(format!(
                "records {} {n} times (source: {m})",
                describe_deposit(d)
            ));
        }
    }
}

/// Native movements without an address on the other side (ADR-0039): each stated one is one
/// the source reads, and each one the source reads touching a native history the trace read,
/// within its blocks, is stated there. One of an owner whose history the trace did not read is
/// no fact of the trace's: a transaction read whole has no place to state it.
fn compare_unaddressed(
    hash: &str,
    claim: &Claim<'_>,
    f: &TxFacts,
    histories: &[History],
    wrong: &mut Vec<String>,
    unsure: &mut Vec<String>,
) {
    let Some(source) = &f.unaddressed else {
        return;
    };
    let mut left: Vec<&UnaddressedFact> = source.iter().collect();
    for (a, u) in &claim.unaddressed {
        let ours = unaddressed_fact(a, u);
        match left.iter().position(|x| **x == ours) {
            Some(i) => {
                left.remove(i);
            }
            None => wrong.push(format!(
                "states {} (source: no such movement)",
                describe_unaddressed(&ours)
            )),
        }
    }
    for u in source {
        for h in histories {
            if h.address == u.owner
                && h.token.is_none()
                && !h
                    .unaddressed
                    .contains(&(hash.to_string(), u.inflow, u.amount))
            {
                let unsure_here = h.unsure(f.block_height);
                if let Some(out) = lacking(h, f.block_height, wrong, unsure) {
                    out.push(if unsure_here {
                        unsure_text(h, &describe_unaddressed(u), f.block_height)
                    } else {
                        format!(
                            "the native history of {} read by the trace lacks {}",
                            h.address,
                            describe_unaddressed(u)
                        )
                    });
                }
            }
        }
    }
}

/// A failed transaction moves nothing (but an OP Stack deposit's mint), and each fee the
/// histories show is the one its sender paid.
fn compare_fees(claim: &Claim<'_>, f: &TxFacts, wrong: &mut Vec<String>) {
    // A failed transaction moves nothing, but an OP Stack deposit's mint (which the source
    // lists as a move of the transaction).
    let minted = |t: &Transfer| {
        t.kind == TransferKind::Internal
            && f.moves.iter().any(|m| {
                m.kind == TransferKind::Internal
                    && m.from == t.from.as_str()
                    && m.to == t.to.as_str()
                    && m.amount == t.amount.raw
            })
    };
    if !f.success && (claim.transfers.iter().any(|t| !minted(t)) || !claim.unaddressed.is_empty()) {
        wrong.push("moved value, but the transaction failed".into());
    }
    for x in &claim.fees {
        if f.from.as_deref().is_some_and(|s| s != x.payer.as_str()) {
            wrong.push(format!(
                "fee paid by {} (source: sent by {})",
                x.payer,
                f.from.as_deref().unwrap_or("?")
            ));
        }
        if f.fee.is_some_and(|fee| fee != x.amount) {
            wrong.push(format!(
                "fee {} in the sender's history (source: {})",
                x.amount,
                f.fee.unwrap_or_default()
            ));
        }
    }
}

/// Every claimed transfer of a kind the source sees must be one of its moves (each move
/// used once); one of a kind it does not see is confirmed by the paying contract's own
/// record, when the source has one. Returns which claimed transfers it confirmed.
fn compare_transfers(claim: &Claim<'_>, f: &TxFacts, wrong: &mut Vec<String>) -> Vec<bool> {
    let mut used = vec![false; f.moves.len()];
    let mut confirmed = vec![false; claim.transfers.len()];
    let mut delivered = vec![false; f.delivered.len()];
    for (k, t) in claim.transfers.iter().enumerate() {
        if !f.sees.kind(&t.kind) {
            // Confirmed by the paying contract's own record, when the source has one.
            if let Some(j) = f.delivered.iter().enumerate().position(|(j, m)| {
                !delivered[j]
                    && m.kind == t.kind
                    && m.from == t.from.as_str()
                    && m.to == t.to.as_str()
                    && m.token.is_none()
                    && t.asset.contract.is_none()
                    && m.amount == t.amount.raw
            }) {
                delivered[j] = true;
                confirmed[k] = true;
            }
            continue;
        }
        let token = t.asset.contract.as_ref().map(|c| c.as_str());
        let same = |m: &Move, from: &str, to: &str| {
            m.kind == t.kind
                && m.from == from
                && m.to == to
                && m.token.as_deref() == token
                && m.amount == t.amount.raw
        };
        let hit = f
            .moves
            .iter()
            .enumerate()
            .position(|(j, m)| !used[j] && same(m, t.from.as_str(), t.to.as_str()))
            .or_else(|| {
                // A WETH wrap or unwrap that an older reader listed as a mint or burn (from or
                // to the zero address; recordings read from Blockscout before ADR-0018).
                let (from, to) = wrap_as_minted(token, t.from.as_str(), t.to.as_str())?;
                f.moves
                    .iter()
                    .enumerate()
                    .position(|(j, m)| !used[j] && same(m, &from, &to))
            });
        match hit {
            Some(j) => {
                used[j] = true;
                confirmed[k] = true;
            }
            None => wrong.push(format!(
                "has no {}",
                describe(&t.kind, t.from.as_str(), t.to.as_str(), token, t.amount.raw)
            )),
        }
    }
    confirmed
}

/// A transaction read whole states every movement in it: each one the source reads is there, as
/// often as the source reads it. Internal ones are not asked of a reading that says its source
/// lists none, but an OP Stack deposit's mint, which the transaction itself states. A
/// transaction known only from a history is known in part, and is not asked.
///
/// The readers leave out tokens whose decimals cannot be read (spam, mostly) without saying so
/// in the reading. A transfer of a token the trace holds elsewhere is no such case, and is
/// wrong; one of a token it holds nowhere is returned, to be said.
fn compare_whole(
    claim: &Claim<'_>,
    f: &TxFacts,
    tokens: &BTreeSet<String>,
    wrong: &mut Vec<String>,
) -> Vec<String> {
    // Another result is said by itself: what one side then moved says nothing more.
    let Some(t) = claim.tx.filter(|t| t.success == f.success) else {
        return Vec::new();
    };
    // A wrap an older reader listed as a mint is the contract's own move (ADR-0018).
    let key = |kind: &TransferKind, from: &str, to: &str, token: Option<&str>, amount: u128| {
        let (from, to) = wrap_as_minted(token, from, to).unwrap_or((from.into(), to.into()));
        (kind_name(kind), from, to, token.map(str::to_string), amount)
    };
    let mut held: BTreeMap<_, usize> = BTreeMap::new();
    for x in &t.transfers {
        let token = x.asset.contract.as_ref().map(|c| c.as_str());
        *held
            .entry(key(
                &x.kind,
                x.from.as_str(),
                x.to.as_str(),
                token,
                x.amount.raw,
            ))
            .or_default() += 1;
    }
    let mut left_out = Vec::new();
    for m in f.moves.iter().filter(|m| m.amount > 0) {
        if m.kind == TransferKind::Internal && t.internal_unlisted && m.from != ZERO_ADDRESS {
            continue;
        }
        let token = m.token.as_deref();
        match held.get_mut(&key(&m.kind, &m.from, &m.to, token, m.amount)) {
            Some(n) if *n > 0 => *n -= 1,
            _ => {
                let what = describe(&m.kind, &m.from, &m.to, token, m.amount);
                if token.is_none_or(|x| tokens.contains(x)) {
                    wrong.push(format!("the trace's reading of it lacks {what}"));
                } else {
                    left_out.push(what);
                }
            }
        }
    }
    left_out
}

/// A move touching a history the trace read, inside the blocks it read, must be in that
/// history itself; and the fee its sender paid, when the trace read the sender's native
/// history.
fn compare_histories(
    hash: &str,
    f: &TxFacts,
    histories: &[History],
    wrong: &mut Vec<String>,
    unsure: &mut Vec<String>,
) {
    let mut need: BTreeMap<(usize, MoveKey), usize> = BTreeMap::new();
    for m in f.moves.iter().filter(|m| m.amount > 0) {
        for (k, h) in histories.iter().enumerate() {
            if (m.from == h.address || m.to == h.address)
                && h.holds(&m.kind, m.token.as_deref())
                && (h.covers(f.block_height) || h.unsure(f.block_height))
            {
                let key = (
                    hash.to_string(),
                    kind_name(&m.kind),
                    m.from.clone(),
                    m.to.clone(),
                    m.token.clone(),
                    m.amount,
                );
                *need.entry((k, key)).or_default() += 1;
            }
        }
    }
    for ((k, key), n) in need {
        let h = &histories[k];
        if h.items.get(&key).copied().unwrap_or(0) < n {
            let what = describe(
                match key.1 {
                    "native" => &TransferKind::Native,
                    "internal" => &TransferKind::Internal,
                    _ => &TransferKind::Token,
                },
                &key.2,
                &key.3,
                key.4.as_deref(),
                key.5,
            );
            let unsure_here = h.unsure(f.block_height);
            if let Some(out) = lacking(h, f.block_height, wrong, unsure) {
                out.push(if unsure_here {
                    unsure_text(h, &what, f.block_height)
                } else {
                    format!(
                        "the history of {} read by the trace lacks {what}",
                        h.address
                    )
                });
            }
        }
    }
    // And the fee its sender paid, when the trace read the sender's native history.
    if let (Some(from), Some(fee)) = (&f.from, f.fee)
        && fee > 0
    {
        for h in histories {
            if &h.address == from && h.token.is_none() && !h.fees.contains(hash) {
                let unsure_here = h.unsure(f.block_height);
                if let Some(out) = lacking(h, f.block_height, wrong, unsure) {
                    out.push(if unsure_here {
                        unsure_text(h, &format!("its fee of {fee}"), f.block_height)
                    } else {
                        format!(
                            "the native history of {from} read by the trace lacks its fee of {fee}"
                        )
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::histories::histories;
    use super::super::ledger::*;
    use super::*;

    const INTERNAL: TransferKind = TransferKind::Internal;

    /// The same move with one thing changed at a time.
    fn others(m: &Move) -> Vec<Move> {
        let mut all = vec![m.clone(); 4];
        all[0].kind = TransferKind::Native;
        all[1].from = B.into();
        all[2].to = B.into();
        all[3].amount += 1;
        all
    }

    /// A failed transaction moves nothing but an OP Stack deposit's mint, exactly as the source
    /// lists it: anything else the trace shows moved in it is wrong.
    #[test]
    fn only_the_mint_itself_moves_in_a_failed_transaction() {
        let t = transfer(1, INTERNAL, ZERO, A, 50, 15);
        let mint = moved(&t);
        let claim = Claim {
            transfers: vec![&t],
            ..Default::default()
        };
        let wrong = |moves: Vec<Move>| {
            let mut f = facts(moves, 0);
            f.success = false;
            let mut wrong = Vec::new();
            compare_fees(&claim, &f, &mut wrong);
            wrong
        };
        assert!(wrong(vec![mint.clone()]).is_empty());
        for other in others(&mint) {
            assert_eq!(
                wrong(vec![other.clone()]),
                ["moved value, but the transaction failed"],
                "{other:?}"
            );
        }
    }

    /// A transfer the source does not see is confirmed by the paying contract's own record of
    /// that very payment, never by one of another amount, receiver, payer or asset, and one
    /// record confirms one transfer.
    #[test]
    fn a_delivery_confirms_its_own_transfer_only() {
        let t = transfer(1, INTERNAL, C, A, 50, 15);
        let confirmed = |claimed: &[&Transfer], delivered: Vec<Move>| {
            let mut f = facts(Vec::new(), 0);
            f.sees.internal = false;
            f.delivered = delivered;
            let claim = Claim {
                transfers: claimed.to_vec(),
                ..Default::default()
            };
            let mut wrong = Vec::new();
            let c = compare_transfers(&claim, &f, &mut wrong);
            assert!(wrong.is_empty());
            c
        };
        let record = moved(&t);
        assert_eq!(confirmed(&[&t], vec![record.clone()]), [true]);
        assert_eq!(confirmed(&[&t, &t], vec![record.clone()]), [true, false]);
        let mut in_token = record.clone();
        in_token.token = Some(TOKEN.into());
        for other in others(&record).into_iter().chain([in_token]) {
            assert_eq!(confirmed(&[&t], vec![other.clone()]), [false], "{other:?}");
        }
        let mut of_token = t.clone();
        of_token.asset.contract = Some(addr(TOKEN));
        assert_eq!(confirmed(&[&of_token], vec![record]), [false]);
    }

    /// What a history lacks is named by its kind and address; after the last block an older
    /// recording holds, it is said that when it arrived cannot be told, and is not wrong.
    #[test]
    fn what_a_history_lacks_is_named() {
        let unseen = transfer(1, INTERNAL, C, A, 50, 15);
        let f = facts(vec![moved(&unseen)], 0);
        let check = |last: u64| {
            let p = page(vec![transfer(2, INTERNAL, B, A, 1, last)], Vec::new());
            let rec = read(A, "", "", p);
            let c = compare(
                &hash(1),
                &Claim::default(),
                &f,
                &histories(&rec, 20),
                &BTreeSet::new(),
            );
            (c.wrong, c.unsure)
        };
        let what = format!("lacks internal {C} → {A} 50");
        let (wrong, unsure) = check(16);
        assert!(wrong.len() == 1 && wrong[0].contains(&what), "{wrong:?}");
        assert!(unsure.is_empty());
        let (wrong, unsure) = check(14);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(
            unsure.len() == 1
                && unsure[0].contains(&what)
                && unsure[0].contains("in block 15")
                && unsure[0].contains("cannot be told"),
            "{unsure:?}"
        );
    }
}
