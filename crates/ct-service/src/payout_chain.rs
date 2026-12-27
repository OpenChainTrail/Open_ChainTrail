//! Where a forward Bitcoin trace went on through what is possibly a service's automated
//! payout chain (ADR-0098, TRACING.md §3.4a).
//!
//! The shape is `ct_heuristics::btc::payout_chains`, read off the transactions the trace
//! itself read. It is said beside the trace: no lead, no amount and no end changes, because
//! one holder paying out in parts by script gives the same shape (the reading is Low, and the
//! words say both). What it gives the reader is the question to ask and where: if the chain is
//! a service's, the ends after it are other customers' payments, and the address paid just
//! before it is the one whose records say what happened to this money.

use std::collections::BTreeMap;

use ct_core::{Claim, Confidence, UtxoTx};
use ct_heuristics::btc::payout_chain::PAYOUT_CHAIN_MAX_GAP_SECS;
use ct_heuristics::btc::payout_chains;
use ct_trace::rules::PAYOUT_CHAIN_MIN_SHARE_PERCENT;
use ct_trace::{Direction, TraceReport};

use crate::views::PayoutChainView;

pub const PAYOUT_CHAIN_HEURISTIC: &str = "service.payout_chain";

pub(crate) fn found(report: &TraceReport, txs: &BTreeMap<String, UtxoTx>) -> Vec<PayoutChainView> {
    if report.direction != Direction::Forward {
        return Vec::new();
    }
    let mut out: Vec<PayoutChainView> = Vec::new();
    for chain in payout_chains(txs) {
        let Some(address) = chain.entry.clone() else {
            continue;
        };
        let first = &chain.txids[0];
        // The ends whose way ran through the payment in and then the chain's first transaction.
        let leads: Vec<u32> = report
            .leads
            .iter()
            .enumerate()
            .filter(|(_, l)| {
                l.path
                    .windows(2)
                    .any(|w| w[0] == chain.paid_in && w[1] == *first)
            })
            .map(|(i, _)| i as u32)
            .collect();
        let amounts = leads.iter().map(|i| report.leads[*i as usize].amount);
        let amount = amounts.fold(0, u64::saturating_add);
        if u128::from(amount) * 100
            < u128::from(PAYOUT_CHAIN_MIN_SHARE_PERCENT) * u128::from(report.seed_amount)
        {
            continue;
        }
        let steps = chain.txids.len() as u32;
        out.push(PayoutChainView {
            address,
            paid_in: chain.paid_in.clone(),
            first: first.clone(),
            steps,
            longest_gap: chain.longest_gap,
            leads,
            amount,
            claim: Claim::Inference {
                heuristic: PAYOUT_CHAIN_HEURISTIC.into(),
                confidence: Confidence::Low,
                evidence: vec![
                    format!(
                        "the coin paid to this address was spent whole into a run of {steps} payments, each from one coin with two outputs, each spending the one before within {} minutes at one fee rate",
                        PAYOUT_CHAIN_MAX_GAP_SECS / 60
                    ),
                    "the payment to this address was made at another fee rate than the run".into(),
                    "a service's wallet paying its customers gives this shape, and so does one holder paying out in parts by script: the shape cannot tell which".into(),
                    "this note changes no amount and no end".into(),
                ],
            },
        });
    }
    // A chain reached only through another chain said already adds nothing: keep the first
    // on each way (the larger share first).
    out.sort_by(|a, b| b.amount.cmp(&a.amount).then_with(|| a.first.cmp(&b.first)));
    let mut kept: Vec<PayoutChainView> = Vec::new();
    for c in out {
        if !kept
            .iter()
            .any(|k| c.leads.iter().all(|l| k.leads.contains(l)))
        {
            kept.push(c);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Saved {
        report: TraceReport,
        txs: BTreeMap<String, UtxoTx>,
    }

    /// The trace of the WannaCry cash-out of 3 August 2017 as read on 2026-12-21, with the
    /// transactions it read.
    fn wannacry() -> Saved {
        let path = format!(
            "{}/tests/fixtures/payout_chain/wannacry-2017.json",
            env!("CARGO_MANIFEST_DIR")
        );
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn the_chain_after_the_payment_of_1_8376_btc_is_said_once_with_the_ends_behind_it() {
        let s = wannacry();
        let found = found(&s.report, &s.txs);
        assert_eq!(found.len(), 1, "{found:?}");
        let c = &found[0];
        assert_eq!(c.address, "18hjgJRmafRkJmGNiNDy9sEsERLw53ZWv3");
        assert!(c.paid_in.starts_with("340b44c7"));
        assert!(c.first.starts_with("1b2a3333"));
        assert_eq!(c.steps, 4);
        assert_eq!(c.longest_gap, 1023);
        // Every end but the two reached another way (the largest and the busy wallet beside it).
        assert_eq!(c.leads.len(), s.report.leads.len() - 2);
        assert!(!c.leads.contains(&0));
        let share = c.amount * 10_000 / s.report.seed_amount;
        assert!((2000..2200).contains(&share), "{share}");
        assert!(c.amount <= 183_760_000, "no more than the coin paid in");
        match &c.claim {
            Claim::Inference {
                heuristic,
                confidence,
                evidence,
            } => {
                assert_eq!(heuristic, PAYOUT_CHAIN_HEURISTIC);
                assert_eq!(*confidence, Confidence::Low);
                assert!(evidence.iter().any(|e| e.contains("cannot tell which")));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nothing_is_said_backward_or_of_a_sliver() {
        let mut s = wannacry();
        s.report.direction = Direction::Backward;
        assert!(found(&s.report, &s.txs).is_empty());
        let mut s = wannacry();
        // The ends behind the chain as just under the least share of a larger trace.
        let behind = found(&s.report, &s.txs)[0].amount;
        s.report.seed_amount = behind * 100 / PAYOUT_CHAIN_MIN_SHARE_PERCENT + 1;
        assert!(found(&s.report, &s.txs).is_empty());
        s.report.seed_amount = behind * 100 / PAYOUT_CHAIN_MIN_SHARE_PERCENT;
        assert_eq!(found(&s.report, &s.txs).len(), 1);
    }
}
