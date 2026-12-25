//! Accounts the trace took to be run by their own keys, which a name from another chain rests on
//! (ADR-0133): who signed the transaction that shows it, read again.

use ct_providers::ProviderError;
use ct_trace::CheckStep;

use crate::report::Severity;

use super::plan::SIGNER_WORK;
use super::run::{AccountRun, Asked, Fact};

impl<'p> AccountRun<'_, 'p> {
    /// Each such account. Address facts.
    pub(super) async fn check_own_keys(
        &mut self,
        own_keys: &'p [(&'p String, &'p String)],
        asked: &Asked<'_>,
    ) {
        for (address, tx) in own_keys {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Addresses);
            let m = self.mark();
            self.check_own_key(address, tx, asked).await;
            self.settle(&m, Fact::OwnKey(address, tx));
            self.worked(SIGNER_WORK);
            self.report(CheckStep::Addresses);
        }
    }

    /// One of them: `tx` is signed with `address`'s own key.
    pub(super) async fn check_own_key(&mut self, address: &str, tx: &str, asked: &Asked<'_>) {
        self.out.addresses.checked += 1;
        let mut why = Vec::new();
        for s in asked.fact_sources {
            match s.signer(tx).await {
                Ok(Some(by)) if by == address => {
                    self.out.addresses.agreed += 1;
                    return;
                }
                Ok(Some(by)) => {
                    self.out.addresses.mismatched += 1;
                    let detail = format!(
                        "the trace took {tx} as signed with this account's own key; {} says {by} signed it",
                        s.name()
                    );
                    self.note(Severity::Mismatch, address, detail);
                    return;
                }
                Ok(None) => why.push(format!("{}: shows no single signature for it", s.name())),
                Err(ProviderError::Unsupported(_)) => {}
                Err(e) => why.push(format!("{}: {e}", s.name())),
            }
        }
        self.out.addresses.unverified += 1;
        if why.is_empty() {
            why.push("no other source shows it".into());
        }
        let detail = format!("who signed {tx} not checked: {}", why.join("; "));
        self.note(Severity::Unverified, address, detail);
    }
}

#[cfg(test)]
mod tests {
    use ct_core::Chain;
    use ct_trace::account::testing::AccountRecording;

    use super::super::ledger::{A, B, Ledger, hash};
    use super::super::verify_account_recording;
    use crate::report::{Severity, Verification};

    async fn checked(signer: Option<&str>) -> Verification {
        let rec = AccountRecording {
            chain: Some(Chain::Ethereum),
            tip_height: Some(20),
            own_keys: [(A.to_string(), hash(7))].into(),
            ..Default::default()
        };
        let mut second = Ledger::default();
        second
            .signers
            .extend(signer.map(|s| (hash(7), s.to_string())));
        verify_account_recording(&rec, &[&second], 0, &mut |_| {}).await
    }

    #[tokio::test]
    async fn who_signed_is_read_again() {
        let v = checked(Some(A)).await;
        assert_eq!((v.addresses.checked, v.addresses.agreed), (1, 1));
        assert!(v.findings.is_empty(), "{:?}", v.findings);

        let v = checked(Some(B)).await;
        assert_eq!(v.addresses.mismatched, 1);
        assert_eq!(v.findings[0].severity, Severity::Mismatch);
        assert!(v.findings[0].detail.contains(B));

        let v = checked(None).await;
        assert_eq!((v.addresses.agreed, v.addresses.unverified), (0, 1));
    }
}
