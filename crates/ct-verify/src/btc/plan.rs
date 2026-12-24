//! What a check of a Bitcoin recording asks, before it asks it: the facts in the order they are
//! checked, each with its work in requests, known from the recording (ADR-0093, addendum of
//! 2026-12-21). A history page of 50 transactions costs the proofs of those 50, not one fact.

use std::collections::HashSet;

use ct_core::{AddressSummary, OutputSpend, UtxoTx};
use ct_trace::CheckStep;
use ct_trace::testing::Recording;

use crate::answer::{AnswerFacts, AnswerKeys};

/// Transactions an Esplora history page lists.
const PAGE_ROWS: u64 = 25;

/// One thing to check.
#[derive(Clone, Copy)]
pub(super) enum Fact<'r> {
    /// A transaction the trace read, recorded under `under`.
    Tx { under: &'r str, tx: &'r UtxoTx },
    /// Where each output of `txid` went.
    Spends {
        txid: &'r str,
        claimed: &'r [OutputSpend],
    },
    /// Where one output went, read from the spending transaction itself (ADR-0119).
    Shown {
        output: &'r str,
        claimed: &'r OutputSpend,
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
}

impl Fact<'_> {
    pub(super) fn step(&self) -> CheckStep {
        match self {
            Fact::Tx { .. } => CheckStep::Transactions,
            Fact::Spends { .. } | Fact::Shown { .. } => CheckStep::Spends,
            Fact::Counts { .. } => CheckStep::Addresses,
            Fact::PageTx { .. } | Fact::Page { .. } => CheckStep::Histories,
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
    raw: HashSet<&'r str>,
    headers: HashSet<&'r str>,
    heights: HashSet<u64>,
}

impl<'r> Read<'r> {
    /// A transaction's proof: its bytes, those of each transaction it spends from, its Merkle
    /// proof, its block's header, and every source's block at that height.
    fn tx(&mut self, t: &'r UtxoTx) -> u64 {
        let mut n = u64::from(self.raw.insert(&t.txid));
        for prev in t.inputs.iter().filter(|i| !i.is_coinbase) {
            if let Some(prev) = &prev.prev_txid {
                n += u64::from(self.raw.insert(prev));
            }
        }
        match &t.block {
            Some(b) => {
                n += 1 + u64::from(self.headers.insert(&b.hash));
                if self.heights.insert(b.height) {
                    n += self.sources;
                }
            }
            None => n += self.sources,
        }
        n
    }
}

/// The facts of `rec` to check (all, or those `answer` names) in the order they are checked,
/// with their work when `sources` sources are asked.
pub(super) fn facts<'r>(
    rec: &'r Recording,
    answer: Option<&AnswerFacts>,
    sources: usize,
) -> Vec<Planned<'r>> {
    let keys: Option<AnswerKeys> = answer.map(AnswerFacts::keys);
    let wants_tx = |id: &str| keys.as_ref().is_none_or(|k| k.tx(id));
    let wants_address = |a: &str| keys.as_ref().is_none_or(|k| k.address(a));
    let sources = sources as u64;
    let mut read = Read {
        sources,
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
    for (txid, claimed) in rec.outspends.iter().filter(|(t, _)| wants_tx(t)) {
        // A spend by a transaction the trace read is proved from that transaction's bytes.
        let spenders = claimed
            .iter()
            .filter_map(|s| s.spending_txid.as_deref())
            .filter(|t| rec.txs.contains_key(*t) && read.raw.insert(t))
            .count() as u64;
        add(Fact::Spends { txid, claimed }, sources + spenders);
    }
    for (output, claimed) in &rec.shown_spends {
        let (txid, _) = output.rsplit_once(':').unwrap_or((output, ""));
        if !wants_tx(txid) {
            continue;
        }
        let spender = claimed.spending_txid.as_deref().unwrap_or_default();
        let work = match rec.txs.get(spender) {
            Some(t) => u64::from(read.raw.insert(&t.txid)),
            None => sources,
        };
        add(Fact::Shown { output, claimed }, work);
    }
    for (address, summary) in rec.summaries.iter().filter(|(a, _)| wants_address(a)) {
        add(Fact::Counts { address, summary }, sources);
    }
    // A check of the answer lists no history (ADR-0093).
    if answer.is_none() {
        for (address, page) in &rec.histories {
            for tx in page.iter().filter(|t| !rec.txs.contains_key(&t.txid)) {
                add(Fact::PageTx { address, tx }, read.tx(tx));
            }
            let pages = page.len() as u64 / PAGE_ROWS + 1;
            add(Fact::Page { address, page }, sources * pages);
        }
    }
    out
}

/// The work of checking `rec` (all of it, or the facts `answer` names) against `sources`
/// sources, in requests: known before the first is sent.
pub fn work(rec: &Recording, answer: Option<&AnswerFacts>, sources: usize) -> u64 {
    facts(rec, answer, sources).iter().map(|p| p.work).sum()
}
