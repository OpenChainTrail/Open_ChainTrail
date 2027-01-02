//! The address a forward account trace starts at, when its activity is a busy wallet's
//! (ADR-0066).
//!
//! A trace follows its start address whatever it looks like: the investigator chose it, and
//! it may be a perpetrator's (TRACING.md §4, rule 4). So a victim who paid straight into a
//! service's busy wallet gets a spread of proportional shares, or a trace that stops at the
//! history limit, and nothing says why. This reads the summary the trace already read for
//! that address and applies the rule the trace applies everywhere else (rule 14, the
//! activity counts). It is said beside the trace: no lead, no amount and no end changes.

use ct_core::{AccountSummary, Claim};
use ct_heuristics::account::service_from_account;
use ct_trace::account::AccountTraceReport;

use crate::views::BusyStartView;

/// The heuristic the note rests on: the trace's own busy-wallet rule.
pub const BUSY_START_HEURISTIC: &str = "service.busy_wallet";

/// `summary`: what the trace read about its start address (`None`: address checks were off,
/// or the read failed; nothing is said then).
pub(crate) fn at_start(
    report: &AccountTraceReport,
    summary: Option<&AccountSummary>,
) -> Option<BusyStartView> {
    let s = summary?;
    // Backward the seed's sender is checked like any address (rule 4 of the backward
    // rules); a contract has its own end.
    if report.direction != ct_trace::Direction::Forward || s.is_contract {
        return None;
    }
    let hint = service_from_account(s)?;
    let mut evidence = hint.evidence;
    evidence.push(
        "the trace follows its start address whatever its activity; this note changes no amount and no end"
            .into(),
    );
    Some(BusyStartView {
        address: s.address.to_string(),
        tx_count: s.tx_count,
        token_transfer_count: s.token_transfer_count,
        tx_count_at_least: s.tx_count_at_least,
        token_transfer_count_at_least: s.token_transfer_count_at_least,
        claim: Claim::Inference {
            heuristic: BUSY_START_HEURISTIC.into(),
            confidence: hint.confidence,
            evidence,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Address, Chain, Confidence};

    fn summary(tx: u64, tokens: u64, contract: bool) -> AccountSummary {
        AccountSummary {
            address: Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap(),
            is_contract: contract,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count: tx,
            token_transfer_count: tokens,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        }
    }

    fn report(direction: ct_trace::Direction) -> AccountTraceReport {
        let mut r: AccountTraceReport = serde_json::from_str(include_str!(
            "../../../app/ui/fixtures/synthetic-eth_trace_forward.json"
        ))
        .map(|v: crate::views::AccountTraceView| v.report)
        .unwrap();
        r.direction = direction;
        r
    }

    #[test]
    fn a_busy_start_is_said_forward_as_an_inference_with_the_counts() {
        let r = report(ct_trace::Direction::Forward);
        let v = at_start(&r, Some(&summary(2_002, 1_800, false))).expect("busy");
        assert_eq!((v.tx_count, v.token_transfer_count), (2_002, 1_800));
        match &v.claim {
            Claim::Inference {
                heuristic,
                confidence,
                evidence,
            } => {
                assert_eq!(heuristic, BUSY_START_HEURISTIC);
                assert_eq!(*confidence, Confidence::Medium);
                assert!(evidence[0].contains("2002 transactions"));
            }
            other => panic!("an inference, never a fact: {other:?}"),
        }
        let high = at_start(&r, Some(&summary(10, 10_000, false))).unwrap();
        assert_eq!(high.claim.confidence(), Confidence::High);
    }

    #[test]
    fn a_count_the_source_cut_off_stays_a_lower_bound() {
        let r = report(ct_trace::Direction::Forward);
        let mut s = summary(1_000, 1_000, false);
        let v = at_start(&r, Some(&s)).unwrap();
        assert!(!v.tx_count_at_least && !v.token_transfer_count_at_least);
        s.token_transfer_count_at_least = true;
        let v = at_start(&r, Some(&s)).unwrap();
        assert!(!v.tx_count_at_least && v.token_transfer_count_at_least);
        s.tx_count_at_least = true;
        assert!(at_start(&r, Some(&s)).unwrap().tx_count_at_least);
    }

    #[test]
    fn nothing_is_said_of_a_quiet_start_a_contract_a_backward_trace_or_an_unread_address() {
        let r = report(ct_trace::Direction::Forward);
        assert!(at_start(&r, Some(&summary(999, 999, false))).is_none());
        assert!(at_start(&r, Some(&summary(5_000, 0, true))).is_none());
        assert!(at_start(&r, None).is_none());
        let back = report(ct_trace::Direction::Backward);
        assert!(at_start(&back, Some(&summary(5_000, 0, false))).is_none());
    }
}
