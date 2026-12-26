//! What a check will read, counted before it starts (ADR-0093).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ct_providers::TransfersPast;
use ct_trace::account::testing::{AccountRecording, FeeLoanFact};

use crate::answer::AnswerFacts;

use super::bands::BUSY_HIGH;
use super::claims::{Claim, claims_of};
use super::histories::{History, histories};

/// Work units (about one request each, ADR-0093) of a transaction checked on its own: one or
/// two requests to each of two sources.
pub(super) const TX_WORK: u64 = 3;

/// Of a balance read at a block (two blocks' balances).
pub(super) const BALANCE_WORK: u64 = 2;
/// Of who signed a transaction.
pub(super) const SIGNER_WORK: u64 = 1;
/// One transaction asked for, once.
pub(super) const LOAN_WORK: u64 = 1;
/// Rows of a list one request returns (Tronscan's page, the smallest of the lists used).
const LIST_ROWS: u64 = 50;
/// Rows a count reads with one request (TronGrid's `/v1` page).
pub(super) const COUNT_ROWS: u64 = 200;

/// Movements counted between two reports of a count's progress (a busy address's count takes
/// minutes: its progress is said as it goes, ADR-0093).
pub(super) const COUNT_STEP: u64 = 1_000;

/// Blocks dated with one header read, about (592 headers dated 2,109 blocks, ADR-0093).
const BLOCKS_A_HEADER: usize = 4;
/// Blocks asked to be dated at once: the dating's progress is said between two such lots.
pub(super) const BLOCKS_AT_ONCE: usize = 200;

/// The work of dating blocks from their headers.
pub(super) fn dating_work(blocks: usize) -> u64 {
    blocks.div_ceil(BLOCKS_A_HEADER) as u64
}

/// The work of listing a history: its rows a page at a time, and its window's ends.
pub(super) fn list_work(h: &History) -> u64 {
    let rows: usize = h.items.values().sum::<usize>() + h.fees.len();
    rows as u64 / LIST_ROWS + 2
}

/// The work of an address's facts: its contract check, and its activity counted as far as the
/// busy-wallet bands need (up to [`BUSY_HIGH`] of each kind), from what it recorded.
pub(super) fn account_work(a: &ct_core::AccountSummary) -> u64 {
    let rows = a
        .tx_count
        .saturating_add(a.token_transfer_count)
        .min(2 * BUSY_HIGH);
    1 + rows / COUNT_ROWS + 2
}

/// Of a history said to be too long to read: its transfers counted at another source, a page at
/// a time (ADR-0118).
pub(super) fn long_work(p: &TransfersPast) -> u64 {
    u64::from(p.listed) / COUNT_ROWS + 2
}

/// What a check goes through, known from the recording before the first request.
pub(super) struct Plan<'r> {
    pub(super) chain: ct_core::Chain,
    /// The answer only (ADR-0093): no history is listed, no balance read.
    quick: bool,
    pub(super) claims: BTreeMap<String, Claim<'r>>,
    /// Every history the trace read: a transaction's moves are compared with them in a check of
    /// the answer too, which does not list them.
    pub(super) histories: Vec<History>,
    pub(super) accounts: Vec<(&'r String, &'r ct_core::AccountSummary)>,
    pub(super) balances: Vec<(&'r String, &'r String)>,
    /// Token histories not read because a source said they are too long, by `address|token`.
    pub(super) long: Vec<(&'r String, &'r TransfersPast)>,
    /// Accounts run by their own keys, each with the transaction that shows it (ADR-0133).
    pub(super) own_keys: Vec<(&'r String, &'r String)>,
    /// Loans of energy a name for an end rests on, by transaction (ADR-0150).
    pub(super) fee_loans: Vec<(&'r String, &'r FeeLoanFact)>,
    /// The tip the trace ended at: histories read to their end are listed up to it (what
    /// arrived after the trace read them is said as such, ADR-0088), and activity counts are
    /// checked up to it. Without one (older recordings), `floor`, and the rest is a gap.
    pub(super) tip: u64,
    /// The highest block the recording holds.
    pub(super) floor: u64,
}

impl<'r> Plan<'r> {
    pub(super) fn of(rec: &'r AccountRecording, answer: Option<&AnswerFacts>) -> Self {
        let floor = highest_block(rec);
        let tip = rec.tip_height.unwrap_or(floor);
        let mut plan = Plan {
            chain: rec.chain.unwrap_or(ct_core::Chain::Ethereum),
            quick: answer.is_some(),
            claims: claims_of(rec),
            histories: histories(rec, tip),
            accounts: rec.accounts.iter().collect(),
            balances: rec.balances.iter().collect(),
            long: rec.long_histories.iter().collect(),
            own_keys: rec.own_keys.iter().collect(),
            fee_loans: rec.fee_loans.iter().collect(),
            tip,
            floor,
        };
        if let Some(a) = answer {
            let keys = a.keys();
            plan.claims.retain(|hash, _| keys.tx(hash));
            plan.accounts.retain(|(address, _)| keys.address(address));
            plan.balances.clear();
            plan.own_keys.retain(|(address, _)| keys.address(address));
            plan.fee_loans.retain(|(_, l)| keys.address(&l.receiver));
            plan.long
                .retain(|(key, _)| keys.address(key.split('|').next().unwrap_or(key)));
        }
        plan
    }

    /// Whether the history lists may confirm this transaction (ADR-0093): Tron's, whose blocks
    /// another source dates. On the other chains each is checked on its own.
    pub(super) fn by_list(&self, c: &Claim<'_>) -> bool {
        self.chain == ct_core::Chain::Tron
            && !self.quick
            && !self.histories.is_empty()
            && c.tx.is_none()
            && c.unaddressed.is_empty()
            && (!c.transfers.is_empty() || !c.fees.is_empty())
    }

    /// The work of dating those transactions' blocks.
    pub(super) fn dating(&self) -> u64 {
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
    pub(super) fn work(&self) -> u64 {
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
            + self.long.iter().map(|(_, p)| long_work(p)).sum::<u64>()
            + self.own_keys.len() as u64 * SIGNER_WORK
            + self.fee_loans.len() as u64 * LOAN_WORK
    }
}

/// The work of checking `rec` (all of it, or the facts `answer` names), in about one request a
/// unit: known before the first is sent. What the lists turn out not to confirm adds to it.
pub fn work(rec: &AccountRecording, answer: Option<&AnswerFacts>) -> u64 {
    Plan::of(rec, answer).work()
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
        .chain(rec.long_histories.values().map(|p| p.block_height))
        .max()
        .unwrap_or(0)
}

/// Block times the recording knows (for sources that filter by time).
pub(super) fn block_times(rec: &AccountRecording) -> HashMap<u64, u64> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A recording can state any count: the work of checking it stays that of the busy bands
    /// (ADR-0118).
    #[test]
    fn a_count_past_a_number_s_top_is_planned_as_a_busy_wallet() {
        let of = |n: u64| -> u64 {
            let a = serde_json::from_value(serde_json::json!({
                "address": {
                    "chain": "tron",
                    "value": "TBqMnLpeUFNMtHvxRXfWnmejTUHGVjtQia",
                },
                "is_contract": false,
                "contract_name": null,
                "tx_count": n,
                "token_transfer_count": n,
                "balance": 0,
                "first_seen": null,
                "last_seen": null,
            }));
            account_work(&a.unwrap())
        };
        assert_eq!(of(u64::MAX), of(BUSY_HIGH));
        assert!(of(1) < of(BUSY_HIGH));
    }
}
