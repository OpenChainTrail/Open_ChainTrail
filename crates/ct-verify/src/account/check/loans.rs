//! The loans of energy a name for an end rests on (ADR-0150): who lent to whom, read again.

use ct_providers::ProviderError;
use ct_trace::CheckStep;
use ct_trace::account::testing::FeeLoanFact;

use crate::report::Severity;

use super::plan::LOAN_WORK;
use super::run::{AccountRun, Asked, Fact};

impl<'p> AccountRun<'_, 'p> {
    /// Each such loan. Address facts, of the address lent to.
    pub(super) async fn check_fee_loans(
        &mut self,
        loans: &'p [(&'p String, &'p FeeLoanFact)],
        asked: &Asked<'_>,
    ) {
        for (tx, loan) in loans {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Addresses);
            let m = self.mark();
            self.check_fee_loan(tx, loan, asked).await;
            self.settle(&m, Fact::FeeLoan(tx, loan));
            self.worked(LOAN_WORK);
            self.report(CheckStep::Addresses);
        }
    }

    /// One of them: in `tx` the lender lent to the receiver, and it took effect.
    pub(super) async fn check_fee_loan(&mut self, tx: &str, loan: &FeeLoanFact, asked: &Asked<'_>) {
        self.out.addresses.checked += 1;
        let mut why = Vec::new();
        for s in asked.fact_sources {
            let differs = match s.fee_loan(tx).await {
                Ok(Some((lender, receiver)))
                    if lender == loan.lender && receiver == loan.receiver =>
                {
                    self.out.addresses.agreed += 1;
                    return;
                }
                Ok(Some((lender, receiver))) => format!("says {lender} lent to {receiver}"),
                Ok(None) => "shows no loan that took effect in it".to_string(),
                Err(ProviderError::Unsupported(_)) => continue,
                Err(e) => {
                    why.push(format!("{}: {e}", s.name()));
                    continue;
                }
            };
            self.out.addresses.mismatched += 1;
            let detail = format!(
                "the trace read in {tx} that {} lent energy or bandwidth to this address; {} {differs}",
                loan.lender,
                s.name()
            );
            self.note(Severity::Mismatch, &loan.receiver, detail);
            return;
        }
        self.out.addresses.unverified += 1;
        if why.is_empty() {
            why.push("no other source shows it".into());
        }
        let detail = format!(
            "who lent energy or bandwidth in {tx} not checked: {}",
            why.join("; ")
        );
        self.note(Severity::Unverified, &loan.receiver, detail);
    }
}

#[cfg(test)]
mod tests {
    use ct_core::Chain;
    use ct_trace::account::testing::{AccountRecording, FeeLoanFact};

    use super::super::ledger::{A, B, Ledger, hash};
    use super::super::verify_account_recording;
    use crate::report::{Severity, Verification};

    async fn checked(loan: Option<(&str, &str)>) -> Verification {
        let read = FeeLoanFact {
            lender: A.into(),
            receiver: B.into(),
        };
        let rec = AccountRecording {
            chain: Some(Chain::Ethereum),
            tip_height: Some(20),
            fee_loans: [(hash(7), read)].into(),
            ..Default::default()
        };
        let mut second = Ledger::default();
        second
            .loans
            .extend(loan.map(|(l, r)| (hash(7), (l.to_string(), r.to_string()))));
        verify_account_recording(&rec, &[&second], 0, &mut |_| {}).await
    }

    #[tokio::test]
    async fn who_lent_to_whom_is_read_again() {
        let v = checked(Some((A, B))).await;
        assert_eq!((v.addresses.checked, v.addresses.agreed), (1, 1));
        assert!(v.findings.is_empty());

        for (loan, said) in [
            (Some((B, B)), "lent to"),
            (Some((A, A)), "lent to"),
            (None, "no loan that took effect"),
        ] {
            let v = checked(loan).await;
            assert_eq!((v.addresses.agreed, v.addresses.mismatched), (0, 1));
            assert_eq!(v.findings[0].severity, Severity::Mismatch);
            assert!(v.findings[0].detail.contains(said));
        }
    }
}
