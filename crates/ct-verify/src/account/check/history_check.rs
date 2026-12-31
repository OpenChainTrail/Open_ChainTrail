//! Whole histories against a source's own list of them.

use std::collections::HashMap;

use ct_core::TransferKind;
use ct_trace::CheckStep;

use crate::account::facts::{FactSource, HistoryFacts, Move, Span};
use crate::account::tron::TRONGRID_NODE;
use crate::report::Severity;

use super::claims::describe_unaddressed;
use super::compare::describe;
use super::histories::History;
use super::life::{Life, check_life};
use super::missing::{Listing, Missing, confirm_missing, missing_from};
use super::plan::list_work;
use super::run::{AccountRun, Asked, Fact};

pub(super) struct HistoryCheck {
    /// At least one source could list it.
    pub(super) listed: bool,
    /// `None`: agreed; else the severity and what is wrong or not verified.
    pub(super) outcome: Option<(Severity, String)>,
    /// Nothing of it lay in a span that could be compared: checked, but not agreed.
    pub(super) nothing_compared: bool,
    /// Movements a source lists after the block it was complete to when the trace read it
    /// (ADR-0088): a note (they arrived after; not a wrong fact), or, where the recording
    /// does not say how far it was read, not verified (when they arrived cannot be told).
    pub(super) later: Option<(Severity, String)>,
}

/// The note on a history whose every row is in one block that may continue on another page.
const NOTHING_COMPARED: &str = "nothing of this history could be compared: all it holds is one block, which may continue on another page";

/// Missing movements confirmed one by one in their transaction; past this, the rest are
/// counted (the history is wrong already).
pub(super) const CONFIRM_AT_MOST: usize = 20;

/// Movements that arrived after a history was read named in its note; past this, counted.
const LATER_NAMED: usize = 5;
/// Transactions whose sources are asked at the same time (each source still paced per host).
pub(super) const TX_CHECKS_AT_ONCE: usize = 4;

pub(super) fn move_matches(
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
pub(super) fn history_span(h: &History, tip: u64, times: &HashMap<u64, u64>) -> Option<Span> {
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

/// What one source answered when asked to list a history.
pub(super) type ListAnswer = ct_providers::Result<HistoryFacts>;

/// A history listed by each source, in order (empty where nothing of it can be compared).
pub(super) async fn list_history(
    h: &History,
    sources: &[&dyn FactSource],
    span: Option<Span>,
) -> Vec<ListAnswer> {
    let Some(span) = span else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(sources.len());
    for s in sources {
        out.push(s.history(&h.address, h.token.as_deref(), span).await);
    }
    out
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
        return lacks(h, sources, &missing, later, s.name(), &asset).await;
    }
    // A token no source lists or knows the past balance of: the wallet's whole life (Tron).
    if !listing.listed && h.token.is_some() {
        match check_life(h, sources, span).await {
            Life::NoSource => {}
            Life::Unchecked(why) => listing.gap(why),
            Life::Read {
                how,
                missing,
                after,
            } => {
                if !after.is_empty() {
                    later = Some(later_note(h, &after, TRONGRID_NODE, &asset));
                }
                if !missing.is_empty() {
                    return lacks(h, sources, &missing, later, TRONGRID_NODE, &asset).await;
                }
                listing.by_sum(how);
            }
        }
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

/// The verdict on a history that lacks what the source `by` lists up to the block it was complete to.
async fn lacks(
    h: &History,
    sources: &[&dyn FactSource],
    missing: &Missing<'_>,
    later: Option<(Severity, String)>,
    by: &str,
    asset: &str,
) -> HistoryCheck {
    let (confirmed, unconfirmed) = confirm_missing(h, sources, missing).await;
    let more = missing
        .len()
        .saturating_sub(confirmed.len() + unconfirmed.len());
    let tail = if more > 0 {
        format!("; and {more} more listed by {by}")
    } else {
        String::new()
    };
    let outcome = if confirmed.is_empty() {
        let detail = format!(
            "{by} lists movements its history of {asset} read by the trace lacks, which no source confirms in their transactions: {}{tail}",
            unconfirmed.join("; ")
        );
        (Severity::Unverified, detail)
    } else {
        let also = if unconfirmed.is_empty() {
            String::new()
        } else {
            format!(
                "; also listed by {by} but not confirmed: {}",
                unconfirmed.join("; ")
            )
        };
        let detail = format!(
            "its history of {asset} read by the trace (blocks {} to {}) lacks: {}{also}{tail}",
            h.first,
            h.reach,
            confirmed.join("; "),
        );
        (Severity::Mismatch, detail)
    };
    HistoryCheck {
        listed: true,
        nothing_compared: false,
        later,
        outcome: Some(outcome),
    }
}

/// What a source lists after the block a history was complete to (ADR-0088), in plain words.
fn later_note(h: &History, after: &Missing<'_>, source: &str, asset: &str) -> (Severity, String) {
    let mut named: Vec<String> =
        after
            .moves
            .iter()
            .map(|(k, block, _)| {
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
                "{source} lists {} after the last one the trace read for this address (block {}) and before the tip it recorded as it ended (block {tip}): {list}. This recording was made before OpenChainTrail kept how far each history was read, so whether {} arrived before the trace read the address or after cannot be told; not counted as wrong",
                if one { "a movement" } else { "movements" },
                h.reach,
                if one { "it" } else { "they" },
            ),
        ),
    }
}

impl<'p> AccountRun<'_, 'p> {
    /// Every history listed once by each source other than the one the trace read it from
    /// (ADR-0093): their answers, in the order of `histories`. Empty where the run was stopped first.
    pub(super) async fn list_histories(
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

    /// Every history the trace read, whole, against another source's list of it: never the
    /// source it was read from (that would only compare an index with itself).
    pub(super) async fn check_histories(
        &mut self,
        histories: &'p [History],
        asked: &Asked<'_>,
        lists: Vec<(Option<Span>, Vec<ListAnswer>)>,
    ) {
        for (h, (span, listed)) in histories.iter().zip(lists) {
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
            self.settle(&m, Fact::History(h));
            self.report(CheckStep::Histories);
        }
    }

    /// One history judged from its lists, counted and noted.
    pub(super) async fn check_history(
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
}

#[cfg(test)]
mod tests {
    use ct_core::Transfer;
    use ct_trace::account::testing::AccountRecording;

    use super::super::histories::histories;
    use super::super::ledger::*;
    use super::*;
    use crate::account::facts::{Listed, ListedFee, UnaddressedFact};

    const NATIVE: TransferKind = TransferKind::Native;
    const INTERNAL: TransferKind = TransferKind::Internal;

    /// A's native history, read whole up to block 20: one payment out, its fee held or not.
    fn native(with_fee: bool) -> AccountRecording {
        let fees = if with_fee {
            vec![fee(1, A, 2, 15)]
        } else {
            Vec::new()
        };
        let mut p = page(vec![transfer(1, NATIVE, A, B, 30, 15)], fees);
        p.complete_to = Some(20);
        read(A, "", "", p)
    }

    /// A source that lists `moves` and `fees` (of the transaction and block given).
    fn lists(moves: &[Transfer], fees: &[(u8, u64, u128)]) -> Ledger {
        Ledger {
            listed: Some(HistoryFacts {
                moves: moves
                    .iter()
                    .map(|t| Listed {
                        tx_hash: t.tx_hash.clone(),
                        block: t.block_height,
                        time: None,
                        m: moved(t),
                    })
                    .collect(),
                unaddressed: Vec::new(),
                fees: fees
                    .iter()
                    .map(|(n, block, amount)| ListedFee {
                        tx_hash: hash(*n),
                        block: *block,
                        time: None,
                        amount: *amount,
                    })
                    .collect(),
                sees: SEES_ALL,
                sees_fees: true,
            }),
            ..Default::default()
        }
    }

    async fn judge(rec: &AccountRecording, sources: &[&dyn FactSource]) -> HistoryCheck {
        let h = histories(rec, 30);
        let span = history_span(&h[0], 30, &HashMap::new());
        let listed = list_history(&h[0], sources, span).await;
        judge_history(&h[0], sources, listed, span).await
    }

    /// A row a source lists twice, of a payment its transaction holds once, does not make the
    /// history wrong; where the transaction holds it twice, it does.
    #[tokio::test]
    async fn a_row_listed_twice_is_wrong_only_where_the_transaction_holds_it_twice() {
        let row = transfer(1, NATIVE, A, B, 30, 15);
        for (held, severity) in [(1, Severity::Unverified), (2, Severity::Mismatch)] {
            let mut s = lists(&[row.clone(), row.clone()], &[(1, 15, 2)]);
            let mut f = facts(vec![moved(&row); held], 2);
            f.from = Some(A.into());
            s.txs.insert(hash(1), f);
            let said = judge(&native(true), &[&s]).await.outcome.unwrap();
            assert_eq!(said.0, severity, "{held}: {}", said.1);
        }
    }

    /// Whether a history that lacks a fee its source lists is found wrong: the replay of an
    /// address's money starts from what it paid too.
    #[tokio::test]
    async fn a_fee_the_history_lacks_is_wrong_once_its_transaction_confirms_it() {
        let paid = moved(&transfer(1, NATIVE, A, B, 30, 15));
        let source = |sender: &str, amount: u128| {
            let mut s = lists(&[transfer(1, NATIVE, A, B, 30, 15)], &[(1, 15, 2)]);
            let mut f = facts(vec![paid.clone()], amount);
            f.from = Some(sender.into());
            s.txs.insert(hash(1), f);
            s
        };
        assert!(
            judge(&native(true), &[&source(A, 2)])
                .await
                .outcome
                .is_none()
        );
        let r = judge(&native(false), &[&source(A, 2)]).await;
        let (severity, text) = r.outcome.unwrap();
        assert_eq!(severity, Severity::Mismatch, "{text}");
        assert!(text.contains("lacks: its fee of 2 in 0x0101"), "{text}");
        // The transaction does not show that fee, or somebody else paid it: not confirmed.
        for other in [source(A, 3), source(B, 2)] {
            let r = judge(&native(false), &[&other]).await;
            let (severity, text) = r.outcome.unwrap();
            assert_eq!(severity, Severity::Unverified, "{text}");
        }
    }

    #[tokio::test]
    async fn a_fee_is_asked_only_of_a_native_history_and_only_when_one_was_paid() {
        let payment = transfer(1, NATIVE, A, B, 30, 15);
        // Of nothing, and from a source that does not list fees whole.
        let nothing = lists(std::slice::from_ref(&payment), &[(1, 15, 0)]);
        assert!(judge(&native(false), &[&nothing]).await.outcome.is_none());
        let mut partly = lists(&[payment], &[(1, 15, 2)]);
        partly.listed.as_mut().unwrap().sees_fees = false;
        assert!(judge(&native(false), &[&partly]).await.outcome.is_none());
        // A token's history holds none.
        let t = transfer(1, TransferKind::Token, A, B, 30, 15);
        let mut p = page(vec![t.clone()], Vec::new());
        p.complete_to = Some(20);
        let r = judge(&read(A, TOKEN, "", p), &[&lists(&[t], &[(1, 15, 2)])]).await;
        assert!(r.outcome.is_none(), "{:?}", r.outcome);
    }

    /// What arrived after the history was read is said by its kind and is not wrong, a fee too.
    #[tokio::test]
    async fn what_came_later_is_a_note() {
        let mut moves = vec![transfer(1, NATIVE, A, B, 30, 15)];
        moves.push(transfer(2, INTERNAL, C, A, 7, 21));
        let r = judge(&native(true), &[&lists(&moves, &[])]).await;
        assert!(r.outcome.is_none());
        let (severity, text) = r.later.unwrap();
        assert_eq!(severity, Severity::Note);
        assert!(
            text.starts_with("A movement arrived after")
                && text.contains(&format!("internal {C} → {A} 7")),
            "{text}"
        );
        moves.push(transfer(3, NATIVE, A, C, 8, 22));
        let r = judge(&native(true), &[&lists(&moves, &[(3, 22, 1)])]).await;
        assert!(r.outcome.is_none(), "{:?}", r.outcome);
        let (_, text) = r.later.unwrap();
        assert!(
            text.starts_with("Movements arrived after")
                && text.contains(&format!("native {A} → {C} 8"))
                && text.contains("its fee of 1 in"),
            "{text}"
        );
    }

    /// Past twenty of a kind the rest are counted, the confirmed and the unconfirmed ones
    /// together, and nothing is said of more where there is none.
    #[tokio::test]
    async fn many_missing_ones_are_counted() {
        let check = |n: u8| async move {
            let mut moves = vec![transfer(1, NATIVE, A, B, 30, 15)];
            moves.extend((10..10 + n).map(|k| {
                let kind = if k % 2 == 0 { NATIVE } else { INTERNAL };
                transfer(k, kind, C, A, u128::from(k), 16)
            }));
            let mut s = lists(&moves, &[(1, 15, 2), (2, 16, 3)]);
            let lost = UnaddressedFact {
                owner: A.into(),
                inflow: true,
                amount: 5,
            };
            s.listed.as_mut().unwrap().unaddressed = vec![(hash(3), 16, lost)];
            // Fifteen of them are in their transactions, native and internal ones.
            for t in &moves[1..16] {
                s.txs.insert(t.tx_hash.clone(), facts(vec![moved(t)], 0));
            }
            let r = judge(&native(true), &[&s]).await;
            let (severity, text) = r.outcome.unwrap();
            assert_eq!(severity, Severity::Mismatch, "{text}");
            assert_eq!(text.matches("confirmed in the transaction by").count(), 15);
            text
        };
        assert!(!check(20).await.contains("more listed"));
        assert!(check(22).await.ends_with("; and 2 more listed by ledger"));
    }

    /// In a recording that cannot tell when a movement arrived, that is said beside what else
    /// was not verified, never in its place.
    #[tokio::test]
    async fn what_cannot_be_told_does_not_hide_another_gap() {
        let mut rec = native(true);
        rec.history.values_mut().next().unwrap().complete_to = None;
        let moves = [
            transfer(1, NATIVE, A, B, 30, 15),
            transfer(2, NATIVE, C, A, 7, 21),
        ];
        let lister = lists(&moves, &[]);
        let r = judge(&rec, &[&lister]).await;
        let (severity, text) = r.outcome.unwrap();
        assert_eq!(severity, Severity::Unverified);
        assert!(text.contains("cannot be told"), "{text}");
        // A second source without lists, whose balance does not fit.
        let other = Ledger::default().balance(A, "", 0, 0).nonce(0, 9);
        let r = judge(&rec, &[&lister, &other]).await;
        let (_, text) = r.outcome.unwrap();
        assert!(text.contains("not confirmed by ledger"), "{text}");
        assert!(r.later.is_some_and(|(_, t)| t.contains("cannot be told")));
    }
}
