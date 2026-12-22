//! Checking a recorded Ethereum or Tron trace against second sources (ADR-0015).
//!
//! For every transaction the trace read (as a transaction, or as a transfer or fee in an
//! address's history): its block, time, position, success, sender and fee, and every transfer
//! the trace used must be what each second source says; and every transfer a source sees in
//! it that touches an address whose history the trace read, in the asset it read and within
//! the blocks it read, must be in that history (a history missing a transfer replays wrong).
//! A fact is agreed when at least one second source confirms it and none contradicts it;
//! a fact no source can see stays not verified. The native coin a history states moved
//! between its address and something that is not an address (a Tron Bancor exchange,
//! ADR-0039) is checked the same way: each such movement must be what a source reads in its
//! transaction, and each one a source reads must be in the history.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::{AccountTx, FeePayment, Transfer, TransferKind, UnaddressedNative};
use ct_heuristics::account::contract_wallet;
use ct_trace::account::testing::AccountRecording;

use super::facts::{
    Activity, DepositFact, FactSource, HistoryFacts, ListedFee, Move, Span, TxFacts,
    UnaddressedFact,
};
use crate::answer::AnswerFacts;
use crate::report::{Finding, Progress, Severity, Tally, Verification};
use crate::second_try::{self, Failures};
use ct_trace::CheckStep;

/// What the trace's data says about one transaction.
#[derive(Default)]
struct Claim<'a> {
    tx: Option<&'a AccountTx>,
    transfers: Vec<&'a Transfer>,
    fees: Vec<&'a FeePayment>,
    /// Native movements without an address on the other side (ADR-0039), with the address
    /// whose history states them.
    unaddressed: Vec<(&'a str, &'a UnaddressedNative)>,
}

fn unaddressed_fact(address: &str, u: &UnaddressedNative) -> UnaddressedFact {
    UnaddressedFact {
        owner: address.to_string(),
        inflow: u.inflow,
        amount: u.amount,
    }
}

fn describe_unaddressed(u: &UnaddressedFact) -> String {
    format!(
        "{} of the native coin {} {} through something that is not an address",
        u.amount,
        if u.inflow { "to" } else { "from" },
        u.owner
    )
}

/// A transfer as content: transaction, kind, sender, receiver, token, amount.
type MoveKey = (String, &'static str, String, String, Option<String>, u128);

fn kind_name(k: &TransferKind) -> &'static str {
    match k {
        TransferKind::Native => "native",
        TransferKind::Internal => "internal",
        TransferKind::Token => "token",
    }
}

fn transfer_key(t: &Transfer) -> MoveKey {
    (
        t.tx_hash.clone(),
        kind_name(&t.kind),
        t.from.to_string(),
        t.to.to_string(),
        t.asset.contract.as_ref().map(|c| c.to_string()),
        t.amount.raw,
    )
}

/// An address's history of one asset that the trace read, the blocks it covers, and what
/// it holds: each history is replayed on its own, so each must be complete.
/// Ether found by the balance between two blocks (both included), net: in, less out.
type Unlisted = (u64, u64, i128);
/// A native movement without an address on the other side (ADR-0039): transaction, into the
/// address, amount.
type Stated = (String, bool, u128);

struct History {
    address: String,
    token: Option<String>,
    first: u64,
    /// The block up to which it holds every movement: for a history not read to its end, the
    /// block before its last (that block may continue on the next page); for one read to its
    /// end, how far its source had listed when the trace read it (its last page's
    /// `complete_to`, ADR-0088), or the last block it holds if that is later.
    reach: u64,
    /// Read to its end: a movement its source lists after `reach` arrived after the trace
    /// read it.
    ended: bool,
    /// Read to its end, but the recording does not say how far (made before ADR-0088, or the
    /// height could not be read): `reach` is only the last block it holds, and a movement
    /// after it up to this block (the tip the trace recorded as it ended) may have arrived
    /// before the trace read the history or after: that cannot be told.
    unsure_to: Option<u64>,
    items: HashMap<MoveKey, usize>,
    /// Transactions whose fee the history holds (native histories).
    fees: HashSet<String>,
    /// The fees it holds, by transaction (native histories).
    fee_amounts: HashMap<String, u128>,
    /// Ether the reader found by the balance but no list showed (rollups, ADR-0026): the
    /// blocks it changed within, and the amount, net (in, less out).
    unlisted: Vec<Unlisted>,
    /// The block of each transaction it holds a movement or fee of.
    blocks: HashMap<String, u64>,
    /// Native movements without an address on the other side it states (ADR-0039).
    unaddressed: HashSet<Stated>,
}

impl History {
    /// Whether it holds every movement of `block`.
    fn covers(&self, block: u64) -> bool {
        block >= self.first && block <= self.reach
    }

    /// Whether a movement of `block` it lacks may have arrived after it was read, in a
    /// recording that does not say when that was (see [`History::unsure_to`]).
    fn unsure(&self, block: u64) -> bool {
        block > self.reach && self.unsure_to.is_some_and(|u| block <= u)
    }

    /// Up to which block its source's list is compared with it: for a history read to its
    /// end, the tip the trace recorded (later movements are said as later), else its reach.
    fn listed_to(&self, tip: u64) -> u64 {
        if self.ended {
            tip.max(self.reach)
        } else {
            self.reach
        }
    }

    fn holds(&self, kind: &TransferKind, token: Option<&str>) -> bool {
        match kind {
            TransferKind::Token => self.token.as_deref() == token && token.is_some(),
            _ => self.token.is_none() && token.is_none(),
        }
    }
}

/// The histories the trace read. `tip`: the tip the trace recorded as it ended (a history
/// read to its end without its read height is unsure up to it).
fn histories(rec: &AccountRecording, tip: u64) -> Vec<History> {
    // Pages by (address, token): the lowest and highest block they hold, whether the first
    // page (from the address's first movement) was read, and whether the last page was the
    // end. Histories are read oldest first, page after page.
    type PageSpan = (Option<u64>, Option<u64>, bool, bool);
    // How far each history's last page says it was complete when read (ADR-0088): `None`
    // when a last page does not say.
    let mut read_to: HashMap<(String, String), Option<u64>> = HashMap::new();
    let mut by: BTreeMap<(String, String), PageSpan> = BTreeMap::new();
    let mut items: HashMap<(String, String), HashMap<MoveKey, usize>> = HashMap::new();
    let mut fees: HashMap<(String, String), HashSet<String>> = HashMap::new();
    let mut fee_amounts: HashMap<(String, String), HashMap<String, u128>> = HashMap::new();
    let mut unlisted: HashMap<(String, String), Vec<Unlisted>> = HashMap::new();
    let mut blocks: HashMap<(String, String), HashMap<String, u64>> = HashMap::new();
    let mut unaddressed: HashMap<(String, String), HashSet<Stated>> = HashMap::new();
    for (key, page) in &rec.history {
        let mut parts = key.splitn(3, '|');
        let (Some(a), Some(t), Some(cursor)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let id = (a.to_string(), t.to_string());
        let held = items.entry(id.clone()).or_default();
        for x in &page.transfers {
            *held.entry(transfer_key(x)).or_default() += 1;
        }
        fees.entry(id.clone())
            .or_default()
            .extend(page.fees.iter().map(|f| f.tx_hash.clone()));
        fee_amounts
            .entry(id.clone())
            .or_default()
            .extend(page.fees.iter().map(|f| (f.tx_hash.clone(), f.amount)));
        for u in &page.unlisted {
            let x = u.amount as i128;
            unlisted.entry(id.clone()).or_default().push((
                u.from_block,
                u.to_block,
                if u.inflow { x } else { -x },
            ));
        }
        unaddressed.entry(id.clone()).or_default().extend(
            page.unaddressed
                .iter()
                .map(|u| (u.tx_hash.clone(), u.inflow, u.amount)),
        );
        blocks.entry(id.clone()).or_default().extend(
            page.transfers
                .iter()
                .map(|t| (t.tx_hash.clone(), t.block_height))
                .chain(
                    page.fees
                        .iter()
                        .map(|f| (f.tx_hash.clone(), f.block_height)),
                ),
        );
        let e = by.entry(id).or_insert((None, None, false, false));
        if cursor.is_empty() {
            e.2 = true;
        }
        let heights = page
            .transfers
            .iter()
            .map(|t| t.block_height)
            .chain(page.fees.iter().map(|f| f.block_height))
            .chain(
                page.unlisted
                    .iter()
                    .flat_map(|u| [u.from_block, u.to_block]),
            )
            .chain(page.unaddressed.iter().map(|u| u.block_height));
        for h in heights {
            e.0 = Some(e.0.map_or(h, |x: u64| x.min(h)));
            e.1 = Some(e.1.map_or(h, |x: u64| x.max(h)));
        }
        if page.next.is_none() {
            e.3 = true;
            let stamp = page.complete_to;
            read_to
                .entry((a.to_string(), t.to_string()))
                .and_modify(|r| *r = r.zip(stamp).map(|(x, y)| x.min(y)))
                .or_insert(stamp);
        }
    }
    by.into_iter()
        .filter_map(|((a, t), (first, last, from_start, ended))| {
            let id = (a.clone(), t.clone());
            let stamp = read_to.remove(&id).flatten();
            let held = last.unwrap_or(0);
            let (reach, unsure_to) = match (ended, stamp) {
                // Not read to its end: the last block may continue on the next page.
                (false, _) => (held.saturating_sub(1), None),
                // Every movement up to how far its source had listed, and up to the last one
                // it holds (its source had listed that far when it was read).
                (true, Some(r)) => (r.max(held), None),
                (true, None) => (held, Some(tip)),
            };
            Some(History {
                items: items.remove(&id).unwrap_or_default(),
                fees: fees.remove(&id).unwrap_or_default(),
                fee_amounts: fee_amounts.remove(&id).unwrap_or_default(),
                unlisted: unlisted.remove(&id).unwrap_or_default(),
                blocks: blocks.remove(&id).unwrap_or_default(),
                unaddressed: unaddressed.remove(&id).unwrap_or_default(),
                address: a,
                token: (!t.is_empty()).then_some(t),
                // Read from the address's first movement: it covers everything before.
                first: if from_start { 0 } else { first? },
                reach,
                ended,
                unsure_to,
            })
        })
        .collect()
}

fn describe(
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

/// A deposit the trace read, in the form a source gives it.
fn deposit_fact(d: &ct_core::BridgeDeposit) -> DepositFact {
    let lower = |a: &ct_core::Address| a.as_str().to_ascii_lowercase();
    DepositFact {
        index: d.index,
        contract: lower(&d.contract),
        relay: d.relay.as_ref().map(lower),
        depositor: d.depositor.as_ref().map(lower),
        recipient: d.recipient.to_ascii_lowercase(),
        token: d.token.as_ref().map(lower),
        remote_token: d.remote_token.as_ref().map(|t| t.to_ascii_lowercase()),
        amount: d.amount,
        fee: d.fee.stated,
        fee_unstated: d.fee.unstated,
        refund_to: d.fee.refund_to.as_ref().map(|r| r.to_ascii_lowercase()),
        withdrawal: d.withdrawal.as_ref().map(withdrawal_fact),
        chain_id: d.to_chain.as_ref().map(|c| c.id),
        chain_contract: d
            .to_chain
            .as_ref()
            .and_then(|c| c.contract.as_ref())
            .map(lower),
        asks_swap: d.protocol == ct_core::BridgeProtocol::SynapseAndSwap,
        swap: d.swap.as_ref().map(|s| super::facts::SwapFact {
            indexes: s.indexes,
            min_out: s.min_out.clone(),
            deadline: s.deadline.clone(),
        }),
        wormhole_numbering: d
            .to_chain
            .as_ref()
            .is_some_and(|c| c.numbering == ct_core::ChainNumbering::Wormhole),
        wormhole: d.wormhole.as_ref().map(|w| super::facts::WormholeFact {
            sequence: w.sequence,
            with_payload: d.protocol == ct_core::BridgeProtocol::WormholeWithPayload,
            amount: w.amount,
            fee: w.fee,
            decimals: w.decimals,
            origin: w
                .origin
                .as_ref()
                .map(|o| (o.chain, o.address.to_ascii_lowercase())),
            payload: w
                .payload
                .as_ref()
                .map(|p| (p.len, p.keccak.to_ascii_lowercase())),
            message_fee: w.message_fee,
        }),
    }
}

pub(crate) fn withdrawal_fact(w: &ct_core::WithdrawalRef) -> super::facts::WithdrawalFact {
    super::facts::WithdrawalFact {
        contract: w.contract.to_ascii_lowercase(),
        id: w.id.to_ascii_lowercase(),
        message: w.message.as_ref().map(|m| m.to_ascii_lowercase()),
    }
}

fn describe_deposit(d: &DepositFact) -> String {
    let what = match &d.withdrawal {
        Some(w) => format!(
            "a withdrawal (known on Ethereum to {} as {})",
            w.contract, w.id
        ),
        None => "a bridge deposit".into(),
    };
    let fee = match (d.fee, d.fee_unstated) {
        (Some(f), _) => format!(
            " (and a fee of {f}{})",
            d.refund_to
                .as_ref()
                .map(|r| format!(", unused refunded to {r}"))
                .unwrap_or_default()
        ),
        (None, true) => " (and a fee it does not state)".into(),
        (None, false) => String::new(),
    };
    let chain = match (d.chain_id, &d.chain_contract) {
        (Some(id), Some(c)) => format!(" into chain {id} (whose contract {c} names the recipient)"),
        (Some(id), None) => format!(" into chain {id}"),
        _ => String::new(),
    };
    let by = d
        .depositor
        .as_ref()
        .map(|a| format!(" by {a}"))
        .unwrap_or_else(|| " (no depositor named)".into());
    let chain = match &d.wormhole {
        Some(w) => format!(
            "{} in Wormhole's numbering; Wormhole message {}{}: {} and {} in its units at {} \
             decimals{}{}, the core's message fee {}",
            chain,
            w.sequence,
            if w.with_payload { " with payload" } else { "" },
            w.amount,
            w.fee,
            w.decimals,
            w.origin
                .as_ref()
                .map(|(c, a)| format!(", wrapped from chain {c} token {a}"))
                .unwrap_or_default(),
            w.payload
                .as_ref()
                .map(|(n, k)| format!(", payload of {n} bytes keccak {k}"))
                .unwrap_or_default(),
            w.message_fee
                .map(|f| f.to_string())
                .unwrap_or_else(|| "not read the same before and after the block".into())
        ),
        None if d.wormhole_numbering => format!("{chain} in Wormhole's numbering"),
        None => chain,
    };
    format!(
        "{what} (log {}, contract {}) of {}{}{fee}{by} for {}{chain}",
        d.index,
        d.contract,
        d.amount,
        d.token
            .as_ref()
            .map(|t| format!(" of {t}"))
            .unwrap_or_default(),
        d.recipient
    )
}

/// How one source's view compares with the claim: contradictions, and which claimed
/// transfers it confirmed.
/// What is wrong, which claimed transfers the source confirms, and what a history read to
/// its end lacks where an older recording cannot tell whether it arrived before the trace
/// read it (ADR-0088).
fn compare(
    hash: &str,
    claim: &Claim<'_>,
    f: &TxFacts,
    histories: &[History],
) -> (Vec<String>, Vec<bool>, Vec<String>) {
    let mut wrong = Vec::new();
    let mut unsure = Vec::new();
    compare_place(claim, f, &mut wrong);
    compare_tx(claim, f, &mut wrong);
    compare_deposits(claim, f, &mut wrong);
    compare_unaddressed(hash, claim, f, histories, &mut wrong, &mut unsure);
    compare_fees(claim, f, &mut wrong);
    let confirmed = compare_transfers(claim, f, &mut wrong);
    compare_histories(hash, f, histories, &mut wrong, &mut unsure);
    (wrong, confirmed, unsure)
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
        "the history of {} read by the trace lacks {what}, in block {block}: after the last movement it holds (block {}) and before the tip the trace recorded as it ended; this recording was made before ChainTrail kept how far each history was read, so whether it arrived before the trace read the address cannot be told",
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
/// within its blocks, is stated there.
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
                "fee {} (source: {})",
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

/// Check everything a recorded account trace read against `sources` (each a second source,
/// independent of the one the trace used).
pub async fn verify_account_recording(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
) -> Verification {
    let never = AtomicBool::new(false);
    verify_account_recording_stoppable(rec, sources, verified_at, progress, &never).await
}

/// [`verify_account_recording`] that ends early when `stop` is set: what was not checked
/// by then is a gap, so the result does not pass.
pub async fn verify_account_recording_stoppable(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
) -> Verification {
    verify_account_recording_with(rec, sources, verified_at, progress, stop, None).await
}

/// [`verify_account_recording_stoppable`], of every fact (`answer` `None`) or only of those
/// the answer rests on (the quick check, ADR-0093: its transactions and addresses, checked as
/// the full check checks them; no whole history, no balance at a block, and the result says it
/// is a quick check).
pub async fn verify_account_recording_with(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    verified_at: u64,
    progress: &mut (dyn FnMut(Progress) + Send),
    stop: &AtomicBool,
    answer: Option<&AnswerFacts>,
) -> Verification {
    let failures = Failures::default();
    let watched = second_try::watch(sources, &failures);
    let sources: Vec<&dyn FactSource> = watched.iter().map(|s| s as &dyn FactSource).collect();
    let sources = sources.as_slice();
    let chain = rec.chain.unwrap_or(ct_core::Chain::Ethereum);
    let plan = Plan::of(rec, answer);
    let Plan {
        claims,
        histories,
        accounts,
        balances,
        tip,
        floor,
        ..
    } = &plan;
    let (tip, floor) = (*tip, *floor);
    let checked_histories: &[History] = if answer.is_some() { &[] } else { histories };
    let total = claims.len() + accounts.len() + checked_histories.len() + balances.len();
    let mut run = AccountRun {
        rec,
        progress,
        stop,
        stopped: false,
        failures: &failures,
        held: Vec::new(),
        relisted: HashSet::new(),
        activity: AskedFor::default(),
        balance_checked: false,
        listed_any: false,
        unlisted: Vec::new(),
        done: 0,
        total,
        work_done: 0,
        work_total: 0,
        out: Verification {
            chain,
            // Sources that can check something here: not the one the trace read everything
            // from.
            sources: sources
                .iter()
                .map(|s| s.name().to_string())
                .filter(|n| !(*n == tx_source(rec) && *n == history_source(rec)))
                .collect(),
            verified_at,
            trace_tip: None,
            transactions: Tally::default(),
            spends: Tally::default(),
            addresses: Tally::default(),
            findings: Vec::new(),
            histories: Tally::default(),
            gaps: Vec::new(),
            notes: Vec::new(),
            requests: None,
            remade: None,
            scope: if answer.is_some() {
                crate::report::CheckScope::Answer
            } else {
                crate::report::CheckScope::All
            },
        },
    };
    run.out
        .gaps
        .extend(answer.and_then(|a| a.not_kept(claims_of(rec).keys())));
    if rec.tip_height.is_none() {
        run.out.gaps.push(format!(
            "this recording has no chain tip: whole histories and activity counts were checked up to block {floor}, the highest it holds, not to the tip the trace ended at"
        ));
    }
    let times = block_times(rec);

    // Transactions, contract flags and counts are checked against sources other than the
    // one the trace read them from (that would only compare a source with itself).
    let tx_from = tx_source(rec);
    let fact_sources: Vec<&dyn FactSource> = sources
        .iter()
        .copied()
        .filter(|s| s.name() != tx_from)
        .collect();
    // Histories against sources other than the one the trace read them from.
    let read_from = history_source(rec);
    let listers: Vec<&dyn FactSource> = sources
        .iter()
        .copied()
        .filter(|s| s.name() != read_from)
        .collect();
    if rec.chain == Some(ct_core::Chain::Tron)
        && ((rec.tx_sources.is_none() && !rec.txs.is_empty())
            || (rec.account_sources.is_none() && !rec.accounts.is_empty()))
    {
        run.out.gaps.push(UNRECORDED_ANSWERERS.into());
    }
    run.work_total = plan.work();
    // Said before the first request: how many facts there are to check (review 5).
    run.report(CheckStep::Histories);
    // Each history listed once, before the transactions: the same lists judge the histories
    // and confirm the transactions whose every row they hold (ADR-0093).
    let mut lists = run
        .list_histories(checked_histories, &listers, tip, &times)
        .await;
    if claims.values().any(|c| plan.by_list(c)) {
        run.list_again(checked_histories, &listers, &mut lists)
            .await;
    }
    let dating = plan.dating();
    let dated_from = run.work_done;
    let settled = if run.should_stop() {
        Settled::default()
    } else {
        settle_by_lists(
            &mut run,
            claims,
            checked_histories,
            &listers,
            &lists,
            sources,
            dating,
        )
        .await
    };
    run.work_done = dated_from + dating;
    // What the lists did not confirm is checked one transaction at a time, as before; what they
    // confirmed though the plan did not count on it is done.
    let (counted_on, confirmed): (Vec<bool>, Vec<bool>) = claims
        .iter()
        .map(|(h, c)| (plan.by_list(c), settled.hashes.contains(h.as_str())))
        .unzip();
    let count = |on: bool, by_lists: bool| {
        let both = counted_on.iter().zip(&confirmed);
        both.filter(|(o, c)| **o == on && **c == by_lists).count() as u64 * TX_WORK
    };
    run.work_total += count(true, false);
    run.worked(count(false, true));
    run.report(CheckStep::Transactions);
    let asked = Asked {
        histories,
        fact_sources: &fact_sources,
        listers: &listers,
        tx_from: &tx_from,
        tip,
    };
    run.check_transactions(claims, &asked, &settled).await;
    run.check_addresses(accounts, &asked).await;
    run.check_balances(balances, &asked).await;
    run.check_histories(checked_histories, &asked, lists).await;
    run.second_try(&asked).await;
    run.gaps(!balances.is_empty(), checked_histories.len());
    if let Some(note) = settled.note() {
        run.out.notes.push(note);
    }
    run.finish()
}

/// Work units (about one request each, ADR-0093) of a transaction checked on its own: one or
/// two requests to each of two sources.
const TX_WORK: u64 = 3;
/// Of a balance read at a block (two blocks' balances).
const BALANCE_WORK: u64 = 2;
/// Rows of a list one request returns (Tronscan's page, the smallest of the lists used).
const LIST_ROWS: u64 = 50;
/// Rows a count reads with one request (TronGrid's `/v1` page).
const COUNT_ROWS: u64 = 200;
/// Movements counted between two reports of a count's progress (a busy address's count takes
/// minutes: its progress is said as it goes, ADR-0093).
const COUNT_STEP: u64 = 1_000;

/// Blocks dated with one header read, about (592 headers dated 2,109 blocks, ADR-0093).
const BLOCKS_A_HEADER: usize = 4;
/// Blocks asked to be dated at once: the dating's progress is said between two such lots.
const BLOCKS_AT_ONCE: usize = 200;

/// The work of dating blocks from their headers.
fn dating_work(blocks: usize) -> u64 {
    blocks.div_ceil(BLOCKS_A_HEADER) as u64
}

/// The work of listing a history: its rows a page at a time, and its window's ends.
fn list_work(h: &History) -> u64 {
    let rows: usize = h.items.values().sum::<usize>() + h.fees.len();
    rows as u64 / LIST_ROWS + 2
}

/// The work of an address's facts: its contract check, and its activity counted as far as the
/// busy-wallet bands need (up to [`BUSY_HIGH`] of each kind), from what it recorded.
fn account_work(a: &ct_core::AccountSummary) -> u64 {
    let rows = (a.tx_count + a.token_transfer_count).min(2 * BUSY_HIGH);
    1 + rows / COUNT_ROWS + 2
}

/// What a check goes through, known from the recording before the first request.
struct Plan<'r> {
    chain: ct_core::Chain,
    /// The answer only (ADR-0093): no history is listed, no balance read.
    quick: bool,
    claims: BTreeMap<String, Claim<'r>>,
    /// Every history the trace read: a transaction's moves are compared with them in a check of
    /// the answer too, which does not list them.
    histories: Vec<History>,
    accounts: Vec<(&'r String, &'r ct_core::AccountSummary)>,
    balances: Vec<(&'r String, &'r String)>,
    /// The tip the trace ended at: histories read to their end are listed up to it (what
    /// arrived after the trace read them is said as such, ADR-0088), and activity counts are
    /// checked up to it. Without one (older recordings), `floor`, and the rest is a gap.
    tip: u64,
    /// The highest block the recording holds.
    floor: u64,
}

impl<'r> Plan<'r> {
    fn of(rec: &'r AccountRecording, answer: Option<&AnswerFacts>) -> Self {
        let floor = highest_block(rec);
        let tip = rec.tip_height.unwrap_or(floor);
        let mut plan = Plan {
            chain: rec.chain.unwrap_or(ct_core::Chain::Ethereum),
            quick: answer.is_some(),
            claims: claims_of(rec),
            histories: histories(rec, tip),
            accounts: rec.accounts.iter().collect(),
            balances: rec.balances.iter().collect(),
            tip,
            floor,
        };
        if let Some(a) = answer {
            let keys = a.keys();
            plan.claims.retain(|hash, _| keys.tx(hash));
            plan.accounts.retain(|(address, _)| keys.address(address));
            plan.balances.clear();
        }
        plan
    }

    /// Whether the history lists may confirm this transaction (ADR-0093): Tron's, whose blocks
    /// another source dates. On the other chains each is checked on its own.
    fn by_list(&self, c: &Claim<'_>) -> bool {
        self.chain == ct_core::Chain::Tron
            && !self.quick
            && !self.histories.is_empty()
            && c.tx.is_none()
            && c.unaddressed.is_empty()
            && (!c.transfers.is_empty() || !c.fees.is_empty())
    }

    /// The work of dating those transactions' blocks.
    fn dating(&self) -> u64 {
        let blocks: BTreeSet<u64> = self
            .claims
            .values()
            .filter(|c| self.by_list(c))
            .flat_map(|c| {
                let moves = c.transfers.iter().map(|t| t.block_height);
                moves.chain(c.fees.iter().map(|f| f.block_height))
            })
            .collect();
        dating_work(blocks.len())
    }

    /// The work ahead, about one request a unit: a transaction a list may confirm counts as
    /// free until the lists say otherwise.
    fn work(&self) -> u64 {
        let lists: u64 = if self.quick {
            0
        } else {
            self.histories.iter().map(list_work).sum()
        };
        let alone = self.claims.values().filter(|c| !self.by_list(c)).count();
        lists
            + self.dating()
            + alone as u64 * TX_WORK
            + self
                .accounts
                .iter()
                .map(|(_, a)| account_work(a))
                .sum::<u64>()
            + self.balances.len() as u64 * BALANCE_WORK
    }
}

/// The work of checking `rec` (all of it, or the facts `answer` names), in about one request a
/// unit: known before the first is sent. What the lists turn out not to confirm adds to it.
pub fn work(rec: &AccountRecording, answer: Option<&AnswerFacts>) -> u64 {
    Plan::of(rec, answer).work()
}

/// Transactions the history lists confirm, row by row (ADR-0093), and by which sources.
#[derive(Default)]
struct Settled {
    hashes: HashSet<String>,
    /// The sources whose lists confirmed them, and those that dated their blocks.
    listed_by: BTreeSet<String>,
    dated_by: BTreeSet<String>,
}

impl Settled {
    /// What the check says of how these were confirmed, beside its result.
    fn note(&self) -> Option<String> {
        let n = self.hashes.len();
        (n > 0).then(|| {
            format!(
                "{n} transaction{} the trace read only in address histories {} confirmed by the lists {} gives of those histories (every transfer and fee the trace read in {}: its transaction, ends, asset, amount, block and time), with {} block{} dated by {}, instead of one transaction at a time",
                if n == 1 { "" } else { "s" },
                if n == 1 { "was" } else { "were" },
                self.listed_by.iter().cloned().collect::<Vec<_>>().join(" and "),
                if n == 1 { "it" } else { "each" },
                if n == 1 { "its" } else { "their" },
                if n == 1 { "" } else { "s" },
                self.dated_by.iter().cloned().collect::<Vec<_>>().join(" and "),
            )
        })
    }
}

/// The transactions whose every fact a history list confirms (ADR-0093): a transaction the
/// trace read only in histories (never whole, nothing moved through something that is not an
/// address), every transfer of which one list of one source holds as often (same transaction,
/// kind, ends, asset, amount, block and time), every fee of which the same source lists as its
/// payer's (amount, block, time), and every block of which another source dates at that time
/// from the chain's block headers. Only where every history the trace read was listed whole by
/// a source (so a transaction's other movements touching a history are checked by that
/// history's list, as the check of the transaction would) — else none, and each is checked on
/// its own. Never a source excluded from checking that transaction.
///
/// The blocks are dated a lot at a time, the work of each said in `run` (`dating` in all).
async fn settle_by_lists(
    run: &mut AccountRun<'_, '_>,
    claims: &BTreeMap<String, Claim<'_>>,
    histories: &[History],
    listers: &[&dyn FactSource],
    lists: &[(Option<Span>, Vec<ListAnswer>)],
    sources: &[&dyn FactSource],
    dating: u64,
) -> Settled {
    let rec = run.rec;
    let mut out = Settled::default();
    let whole = histories.len() == lists.len()
        && lists
            .iter()
            .all(|(span, answers)| span.is_none() || answers.iter().any(|a| a.is_ok()));
    if histories.is_empty() || !whole {
        return out;
    }
    // Rows and fees by transaction: (history, source, row).
    let mut rows: HashMap<&str, Vec<(usize, usize, &super::facts::Listed)>> = HashMap::new();
    let mut fees: HashMap<&str, Vec<(usize, usize, &ListedFee)>> = HashMap::new();
    for (hi, (_, answers)) in lists.iter().enumerate() {
        for (si, a) in answers.iter().enumerate() {
            let Ok(f) = a else { continue };
            for l in &f.moves {
                rows.entry(l.tx_hash.as_str())
                    .or_default()
                    .push((hi, si, l));
            }
            if f.sees_fees {
                for x in &f.fees {
                    fees.entry(x.tx_hash.as_str())
                        .or_default()
                        .push((hi, si, x));
                }
            }
        }
    }
    // Candidates: by which source's lists, and their blocks with the times the trace read.
    let mut candidates: Vec<(&str, usize, BTreeMap<u64, u64>)> = Vec::new();
    for (hash, c) in claims {
        if c.tx.is_some()
            || !c.unaddressed.is_empty()
            || (c.transfers.is_empty() && c.fees.is_empty())
        {
            continue;
        }
        let allowed = tx_checkers(rec, listers, hash);
        let here = rows.get(hash.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        let paid = fees.get(hash.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        for (si, s) in listers.iter().enumerate() {
            if !allowed.iter().any(|a| a.name() == s.name()) {
                continue;
            }
            if let Some(blocks) = listed_whole(c, histories, si, here, paid) {
                candidates.push((hash.as_str(), si, blocks));
                break;
            }
        }
    }
    // Each block dated by a source other than the one whose lists hold its rows.
    let mut dated: HashMap<(usize, u64), (u64, String)> = HashMap::new();
    let mut dating_left = dating;
    for d in sources {
        let wanted: BTreeSet<u64> = candidates
            .iter()
            .filter(|(_, si, _)| listers[*si].name() != d.name())
            .flat_map(|(_, si, blocks)| {
                blocks
                    .keys()
                    .filter(|b| !dated.contains_key(&(*si, **b)))
                    .copied()
                    .collect::<Vec<_>>()
            })
            .collect();
        if wanted.is_empty() {
            continue;
        }
        let wanted: Vec<u64> = wanted.into_iter().collect();
        let mut times: BTreeMap<u64, u64> = BTreeMap::new();
        for lot in wanted.chunks(BLOCKS_AT_ONCE) {
            if run.should_stop() {
                break;
            }
            // A lot not dated: its transactions are checked on their own.
            let Ok(t) = d.block_times(&lot.iter().copied().collect()).await else {
                break;
            };
            times.extend(t);
            let units = dating_work(lot.len()).min(dating_left);
            dating_left -= units;
            run.worked(units);
            run.report(CheckStep::Transactions);
        }
        for (_, si, blocks) in &candidates {
            if listers[*si].name() == d.name() {
                continue;
            }
            for b in blocks.keys() {
                if let Some(t) = times.get(b) {
                    dated
                        .entry((*si, *b))
                        .or_insert_with(|| (*t, d.name().to_string()));
                }
            }
        }
    }
    for (hash, si, blocks) in candidates {
        let by: Option<Vec<&str>> = blocks
            .iter()
            .map(|(b, t)| match dated.get(&(si, *b)) {
                Some((time, name)) if time == t => Some(name.as_str()),
                _ => None,
            })
            .collect();
        if let Some(by) = by {
            out.hashes.insert(hash.to_string());
            out.listed_by.insert(listers[si].name().to_string());
            out.dated_by.extend(by.into_iter().map(str::to_string));
        }
    }
    out
}

/// Whether source `si`'s lists hold every transfer and fee of a claim (see
/// [`settle_by_lists`]); its blocks with the times the trace read, when they do.
fn listed_whole(
    c: &Claim<'_>,
    histories: &[History],
    si: usize,
    rows: &[(usize, usize, &super::facts::Listed)],
    fees: &[(usize, usize, &ListedFee)],
) -> Option<BTreeMap<u64, u64>> {
    let mut blocks: BTreeMap<u64, u64> = BTreeMap::new();
    let mut place = |block: u64, time: u64| match blocks.insert(block, time) {
        Some(t) if t != time => None,
        _ => Some(()),
    };
    // Transfers by content, block and time: as many in one list as the claim holds.
    let mut want: BTreeMap<(MoveKey, u64, u64), usize> = BTreeMap::new();
    for t in &c.transfers {
        *want
            .entry((transfer_key(t), t.block_height, t.time))
            .or_default() += 1;
    }
    for ((key, block, time), n) in &want {
        let found = (0..histories.len()).any(|hi| {
            rows.iter()
                .filter(|(h, s, l)| {
                    *h == hi
                        && *s == si
                        && l.block == *block
                        && l.time == Some(*time)
                        && move_matches(
                            &l.m,
                            &kind_of(key.1),
                            &key.2,
                            &key.3,
                            key.4.as_deref(),
                            key.5,
                        )
                })
                .count()
                >= *n
        });
        if !found {
            return None;
        }
        place(*block, *time)?;
    }
    for f in &c.fees {
        let found = fees.iter().any(|(hi, s, x)| {
            *s == si
                && histories[*hi].token.is_none()
                && histories[*hi].address == f.payer.as_str()
                && x.amount == f.amount
                && x.block == f.block_height
                && x.time == Some(f.time)
        });
        if !found {
            return None;
        }
        place(f.block_height, f.time)?;
    }
    Some(blocks)
}

/// A transfer kind from its name in a [`MoveKey`].
fn kind_of(name: &str) -> TransferKind {
    match name {
        "native" => TransferKind::Native,
        "internal" => TransferKind::Internal,
        _ => TransferKind::Token,
    }
}

/// What the trace's data says about each transaction it read, by hash: the transaction read
/// whole, and the transfers, fees and movements without an address that its histories show.
fn claims_of(rec: &AccountRecording) -> BTreeMap<String, Claim<'_>> {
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

/// The block a claim names first (a transfer's, a fee's, a movement's, or the transaction's).
fn block_of(claim: &Claim<'_>) -> Option<u64> {
    claim
        .transfers
        .first()
        .map(|t| t.block_height)
        .or_else(|| claim.fees.first().map(|f| f.block_height))
        .or_else(|| claim.unaddressed.first().map(|(_, u)| u.block_height))
        .or_else(|| claim.tx.and_then(|t| t.block.as_ref().map(|b| b.height)))
}

/// The sources that may check one transaction: never the one that answered the trace for it
/// (a fallback's, when the first failed: audit LA-5).
fn tx_checkers<'s>(
    rec: &AccountRecording,
    sources: &[&'s dyn FactSource],
    hash: &str,
) -> Vec<&'s dyn FactSource> {
    let by = answered_tx(rec, hash);
    sources
        .iter()
        .copied()
        .filter(|s| by.is_none_or(|b| !same_service(s.name(), b, FactKind::Transaction)))
        .collect()
}

/// One run of the checks on an account recording: what is found so far, and the progress
/// every step reports as it goes.
struct AccountRun<'r, 'p> {
    rec: &'r AccountRecording,
    failures: &'p Failures,
    /// Facts left unverified while a source refused for the moment: asked once more at the end.
    held: Vec<Held<'p>>,
    /// The histories (by place) whose lists had their second try before the transactions.
    relisted: HashSet<usize>,
    /// What the gaps say of whole kinds of fact, told at the end ([`AccountRun::gaps`]).
    activity: AskedFor,
    balance_checked: bool,
    listed_any: bool,
    unlisted: Vec<String>,
    progress: &'p mut (dyn FnMut(Progress) + Send),
    stop: &'r AtomicBool,
    /// The user stopped the run: what was not checked by then is a gap.
    stopped: bool,
    /// Facts checked so far, of `total`.
    done: usize,
    total: usize,
    /// Work done so far, of `work_total`, in about one request a unit (ADR-0093).
    work_done: u64,
    work_total: u64,
    out: Verification,
}

/// Whether an address's activity needed counting, and whether a source counted it.
#[derive(Default)]
struct AskedFor {
    needed: bool,
    counted: bool,
}

/// The sources a run asks, and what it compares them with.
struct Asked<'a> {
    histories: &'a [History],
    /// For transactions, addresses and balances.
    fact_sources: &'a [&'a dyn FactSource],
    /// For whole histories.
    listers: &'a [&'a dyn FactSource],
    tx_from: &'a str,
    tip: u64,
}

/// One fact, as it is asked again.
#[derive(Clone, Copy)]
enum Fact<'p> {
    Tx(&'p str, &'p Claim<'p>),
    Address(&'p str, &'p ct_core::AccountSummary),
    Balance(&'p str, &'p str),
    History(&'p History),
}

impl Fact<'_> {
    fn work(&self) -> u64 {
        match self {
            Fact::Tx(..) => TX_WORK,
            Fact::Address(_, a) => account_work(a),
            Fact::Balance(..) => BALANCE_WORK,
            Fact::History(h) => list_work(h),
        }
    }
}

/// Where a run's outcome stood before a fact was checked.
struct Mark {
    transactions: Tally,
    addresses: Tally,
    histories: Tally,
    findings: usize,
    failures: usize,
}

/// A fact held back for a second try, with what the first one found: that stands where there is
/// no second.
struct Held<'p> {
    fact: Fact<'p>,
    transactions: Tally,
    addresses: Tally,
    histories: Tally,
    findings: Vec<Finding>,
}

/// What the sources said about one transaction.
struct TxAnswers {
    agree: Vec<String>,
    contra: Vec<(String, Vec<String>)>,
    unavailable: Vec<String>,
    /// Which claimed transfers an agreeing source confirmed.
    confirmed: Vec<bool>,
    /// Whether an agreeing source read its native movements without an address on the
    /// other side (ADR-0039).
    unaddressed_read: bool,
    /// Whether TronGrid's node API agreed on a transaction TronGrid's reader gave: only its
    /// raw-byte proof is its own (owner decision of 2026-12-18 on the audit's open item).
    node_only_raw: bool,
    /// What a history read to its end lacks where an older recording cannot tell whether it
    /// arrived before the trace read it (ADR-0088), from the agreeing sources.
    unsure: Vec<String>,
}

impl TxAnswers {
    /// Each source's answer compared with the claim.
    fn collect(
        hash: &str,
        claim: &Claim<'_>,
        sources: &[&dyn FactSource],
        answer: Vec<ct_providers::Result<Option<TxFacts>>>,
        histories: &[History],
        read_by: &str,
    ) -> Self {
        let mut a = TxAnswers {
            agree: Vec::new(),
            contra: Vec::new(),
            unavailable: Vec::new(),
            confirmed: vec![false; claim.transfers.len()],
            unaddressed_read: claim.unaddressed.is_empty(),
            node_only_raw: false,
            unsure: Vec::new(),
        };
        for (s, got) in sources.iter().zip(answer) {
            match got {
                Ok(Some(f)) => {
                    let (wrong, ok, unsure) = compare(hash, claim, &f, histories);
                    if wrong.is_empty() {
                        for u in unsure {
                            if !a.unsure.contains(&u) {
                                a.unsure.push(u);
                            }
                        }
                    }
                    if wrong.is_empty() && raw_bytes_only(s.name(), read_by) {
                        a.node_only_raw = true;
                        for ((c, o), t) in a.confirmed.iter_mut().zip(ok).zip(&claim.transfers) {
                            *c |= o && t.kind == TransferKind::Native;
                        }
                    } else if wrong.is_empty() {
                        a.unaddressed_read |= f.unaddressed.is_some();
                        a.agree.push(s.name().to_string());
                        for (c, o) in a.confirmed.iter_mut().zip(ok) {
                            *c |= o;
                        }
                    } else {
                        a.contra.push((s.name().to_string(), wrong));
                    }
                }
                Ok(None) => {
                    a.contra
                        .push((s.name().to_string(), vec!["no such transaction".into()]));
                }
                Err(e) => a.unavailable.push(e.to_string()),
            }
        }
        a
    }

    /// The contradicting sources and what each found wrong.
    fn contra_text(&self) -> String {
        self.contra
            .iter()
            .map(|(n, w)| format!("{n}: {}", w.join("; ")))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// No other source contradicts it and at least one agrees.
    fn agreed(&self) -> bool {
        self.contra.is_empty() && !self.agree.is_empty()
    }
}

impl<'p> AccountRun<'_, 'p> {
    /// The outcome so far, before a fact is checked.
    fn mark(&self) -> Mark {
        Mark {
            transactions: self.out.transactions,
            addresses: self.out.addresses,
            histories: self.out.histories,
            findings: self.out.findings.len(),
            failures: self.failures.count(),
        }
    }

    /// Whether the fact checked since `m` was left unverified (never found wrong) while a source
    /// refused for the moment or gave no answer.
    fn passing(&self, m: &Mark) -> bool {
        let found = &self.out.findings[m.findings..];
        self.failures.count() > m.failures
            && found.iter().any(|f| f.severity == Severity::Unverified)
            && !found.iter().any(|f| f.severity == Severity::Mismatch)
    }

    /// Ends the fact checked since `m`: its outcome stands, or it is held back for its second
    /// try, its outcome taken out of the result until then.
    fn settle(&mut self, m: &Mark, fact: Fact<'p>) {
        if !self.passing(m) {
            self.done += 1;
            return;
        }
        self.held.push(Held {
            fact,
            transactions: self.out.transactions.since(&m.transactions),
            addresses: self.out.addresses.since(&m.addresses),
            histories: self.out.histories.since(&m.histories),
            findings: self.out.findings.split_off(m.findings),
        });
        self.out.transactions = m.transactions;
        self.out.addresses = m.addresses;
        self.out.histories = m.histories;
    }

    /// The facts held back, asked once more after a pause (ADR-0093, addendum of 2026-12-21):
    /// what each finds now is its outcome, whatever it is. One not asked again (stopped, or the
    /// source still fails) keeps what the first try found.
    async fn second_try(&mut self, asked: &Asked<'_>) {
        let held = std::mem::take(&mut self.held);
        if held.is_empty() {
            return;
        }
        if !self.should_stop() {
            self.work_total += held.iter().map(|h| h.fact.work()).sum::<u64>();
            self.report(CheckStep::SecondTry);
            second_try::pause(self.stop).await;
        }
        let mut failed_in_a_row = 0;
        for h in held {
            if self.should_stop() || failed_in_a_row >= second_try::GIVE_UP_AFTER {
                self.out.transactions.add(&h.transactions);
                self.out.addresses.add(&h.addresses);
                self.out.histories.add(&h.histories);
                self.out.findings.extend(h.findings);
            } else {
                let m = self.mark();
                let until = self.work_done + h.fact.work();
                match h.fact {
                    Fact::Tx(hash, claim) => {
                        let block = block_of(claim);
                        let answer = futures_util::future::join_all(
                            tx_checkers(self.rec, asked.fact_sources, hash)
                                .into_iter()
                                .map(|s| s.tx(hash, block)),
                        )
                        .await;
                        self.check_tx(hash, claim, answer, asked).await;
                    }
                    Fact::Address(address, a) => self.check_address(address, a, asked).await,
                    Fact::Balance(key, read) => {
                        self.balance_checked |=
                            self.check_balance(key, read, asked.fact_sources).await;
                    }
                    Fact::History(h) => {
                        let span = history_span(h, asked.tip, &block_times(self.rec));
                        let listed = list_history(h, asked.listers, span).await;
                        self.check_history(h, asked, listed, span).await;
                    }
                }
                failed_in_a_row = if self.passing(&m) {
                    failed_in_a_row + 1
                } else {
                    0
                };
                self.work_done = self.work_done.max(until);
            }
            self.done += 1;
            self.report(CheckStep::SecondTry);
        }
    }

    /// The histories a source did not list for a passing reason, asked for once more after a
    /// pause, before the transactions: one list missing would have every transaction the lists
    /// confirm checked on its own, thousands of requests instead of one page. This is their
    /// second try: none follows at the end.
    async fn list_again(
        &mut self,
        histories: &[History],
        listers: &[&dyn FactSource],
        lists: &mut [(Option<Span>, Vec<ListAnswer>)],
    ) {
        let failed = |answers: &[ListAnswer]| {
            answers
                .iter()
                .any(|a| a.as_ref().is_err_and(|e| e.is_transient()))
        };
        let again: Vec<usize> = (0..lists.len().min(histories.len()))
            .filter(|i| failed(&lists[*i].1))
            .collect();
        if again.is_empty() || self.should_stop() {
            return;
        }
        self.relisted = again.iter().copied().collect();
        self.work_total += again.iter().map(|i| list_work(&histories[*i])).sum::<u64>();
        self.report(CheckStep::SecondTry);
        second_try::pause(self.stop).await;
        let mut failed_in_a_row = 0;
        for i in again {
            if !self.should_stop() && failed_in_a_row < second_try::GIVE_UP_AFTER {
                let answers = list_history(&histories[i], listers, lists[i].0).await;
                failed_in_a_row = if failed(&answers) {
                    failed_in_a_row + 1
                } else {
                    0
                };
                lists[i].1 = answers;
            }
            self.worked(list_work(&histories[i]));
            self.report(CheckStep::SecondTry);
        }
    }

    /// The kinds of fact no source could check, once every fact has had its tries. A stopped
    /// run has a gap of its own ([`AccountRun::finish`]); a history no source could list is said
    /// there too.
    fn gaps(&mut self, balances: bool, histories: usize) {
        let whole = !self.stopped;
        let no_list = whole && histories > 0 && !self.listed_any;
        for (missing, what) in [
            (
                whole && self.activity.needed && !self.activity.counted,
                "activity counts (the busy-wallet check)",
            ),
            (
                whole && balances && !self.balance_checked,
                "balances at blocks (where unlisted ether was placed)",
            ),
            (
                no_list,
                "whole histories (transfers in transactions the trace never saw)",
            ),
        ] {
            if missing {
                self.out.gaps.push(no_source_gap(self.rec, what));
            }
        }
        if !no_list && !self.unlisted.is_empty() {
            // Some listed, these not: never left out silently.
            self.out.gaps.push(format!(
                "{} of {} whole histories not checked (no other source could list them): {}",
                self.unlisted.len(),
                histories,
                self.unlisted.join(", ")
            ));
        }
    }

    /// Tell the caller how far the run is, at this step.
    fn report(&mut self, step: CheckStep) {
        self.work_total = self.work_total.max(self.work_done);
        (self.progress)(Progress {
            done: self.done,
            total: self.total,
            step,
            work_done: self.work_done,
            work_total: self.work_total,
        });
    }

    /// `units` of work done.
    fn worked(&mut self, units: u64) {
        self.work_done = self.work_done.saturating_add(units);
    }

    /// Every history listed once by each source other than the one the trace read it from
    /// (ADR-0093): their answers, in the order of `histories`, for judging the histories and
    /// confirming the transactions they hold. Empty where the run was stopped first.
    async fn list_histories(
        &mut self,
        histories: &[History],
        listers: &[&dyn FactSource],
        tip: u64,
        times: &HashMap<u64, u64>,
    ) -> Vec<(Option<Span>, Vec<ListAnswer>)> {
        let mut out = Vec::with_capacity(histories.len());
        for h in histories {
            if self.should_stop() {
                return Vec::new();
            }
            let span = history_span(h, tip, times);
            let answers = list_history(h, listers, span).await;
            out.push((span, answers));
            self.worked(list_work(h));
            self.report(CheckStep::Histories);
        }
        out
    }

    /// A finding about `subject`.
    fn note(&mut self, severity: Severity, subject: &str, detail: String) {
        self.out.findings.push(Finding {
            severity,
            subject: subject.to_string(),
            detail,
        });
    }

    /// Whether the user stopped the run (once stopped, it stays stopped).
    fn should_stop(&mut self) -> bool {
        if self.stopped || self.stop.load(Ordering::Relaxed) {
            self.stopped = true;
        }
        self.stopped
    }

    /// Every transaction the trace read, against the sources that may check it. Each
    /// source's answer for a few transactions at once: an index can take most of a minute
    /// to answer one old transaction (Blockscout, before ADR-0019, computed internal
    /// transfers on demand), so one at a time a trace of 100 transactions took hours. Judged
    /// in order, as before.
    async fn check_transactions(
        &mut self,
        claims: &'p BTreeMap<String, Claim<'p>>,
        asked: &Asked<'_>,
        settled: &Settled,
    ) {
        let rec = self.rec;
        let sources = asked.fact_sources;
        // Those the history lists confirmed whole (ADR-0093): agreed, no request.
        let mut said = 0;
        for hash in claims
            .keys()
            .filter(|h| settled.hashes.contains(h.as_str()))
        {
            let _ = hash;
            self.out.transactions.checked += 1;
            self.out.transactions.agreed += 1;
            self.done += 1;
            said += 1;
            if said % 100 == 0 {
                self.report(CheckStep::Transactions);
            }
        }
        if said > 0 {
            self.report(CheckStep::Transactions);
        }
        let claim_list: Vec<(&'p String, &'p Claim<'p>)> = claims
            .iter()
            .filter(|(h, _)| !settled.hashes.contains(h.as_str()))
            .collect();
        let mut answers: Vec<Vec<ct_providers::Result<Option<TxFacts>>>> = Vec::new();
        for (i, (hash, claim)) in claim_list.iter().enumerate() {
            if self.should_stop() {
                break;
            }
            if i % TX_CHECKS_AT_ONCE == 0 {
                let batch = claim_list[i..]
                    .iter()
                    .take(TX_CHECKS_AT_ONCE)
                    .map(|(h, c)| {
                        let block = block_of(c);
                        // Each source is another host: asked at once (each host keeps its own
                        // pace).
                        futures_util::future::join_all(
                            tx_checkers(rec, sources, h)
                                .into_iter()
                                .map(move |s| s.tx(h, block)),
                        )
                    });
                answers = futures_util::future::join_all(batch).await;
                answers.reverse();
            }
            let answer = answers.pop().unwrap_or_default();
            let mut m = self.mark();
            // Asked for with the others of its lot, so before this mark.
            if answer
                .iter()
                .any(|a| a.as_ref().is_err_and(|e| e.is_transient()))
            {
                m.failures = m.failures.saturating_sub(1);
            }
            self.check_tx(hash, claim, answer, asked).await;
            self.settle(&m, Fact::Tx(hash, claim));
            self.worked(TX_WORK);
            self.report(CheckStep::Transactions);
        }
    }

    /// One transaction judged from its sources' answers, with a note on each transfer that
    /// moves nothing.
    async fn check_tx(
        &mut self,
        hash: &str,
        claim: &Claim<'_>,
        answer: Vec<ct_providers::Result<Option<TxFacts>>>,
        asked: &Asked<'_>,
    ) {
        let rec = self.rec;
        let (histories, fact_sources) = (asked.histories, asked.fact_sources);
        let checkers = tx_checkers(rec, fact_sources, hash);
        let sources = checkers.as_slice();
        let read_by = answered_tx(rec, hash).unwrap_or(asked.tx_from);
        let mut a = TxAnswers::collect(hash, claim, sources, answer, histories, read_by);
        self.out.transactions.checked += 1;
        // Internal transfers no source lists (Infura has no traces): by balance.
        let mut balance_why = Vec::new();
        if a.agreed() {
            balance_why = balance_confirm(rec, histories, claim, &mut a.confirmed, sources).await;
        }
        // A disagreement with TronGrid's node, the reader's own service, agreeing stays a
        // disagreement: the raw bytes it proves are the chain's, so which side is wrong is open.
        if a.node_only_raw {
            a.agree.push(format!(
                "{} (the service the trace read it from, by its raw bytes)",
                super::tron::TRONGRID_NODE
            ));
        }
        let left_out = sources.len() < fact_sources.len();
        self.judge_tx(hash, claim, &a, &balance_why, left_out, read_by);
        // An internal transfer from a contract to itself: no source lists it (no traces) and
        // no balance shows it, and nothing rests on it (the trace and the bridge pairing skip
        // such transfers: they move nothing).
        if a.agreed() {
            for (k, t) in claim.transfers.iter().enumerate() {
                if !a.confirmed[k] && to_itself(t) {
                    self.note(
                        Severity::Note,
                        hash,
                        format!(
                            "{}: from an address to itself, it moves nothing; no source sees it, and nothing the trace reports rests on it",
                            describe(&t.kind, t.from.as_str(), t.to.as_str(), None, t.amount.raw)
                        ),
                    );
                }
            }
        }
    }

    /// The transaction's verdict: agreed, mismatched or not verified (and why), counted and
    /// noted. `left_out`: a source was not asked because it answered the trace.
    fn judge_tx(
        &mut self,
        hash: &str,
        claim: &Claim<'_>,
        a: &TxAnswers,
        balance_why: &[String],
        left_out: bool,
        read_by: &str,
    ) {
        let unavailable = &a.unavailable;
        if !a.contra.is_empty() && a.agree.is_empty() {
            self.out.transactions.mismatched += 1;
            self.note(Severity::Mismatch, hash, a.contra_text());
        } else if !a.contra.is_empty() {
            self.out.transactions.unverified += 1;
            self.note(
                Severity::Unverified,
                hash,
                format!(
                    "the sources disagree: {} agree; {}",
                    a.agree.join(", "),
                    a.contra_text()
                ),
            );
        } else if a.node_only_raw && a.agree.len() == 1 {
            self.out.transactions.unverified += 1;
            self.note(
                Severity::Unverified,
                hash,
                format!(
                    "checked by one source only: {read_by} gave the trace this transaction and its node API, the same service, agreed; only what its raw bytes prove (the sender, the receiver and the amount it sends directly) is checked; its block, time, fee, result, token transfers and internal transfers are not checked by a second source{}",
                    if unavailable.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", unavailable.join("; "))
                    }
                ),
            );
        } else if a.agree.is_empty() {
            self.out.transactions.unverified += 1;
            let detail = match answered_tx(self.rec, hash) {
                Some(by) if left_out => format!(
                    "no source other than {by}, which gave the trace this transaction, could check it{}",
                    if unavailable.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", unavailable.join("; "))
                    }
                ),
                _ => format!("no source could check it: {}", unavailable.join("; ")),
            };
            self.note(Severity::Unverified, hash, detail);
        } else if !a.unaddressed_read {
            self.out.transactions.unverified += 1;
            self.note(
                Severity::Unverified,
                hash,
                format!(
                    "no source reads what it moved through something that is not an address ({})",
                    claim
                        .unaddressed
                        .iter()
                        .map(|(owner, u)| describe_unaddressed(&unaddressed_fact(owner, u)))
                        .collect::<Vec<_>>()
                        .join("; ")
                ),
            );
        } else if let Some(k) = a
            .confirmed
            .iter()
            .enumerate()
            .position(|(k, c)| !c && !to_itself(claim.transfers[k]))
        {
            let t = claim.transfers[k];
            self.out.transactions.unverified += 1;
            self.note(
                Severity::Unverified,
                hash,
                format!(
                    "no source sees its {} transfers ({}){}",
                    match t.kind {
                        TransferKind::Native => "native",
                        TransferKind::Internal => "internal",
                        TransferKind::Token => "token",
                    },
                    describe(
                        &t.kind,
                        t.from.as_str(),
                        t.to.as_str(),
                        t.asset.contract.as_ref().map(|c| c.as_str()),
                        t.amount.raw
                    ),
                    if balance_why.is_empty() {
                        String::new()
                    } else {
                        format!("; balance check: {}", balance_why.join("; "))
                    }
                ),
            );
        } else if !a.unsure.is_empty() {
            // Its own facts agree; what a history lacks of it may have arrived after the trace
            // read the history (an older recording does not say when that was).
            self.out.transactions.unverified += 1;
            self.note(Severity::Unverified, hash, a.unsure.join("; "));
        } else {
            self.out.transactions.agreed += 1;
        }
    }

    /// Every address's facts the trace read (contract or not, activity band, code), against
    /// the sources other than the one that gave them.
    async fn check_addresses(
        &mut self,
        accounts: &'p [(&'p String, &'p ct_core::AccountSummary)],
        asked: &Asked<'_>,
    ) {
        for (address, a) in accounts {
            if self.should_stop() {
                break;
            }
            // Said as it starts: a busy address's activity count can take minutes.
            self.report(CheckStep::Addresses);
            let start = self.work_done;
            let m = self.mark();
            self.check_address(address, a, asked).await;
            self.settle(&m, Fact::Address(address, a));
            // The address's own estimate, whatever its count took (a count it overran was
            // added to the total as it went).
            self.work_done = self.work_done.max(start + account_work(a));
            self.report(CheckStep::Addresses);
        }
    }

    /// One address's facts, counted and noted; also whether a source could count its activity,
    /// and whether its counts needed a source that is not the one that gave them.
    async fn check_address(
        &mut self,
        address: &str,
        a: &ct_core::AccountSummary,
        asked: &Asked<'_>,
    ) {
        let (fact_sources, tip) = (asked.fact_sources, asked.tip);
        // Never the source that gave the trace these facts, nor one reading the same service
        // (audit LA-5: TronGrid's node API counts from the lists TronGrid's reader counted).
        let by = answered_account(self.rec, address);
        let checkers: Vec<&dyn FactSource> = fact_sources
            .iter()
            .copied()
            .filter(|s| by.is_none_or(|b| !same_service(s.name(), b, FactKind::Address)))
            .collect();
        let left_out = checkers.len() < fact_sources.len();
        let sources = checkers.as_slice();
        let mut agree = 0;
        let mut contra = Vec::new();
        let mut unavailable = Vec::new();
        for s in sources {
            match s.is_contract(address).await {
                Ok(c) if c == a.is_contract => agree += 1,
                Ok(c) => {
                    contra.push(format!("{}: contract {c}", s.name()));
                }
                Err(ct_providers::ProviderError::Unsupported(_)) => {}
                Err(e) => unavailable.push(e.to_string()),
            }
        }
        self.out.addresses.checked += 1;
        let what = format!(
            "recorded as {}a contract",
            if a.is_contract { "" } else { "not " }
        );
        // The busy-wallet band the trace's counts put it in, as every counting source sees it;
        // its progress said every [`COUNT_STEP`] movements counted.
        let bands = {
            let start = self.work_done;
            let budget = account_work(a);
            let mut tick = |units: u64| {
                let before = self.work_done.max(start + budget);
                self.work_done += units;
                // A count past its estimate: the rest of the work is no less than it was.
                self.work_total += self.work_done.saturating_sub(before);
                self.report(CheckStep::Addresses);
            };
            activity_bands(address, a, sources, tip, &mut tick).await
        };
        // Counts left unchecked because only their own source could count them are this
        // address's finding below, not the trace's gap.
        let counts_needed = !bands.moot && !left_out;
        // Its code hash and the name in its verified source (ADR-0024).
        let code = code_checks(address, a, sources).await;
        for n in bands.notes.iter().chain(&code.notes) {
            self.note(Severity::Note, address, n.clone());
        }
        let mut wrong = code.wrong;
        let mut why = Vec::new();
        if !contra.is_empty() && agree == 0 {
            wrong.insert(0, format!("{what}; {}", contra.join("; ")));
        } else if !contra.is_empty() {
            why.push(format!(
                "{what}; the sources disagree: {}",
                contra.join("; ")
            ));
        } else if agree == 0 && unavailable.is_empty() && left_out {
            why.push(format!(
                "{what}; not checked: no source other than {}, which gave the trace these facts, checks it",
                by.unwrap_or_default()
            ));
        } else if agree == 0 {
            why.push(format!("contract check: {}", unavailable.join("; ")));
        }
        if !bands.counted && !bands.moot && left_out {
            why.push(format!(
                "activity: recorded {} transactions and {} token transfers; not checked: no source other than {}, which gave the trace these counts, counts it",
                a.tx_count,
                a.token_transfer_count,
                by.unwrap_or_default()
            ));
        }
        why.extend(bands.problems);
        why.extend(code.problems);
        if !wrong.is_empty() {
            self.out.addresses.mismatched += 1;
            wrong.extend(why);
            self.note(Severity::Mismatch, address, wrong.join("; "));
        } else if !why.is_empty() {
            self.out.addresses.unverified += 1;
            self.note(Severity::Unverified, address, why.join("; "));
        } else {
            self.out.addresses.agreed += 1;
        }
        self.activity.counted |= bands.counted;
        self.activity.needed |= counts_needed;
    }

    /// Balances the trace read at blocks to place ether its source does not list (ADR-0026):
    /// each read again from a source other than the one the trace used. Address facts.
    async fn check_balances(
        &mut self,
        balances: &'p [(&'p String, &'p String)],
        asked: &Asked<'_>,
    ) {
        for (key, read) in balances {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Balances);
            let m = self.mark();
            self.balance_checked |= self.check_balance(key, read, asked.fact_sources).await;
            self.settle(&m, Fact::Balance(key, read));
            self.worked(BALANCE_WORK);
            self.report(CheckStep::Balances);
        }
    }

    /// One balance at a block (`address|block`), counted and noted; true when a source
    /// answered for it, or failed to.
    async fn check_balance(&mut self, key: &str, read: &str, sources: &[&dyn FactSource]) -> bool {
        let Some((address, block)) = key
            .rsplit_once('|')
            .and_then(|(a, b)| Some((a, b.parse::<u64>().ok()?)))
        else {
            self.out.addresses.checked += 1;
            self.out.addresses.mismatched += 1;
            self.note(
                Severity::Mismatch,
                key,
                "not a balance key (address|block)".into(),
            );
            return false;
        };
        let Ok(read) = read.parse::<u128>() else {
            self.out.addresses.checked += 1;
            self.out.addresses.mismatched += 1;
            self.note(
                Severity::Mismatch,
                address,
                format!("balance {read:?} is not a number"),
            );
            return false;
        };
        let mut seen = None;
        let mut why = Vec::new();
        for s in sources {
            match s.balance_at(address, block).await {
                Ok(b) => {
                    seen = Some((s.name(), b));
                    break;
                }
                Err(ct_providers::ProviderError::Unsupported(_)) => {}
                Err(e) => why.push(format!("{}: {e}", s.name())),
            }
        }
        if seen.is_none() && why.is_empty() {
            return false;
        }
        self.out.addresses.checked += 1;
        match seen {
            Some((_, b)) if b == read => self.out.addresses.agreed += 1,
            Some((name, b)) => {
                self.out.addresses.mismatched += 1;
                self.note(
                    Severity::Mismatch,
                    address,
                    format!("balance after block {block}: the trace read {read}, {name} says {b}"),
                );
            }
            None => {
                self.out.addresses.unverified += 1;
                self.note(
                    Severity::Unverified,
                    address,
                    format!(
                        "balance after block {block} not checked: {}",
                        why.join("; ")
                    ),
                );
            }
        }
        true
    }

    /// Every history the trace read, whole, against another source's list of it: never the
    /// source it was read from (that would only compare an index with itself).
    async fn check_histories(
        &mut self,
        histories: &'p [History],
        asked: &Asked<'_>,
        lists: Vec<(Option<Span>, Vec<ListAnswer>)>,
    ) {
        for (i, (h, (span, listed))) in histories.iter().zip(lists).enumerate() {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Histories);
            let mut m = self.mark();
            // Listed at the start of the check, so before this mark.
            if listed
                .iter()
                .any(|a| a.as_ref().is_err_and(|e| e.is_transient()))
            {
                m.failures = m.failures.saturating_sub(1);
            }
            self.check_history(h, asked, listed, span).await;
            if self.relisted.contains(&i) {
                self.done += 1;
            } else {
                self.settle(&m, Fact::History(h));
            }
            self.report(CheckStep::Histories);
        }
    }

    /// One history judged from its lists, counted and noted.
    async fn check_history(
        &mut self,
        h: &History,
        asked: &Asked<'_>,
        listed: Vec<ListAnswer>,
        span: Option<Span>,
    ) {
        let r = judge_history(h, asked.listers, listed, span).await;
        if r.listed {
            self.listed_any = true;
            self.tally_history(h, &r);
        } else {
            self.unlisted.push(format!(
                "{} ({})",
                h.address,
                h.token.as_deref().unwrap_or("native")
            ));
        }
    }

    /// A history some source listed: counted by its outcome, and noted.
    fn tally_history(&mut self, h: &History, r: &HistoryCheck) {
        self.out.histories.checked += 1;
        match &r.outcome {
            Some((Severity::Mismatch, d)) => {
                self.out.histories.mismatched += 1;
                self.note(Severity::Mismatch, &h.address, d.clone());
            }
            // Counted as checked, not as agreed: nothing was compared.
            Some((Severity::Note, d)) if r.nothing_compared => {
                self.note(Severity::Note, &h.address, d.clone());
            }
            Some((Severity::Note, d)) => {
                self.out.histories.agreed += 1;
                self.note(Severity::Note, &h.address, d.clone());
            }
            Some((s, d)) => {
                self.out.histories.unverified += 1;
                self.note(*s, &h.address, d.clone());
            }
            None => self.out.histories.agreed += 1,
        }
        // What arrived after the trace read it, said beside whatever else was found.
        if let Some((severity, d)) = &r.later {
            self.note(*severity, &h.address, d.clone());
        }
    }

    /// The result: findings by severity, and a gap when the user stopped the run.
    fn finish(mut self) -> Verification {
        self.out.findings.sort_by_key(|f| f.severity);
        if self.stopped {
            let (done, total) = (self.done, self.total);
            self.out.gaps.push(format!(
                "stopped by the user after {done} of {total} transactions, addresses and histories"
            ));
        }
        self.out
    }
}

/// A gap for a Tron recording made before the source of each fact was kept (audit LA-5).
const UNRECORDED_ANSWERERS: &str = "this recording does not say which source answered each transaction and address (it was made before ChainTrail kept that): where TronGrid or Tronscan failed during the trace and the other answered, that answer was checked like the rest, possibly against the source that gave it";

/// Kinds of fact whose sources are compared by [`same_service`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum FactKind {
    Transaction,
    Address,
}

/// Whether the verifier's source `checker` reads the same service the trace's reader `reader`
/// read a fact of this kind from: its agreement would only repeat that answer. The same name
/// is the same service; besides, a Tron address's facts TronGrid's reader gave (the `/v1`
/// lists' counts, `/wallet/getcontract`) are what TronGrid's node API source reads to check
/// them.
fn same_service(checker: &str, reader: &str, kind: FactKind) -> bool {
    checker == reader
        || (kind == FactKind::Address
            && reader == ct_providers::TRONGRID_HOST
            && checker == super::tron::TRONGRID_NODE)
}

/// Whether `checker`'s agreement on a transaction `reader` gave checks only what the raw
/// transaction proves: TronGrid's node API is the service TronGrid's reader read the
/// transaction from, so its block, time, fee, result, events and internal transfers repeat that
/// answer; only the raw bytes, hashed to the id, are the chain's own (ADR-0020 addendum).
fn raw_bytes_only(checker: &str, reader: &str) -> bool {
    checker == super::tron::TRONGRID_NODE && reader == ct_providers::TRONGRID_HOST
}

/// The source that answered the trace for this transaction, when the recording says.
fn answered_tx<'r>(rec: &'r AccountRecording, hash: &str) -> Option<&'r str> {
    rec.tx_sources.as_ref()?.get(hash).map(String::as_str)
}

/// The source that gave the trace this address's facts, when the recording says.
fn answered_account<'r>(rec: &'r AccountRecording, address: &str) -> Option<&'r str> {
    rec.account_sources
        .as_ref()?
        .get(address)
        .map(String::as_str)
}

/// Where the recording's histories were read from (before recordings kept it, the only
/// history source of each chain).
fn history_source(rec: &AccountRecording) -> String {
    match (&rec.history_source, rec.chain) {
        (Some(s), _) => s.clone(),
        (None, Some(ct_core::Chain::Tron)) => "api.trongrid.io".into(),
        (None, _) => "eth.blockscout.com".into(),
    }
}

/// Where the recording's transactions and address facts were read from (before recordings
/// kept it, the only source of each chain).
fn tx_source(rec: &AccountRecording) -> String {
    match (&rec.tx_source, rec.chain) {
        (Some(s), _) => s.clone(),
        (None, Some(ct_core::Chain::Tron)) => "api.trongrid.io".into(),
        (None, _) => "eth.blockscout.com".into(),
    }
}

/// A gap for a kind of fact no source here can check, saying what would.
fn no_source_gap(rec: &AccountRecording, what: &str) -> String {
    match rec.chain {
        // Read by an earlier reader (before ADR-0023): Alchemy, with a key, lists and counts.
        Some(ct_core::Chain::Ethereum) if tx_source(rec) != "eth-mainnet.g.alchemy.com" => format!(
            "{what}: not checked (needs an Alchemy key: the free public node cannot list or count them)"
        ),
        Some(ct_core::Chain::Ethereum) => format!(
            "{what}: not checked (no source other than the one the trace read could list or count them)"
        ),
        _ => format!("{what}: not checked (no source here can list or count them)"),
    }
}

/// The highest block the recording holds (a lower bound of the tip the trace ended at).
fn highest_block(rec: &AccountRecording) -> u64 {
    rec.history
        .values()
        .flat_map(|p| {
            p.transfers
                .iter()
                .map(|t| t.block_height)
                .chain(p.fees.iter().map(|f| f.block_height))
        })
        .chain(
            rec.txs
                .values()
                .filter_map(|t| t.block.as_ref().map(|b| b.height)),
        )
        .max()
        .unwrap_or(0)
}

/// Block times the recording knows (for sources that filter by time).
fn block_times(rec: &AccountRecording) -> HashMap<u64, u64> {
    let mut m = HashMap::new();
    for p in rec.history.values() {
        for t in &p.transfers {
            m.insert(t.block_height, t.time);
        }
        for f in &p.fees {
            m.insert(f.block_height, f.time);
        }
    }
    for t in rec.txs.values() {
        if let Some(b) = &t.block {
            m.insert(b.height, b.time);
        }
    }
    m
}

/// The busy-wallet limits as TRACING.md §4 states them, written here again: the checker's own
/// numbers, so a wrong one in the engine is found and not agreed with. A test holds the two
/// and the document together.
const BUSY_MEDIUM: u64 = 1_000;
const BUSY_HIGH: u64 = 10_000;

/// The busy-wallet band of a count: 0 below Medium, 1 Medium, 2 High
/// (`ct_heuristics::account::service_from_account`).
fn band(activity: u64) -> u8 {
    if activity >= BUSY_HIGH {
        2
    } else if activity >= BUSY_MEDIUM {
        1
    } else {
        0
    }
}

fn band_name(b: u8) -> &'static str {
    match b {
        0 => "under 1,000 movements (not a busy wallet)",
        1 => "1,000 to 9,999 movements (busy wallet, Medium)",
        _ => "10,000 movements or more (busy wallet, High)",
    }
}

struct Bands {
    /// At least one source could count.
    counted: bool,
    /// No inference rests on the counts (a contract that is not a wallet).
    moot: bool,
    /// Why the band is not confirmed (empty: confirmed by every counting source).
    problems: Vec<String>,
    /// What a lower bound confirmed only in part (no inference rests on the rest).
    notes: Vec<String>,
}

/// The band a source puts an address in, up to block `tip`. Each count is asked for a step of
/// [`COUNT_STEP`] at a time (a counting source goes on from where it stopped), and `tick` told
/// the work each step took, so a busy address's long count shows its progress (ADR-0093).
async fn source_band(
    s: &dyn FactSource,
    address: &str,
    tip: u64,
    tick: &mut (dyn FnMut(u64) + Send),
) -> ct_providers::Result<u8> {
    let tx_m = counted_at_least(s, address, Activity::Transactions, BUSY_MEDIUM, tip, tick).await?;
    let tok_m =
        counted_at_least(s, address, Activity::TokenTransfers, BUSY_MEDIUM, tip, tick).await?;
    if !tx_m && !tok_m {
        return Ok(0);
    }
    let tx_h =
        tx_m && counted_at_least(s, address, Activity::Transactions, BUSY_HIGH, tip, tick).await?;
    let tok_h = tok_m
        && counted_at_least(s, address, Activity::TokenTransfers, BUSY_HIGH, tip, tick).await?;
    Ok(if tx_h || tok_h { 2 } else { 1 })
}

/// Whether `address` had at least `n` movements of `kind` by block `tip`, asked for a step of
/// [`COUNT_STEP`] at a time: the same answer as asking for `n` at once.
async fn counted_at_least(
    s: &dyn FactSource,
    address: &str,
    kind: Activity,
    n: u64,
    tip: u64,
    tick: &mut (dyn FnMut(u64) + Send),
) -> ct_providers::Result<bool> {
    let mut k = COUNT_STEP.min(n);
    loop {
        if !s.activity_at_least(address, kind, k, tip).await? {
            return Ok(false);
        }
        if k >= n {
            return Ok(true);
        }
        tick(COUNT_STEP / COUNT_ROWS);
        k = (k + COUNT_STEP).min(n);
    }
}

async fn activity_bands(
    address: &str,
    a: &ct_core::AccountSummary,
    sources: &[&dyn FactSource],
    tip: u64,
    tick: &mut (dyn FnMut(u64) + Send),
) -> Bands {
    let recorded = band(a.tx_count.max(a.token_transfer_count));
    let recorded_text = || {
        format!(
            "recorded {}{} transactions and {}{} token transfers ({})",
            if a.tx_count_at_least { "at least " } else { "" },
            a.tx_count,
            if a.token_transfer_count_at_least {
                "at least "
            } else {
                ""
            },
            a.token_transfer_count,
            band_name(recorded),
        )
    };
    let mut out = Bands {
        counted: false,
        moot: false,
        problems: Vec::new(),
        notes: Vec::new(),
    };
    for s in sources {
        match source_band(*s, address, tip, tick).await {
            Ok(b) if b == recorded => out.counted = true,
            Ok(b) => {
                out.counted = true;
                out.problems.push(format!(
                    "activity: {}; {} counts {} up to block {tip}",
                    recorded_text(),
                    s.name(),
                    band_name(b)
                ));
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => {
                out.counted = true;
                out.problems
                    .push(format!("activity could not be counted: {e}"));
            }
        }
    }
    if out.counted {
        return out;
    }
    // No source counts: the transactions it had sent (its nonce) are a lower bound of its
    // activity (ADR-0024). A contract's nonce counts the contracts it created instead.
    if a.is_contract {
        // A contract that is not a contract wallet ends the trace whatever its activity
        // (TRACING.md §4, "Endpoints"): no inference rests on its counts. Whether it is one
        // rests on its code hash, read again below (`code_checks`): a contract recorded
        // without one (before ADR-0024, or on Tron) is a wallet or not by a name nothing
        // checks, so its counts stay needed.
        out.moot = a.code_hash.is_some() && !contract_wallet(a);
        if recorded == 0 {
            return out;
        }
        if out.moot {
            out.notes.push(format!(
                "activity: {}; not checked (no source counts a contract's activity), and \
                 nothing rests on it: a contract that is not a wallet ends the trace whatever \
                 its activity",
                recorded_text()
            ));
            return out;
        }
        // Only where a nonce could have been the lower bound (else the trace's gap on
        // activity counts as a whole says it already).
        for s in sources {
            if !matches!(
                s.nonce_at(address, tip).await,
                Err(ct_providers::ProviderError::Unsupported(_))
            ) {
                out.problems.push(format!(
                    "activity: {}; not checked: no source counts a contract's activity (its nonce counts only the contracts it created)",
                    recorded_text()
                ));
                break;
            }
        }
        return out;
    }
    for s in sources {
        let sent = match s.nonce_at(address, tip).await {
            Ok(n) => n,
            Err(ct_providers::ProviderError::Unsupported(_)) => continue,
            Err(e) => {
                out.problems
                    .push(format!("activity could not be counted: {e}"));
                return out;
            }
        };
        out.counted = true;
        let lower = band(sent);
        let by = format!("{} counts {sent} sent by block {tip}", s.name());
        if lower > recorded {
            out.problems
                .push(format!("activity: {}; {by}", recorded_text()));
        } else if lower < recorded {
            out.problems.push(format!(
                "activity: {}; {by}, and nothing counts the transactions and token transfers it received",
                recorded_text()
            ));
        } else if recorded < 2 {
            // The band's lower end is confirmed by what it sent; that it stayed below the
            // next band is not (received ones are not counted). No inference rests on the
            // part not confirmed: it could only have missed a stronger one.
            // Two counts of different things, not a change (review 5, investigator finding 7:
            // "Changed since" for a count that never changed).
            out.notes.push(format!(
                "activity: counted differently, nothing changed: {}, sent and received; \
                 {} counts only what it sent, {sent} by block {tip}, which agrees with that band; \
                 no source counts what it received",
                recorded_text(),
                s.name()
            ));
        }
        return out;
    }
    out
}

/// What the code hash and verified name checks found for one address.
#[derive(Default)]
struct CodeCheck {
    wrong: Vec<String>,
    problems: Vec<String>,
    notes: Vec<String>,
}

/// The recorded code hash against a node's, and a name from verified source (ADR-0024)
/// against the name source's own answer and the code it was matched to.
async fn code_checks(
    address: &str,
    a: &ct_core::AccountSummary,
    sources: &[&dyn FactSource],
) -> CodeCheck {
    let mut out = CodeCheck::default();
    let sourcify_name = a
        .contract_name
        .as_ref()
        .filter(|_| a.contract_name_source.as_deref() == Some("sourcify.dev"));
    if a.code_hash.is_none() && sourcify_name.is_none() {
        return out;
    }
    // The code now, from the first node that reads it.
    let mut node: Option<(String, Option<String>)> = None;
    let mut unreadable = Vec::new();
    for s in sources {
        match s.code_hash(address).await {
            Ok(h) => {
                node = Some((s.name().to_string(), h));
                break;
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => unreadable.push(e.to_string()),
        }
    }
    if let Some(h) = &a.code_hash {
        match &node {
            Some((_, Some(x))) if x == h => {}
            Some((n, x)) => out.problems.push(format!(
                "code: recorded hash {h}; {n} reads {} now (it may have changed since)",
                x.as_deref().unwrap_or("no contract code")
            )),
            None => out.problems.push(format!(
                "code hash not checked: {}",
                if unreadable.is_empty() {
                    "no source reads contract code".to_string()
                } else {
                    unreadable.join("; ")
                }
            )),
        }
    }
    let Some(name) = sourcify_name else {
        return out;
    };
    let mut answer = None;
    let mut failed = Vec::new();
    for s in sources {
        match s.verified_name(address).await {
            Ok(v) => {
                answer = Some(v);
                break;
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => failed.push(e.to_string()),
        }
    }
    match answer {
        Some(Some(v)) if &v.name != name => out.wrong.push(format!(
            "contract name: recorded {name}; {} names its verified source {}",
            v.source, v.name
        )),
        Some(Some(v)) => match &node {
            Some((n, Some(x))) if *x == v.code_hash => out.notes.push(format!(
                "contract name {name}: from its verified source on {} (the name has this one source); the code {} matched is the code {n} holds",
                v.source, v.source
            )),
            Some((n, _)) => out.problems.push(format!(
                "contract name {name}: the code {} matched is not the code {n} holds now",
                v.source
            )),
            None => out.problems.push(format!(
                "contract name {name}: its code could not be read to compare with {}",
                v.source
            )),
        },
        Some(None) => out.problems.push(format!(
            "contract name {name}: sourcify.dev has no verified source for it now"
        )),
        None => out.problems.push(format!(
            "contract name {name} not checked: {}",
            if failed.is_empty() {
                "no source looks names up".to_string()
            } else {
                failed.join("; ")
            }
        )),
    }
    out
}

struct HistoryCheck {
    /// At least one source could list it.
    listed: bool,
    /// `None`: agreed; else the severity and what is wrong or not verified.
    outcome: Option<(Severity, String)>,
    /// Nothing of it lay in a span that could be compared: checked, but not agreed.
    nothing_compared: bool,
    /// Movements a source lists after the block it was complete to when the trace read it
    /// (ADR-0088): a note (they arrived after; not a wrong fact), or, where the recording
    /// does not say how far it was read, not verified (when they arrived cannot be told).
    later: Option<(Severity, String)>,
}

/// The note on a history whose every row is in one block that may continue on another page.
const NOTHING_COMPARED: &str = "nothing of this history could be compared: all it holds is one block, which may continue on another page";

/// Missing movements confirmed one by one in their transaction; past this, the rest are
/// counted (the history is wrong already).
const CONFIRM_AT_MOST: usize = 20;
/// Movements that arrived after a history was read named in its note; past this, counted.
const LATER_NAMED: usize = 5;
/// Transactions whose sources are asked at the same time (each source still paced per host).
const TX_CHECKS_AT_ONCE: usize = 4;

fn move_matches(
    m: &Move,
    kind: &TransferKind,
    from: &str,
    to: &str,
    token: Option<&str>,
    amount: u128,
) -> bool {
    m.kind == *kind
        && m.from == from
        && m.to == to
        && m.token.as_deref() == token
        && m.amount == amount
}

/// The span of blocks a history is compared over: up to the block it was complete to (a history
/// read to its end, up to the tip the trace recorded), with the times the recording holds for
/// its ends. `None`: nothing of it can be compared (all it holds is one block, which may
/// continue on another page).
fn history_span(h: &History, tip: u64, times: &HashMap<u64, u64>) -> Option<Span> {
    let to_block = h.listed_to(tip);
    (to_block >= h.first).then(|| Span {
        from_block: h.first,
        to_block,
        from_time: if h.first == 0 {
            Some(0)
        } else {
            times.get(&h.first).copied()
        },
        to_time: times.get(&to_block).copied(),
    })
}

/// What one source answered when asked to list a history (read once: the same answer judges the
/// history and confirms the transactions it holds, ADR-0093).
type ListAnswer = ct_providers::Result<HistoryFacts>;

/// A history listed by each source, in order (empty where nothing of it can be compared).
async fn list_history(
    h: &History,
    sources: &[&dyn FactSource],
    span: Option<Span>,
) -> Vec<ListAnswer> {
    let Some(span) = span else {
        return Vec::new();
    };
    // The sources at once: each is another host with its own pace (the shared client keeps
    // every host's), so one source's list is not waited for before the next is asked.
    futures_util::future::join_all(
        sources
            .iter()
            .map(|s| s.history(&h.address, h.token.as_deref(), span)),
    )
    .await
}

/// A history the trace read, against each source's list of it (`listed`, one answer per
/// source, as [`list_history`] read them): every movement and fee a source lists up to the
/// block the history was complete to must be in the history (each history is replayed on its
/// own). A movement the history lacks is wrong when a source confirms it in its transaction,
/// not verified when none can. One listed after that block arrived after the trace read the
/// history: said as such, never as wrong (ADR-0088).
async fn judge_history(
    h: &History,
    sources: &[&dyn FactSource],
    listed: Vec<ListAnswer>,
    span: Option<Span>,
) -> HistoryCheck {
    let asset = h.token.clone().unwrap_or_else(|| "the native coin".into());
    let Some(span) = span else {
        return HistoryCheck {
            listed: true,
            outcome: Some((Severity::Note, NOTHING_COMPARED.into())),
            nothing_compared: true,
            later: None,
        };
    };
    // A balance is compared where the history is known complete: up to its reach, or for a
    // recording that does not say how far a history read to its end was read, up to the
    // tip as before (a difference there is not verified, never wrong).
    let balance_to = if h.unsure_to.is_some() {
        span.to_block
    } else {
        h.reach
    };
    let mut listing = Listing::default();
    let mut later = None;
    for (s, answer) in sources.iter().zip(listed) {
        let facts: HistoryFacts = match answer {
            Ok(f) => f,
            // A history this source does not list: its sum (and, native, its sent count)
            // against the balance (and nonce) at the window's ends (ADR-0023).
            Err(ct_providers::ProviderError::Unsupported(_)) => {
                listing.by_balance(h, *s, balance_to, &asset).await;
                continue;
            }
            Err(e) => {
                listing.listed = true;
                listing.unavailable.push(e.to_string());
                continue;
            }
        };
        listing.listed = true;
        let (missing, after) = missing_from(h, &facts).split_at(h.reach);
        if later.is_none() && !after.is_empty() {
            later = Some(later_note(h, &after, s.name(), &asset));
        }
        if missing.is_empty() {
            continue;
        }
        let (confirmed, unconfirmed) = confirm_missing(h, sources, &missing).await;
        let more = missing
            .len()
            .saturating_sub(confirmed.len() + unconfirmed.len());
        let tail = if more > 0 {
            format!("; and {more} more listed by {}", s.name())
        } else {
            String::new()
        };
        return HistoryCheck {
            listed: listing.listed,
            nothing_compared: false,
            later,
            outcome: Some(if !confirmed.is_empty() {
                (
                    Severity::Mismatch,
                    format!(
                        "its history of {asset} read by the trace (blocks {} to {}) lacks: {}{}{tail}",
                        h.first,
                        h.reach,
                        confirmed.join("; "),
                        if unconfirmed.is_empty() {
                            String::new()
                        } else {
                            format!(
                                "; also listed by {} but not confirmed: {}",
                                s.name(),
                                unconfirmed.join("; ")
                            )
                        }
                    ),
                )
            } else {
                (
                    Severity::Unverified,
                    format!(
                        "{} lists movements its history of {asset} read by the trace lacks, which no source confirms in their transactions: {}{tail}",
                        s.name(),
                        unconfirmed.join("; ")
                    ),
                )
            }),
        };
    }
    let mut out = listing.outcome(&asset);
    match later {
        // Nothing else found: what cannot be told is the history's outcome (counted as not
        // verified, not as agreed).
        Some(l @ (Severity::Unverified, _)) if out.outcome.is_none() => out.outcome = Some(l),
        l => out.later = l,
    }
    out
}

/// What a source lists after the block a history was complete to (ADR-0088), in plain words.
fn later_note(h: &History, after: &Missing<'_>, source: &str, asset: &str) -> (Severity, String) {
    let mut named: Vec<String> =
        after
            .moves
            .iter()
            .map(|(k, block)| {
                let kind = match k.1 {
                    "native" => TransferKind::Native,
                    "internal" => TransferKind::Internal,
                    _ => TransferKind::Token,
                };
                format!(
                    "{} in {} (block {block})",
                    describe(&kind, &k.2, &k.3, k.4.as_deref(), k.5),
                    k.0
                )
            })
            .chain(after.fees.iter().map(|f| {
                format!(
                    "its fee of {} in {} (block {})",
                    f.amount, f.tx_hash, f.block
                )
            }))
            .chain(after.unaddressed.iter().map(|(tx, block, u)| {
                format!("{} in {tx} (block {block})", describe_unaddressed(u))
            }))
            .collect();
    let n = named.len();
    let more = n.saturating_sub(LATER_NAMED);
    named.truncate(LATER_NAMED);
    let list = format!(
        "{}{}",
        named.join("; "),
        if more > 0 {
            format!("; and {more} more")
        } else {
            String::new()
        }
    );
    let one = n == 1;
    match h.unsure_to {
        None => (
            Severity::Note,
            format!(
                "{} after the trace read this address: its history of {asset} holds every movement up to block {}, and {source} lists {} later: {list}. {} not part of what the trace used, so not a wrong fact; a new trace would include {}",
                if one {
                    "A movement arrived"
                } else {
                    "Movements arrived"
                },
                h.reach,
                if one { "this one" } else { "these" },
                if one { "It is" } else { "They are" },
                if one { "it" } else { "them" },
            ),
        ),
        Some(tip) => (
            Severity::Unverified,
            format!(
                "{source} lists {} after the last one the trace read for this address (block {}) and before the tip it recorded as it ended (block {tip}): {list}. This recording was made before ChainTrail kept how far each history was read, so whether {} arrived before the trace read the address or after cannot be told; not counted as wrong",
                if one { "a movement" } else { "movements" },
                h.reach,
                if one { "it" } else { "they" },
            ),
        ),
    }
}

/// What the sources said of a history before any listed something it lacks.
#[derive(Default)]
struct Listing {
    /// A source could list it, or check it by balance, or tried and failed.
    listed: bool,
    unavailable: Vec<String>,
    /// What the balance checks could not explain.
    balance_gaps: Vec<String>,
    /// Token histories checked by balance, not transfer by transfer.
    balance_notes: Vec<String>,
}

impl Listing {
    /// A history source `s` does not list, checked by its balance (and nonce) instead.
    async fn by_balance(&mut self, h: &History, s: &dyn FactSource, to_block: u64, asset: &str) {
        match balance_check_history(h, s, to_block).await {
            Ok(None) => {
                self.listed = true;
                if h.token.is_some() {
                    self.balance_notes.push(format!(
                        "its history of {asset} (blocks {} to {to_block}) checked by its token balance at both ends ({}), not transfer by transfer: the window is too wide to search",
                        h.first,
                        s.name()
                    ));
                }
            }
            Ok(Some(gap)) => {
                self.listed = true;
                self.balance_gaps.push(gap);
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => {
                self.listed = true;
                self.unavailable.push(e.to_string());
            }
        }
    }

    /// The history's outcome when no source listed anything it lacks.
    fn outcome(self, asset: &str) -> HistoryCheck {
        let Listing {
            listed,
            unavailable,
            balance_gaps,
            balance_notes,
        } = self;
        HistoryCheck {
            listed,
            nothing_compared: false,
            later: None,
            outcome: if !balance_gaps.is_empty() {
                Some((Severity::Unverified, balance_gaps.join("; ")))
            } else if !balance_notes.is_empty() && unavailable.is_empty() {
                Some((Severity::Note, balance_notes.join("; ")))
            } else if !unavailable.is_empty() && listed {
                Some((
                    Severity::Unverified,
                    format!(
                        "its history of {asset} could not be listed: {}",
                        unavailable.join("; ")
                    ),
                ))
            } else {
                None
            },
        }
    }
}

/// What one source lists in a history's span that the history lacks.
struct Missing<'f> {
    moves: Vec<(MoveKey, u64)>,
    fees: Vec<&'f ListedFee>,
    unaddressed: Vec<&'f (String, u64, UnaddressedFact)>,
}

impl<'f> Missing<'f> {
    /// What lies up to `reach` (the history must hold it) and what lies after it (arrived
    /// after the trace read the history, ADR-0088).
    fn split_at(self, reach: u64) -> (Missing<'f>, Missing<'f>) {
        let (moves, moves_after) = self.moves.into_iter().partition(|(_, b)| *b <= reach);
        let (fees, fees_after) = self.fees.into_iter().partition(|f| f.block <= reach);
        let (unaddressed, unaddressed_after) = self
            .unaddressed
            .into_iter()
            .partition(|(_, b, _)| *b <= reach);
        (
            Missing {
                moves,
                fees,
                unaddressed,
            },
            Missing {
                moves: moves_after,
                fees: fees_after,
                unaddressed: unaddressed_after,
            },
        )
    }

    /// Movements, fees and movements without an address, together.
    fn len(&self) -> usize {
        self.moves.len() + self.fees.len() + self.unaddressed.len()
    }

    /// The source lists nothing the history lacks.
    fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.fees.is_empty() && self.unaddressed.is_empty()
    }
}

/// The movements (of kinds the source sees), fees and movements without an address that the
/// source lists and the history lacks.
fn missing_from<'f>(h: &History, facts: &'f HistoryFacts) -> Missing<'f> {
    let mut need: BTreeMap<MoveKey, (usize, u64)> = BTreeMap::new();
    for l in facts.moves.iter().filter(|l| l.m.amount > 0) {
        if !facts.sees.kind(&l.m.kind) {
            continue;
        }
        let key = (
            l.tx_hash.clone(),
            kind_name(&l.m.kind),
            l.m.from.clone(),
            l.m.to.clone(),
            l.m.token.clone(),
            l.m.amount,
        );
        let e = need.entry(key).or_insert((0, l.block));
        e.0 += 1;
    }
    let moves: Vec<(MoveKey, u64)> = need
        .into_iter()
        .filter(|(k, (n, _))| h.items.get(k).copied().unwrap_or(0) < *n)
        .map(|(k, (_, b))| (k, b))
        .collect();
    let fees: Vec<_> = if facts.sees_fees && h.token.is_none() {
        facts
            .fees
            .iter()
            .filter(|f| f.amount > 0 && !h.fees.contains(&f.tx_hash))
            .collect()
    } else {
        Vec::new()
    };
    let unaddressed: Vec<_> = facts
        .unaddressed
        .iter()
        .filter(|(tx, _, u)| {
            h.token.is_none()
                && u.owner == h.address
                && !h.unaddressed.contains(&(tx.clone(), u.inflow, u.amount))
        })
        .collect();
    Missing {
        moves,
        fees,
        unaddressed,
    }
}

/// Each missing movement and fee (at most [`CONFIRM_AT_MOST`] of each kind) looked for in its
/// transaction, with every source: those a source confirms, and those none does.
async fn confirm_missing(
    h: &History,
    sources: &[&dyn FactSource],
    missing: &Missing<'_>,
) -> (Vec<String>, Vec<String>) {
    let mut confirmed = Vec::new();
    let mut unconfirmed = Vec::new();
    let mut settle = |text: String, seen_by: Option<String>| match seen_by {
        Some(by) => confirmed.push(format!("{text}, confirmed in the transaction by {by}")),
        None => unconfirmed.push(text),
    };
    for (k, block) in missing.moves.iter().take(CONFIRM_AT_MOST) {
        let kind = match k.1 {
            "native" => TransferKind::Native,
            "internal" => TransferKind::Internal,
            _ => TransferKind::Token,
        };
        let text = format!(
            "{} in {} (block {block})",
            describe(&kind, &k.2, &k.3, k.4.as_deref(), k.5),
            k.0
        );
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(f)) = t.tx(&k.0, Some(*block)).await
                && f.moves
                    .iter()
                    .any(|m| move_matches(m, &kind, &k.2, &k.3, k.4.as_deref(), k.5))
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    for f in missing.fees.iter().take(CONFIRM_AT_MOST) {
        let text = format!(
            "its fee of {} in {} (block {})",
            f.amount, f.tx_hash, f.block
        );
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(x)) = t.tx(&f.tx_hash, Some(f.block)).await
                && x.from.as_deref() == Some(h.address.as_str())
                && x.fee == Some(f.amount)
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    for (tx, block, u) in missing.unaddressed.iter().take(CONFIRM_AT_MOST) {
        let text = format!("{} in {tx} (block {block})", describe_unaddressed(u));
        let mut seen_by = None;
        for t in sources {
            if let Ok(Some(x)) = t.tx(tx, Some(*block)).await
                && x.unaddressed.as_ref().is_some_and(|l| l.contains(u))
            {
                seen_by = Some(t.name().to_string());
                break;
            }
        }
        settle(text, seen_by);
    }
    (confirmed, unconfirmed)
}

/// A history the trace read against one source's balances at the window's ends: the balance
/// must have changed by what the history moved in, less what it moved out (and, native, its
/// fees); a native history's nonce by the transactions it sent (each paid a fee). `Ok(None)`:
/// they agree; `Ok(Some(gap))`: they do not, which balance changes in no list (mining
/// rewards, staking withdrawals, a self-destruct's refund, a token that rebases or charges on
/// transfer) or a contract's own nonce can explain, so it is a stated gap, never "wrong".
async fn balance_check_history(
    h: &History,
    s: &dyn FactSource,
    to_block: u64,
) -> ct_providers::Result<Option<String>> {
    let a = h.address.as_str();
    let token = h.token.as_deref();
    // A history not read to its end is checked up to the block before its last (that block
    // may continue on the next page): what it holds of later blocks is left out.
    let within = |tx: &str| h.blocks.get(tx).is_none_or(|b| *b <= to_block);
    let (mut moved_in, mut moved_out) = (0i128, 0i128);
    for (k, n) in h.items.iter().filter(|(k, _)| within(&k.0)) {
        let same_asset = match token {
            Some(t) => k.1 == "token" && k.4.as_deref() == Some(t),
            None => k.1 != "token" && k.4.is_none(),
        };
        if !same_asset {
            continue;
        }
        let x = k.5 as i128 * *n as i128;
        if k.3 == a {
            moved_in += x;
        }
        if k.2 == a {
            moved_out += x;
        }
    }
    let balance = |b: u64| async move {
        match token {
            Some(t) => s.token_balance_at(a, t, b).await,
            None => s.balance_at(a, b).await,
        }
    };
    let before = match h.first.checked_sub(1) {
        Some(b) => balance(b).await?,
        None => 0,
    };
    let after = balance(to_block).await?;
    let changed = after as i128 - before as i128;
    if token.is_some() {
        let listed = moved_in - moved_out;
        if changed == listed {
            return Ok(None);
        }
        return Ok(Some(format!(
            "its history of {} (blocks {} to {to_block}) is not confirmed by {}: the token balance changed by {changed}, the history moved {listed} (in {moved_in}, out {moved_out}); the window is too wide to search transfer by transfer (a token that rebases or charges on transfer can explain a difference)",
            token.unwrap_or_default(),
            h.first,
            s.name()
        )));
    }
    let fees: i128 = h
        .fee_amounts
        .iter()
        .filter(|(tx, _)| within(tx))
        .map(|(_, f)| *f as i128)
        .sum();
    // Transactions it sent: those that paid a fee, its own transfers, and OP Stack deposits
    // it sent (they raise its nonce but pay no fee here; each mints to its sender, ADR-0026).
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    let mut sent_txs: HashSet<&str> = h
        .fee_amounts
        .keys()
        .map(String::as_str)
        .filter(|tx| within(tx))
        .collect();
    sent_txs.extend(
        h.items
            .keys()
            .filter(|k| {
                (k.1 == "native" && k.2 == a) || (k.1 == "internal" && k.2 == ZERO && k.3 == a)
            })
            .map(|k| k.0.as_str())
            .filter(|tx| within(tx)),
    );
    let sent = sent_txs.len() as u64;
    let nonce_before = match h.first.checked_sub(1) {
        Some(b) => s.nonce_at(a, b).await?,
        None => 0,
    };
    let nonce_after = s.nonce_at(a, to_block).await?;
    // Ether the reader reported unlisted (found by the balance, ADR-0026) counts as moved: it
    // was recorded as such, never as a listed transfer.
    // (A change found between two blocks that straddle the end counts: it cannot be split.)
    let unlisted_net: i128 = h
        .unlisted
        .iter()
        .filter(|(from, _, _)| *from <= to_block)
        .map(|(_, _, x)| *x)
        .sum();
    let listed = moved_in - moved_out - fees + unlisted_net;
    let rose = nonce_after.saturating_sub(nonce_before);
    if changed == listed && rose == sent {
        return Ok(None);
    }
    let unlisted = if unlisted_net == 0 {
        String::new()
    } else {
        format!(", unlisted {unlisted_net}")
    };
    Ok(Some(format!(
        "its native history (blocks {} to {to_block}) is not confirmed by {}: the balance changed by {changed} and the nonce rose by {rose}; the history moved {listed} (in {moved_in}, out {moved_out}, fees {fees}{unlisted}) in {sent} sent transactions (balance changes in no list, such as mining rewards or staking withdrawals, or a contract's own nonce, can explain this)",
        h.first,
        s.name()
    )))
}

/// The native moves of `address` in block `block` the trace knows, net: its native history
/// there when the trace read one covering the block (everything it did in the block), else
/// this transaction's moves and fee.
fn known_net_in_block(
    rec: &AccountRecording,
    histories: &[History],
    claim: &Claim<'_>,
    address: &str,
    block: u64,
) -> i128 {
    let native = |k: &TransferKind| *k != TransferKind::Token;
    let net = |t: &Transfer| {
        let mut x = 0i128;
        if t.to.as_str() == address {
            x += t.amount.raw as i128;
        }
        if t.from.as_str() == address {
            x -= t.amount.raw as i128;
        }
        x
    };
    if histories
        .iter()
        .any(|h| h.address == address && h.token.is_none() && h.covers(block))
    {
        let prefix = format!("{address}||");
        let mut sum = 0i128;
        for (key, page) in &rec.history {
            if !key.starts_with(&prefix) {
                continue;
            }
            sum += page
                .transfers
                .iter()
                .filter(|t| t.block_height == block && native(&t.kind))
                .map(net)
                .sum::<i128>();
            sum -= page
                .fees
                .iter()
                .filter(|f| f.block_height == block && f.payer.as_str() == address)
                .map(|f| f.amount as i128)
                .sum::<i128>();
        }
        return sum;
    }
    match claim.tx {
        Some(t) => {
            let moved: i128 = t
                .transfers
                .iter()
                .filter(|x| native(&x.kind))
                .map(net)
                .sum();
            moved
                - if t.from.as_str() == address {
                    t.fee as i128
                } else {
                    0
                }
        }
        None => {
            let moved: i128 = claim
                .transfers
                .iter()
                .filter(|x| native(&x.kind))
                .map(|x| net(x))
                .sum();
            moved
                - claim
                    .fees
                    .iter()
                    .filter(|f| f.payer.as_str() == address)
                    .map(|f| f.amount as i128)
                    .sum::<i128>()
        }
    }
}

/// An internal transfer from an address to itself: it changes no balance, so no balance can
/// confirm it, and the trace skips it (it moves nothing).
fn to_itself(t: &Transfer) -> bool {
    t.kind == TransferKind::Internal && t.from == t.to
}

/// Internal transfers no source lists, checked by balance (ADR-0023). An address's balance
/// at the end of the block, less at the end of the one before, must equal what the trace
/// knows it moved in the block: one equation, so it confirms a transfer only when that is the
/// only unconfirmed internal transfer touching the address (else two wrong amounts could
/// cancel out, as through a contract that passes ether on); a transfer to itself, which
/// changes no balance, is not an unknown of it. Each confirmation can free the
/// next (the receiver confirms the last hop, the hop before is then the only unknown of the
/// contract it passed through), so it repeats until nothing more is confirmed. Returns why
/// the rest are not.
async fn balance_confirm(
    rec: &AccountRecording,
    histories: &[History],
    claim: &Claim<'_>,
    confirmed: &mut [bool],
    sources: &[&dyn FactSource],
) -> Vec<String> {
    let open = |confirmed: &[bool]| -> Vec<usize> {
        claim
            .transfers
            .iter()
            .enumerate()
            .filter(|(k, t)| !confirmed[*k] && t.kind == TransferKind::Internal && !to_itself(t))
            .map(|(k, _)| k)
            .collect()
    };
    if open(confirmed).is_empty() {
        return Vec::new();
    }
    // A transfer read twice (in a history and in its transaction) is one unknown.
    let same =
        |a: usize, b: usize| transfer_key(claim.transfers[a]) == transfer_key(claim.transfers[b]);
    let mut deltas: HashMap<String, Result<(i128, String), String>> = HashMap::new();
    loop {
        let todo = open(confirmed);
        let mut progressed = false;
        for &k in &todo {
            let t = claim.transfers[k];
            for address in [t.to.as_str(), t.from.as_str()] {
                let others = todo.iter().any(|&j| {
                    !same(j, k) && {
                        let u = claim.transfers[j];
                        u.to.as_str() == address || u.from.as_str() == address
                    }
                });
                if others {
                    continue;
                }
                if !deltas.contains_key(address) {
                    let d = balance_delta(address, t.block_height, sources).await;
                    deltas.insert(address.to_string(), d);
                }
                let known = known_net_in_block(rec, histories, claim, address, t.block_height);
                if let Some(Ok((delta, _))) = deltas.get(address)
                    && *delta == known
                {
                    for (j, c) in confirmed.iter_mut().enumerate() {
                        if same(j, k) {
                            *c = true;
                        }
                    }
                    progressed = true;
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    let mut why = Vec::new();
    for k in open(confirmed) {
        let t = claim.transfers[k];
        let mut parts = Vec::new();
        for address in [t.to.as_str(), t.from.as_str()] {
            let known = known_net_in_block(rec, histories, claim, address, t.block_height);
            match deltas.get(address) {
                Some(Ok((delta, by))) => parts.push(format!(
                    "{by}: the balance of {address} changed by {delta} in block {}, the trace knows {known}",
                    t.block_height
                )),
                Some(Err(e)) => parts.push(e.clone()),
                None => parts.push(format!(
                    "{address} moved other unconfirmed internal transfers in it"
                )),
            }
        }
        why.push(format!(
            "{}: {}",
            describe(&t.kind, t.from.as_str(), t.to.as_str(), None, t.amount.raw),
            parts.join("; ")
        ));
    }
    why.dedup();
    why
}

/// How the balance of `address` changed in block `block`, from the first source that reads
/// past balances (and its name).
async fn balance_delta(
    address: &str,
    block: u64,
    sources: &[&dyn FactSource],
) -> Result<(i128, String), String> {
    let Some(prev) = block.checked_sub(1) else {
        return Err("no block before it".into());
    };
    let mut why = Vec::new();
    for s in sources {
        match (
            s.balance_at(address, block).await,
            s.balance_at(address, prev).await,
        ) {
            (Ok(after), Ok(before)) => {
                return Ok((after as i128 - before as i128, s.name().to_string()));
            }
            (Err(ct_providers::ProviderError::Unsupported(_)), _)
            | (_, Err(ct_providers::ProviderError::Unsupported(_))) => {}
            (Err(e), _) | (_, Err(e)) => why.push(e.to_string()),
        }
    }
    Err(if why.is_empty() {
        "no source reads past balances".into()
    } else {
        why.join("; ")
    })
}

/// A claimed WETH move from or to the zero address, as the WETH contract's own move: wrapping
/// is WETH from the contract, unwrapping WETH to it (`eth::WETH`); `None` for anything else.
fn wrap_as_minted(token: Option<&str>, from: &str, to: &str) -> Option<(String, String)> {
    const ZERO: &str = "0x0000000000000000000000000000000000000000";
    let weth = super::eth::WETH;
    if token != Some(weth) {
        return None;
    }
    match (from == ZERO, to == ZERO) {
        (true, false) => Some((weth.to_string(), to.to_string())),
        (false, true) => Some((from.to_string(), weth.to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Audit LA-5: TronGrid's node API source reads the lists and the contract call TronGrid's
    /// reader gave an address's facts from, so it never checks those; Tronscan's own answers
    /// are never checked against Tronscan.
    /// The checker's limits are its own numbers (never the engine's constants): equal to the
    /// engine's and to what TRACING.md prints, and each band starts exactly at its limit.
    #[test]
    fn the_busy_wallet_bands_start_exactly_at_their_limits() {
        use ct_heuristics::account::{ACCOUNT_SERVICE_HIGH, ACCOUNT_SERVICE_MEDIUM};
        assert_eq!(
            (BUSY_MEDIUM, BUSY_HIGH),
            (ACCOUNT_SERVICE_MEDIUM, ACCOUNT_SERVICE_HIGH)
        );
        assert_eq!([band(0), band(999), band(1_000), band(1_001)], [0, 0, 1, 1]);
        assert_eq!([band(9_999), band(10_000), band(10_001)], [1, 2, 2]);
        assert!(band_name(1).starts_with("1,000 to 9,999") && band_name(2).starts_with("10,000"));
    }

    #[test]
    fn the_same_service_never_checks_its_own_answer() {
        let (grid, node, scan) = (
            ct_providers::TRONGRID_HOST,
            super::super::tron::TRONGRID_NODE,
            "apilist.tronscanapi.com",
        );
        assert!(same_service(scan, scan, FactKind::Transaction));
        assert!(same_service(scan, scan, FactKind::Address));
        assert!(same_service(node, grid, FactKind::Address));
        assert!(!same_service(scan, grid, FactKind::Address));
        assert!(!same_service(node, scan, FactKind::Address));
        assert!(!same_service(node, grid, FactKind::Transaction));
    }

    /// A Tron recording made before the answering source of each fact was kept says so.
    #[tokio::test]
    async fn a_tron_recording_without_answering_sources_states_a_gap() {
        let a = ct_core::Address::parse(ct_core::Chain::Tron, "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ")
            .unwrap();
        let mut rec = AccountRecording {
            chain: Some(ct_core::Chain::Tron),
            tip_height: Some(10),
            ..Default::default()
        };
        rec.accounts.insert(
            a.to_string(),
            ct_core::AccountSummary {
                address: a.clone(),
                is_contract: false,
                contract_name: None,
                contract_name_source: None,
                code_hash: None,
                tx_count: 1,
                token_transfer_count: 0,
                tx_count_at_least: false,
                token_transfer_count_at_least: false,
                balance: 0,
                first_seen: None,
                last_seen: None,
            },
        );
        let v = verify_account_recording(&rec, &[], 0, &mut |_| {}).await;
        assert!(
            v.gaps.iter().any(|g| g == UNRECORDED_ANSWERERS),
            "{:?}",
            v.gaps
        );
        rec.account_sources = Some([(a.to_string(), "apilist.tronscanapi.com".into())].into());
        let v = verify_account_recording(&rec, &[], 0, &mut |_| {}).await;
        assert!(
            !v.gaps.iter().any(|g| g == UNRECORDED_ANSWERERS),
            "{:?}",
            v.gaps
        );
    }
}
