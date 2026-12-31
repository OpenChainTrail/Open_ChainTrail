//! Payments into Relay and the transactions that answer them (ADR-0180), each checked against a source of
//! its chain: that the payment's receipt holds the depository's own record of the number, and that the other
//! transaction succeeded and ends its call data with it. Read here from the event's ABI again, apart from
//! the note's reader (`ct_core::relay`).

use std::sync::atomic::{AtomicBool, Ordering};

use ct_core::{Chain, RelayLink};
use ct_providers::ProviderError;
use ct_trace::account::testing::AccountRecording;
use serde_json::Value;

use super::facts::FactSource;
use crate::second_try::{self, Failures};
use crate::{Finding, Severity, Verification};

const DEPOSITORY: &str = "0x4cd00e387622c35bddb9b4c962c136462338bc31";
/// Each event of a payment in, with how many bytes its record holds: the last 32 are the number.
const RECORDS: [(&str, usize); 2] = [
    (
        "0x8032066556caf3967d8fec4ad22a2d9e1e9576556b2903a0fcd5b1fd201e3477",
        96,
    ),
    (
        "0x49fed1d0b752ce30eee63c7a81133f3363b532fec5d4d7dd1ccfd005de4555e1",
        128,
    ),
];

/// The chains whose sources check `rec`'s payments into Relay.
pub fn relayed_check_chains(rec: &AccountRecording) -> Vec<Chain> {
    let both = rec.relayed.iter().flat_map(|l| [l.paid_on, l.answered_on]);
    let mut chains: Vec<Chain> = both.collect();
    chains.sort();
    chains.dedup();
    chains
}

/// Whether a receipt's logs hold the depository's record of a payment with this number.
fn records(logs: &[Value], number: &str) -> bool {
    let is = |v: &Value, text: &str| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(text));
    logs.iter()
        .filter(|l| is(&l["address"], DEPOSITORY) && l["removed"] != true)
        .any(|l| {
            let data = l["data"].as_str().and_then(|d| d.strip_prefix("0x"));
            let bytes = data.and_then(|d| hex::decode(d).ok()).unwrap_or_default();
            let of = |(topic, long): &(&str, usize)| {
                is(&l["topics"][0], topic)
                    && bytes.len() == *long
                    && hex::encode(&bytes[long - 32..]) == number
            };
            RECORDS.iter().any(of)
        })
}

/// What is wrong with a link, `None` when nothing is; an error where a source did not answer.
async fn wrong(
    l: &RelayLink,
    paid: &dyn FactSource,
    answered: &dyn FactSource,
) -> Result<Option<String>, ProviderError> {
    let logs = paid.receipt_logs(&l.paid_tx).await?;
    if l.number.len() != 64 || !records(&logs, &l.number) {
        return Ok(Some(format!(
            "{} shows no payment into Relay with that number in {}",
            paid.name(),
            l.paid_tx
        )));
    }
    if l.answer_tx == l.paid_tx {
        return Ok(Some("it is the payment itself".into()));
    }
    let data = answered.call_data(&l.answer_tx).await?;
    if !data.ends_with(&l.number) {
        let who = answered.name();
        return Ok(Some(format!("its call data at {who} does not end with it")));
    }
    let fact = answered.tx(&l.answer_tx, None).await?;
    let failed = fact.is_none_or(|f| !f.success);
    Ok(failed.then(|| format!("{} does not show it succeed", answered.name())))
}

/// Check every payment into Relay in `rec` against the sources of its two chains, adding to `v` (each counts
/// as a transaction checked). One whose chains have no source here is a gap; one a source did not answer for
/// is asked once more after a pause, unless `stop` is set.
pub async fn verify_relayed(
    rec: &AccountRecording,
    sources: &[&dyn FactSource],
    v: &mut Verification,
    stop: &AtomicBool,
) {
    let failures = Failures::default();
    let watched = second_try::watch(sources, &failures);
    let on = |c: Chain| watched.iter().find(|s| s.chain() == c);
    for l in &rec.relayed {
        let (Some(paid), Some(answered)) = (on(l.paid_on), on(l.answered_on)) else {
            let gap = "payments through Relay: not checked (needs your Infura key, which checks them on Infura's nodes for both chains)";
            if !v.gaps.iter().any(|g| g == gap) {
                v.gaps.push(gap.into());
            }
            continue;
        };
        for s in [paid, answered] {
            if !v.sources.iter().any(|n| n == s.name()) {
                v.sources.push(s.name().to_string());
            }
        }
        let failed = failures.count();
        let mut found = wrong(l, paid, answered).await;
        if found.is_err() && failures.count() > failed {
            failures.pause(stop).await;
            if !stop.load(Ordering::Relaxed) {
                found = wrong(l, paid, answered).await;
            }
        }
        v.transactions.checked += 1;
        let (severity, why) = match found {
            Ok(None) => {
                v.transactions.agreed += 1;
                continue;
            }
            Ok(Some(why)) => {
                v.transactions.mismatched += 1;
                (Severity::Mismatch, why)
            }
            Err(e) => {
                v.transactions.unverified += 1;
                (Severity::Unverified, format!("not checked: {e}"))
            }
        };
        v.findings.push(Finding {
            severity,
            subject: l.answer_tx.clone(),
            detail: format!(
                "payment through Relay, answered on {}: {why}",
                l.answered_on.display_name()
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use serde_json::json;

    use super::super::facts::{Sees, TxFacts};
    use super::*;
    use crate::Tally;

    const NUMBER: &str = "054d913fea49c2e848db1b508e097f8a338773a1a6c301836ec1f811826c234a";

    struct Node {
        chain: Chain,
        data: &'static str,
        success: bool,
    }

    #[async_trait]
    impl FactSource for Node {
        fn name(&self) -> &str {
            self.chain.display_name()
        }
        fn chain(&self) -> Chain {
            self.chain
        }
        async fn tx(&self, _: &str, _: Option<u64>) -> Result<Option<TxFacts>, ProviderError> {
            Ok(Some(TxFacts {
                block_height: 1,
                time: None,
                tx_index: None,
                success: self.success,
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
        async fn is_contract(&self, _: &str) -> Result<bool, ProviderError> {
            unimplemented!()
        }
        async fn receipt_logs(&self, _: &str) -> Result<Vec<Value>, ProviderError> {
            let data = format!("0x{:0>64}{:0>64}{NUMBER}", "a1".repeat(20), "ff");
            Ok(vec![
                json!({"address": DEPOSITORY, "topics": [RECORDS[0].0], "data": data}),
            ])
        }
        async fn call_data(&self, _: &str) -> Result<String, ProviderError> {
            Ok(format!("0xa9059cbb{}", self.data))
        }
    }

    async fn check(number: &str, data: &'static str, success: bool, both: bool) -> Verification {
        let rec = AccountRecording {
            relayed: vec![RelayLink {
                number: number.into(),
                paid_on: Chain::Ethereum,
                paid_tx: "0xaa".into(),
                answered_on: Chain::Base,
                answer_tx: "0xbb".into(),
            }],
            ..Default::default()
        };
        assert_eq!(relayed_check_chains(&rec), [Chain::Ethereum, Chain::Base]);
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
        let node = |chain| Node {
            chain,
            data,
            success,
        };
        let (here, there) = (node(Chain::Ethereum), node(Chain::Base));
        let sources: Vec<&dyn FactSource> = if both {
            vec![&here, &there]
        } else {
            vec![&here]
        };
        verify_relayed(&rec, &sources, &mut v, &AtomicBool::new(false)).await;
        v
    }

    #[tokio::test]
    async fn the_number_is_read_again_on_both_chains() {
        let v = check(NUMBER, NUMBER, true, true).await;
        assert_eq!((v.transactions.agreed, v.findings.len()), (1, 0));
        // Another number at the end, a number the payment does not state, a failed transaction.
        let other = "f5d4d913fea49c2e848db1b508e097f8a338773a1a6c301836ec1f811826c234";
        for (number, data, success) in [
            (NUMBER, other, true),
            (other, other, true),
            (NUMBER, NUMBER, false),
        ] {
            let v = check(number, data, success, true).await;
            assert_eq!(v.transactions.mismatched, 1);
            assert_eq!(v.findings[0].severity, Severity::Mismatch);
        }
        // Without a source of the other chain it is a gap, not a finding.
        let v = check(NUMBER, NUMBER, true, false).await;
        assert_eq!((v.transactions.checked, v.gaps.len()), (0, 1));
    }
}
