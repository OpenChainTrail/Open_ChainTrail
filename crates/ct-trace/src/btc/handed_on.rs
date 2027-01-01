//! Forward: a busy address that hands every payment on, whole and alone, to one company's account at
//! another exchange (TRACING.md §3.3a, ADR-0189). Busy as it is, it is that company's deposit address.

use ct_core::{Address, Claim, Confidence, Label, UtxoTx};
use ct_heuristics::btc::deposit::{HANDED_ON_TO_ACCOUNT, could_hand_on, handed_on};

use super::{Endpoint, Tracer, label_evidence, label_title, stop_reason, surer};
use crate::report::StopReason;

/// Whether the label says so: a part of its note, its role, begins "‹company›'s account at ".
fn account_elsewhere(label: &Label) -> bool {
    let begins = format!("{}'s account at ", label.entity);
    (label.note.as_deref()).is_some_and(|n| n.split(';').any(|p| p.trim().starts_with(&begins)))
}

impl Tracer<'_> {
    /// The end at the busy `address` with a name, where the newest page of its history gives one. One
    /// page is read, only where the counts fit, and counts against the address checks' budget; not
    /// read, the end stays a busy wallet without a name.
    pub(super) async fn busy_deposit(
        &mut self,
        address: &Address,
    ) -> Result<Option<Endpoint>, StopReason> {
        if let Some(known) = self.busy_deposits.get(address) {
            return Ok(known.clone());
        }
        let fits = (self.summaries.get(address))
            .and_then(|s| s.as_ref())
            .is_some_and(could_hand_on);
        if !fits || !self.deposit_rule_applies(address) {
            return Ok(None);
        }
        if self.stats.addresses_checked >= self.check_budget() {
            self.stats.address_checks_skipped += 1;
            return Ok(None);
        }
        self.stats.addresses_checked += 1;
        let found = match self.provider.address_txs(address, None).await {
            Ok(page) => self.named_by_accounts(address, &page),
            Err(e) => {
                let stop = stop_reason(&e, "address history could not be read");
                if matches!(stop, StopReason::Stopped) {
                    return Err(stop);
                }
                self.stats.address_checks_failed += 1;
                None
            }
        };
        self.busy_deposits.insert(address.clone(), found.clone());
        Ok(found)
    }

    fn named_by_accounts(&self, address: &Address, page: &[UtxoTx]) -> Option<Endpoint> {
        let paid = handed_on(address, page)?;
        let labels: Vec<Label> = (paid.iter())
            .map(|a| self.label_of(a).filter(|l| self.stops_at(l)))
            .collect::<Option<_>>()?;
        let accounts: Vec<&Label> = labels.iter().filter(|l| account_elsewhere(l)).collect();
        let l = (accounts.iter().copied())
            .reduce(|a, b| if surer(b, a) { b } else { a })?
            .clone();
        let one = (labels.iter()).all(|x| x.entity.eq_ignore_ascii_case(&l.entity));
        if accounts.len() < HANDED_ON_TO_ACCOUNT || !one {
            return None;
        }
        Some((
            format!("Likely {}: deposit address", label_title(&l)),
            l.category,
            Claim::Inference {
                heuristic: "service.deposit_address".into(),
                confidence: l.claim.confidence().min(Confidence::Medium),
                evidence: vec![
                    format!(
                        "each of its newest {} payments out went on whole and alone to an address that \
                         labels give to {}, {} of them to an account it holds at another exchange",
                        paid.len(),
                        l.entity,
                        accounts.len()
                    ),
                    "read from the newest page of its history to date, not only up to this transfer".into(),
                    "the other reading: one owner who pays that company this way, each payment on its own"
                        .into(),
                    label_evidence(&l),
                ],
            },
        ))
    }
}
