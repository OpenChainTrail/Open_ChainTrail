//! Bridge arrivals a trace read on the chains deposits went to (ADR-0026), each checked
//! against a source of that chain: the transaction there, its block and time, that it
//! succeeded, and that it brought the amount to the recipient (its own value, or the L2
//! standard bridge's delivery event).
//!
//! A withdrawal's finalization on Ethereum (ADR-0027) is checked from the record the trace
//! read on the rollup (itself checked against the rollup's source with the verifier's own
//! decoder): the verifier's own reading of the Ethereum receipt must find the portal or outbox
//! finalizing that withdrawal and the event the trace names paying its recipient and amount.

use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::BridgeArrival;
use ct_trace::account::testing::AccountRecording;

use super::facts::FactSource;
use crate::second_try::{self, Failures};
use crate::{Finding, Severity, Verification};

fn finding(v: &mut Verification, severity: Severity, a: &BridgeArrival, detail: String) {
    v.findings.push(Finding {
        severity,
        subject: a.tx_hash.clone(),
        detail: format!("arrival on {}: {detail}", a.chain.display_name()),
    });
}

/// Check every arrival in `rec` against the source of its chain among `sources`, adding to
/// `v` (each counts as a transaction checked). An arrival whose chain has no source here is a
/// gap. One its source did not answer for is asked once more after a pause, unless `stop` is set
/// (ADR-0093, addendum of 2026-12-21).
pub async fn verify_arrivals(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    v: &mut Verification,
    stop: &AtomicBool,
) {
    let failures = Failures::default();
    let watched = second_try::watch(sources, &failures);
    let sources: Vec<&dyn FactSource> = watched.iter().map(|s| s as &dyn FactSource).collect();
    let mut held = Vec::new();
    for a in &rec.arrivals {
        let Some(s) = sources.iter().copied().find(|s| s.chain() == a.chain) else {
            let gap = format!(
                "bridge arrivals on {}: not checked (needs your Infura key, which checks them on Infura's node for that chain)",
                a.chain.display_name()
            );
            if !v.gaps.contains(&gap) {
                v.gaps.push(gap);
            }
            continue;
        };
        if !v.sources.iter().any(|n| n == s.name()) {
            v.sources.push(s.name().to_string());
        }
        let (before, noted, failed) = (v.transactions, v.findings.len(), failures.count());
        check(rec, s, a, v).await;
        // Left unverified while its source refused for the moment: asked once more below.
        let unread = v.findings[noted..]
            .iter()
            .any(|f| f.severity == Severity::Unverified);
        if unread && failures.count() > failed {
            let first = (v.transactions, v.findings.split_off(noted));
            v.transactions = before;
            held.push((s, a, first.0.since(&before), first.1));
        }
    }
    if held.is_empty() {
        return;
    }
    second_try::pause(stop).await;
    for (s, a, counted, findings) in held {
        if stop.load(Ordering::Relaxed) {
            v.transactions.add(&counted);
            v.findings.extend(findings);
        } else {
            check(rec, s, a, v).await;
        }
    }
}

/// One arrival against its chain's source, counted and noted in `v`.
async fn check(
    rec: &AccountRecording,
    s: &dyn FactSource,
    a: &BridgeArrival,
    v: &mut Verification,
) {
    v.transactions.checked += 1;
    let mut wrong = Vec::new();
    match s.tx(&a.tx_hash, Some(a.block_height)).await {
        Err(e) => {
            v.transactions.unverified += 1;
            finding(v, Severity::Unverified, a, format!("not checked: {e}"));
            return;
        }
        Ok(None) => wrong.push(format!("{} has no such transaction", s.name())),
        Ok(Some(f)) => {
            if f.block_height != a.block_height {
                wrong.push(format!(
                    "block {} (source: {})",
                    a.block_height, f.block_height
                ));
            }
            if f.time.is_some_and(|t| t != a.time) {
                wrong.push(format!("time {} (source: {:?})", a.time, f.time));
            }
            if !f.success {
                wrong.push("it failed".into());
            }
            let to = a.recipient.as_str().to_ascii_lowercase();
            let token = a
                .asset
                .contract
                .as_ref()
                .map(|c| c.as_str().to_ascii_lowercase());
            match (a.event_index, &a.withdrawal) {
                (_, Some(w)) => {
                    if let Some(why) = finalizes(rec, s, a, w).await {
                        match why {
                            // What the source already contradicts stays a mismatch.
                            Err(e) if !wrong.is_empty() => {
                                wrong.push(format!("finalization not checked: {e}"));
                            }
                            Err(e) => {
                                v.transactions.unverified += 1;
                                finding(
                                    v,
                                    Severity::Unverified,
                                    a,
                                    format!("finalization not checked: {e}"),
                                );
                                return;
                            }
                            Ok(why) => wrong.push(why),
                        }
                    }
                }
                (None, None) => {
                    let carried = f.moves.iter().any(|m| {
                        m.kind == ct_core::TransferKind::Native
                            && m.to == to
                            && m.token.is_none()
                            && m.amount == a.amount
                    });
                    if token.is_some() || !carried {
                        wrong.push(format!("it does not itself send {} to {to}", a.amount));
                    }
                }
                (Some(i), None) => match s.bridge_delivery(&a.tx_hash, i).await {
                    Ok(Some(d)) if d.to == to && d.amount == a.amount && d.token == token => {}
                    Ok(Some(d)) => wrong.push(format!(
                        "log {i} delivers {} of {} to {} (the trace: {} of {} to {to})",
                        d.amount,
                        d.token.as_deref().unwrap_or("ether"),
                        d.to,
                        a.amount,
                        token.as_deref().unwrap_or("ether")
                    )),
                    Ok(None) => wrong.push(format!("log {i} is not a bridge delivery")),
                    Err(e) if !wrong.is_empty() => {
                        wrong.push(format!("delivery not checked: {e}"));
                    }
                    Err(e) => {
                        v.transactions.unverified += 1;
                        finding(
                            v,
                            Severity::Unverified,
                            a,
                            format!("delivery not checked: {e}"),
                        );
                        return;
                    }
                },
            }
        }
    }
    if wrong.is_empty() {
        v.transactions.agreed += 1;
    } else {
        v.transactions.mismatched += 1;
        finding(v, Severity::Mismatch, a, wrong.join("; "));
    }
}

/// Whether `a` finalizes withdrawal `w` as the trace recorded it on the rollup: `None` when
/// it does; `Some(Ok(why))` when it does not; `Some(Err(e))` when the receipt could not be
/// read.
async fn finalizes(
    rec: &AccountRecording,
    s: &dyn FactSource,
    a: &BridgeArrival,
    w: &ct_core::WithdrawalRef,
) -> Option<Result<String, ct_providers::ProviderError>> {
    let record = rec
        .txs
        .values()
        .filter_map(|t| t.bridge_deposits.as_ref())
        .flatten()
        .find(|d| d.withdrawal.as_ref() == Some(w));
    let Some(d) = record else {
        return Some(Ok(format!(
            "the withdrawal it finalizes ({} at {}) is not one the trace read",
            w.id, w.contract
        )));
    };
    let recipient = d.recipient.to_ascii_lowercase();
    if a.recipient.as_str().to_ascii_lowercase() != recipient || a.amount != d.amount {
        return Some(Ok(format!(
            "it pays {} to {} (the withdrawal: {} to {recipient})",
            a.amount, a.recipient, d.amount
        )));
    }
    let logs = match s.receipt_logs(&a.tx_hash).await {
        Ok(l) => l,
        Err(e) => return Some(Err(e)),
    };
    match super::eth::withdrawals::finalization(
        &logs,
        &super::check::withdrawal_fact(w),
        &d.depositor
            .as_ref()
            .map(|a| a.as_str().to_ascii_lowercase())
            .unwrap_or_default(),
        &recipient,
        d.amount,
    ) {
        Ok(i) if Some(i) == a.event_index => None,
        Ok(i) => Some(Ok(match a.event_index {
            Some(j) => format!("log {i} pays the withdrawal, not log {j}"),
            None => format!("log {i} pays the withdrawal; the trace names no log"),
        })),
        Err(why) => Some(Ok(why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tally;
    use crate::account::facts::{Delivery, Sees, TxFacts};
    use ct_core::{Address, Asset, Chain};
    use ct_providers::{ProviderError, Result};

    /// A rollup source that places the transaction in `block` and cannot read its receipt.
    struct Source {
        block: u64,
    }

    #[async_trait::async_trait]
    impl FactSource for Source {
        fn name(&self) -> &str {
            "second"
        }
        fn chain(&self) -> Chain {
            Chain::Optimism
        }
        async fn tx(&self, _: &str, _: Option<u64>) -> Result<Option<TxFacts>> {
            Ok(Some(TxFacts {
                block_height: self.block,
                time: Some(1_700_000_000),
                tx_index: None,
                success: true,
                from: None,
                fee: None,
                moves: Vec::new(),
                sees: Sees {
                    native: true,
                    internal: false,
                    token: true,
                },
                delivered: Vec::new(),
                deposits: None,
                unaddressed: None,
            }))
        }
        async fn is_contract(&self, _: &str) -> Result<bool> {
            unimplemented!()
        }
        async fn bridge_delivery(&self, _: &str, _: u32) -> Result<Option<Delivery>> {
            Err(ProviderError::Unavailable {
                source_name: "second".into(),
                detail: "down".into(),
            })
        }
    }

    async fn check(block: u64) -> Verification {
        let rec = AccountRecording {
            arrivals: vec![BridgeArrival {
                chain: Chain::Optimism,
                tx_hash: "0xaa".into(),
                block_height: 100,
                time: 1_700_000_000,
                recipient: Address::parse(
                    Chain::Optimism,
                    "0x4200000000000000000000000000000000000010",
                )
                .unwrap(),
                asset: Asset::native(Chain::Optimism),
                amount: 5,
                event_index: Some(3),
                withdrawal: None,
            }],
            ..Default::default()
        };
        let mut v = Verification {
            chain: Chain::Ethereum,
            sources: Vec::new(),
            verified_at: 0,
            trace_tip: None,
            transactions: Tally::default(),
            spends: Tally::default(),
            addresses: Tally::default(),
            histories: Tally::default(),
            findings: Vec::new(),
            gaps: Vec::new(),
            notes: Vec::new(),
            requests: None,
            remade: None,
            scope: Default::default(),
        };
        let source = Source { block };
        verify_arrivals(&rec, &[&source], &mut v, &AtomicBool::new(false)).await;
        v
    }

    #[tokio::test(start_paused = true)]
    async fn a_contradicted_arrival_stays_a_mismatch_when_its_delivery_cannot_be_read() {
        // Another block per the source, and the delivery event could not be read.
        let v = check(101).await;
        assert_eq!(
            (v.transactions.mismatched, v.transactions.unverified),
            (1, 0)
        );
        assert_eq!(v.findings.len(), 1);
        assert_eq!(v.findings[0].severity, Severity::Mismatch);
        assert!(v.findings[0].detail.contains("block 100 (source: 101)"));
        assert!(v.findings[0].detail.contains("delivery not checked"));
        // Nothing contradicted: only not checked, as before, after a second try; said once.
        let v = check(100).await;
        assert_eq!((v.transactions.checked, v.findings.len()), (1, 1));
        assert_eq!(
            (v.transactions.mismatched, v.transactions.unverified),
            (0, 1)
        );
        assert_eq!(v.findings[0].severity, Severity::Unverified);
    }
}
