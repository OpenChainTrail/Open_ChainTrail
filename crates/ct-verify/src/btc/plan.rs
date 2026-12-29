//! What a check of a Bitcoin recording asks, before it asks it: the facts in the order they are
//! checked, each with its work in requests, known from the recording (ADR-0093, addendum of
//! 2026-12-21). A history page of 25 transactions costs the proofs of those 25, not one fact.

use std::collections::HashSet;

use ct_core::{AddressSummary, BlockRef, OutputSpend, TxHabits, UtxoTx};
use ct_trace::CheckStep;
use ct_trace::testing::Recording;

use super::share::Ask;
use crate::answer::{AnswerFacts, AnswerKeys};

/// Transactions an Esplora history page lists.
pub(super) const PAGE_ROWS: u64 = 25;

/// Requests that read a history of `rows` down to its end: its pages, and one that is empty.
fn list_requests(rows: usize) -> u64 {
    (rows as u64).div_ceil(PAGE_ROWS) + 1
}

/// One thing to check.
#[derive(Clone, Copy)]
pub(super) enum Fact<'r> {
    /// A transaction the trace read, recorded under `under`.
    Tx { under: &'r str, tx: &'r UtxoTx },
    /// How a transaction was put together that the trace only compared with a payment: its own
    /// bytes and its block, not what its inputs held (ADR-0123).
    Habits { txid: &'r str, habits: &'r TxHabits },
    /// Where each output of `txid` went.
    Spends {
        txid: &'r str,
        claimed: &'r [OutputSpend],
    },
    /// Where one output went, read from the spending transaction itself (ADR-0119).
    Shown {
        output: &'r str,
        claimed: &'r OutputSpend,
        /// That transaction is among the facts checked, its block with it. Not so where a check
        /// of the answer does not name it.
        spender_checked: bool,
    },
    /// An address's activity counts.
    Counts {
        address: &'r str,
        summary: &'r AddressSummary,
    },
    /// A transaction on `address`'s history page the trace did not read otherwise. Part of the
    /// page's fact: not counted by itself.
    PageTx { address: &'r str, tx: &'r UtxoTx },
    /// An address's history page, whole.
    Page {
        address: &'r str,
        page: &'r [UtxoTx],
    },
    /// When an address was used, by its history page: the ids and blocks alone (ADR-0123).
    Uses {
        address: &'r str,
        uses: &'r [(String, u64)],
    },
}

impl Fact<'_> {
    pub(super) fn step(&self) -> CheckStep {
        match self {
            Fact::Tx { .. } | Fact::Habits { .. } => CheckStep::Transactions,
            Fact::Spends { .. } | Fact::Shown { .. } => CheckStep::Spends,
            Fact::Counts { .. } => CheckStep::Addresses,
            Fact::PageTx { .. } | Fact::Page { .. } | Fact::Uses { .. } => CheckStep::Histories,
        }
    }

    /// Whether it is one of the facts a check says it checked ("12 of 40").
    pub(super) fn counts(&self) -> bool {
        !matches!(self, Fact::PageTx { .. })
    }
}

/// A fact with its work: the requests it takes when every source answers.
#[derive(Clone, Copy)]
pub(super) struct Planned<'r> {
    pub(super) fact: Fact<'r>,
    pub(super) work: u64,
}

/// What earlier facts of the run have read already: each is asked for once.
struct Read<'r> {
    sources: u64,
    /// The requests of the facts so far, in the order the check makes them.
    asks: Vec<Ask>,
    raw: HashSet<&'r str>,
    headers: HashSet<&'r str>,
    heights: HashSet<u64>,
}

impl<'r> Read<'r> {
    /// A transaction's bytes: a request the first time.
    fn bytes(&mut self, txid: &'r str) -> u64 {
        let new = self.raw.insert(txid);
        if new {
            self.asks.push(Ask::Raw(txid.to_string()));
        }
        u64::from(new)
    }

    /// A transaction's proof: its bytes, those of each transaction it spends from, its Merkle
    /// proof, its block's header, and every source's block at that height.
    fn tx(&mut self, t: &'r UtxoTx) -> u64 {
        let mut n = self.bytes(&t.txid);
        for prev in t.inputs.iter().filter(|i| !i.is_coinbase) {
            if let Some(prev) = &prev.prev_txid {
                n += self.bytes(prev);
            }
        }
        n + self.placed(&t.txid, t.block.as_ref())
    }

    /// A history row's proof: its own bytes and its block. What its inputs held is in the
    /// sources' lists of the address, read for the page (`check.rs`, `listed`).
    fn row(&mut self, t: &'r UtxoTx) -> u64 {
        let own = self.bytes(&t.txid);
        if self.sources > 1 {
            return own + self.placed(&t.txid, t.block.as_ref());
        }
        own + self.tx(t)
    }

    /// The proof that a transaction is in its block, or every source's word that it is in none.
    fn placed(&mut self, txid: &str, block: Option<&'r BlockRef>) -> u64 {
        let Some(b) = block else {
            return self.sources;
        };
        let mut n = 1;
        if self.headers.insert(&b.hash) {
            self.asks.push(Ask::Header(b.hash.clone()));
            n += 1;
        }
        self.asks.push(Ask::Merkle(txid.to_string()));
        if self.heights.insert(b.height) {
            self.asks.push(Ask::BlockAt(b.height));
            n += self.sources;
        }
        n
    }
}

/// The facts of `rec` to check (all, or those `answer` names) in the order they are checked,
/// with their work when `sources` sources are asked, and the requests they take in the order
/// they are made (a history's pages apart: each says where the next starts).
pub(super) fn facts<'r>(
    rec: &'r Recording,
    answer: Option<&AnswerFacts>,
    sources: usize,
) -> (Vec<Planned<'r>>, Vec<Ask>) {
    let keys: Option<AnswerKeys> = answer.map(AnswerFacts::keys);
    let wants_tx = |id: &str| keys.as_ref().is_none_or(|k| k.tx(id));
    let wants_address = |a: &str| keys.as_ref().is_none_or(|k| k.address(a));
    let sources = sources as u64;
    let mut read = Read {
        sources,
        asks: Vec::new(),
        raw: HashSet::new(),
        headers: HashSet::new(),
        heights: HashSet::new(),
    };
    let mut out = Vec::new();
    let mut add = |fact, work: u64| {
        out.push(Planned {
            fact,
            work: work.max(1),
        });
    };
    for (under, tx) in rec.txs.iter().filter(|(t, _)| wants_tx(t)) {
        add(Fact::Tx { under, tx }, read.tx(tx));
    }
    for (txid, habits) in rec.habits.iter().filter(|(t, _)| wants_tx(t)) {
        let work = read.bytes(txid) + read.placed(txid, habits.block.as_ref());
        add(Fact::Habits { txid, habits }, work);
    }
    for (txid, claimed) in rec.outspends.iter().filter(|(t, _)| wants_tx(t)) {
        // A spend by a transaction the trace read is proved from that transaction's bytes.
        read.asks.push(Ask::Spends(txid.clone()));
        let spenders: u64 = claimed
            .iter()
            .filter_map(|s| s.spending_txid.as_deref())
            .filter(|t| rec.txs.contains_key(*t))
            .map(|t| read.bytes(t))
            .sum();
        add(Fact::Spends { txid, claimed }, sources + spenders);
    }
    for (output, claimed) in &rec.shown_spends {
        let (txid, _) = output.rsplit_once(':').unwrap_or((output, ""));
        if !wants_tx(txid) {
            continue;
        }
        let spender = claimed.spending_txid.as_deref().unwrap_or_default();
        let spender_checked = wants_tx(spender);
        let own = rec.txs.get(spender);
        let mut work = 0;
        if own.is_none() || !spender_checked {
            read.asks.push(Ask::Spends(txid.to_string()));
            work += sources;
        }
        if let Some(t) = own {
            work += read.bytes(&t.txid);
        }
        let fact = Fact::Shown {
            output,
            claimed,
            spender_checked,
        };
        add(fact, work);
    }
    for (address, summary) in rec.summaries.iter().filter(|(a, _)| wants_address(a)) {
        read.asks.push(Ask::Counts(address.clone()));
        add(Fact::Counts { address, summary }, sources);
    }
    // A check of the answer lists no history (ADR-0093).
    if answer.is_none() {
        for (address, page) in &rec.histories {
            // The lists first: they say what the rows' inputs held.
            let work = sources * list_requests(page.len());
            add(Fact::Page { address, page }, work);
            for tx in page.iter().filter(|t| !rec.txs.contains_key(&t.txid)) {
                add(Fact::PageTx { address, tx }, read.row(tx));
            }
        }
        for (address, uses) in &rec.uses {
            let work = sources * list_requests(uses.len());
            add(Fact::Uses { address, uses }, work);
        }
    }
    (out, read.asks)
}

/// The work of checking `rec` (all of it, or the facts `answer` names) against `sources`
/// sources, in requests: known before the first is sent.
pub fn work(rec: &Recording, answer: Option<&AnswerFacts>, sources: usize) -> u64 {
    let (facts, _) = facts(rec, answer, sources);
    facts.iter().map(|p| p.work).sum()
}
