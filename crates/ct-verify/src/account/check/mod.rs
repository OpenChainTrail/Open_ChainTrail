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

mod addresses;
mod balances;
mod bands;
mod claims;
mod code;
mod compare;
mod deposits;
mod histories;
mod history_check;
#[cfg(test)]
mod ledger;
mod lists;
mod loans;
mod long;
mod missing;
mod plan;
mod run;
mod signed;
mod sources;
mod transactions;

pub(crate) use deposits::{deposit_fact, withdrawal_fact};
pub use plan::work;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

use ct_trace::CheckStep;
use ct_trace::account::testing::AccountRecording;

use crate::account::facts::FactSource;
use crate::answer::AnswerFacts;
use crate::report::{Progress, Tally, Verification};
use crate::second_try::{self, Failures};

use claims::claims_of;
use histories::History;
use lists::{Settled, settle_by_lists};
use plan::{Plan, TX_WORK, block_times};
use run::{AccountRun, Asked, AskedFor};
use sources::{UNRECORDED_ANSWERERS, history_source, tx_source};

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
    let plan = Plan::of(rec, answer);
    let Plan {
        claims,
        histories,
        accounts,
        balances,
        long,
        own_keys,
        fee_loans,
        tip,
        floor,
        ..
    } = &plan;
    let (tip, floor) = (*tip, *floor);
    let checked_histories: &[History] = if answer.is_some() { &[] } else { histories };
    let total = claims.len()
        + accounts.len()
        + checked_histories.len()
        + balances.len()
        + long.len()
        + own_keys.len()
        + fee_loans.len();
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
        out: nothing_checked_yet(rec, sources, verified_at, answer.is_some()),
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
    let fact_sources = others(sources, &tx_from);
    // Histories against sources other than the one the trace read them from.
    let listers = others(sources, &history_source(rec));
    if rec.chain == Some(ct_core::Chain::Tron)
        && ((rec.tx_sources.is_none() && !rec.txs.is_empty())
            || (rec.account_sources.is_none() && !rec.accounts.is_empty()))
    {
        run.out.gaps.push(UNRECORDED_ANSWERERS.into());
    }
    run.work_total = plan.work();
    // Said before the first request: how many facts there are to check.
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
    run.check_long_histories(long, &asked).await;
    run.check_own_keys(own_keys, &asked).await;
    run.check_fee_loans(fee_loans, &asked).await;
    run.check_histories(checked_histories, &asked, lists).await;
    run.second_try(&asked).await;
    run.gaps(!balances.is_empty(), checked_histories.len());
    if let Some(note) = settled.note() {
        run.out.notes.push(note);
    }
    run.finish()
}

/// The result before anything is checked.
fn nothing_checked_yet(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    verified_at: u64,
    quick: bool,
) -> Verification {
    Verification {
        chain: rec.chain.unwrap_or(ct_core::Chain::Ethereum),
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
        scope: if quick {
            crate::report::CheckScope::Answer
        } else {
            crate::report::CheckScope::All
        },
    }
}

/// The sources but the one named `read_from`.
fn others<'s>(sources: &[&'s dyn FactSource], read_from: &str) -> Vec<&'s dyn FactSource> {
    sources
        .iter()
        .copied()
        .filter(|s| s.name() != read_from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sources::UNRECORDED_ANSWERERS;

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
