//! Transactions checked one at a time against the sources that did not answer the trace.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::TransferKind;
use ct_trace::CheckStep;
use ct_trace::account::testing::AccountRecording;

use crate::account::facts::{FactSource, TxFacts};
use crate::report::Severity;

use super::balances::{balance_confirm, to_itself};
use super::claims::{Claim, block_of, describe_unaddressed, unaddressed_fact};
use super::compare::{Compared, compare, describe};
use super::history_check::TX_CHECKS_AT_ONCE;
use super::plan::tx_work;
use super::run::{AccountRun, Asked, Fact};
use super::sources::{FactKind, answered_tx, raw_bytes_only, same_service};

/// The sources that may check one transaction: never the one that answered the trace for it
/// (a fallback's, when the first failed: audit LA-5).
pub(super) fn tx_checkers<'s>(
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

/// The sources asked about one transaction, each with what it answered.
pub(super) struct TxAnswer<'s> {
    sources: Vec<&'s dyn FactSource>,
    said: Vec<ct_providers::Result<Option<TxFacts>>>,
}

/// Asks the sources that may check one transaction. Of one the trace read only in address
/// histories, TronGrid's node, the service that listed it, would add nothing to another
/// company's answer, which is hashed to the same id: it is asked only where that one leaves
/// something open (ADR-0179).
pub(super) async fn ask_tx<'s>(
    rec: &AccountRecording,
    hash: &str,
    claim: &Claim<'_>,
    asked: &Asked<'s>,
) -> TxAnswer<'s> {
    let block = block_of(claim);
    let read_by = answered_tx(rec, hash).unwrap_or(asked.tx_from);
    let of = |sources: &[&'s dyn FactSource]| {
        futures_util::future::join_all(
            sources
                .iter()
                .map(|s| s.tx(hash, block))
                .collect::<Vec<_>>(),
        )
    };
    let all = tx_checkers(rec, asked.fact_sources, hash);
    let (repeats, others): (Vec<_>, Vec<_>) = all
        .iter()
        .copied()
        .partition(|s| raw_bytes_only(s.name(), read_by));
    if claim.tx.is_some() || repeats.is_empty() || others.is_empty() {
        let said = of(&all).await;
        return TxAnswer { sources: all, said };
    }
    // Of token transfers alone, where no history of the coin could lack what else it did.
    let tokens_only = claim.fees.is_empty()
        && claim.unaddressed.is_empty()
        && claim
            .transfers
            .iter()
            .all(|t| t.kind == TransferKind::Token)
        && asked.histories.iter().all(|h| h.token.is_some());
    let said = if tokens_only {
        futures_util::future::join_all(others.iter().map(|s| s.token_tx(hash, block))).await
    } else {
        of(&others).await
    };
    let mut a = TxAnswer {
        said,
        sources: others,
    };
    if !TxAnswers::collect(hash, claim, &a, asked, read_by).settles() {
        a.said.extend(of(&repeats).await);
        a.sources.extend(repeats);
    }
    a
}

/// Adds to `to` what it does not hold yet.
fn add_new<T: PartialEq>(to: &mut Vec<T>, more: Vec<T>) {
    for x in more {
        if !to.contains(&x) {
            to.push(x);
        }
    }
}

/// What the sources said about one transaction.
struct TxAnswers {
    pub(super) agree: Vec<String>,
    pub(super) contra: Vec<(String, Vec<String>)>,
    pub(super) unavailable: Vec<String>,
    /// Which claimed transfers an agreeing source confirmed.
    pub(super) confirmed: Vec<bool>,
    /// Whether an agreeing source read its native movements without an address on the
    /// other side (ADR-0039).
    unaddressed_read: bool,
    /// Whether TronGrid's node API agreed on a transaction TronGrid's reader gave: only its
    /// raw-byte proof is its own (owner decision of 2026-12-18 on the audit's open item).
    node_only_raw: bool,
    /// What a history read to its end lacks where an older recording cannot tell whether it
    /// arrived before the trace read it (ADR-0088), from the agreeing sources.
    pub(super) unsure: Vec<String>,
    /// Transfers the trace's reading leaves out, of tokens it holds nowhere, from the agreeing
    /// sources.
    left_out: Vec<String>,
    /// What the claim states that no agreeing source gives: its time, sender or fee.
    not_given: Vec<&'static str>,
}

/// What a claim states of a transaction's time, sender and fee, by the word for each, that
/// `f` gives.
fn stated(claim: &Claim<'_>, f: &TxFacts) -> [(&'static str, bool); 3] {
    let paid = claim.tx.is_some() || !claim.fees.is_empty();
    [
        ("its time", block_of(claim).is_none() || f.time.is_some()),
        ("its sender", !paid || f.from.is_some()),
        ("its fee", !paid || f.fee.is_some()),
    ]
}

impl TxAnswers {
    /// Each source's answer compared with the claim.
    pub(super) fn collect(
        hash: &str,
        claim: &Claim<'_>,
        answer: &TxAnswer<'_>,
        asked: &Asked<'_>,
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
            left_out: Vec::new(),
            not_given: Vec::new(),
        };
        let mut given: BTreeSet<&str> = BTreeSet::new();
        let mut missed: Vec<&'static str> = Vec::new();
        for (s, got) in answer.sources.iter().zip(&answer.said) {
            match got {
                Ok(Some(f)) => {
                    let Compared {
                        wrong,
                        confirmed: ok,
                        unsure,
                        left_out,
                    } = compare(hash, claim, f, asked.histories, asked.tokens);
                    if wrong.is_empty() {
                        add_new(&mut a.unsure, unsure);
                        add_new(&mut a.left_out, left_out);
                    }
                    if wrong.is_empty() && raw_bytes_only(s.name(), read_by) {
                        a.node_only_raw = true;
                        for ((c, o), t) in a.confirmed.iter_mut().zip(ok).zip(&claim.transfers) {
                            *c |= o && t.kind == TransferKind::Native;
                        }
                    } else if wrong.is_empty() {
                        a.unaddressed_read |= f.unaddressed.is_some();
                        for (what, gives) in stated(claim, f) {
                            if gives {
                                given.insert(what);
                            } else {
                                add_new(&mut missed, vec![what]);
                            }
                        }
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
        missed.retain(|what| !given.contains(what));
        a.not_given = missed;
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
    pub(super) fn agreed(&self) -> bool {
        self.contra.is_empty() && !self.agree.is_empty()
    }

    /// Agreed, with every part of the claim given and nothing a further source could add.
    fn settles(&self) -> bool {
        self.agreed()
            && self.unavailable.is_empty()
            && self.not_given.is_empty()
            && self.unaddressed_read
            && self.confirmed.iter().all(|c| *c)
    }
}

impl<'p> AccountRun<'_, 'p> {
    /// Every transaction the trace read, against the sources that may check it. Each
    /// source's answer for a few transactions at once: an index can take most of a minute
    /// to answer one old transaction (Blockscout, before ADR-0019, computed internal
    /// transfers on demand), so one at a time a trace of 100 transactions took hours. Judged
    /// in order, as before.
    pub(super) async fn check_transactions(
        &mut self,
        claims: &'p BTreeMap<String, Claim<'p>>,
        asked: &Asked<'_>,
    ) {
        let rec = self.rec;
        let claim_list: Vec<(&'p String, &'p Claim<'p>)> = claims.iter().collect();
        let mut answers: Vec<TxAnswer<'_>> = Vec::new();
        for (i, (hash, claim)) in claim_list.iter().enumerate() {
            if self.should_stop() {
                break;
            }
            if i % TX_CHECKS_AT_ONCE == 0 {
                let batch = claim_list[i..]
                    .iter()
                    .take(TX_CHECKS_AT_ONCE)
                    // Each source is another host: asked at once (each host keeps its own pace).
                    .map(|(h, c)| ask_tx(rec, h, c, asked));
                answers = futures_util::future::join_all(batch).await;
                answers.reverse();
            }
            let Some(answer) = answers.pop() else { break };
            let mut m = self.mark();
            // Asked for with the others of its lot, so before this mark.
            if answer
                .said
                .iter()
                .any(|a| a.as_ref().is_err_and(|e| e.is_transient()))
            {
                m.failures = m.failures.saturating_sub(1);
            }
            self.check_tx(hash, claim, answer, asked).await;
            self.settle(&m, Fact::Tx(hash, claim));
            self.worked(tx_work(rec));
            self.report(CheckStep::Transactions);
        }
    }

    /// One transaction judged from its sources' answers, with a note on each transfer that
    /// moves nothing.
    pub(super) async fn check_tx(
        &mut self,
        hash: &str,
        claim: &Claim<'_>,
        answer: TxAnswer<'_>,
        asked: &Asked<'_>,
    ) {
        let rec = self.rec;
        let (histories, fact_sources) = (asked.histories, asked.fact_sources);
        let sources = answer.sources.as_slice();
        let read_by = answered_tx(rec, hash).unwrap_or(asked.tx_from);
        let mut a = TxAnswers::collect(hash, claim, &answer, asked, read_by);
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
                crate::account::tron::TRONGRID_NODE
            ));
        }
        let left_out = sources.len() < fact_sources.len();
        self.judge_tx(hash, claim, &a, &balance_why, left_out, read_by);
        if a.agreed() && !a.left_out.is_empty() {
            self.note(
                Severity::Note,
                hash,
                format!(
                    "it also moved tokens the trace leaves out: {}. OpenChainTrail does not list a token whose number of decimals it cannot read, which is mostly spam; nothing the trace reports rests on it",
                    a.left_out.join("; ")
                ),
            );
        }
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
        } else if !a.not_given.is_empty() {
            self.out.transactions.unverified += 1;
            self.note(
                Severity::Unverified,
                hash,
                format!(
                    "no other source gives {}, so that is not checked",
                    a.not_given.join(" or ")
                ),
            );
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
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use ct_core::Chain;
    use ct_providers::{Result, TRONGRID_HOST};

    use super::super::ledger::*;
    use super::*;
    use crate::account::facts::{HistoryFacts, Span};
    use crate::account::tron::TRONGRID_NODE;

    /// A source of this name with one answer, and how often it was asked.
    struct Named(&'static str, TxFacts, AtomicUsize);

    #[async_trait]
    impl FactSource for Named {
        fn name(&self) -> &str {
            self.0
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tx(&self, _: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
            self.2.fetch_add(1, Ordering::Relaxed);
            Ok(Some(self.1.clone()))
        }
        async fn is_contract(&self, _: &str) -> Result<bool> {
            Ok(false)
        }
        async fn history(&self, _: &str, _: Option<&str>, _: Span) -> Result<HistoryFacts> {
            unreachable!("asked for transactions only")
        }
    }

    /// Of a payment read only in TronGrid's lists, TronGrid's node is asked where the other
    /// company's answer leaves something open: a kind it does not see, or another amount.
    #[tokio::test]
    async fn the_node_that_listed_a_payment_is_asked_only_where_something_is_open() {
        let t = transfer(1, TransferKind::Internal, A, B, 30, 15);
        let claim = Claim {
            transfers: vec![&t],
            ..Default::default()
        };
        let right = TxFacts {
            time: Some(t.time),
            ..facts(vec![moved(&t)], 2)
        };
        let mut blind = facts(Vec::new(), 2);
        blind.time = Some(t.time);
        blind.sees.internal = false;
        let mut other = moved(&t);
        other.amount = 31;
        let wrong = TxFacts {
            moves: vec![other],
            ..right.clone()
        };
        let (rec, tokens) = (AccountRecording::default(), BTreeSet::new());
        for (answer, node_asked) in [(right.clone(), 0), (blind, 1), (wrong, 1)] {
            let node = Named(TRONGRID_NODE, right.clone(), AtomicUsize::new(0));
            let company = Named("company", answer, AtomicUsize::new(0));
            let asked = Asked {
                histories: &[],
                tokens: &tokens,
                fact_sources: &[&node, &company],
                listers: &[],
                tx_from: TRONGRID_HOST,
                tip: 30,
            };
            let got = ask_tx(&rec, &hash(1), &claim, &asked).await;
            assert_eq!(node.2.load(Ordering::Relaxed), node_asked);
            assert_eq!(company.2.load(Ordering::Relaxed), 1);
            assert_eq!(got.sources.len(), got.said.len());
        }
    }
}
