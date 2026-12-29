//! One run of the checker: what it has found, how far it is, and what it asks for again.

use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use ct_providers::TransfersPast;
use ct_trace::CheckStep;
use ct_trace::account::testing::{AccountRecording, FeeLoanFact};

use crate::account::facts::{FactSource, Span};
use crate::report::{Finding, Progress, Severity, Tally, Verification};
use crate::second_try::{self, Failures};

use super::claims::{Claim, block_of};
use super::histories::History;
use super::history_check::{ListAnswer, history_span, list_history};
use super::plan::{
    BALANCE_WORK, LOAN_WORK, SIGNER_WORK, TX_WORK, account_work, block_times, list_work, long_work,
};
use super::sources::no_source_gap;
use super::transactions::tx_checkers;

/// One run of the checks on an account recording: what is found so far, and the progress
/// every step reports as it goes.
pub(super) struct AccountRun<'r, 'p> {
    pub(super) rec: &'r AccountRecording,
    pub(super) failures: &'p Failures,
    /// Facts left unverified while a source refused for the moment: asked once more at the end.
    pub(super) held: Vec<Held<'p>>,
    /// The histories (by place) whose lists had their second try before the transactions.
    pub(super) relisted: HashSet<usize>,
    /// What the gaps say of whole kinds of fact, told at the end ([`AccountRun::gaps`]).
    pub(super) activity: AskedFor,
    pub(super) balance_checked: bool,
    pub(super) listed_any: bool,
    pub(super) unlisted: Vec<String>,
    pub(super) progress: &'p mut (dyn FnMut(Progress) + Send),
    pub(super) stop: &'r AtomicBool,
    /// The user stopped the run: what was not checked by then is a gap.
    pub(super) stopped: bool,
    /// Facts checked so far, of `total`.
    pub(super) done: usize,
    pub(super) total: usize,
    /// Work done so far, of `work_total`, in about one request a unit (ADR-0093).
    pub(super) work_done: u64,
    pub(super) work_total: u64,
    pub(super) out: Verification,
}

/// Whether an address's activity needed counting, and whether a source counted it.
#[derive(Default)]
pub(super) struct AskedFor {
    pub(super) needed: bool,
    pub(super) counted: bool,
}

/// The sources a run asks, and what it compares them with.
pub(super) struct Asked<'a> {
    pub(super) histories: &'a [History],
    /// Every token the trace holds a transfer or a history of.
    pub(super) tokens: &'a BTreeSet<String>,
    /// For transactions, addresses and balances.
    pub(super) fact_sources: &'a [&'a dyn FactSource],
    /// For whole histories.
    pub(super) listers: &'a [&'a dyn FactSource],
    pub(super) tx_from: &'a str,
    pub(super) tip: u64,
}

/// One fact, as it is asked again.
#[derive(Clone, Copy)]
pub(super) enum Fact<'p> {
    Tx(&'p str, &'p Claim<'p>),
    Address(&'p str, &'p ct_core::AccountSummary),
    Balance(&'p str, &'p str),
    History(&'p History),
    Long(&'p str, &'p TransfersPast),
    OwnKey(&'p str, &'p str),
    FeeLoan(&'p str, &'p FeeLoanFact),
}

impl Fact<'_> {
    pub(super) fn work(&self) -> u64 {
        match self {
            Fact::Tx(..) => TX_WORK,
            Fact::Address(_, a) => account_work(a),
            Fact::Balance(..) => BALANCE_WORK,
            Fact::History(h) => list_work(h),
            Fact::Long(_, p) => long_work(p),
            Fact::OwnKey(..) => SIGNER_WORK,
            Fact::FeeLoan(..) => LOAN_WORK,
        }
    }
}

/// Where a run's outcome stood before a fact was checked.
pub(super) struct Mark {
    pub(super) transactions: Tally,
    pub(super) addresses: Tally,
    pub(super) histories: Tally,
    pub(super) findings: usize,
    pub(super) failures: usize,
}

/// A fact held back for a second try, with what the first one found: that stands where there is
/// no second.
pub(super) struct Held<'p> {
    fact: Fact<'p>,
    pub(super) transactions: Tally,
    pub(super) addresses: Tally,
    pub(super) histories: Tally,
    pub(super) findings: Vec<Finding>,
}

impl<'p> AccountRun<'_, 'p> {
    /// Tell the caller how far the run is, at this step.
    pub(super) fn report(&mut self, step: CheckStep) {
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
    pub(super) fn worked(&mut self, units: u64) {
        self.work_done = self.work_done.saturating_add(units);
    }

    /// A finding about `subject`.
    pub(super) fn note(&mut self, severity: Severity, subject: &str, detail: String) {
        self.out.findings.push(Finding {
            severity,
            subject: subject.to_string(),
            detail,
        });
    }

    /// Whether the user stopped the run (once stopped, it stays stopped).
    pub(super) fn should_stop(&mut self) -> bool {
        if self.stopped || self.stop.load(Ordering::Relaxed) {
            self.stopped = true;
        }
        self.stopped
    }

    /// The outcome so far, before a fact is checked.
    pub(super) fn mark(&self) -> Mark {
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
    pub(super) fn settle(&mut self, m: &Mark, fact: Fact<'p>) {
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
    pub(super) async fn second_try(&mut self, asked: &Asked<'_>) {
        let held = std::mem::take(&mut self.held);
        if held.is_empty() {
            return;
        }
        if !self.should_stop() {
            self.work_total += held.iter().map(|h| h.fact.work()).sum::<u64>();
            self.report(CheckStep::SecondTry);
            self.failures.pause(self.stop).await;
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
                    Fact::Long(key, past) => self.check_long(key, past, asked).await,
                    Fact::OwnKey(address, tx) => self.check_own_key(address, tx, asked).await,
                    Fact::FeeLoan(tx, loan) => self.check_fee_loan(tx, loan, asked).await,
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
    pub(super) async fn list_again(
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
        self.failures.pause(self.stop).await;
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
    pub(super) fn gaps(&mut self, balances: bool, histories: usize) {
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

    /// The result: findings by severity, and a gap when the user stopped the run.
    pub(super) fn finish(mut self) -> Verification {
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
