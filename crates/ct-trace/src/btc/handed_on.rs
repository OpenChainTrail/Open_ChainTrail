//! Forward: a busy address that is a company's deposit address all the same (TRACING.md §3.3a): it hands
//! every payment on, whole and alone, to one company's account at another exchange (ADR-0195), or its
//! payments out are sweeps together with other addresses of one company (ADR-0201).

use ct_core::{Address, Claim, Confidence, Label, UtxoTx};
use ct_heuristics::btc::deposit::{
    HANDED_ON_TO_ACCOUNT, could_hand_on, handed_on, swept_with_others,
};

use super::{Endpoint, Tracer, company_title, label_evidence, stop_reason, surer};
use crate::report::StopReason;

/// Whether the label is the company's account at another company (ADR-0196).
fn account_elsewhere(label: &Label) -> bool {
    label.shown() != label.entity
}

impl Tracer<'_> {
    /// The end at the busy `address` with a name, where the newest page of its history gives one. One
    /// page is read, and counts against the address checks' budget; not read, the end stays a busy
    /// wallet without a name.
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
        if !self.deposit_rule_applies(address) {
            return Ok(None);
        }
        if self.stats.addresses_checked >= self.check_budget() {
            self.stats.address_checks_skipped += 1;
            self.busy_deposits.insert(address.clone(), None);
            return Ok(None);
        }
        self.stats.addresses_checked += 1;
        let found = match self.provider.address_txs(address, None).await {
            Ok(page) => (fits
                .then(|| self.named_by_accounts(address, &page))
                .flatten())
            .or_else(|| self.named_by_sweeps(address, &page)),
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

    /// The company whose other addresses are spent with the busy `address`; where none of those has a
    /// label, the one whose own wallet, by a High label, its payments went to.
    fn named_by_sweeps(&self, address: &Address, page: &[UtxoTx]) -> Option<Endpoint> {
        let spends: Vec<UtxoTx> =
            (swept_with_others(address, page)?.into_iter().cloned()).collect();
        let beside = self.spent_together(address, &spends);
        let none_labelled = || {
            (spends.iter().flat_map(|t| t.input_addresses()))
                .all(|a| a == address || self.label_of(a).is_none())
        };
        let (l, why) = match beside {
            Some(named) => named,
            None if none_labelled() => self.paid_own_wallet(&spends)?,
            None => return None,
        };
        Some((
            format!("Likely {}: deposit address", company_title(&l)),
            l.category,
            Claim::Inference {
                heuristic: "service.deposit_address".into(),
                confidence: l.claim.confidence().min(Confidence::Medium),
                evidence: vec![
                    format!(
                        "busy, but its newest {} payments out are sweeps: most also spend 2 or more other \
                         addresses, and none pays anything back to it",
                        spends.len()
                    ),
                    why,
                    "read from the newest page of its history to date, not only up to this transfer".into(),
                    label_evidence(&l),
                ],
            },
        ))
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
            format!("Likely {}: deposit address", company_title(&l)),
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
