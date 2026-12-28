//! The outcome of a verification: what was checked, how, and every problem found.

use ct_core::Chain;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// The data the trace used is wrong: its result must not be relied on.
    Mismatch,
    /// Could not be checked (a source failed, the sources disagree, or no proof exists).
    Unverified,
    /// Not a fault: changed since the trace in a way the chain allows (spent since,
    /// confirmed since; the trace stands as of its tip), or checked another way than the
    /// fact itself (two sources counting different things, a balance instead of a list).
    Note,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    /// What it is about: a txid, `txid:vout`, an address.
    pub subject: String,
    pub detail: String,
}

/// How the facts of one kind were checked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub checked: u32,
    /// Proved from the chain's own data (hashes, Merkle proofs, proof of work).
    pub proved: u32,
    /// Confirmed by every source agreeing (where no proof exists, e.g. "unspent").
    pub agreed: u32,
    pub mismatched: u32,
    pub unverified: u32,
}

impl Tally {
    /// What was counted since `before`.
    pub(crate) fn since(&self, before: &Tally) -> Tally {
        Tally {
            checked: self.checked - before.checked,
            proved: self.proved - before.proved,
            agreed: self.agreed - before.agreed,
            mismatched: self.mismatched - before.mismatched,
            unverified: self.unverified - before.unverified,
        }
    }

    pub(crate) fn add(&mut self, more: &Tally) {
        self.checked += more.checked;
        self.proved += more.proved;
        self.agreed += more.agreed;
        self.mismatched += more.mismatched;
        self.unverified += more.unverified;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verification {
    pub chain: Chain,
    /// The sources the facts were checked against.
    pub sources: Vec<String>,
    /// Unix seconds.
    pub verified_at: u64,
    /// The chain tip the trace recorded, against which "unspent" is judged.
    pub trace_tip: Option<u64>,
    pub transactions: Tally,
    pub spends: Tally,
    pub addresses: Tally,
    /// Address histories the trace read, each checked whole against a second source's list.
    #[serde(default)]
    pub histories: Tally,
    pub findings: Vec<Finding>,
    /// Kinds of fact this verification cannot check yet: until there are none, it has not
    /// shown that every fact is right.
    #[serde(default)]
    pub gaps: Vec<String>,
    /// About this check rather than the facts (e.g. the case's activity log could not record
    /// it): shown beside the result, never changes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Every request this check sent (ADR-0060): when, to which host, and the SHA-256 of the
    /// answer. Filled in by the app around the check; `None` where nothing kept the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requests: Option<ct_providers::RequestList>,
    /// A saved trace's result made again from these facts by the engine of this version, and
    /// compared with the result the file holds (ADR-0088 part B). `None` where it was not
    /// tried: a trace of this app run (its result was made here), or a check made before it
    /// existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remade: Option<Remade>,
    /// Which facts were checked: all the trace read, or only those its answer rests on (the
    /// quick check, ADR-0093). A quick check never passes as a full one.
    #[serde(default, skip_serializing_if = "CheckScope::is_all")]
    pub scope: CheckScope,
}

/// Which facts a check covers (ADR-0093).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckScope {
    /// Only the payment the trace starts at and the address paid. (In order of how much each
    /// covers: a check of less never takes the place of one of more.)
    Payment,
    /// The facts the answer rests on: the transactions of the routes the result shows and the
    /// facts of the addresses on them; not the whole histories its shares were worked out
    /// from, nor the other facts the trace read.
    Answer,
    /// Every fact the trace read.
    #[default]
    All,
}

impl CheckScope {
    pub fn is_all(&self) -> bool {
        *self == CheckScope::All
    }
}

/// A saved trace's result made again from the facts it kept (ADR-0088 part B).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Remade {
    /// The same result, to the last base unit.
    Same,
    /// Another result: the file's is not what its facts give. `at` says, in plain words,
    /// where the two first differ.
    Differs { at: String },
    /// Not made again, and why (another version made it, the trace was stopped, its record
    /// does not hold everything it read): the result shown is the file's.
    NotRemade { why: String },
}

impl Verification {
    pub fn count(&self, severity: Severity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    /// Every fact checked, none wrong, and where the result was made again from them, the
    /// same result. Never a quick check (ADR-0093): it did not check every fact.
    pub fn passed(&self) -> bool {
        self.scope == CheckScope::All && self.clean()
    }

    /// A quick check of the facts the answer rests on, or of the payment alone, all of them
    /// right (ADR-0093): "the facts behind the answer: checked", never "every fact". `scope`
    /// says which.
    pub fn answer_passed(&self) -> bool {
        !self.scope.is_all() && self.clean()
    }

    /// Facts an independent source confirmed. None: nothing was checked, whatever was asked.
    pub fn confirmed(&self) -> usize {
        [
            &self.transactions,
            &self.spends,
            &self.addresses,
            &self.histories,
        ]
        .iter()
        .map(|t| (t.proved + t.agreed) as usize)
        .sum()
    }

    /// Nothing wrong, nothing unverified, no gap, and no other result from the facts.
    fn clean(&self) -> bool {
        self.count(Severity::Mismatch) == 0
            && self.count(Severity::Unverified) == 0
            && self.gaps.is_empty()
            && !self.result_differs()
    }

    /// The result made again from the facts is not the one the trace shows.
    pub fn result_differs(&self) -> bool {
        matches!(self.remade, Some(Remade::Differs { .. }))
    }
}

/// Progress of a verification: facts checked so far of all to check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    /// The kind of fact checked now (sent as each starts, and after each).
    pub step: ct_trace::CheckStep,
    /// The work done and the work in all, in about one request a unit (ADR-0093): what the
    /// time left is reckoned from, since facts differ in cost (a busy address's count takes
    /// dozens of requests, a transaction a list confirmed none). Revised as the check learns
    /// what it needs; never less than `work_done`.
    pub work_done: u64,
    pub work_total: u64,
}
