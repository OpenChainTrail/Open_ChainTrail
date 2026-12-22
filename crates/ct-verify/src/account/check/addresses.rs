//! Addresses (contract or wallet, activity) and balances at a block.

use ct_trace::CheckStep;

use crate::account::facts::FactSource;
use crate::report::Severity;

use super::bands::activity_bands;
use super::code::code_checks;
use super::plan::{BALANCE_WORK, account_work};
use super::run::{AccountRun, Asked, Fact};
use super::sources::{FactKind, answered_account, same_service};

impl<'p> AccountRun<'_, 'p> {
    /// Every address's facts the trace read (contract or not, activity band, code), against
    /// the sources other than the one that gave them.
    pub(super) async fn check_addresses(
        &mut self,
        accounts: &'p [(&'p String, &'p ct_core::AccountSummary)],
        asked: &Asked<'_>,
    ) {
        for (address, a) in accounts {
            if self.should_stop() {
                break;
            }
            // Said as it starts: a busy address's activity count can take minutes.
            self.report(CheckStep::Addresses);
            let start = self.work_done;
            let m = self.mark();
            self.check_address(address, a, asked).await;
            self.settle(&m, Fact::Address(address, a));
            // The address's own estimate, whatever its count took (a count it overran was
            // added to the total as it went).
            self.work_done = self.work_done.max(start + account_work(a));
            self.report(CheckStep::Addresses);
        }
    }

    /// One address's facts, counted and noted; also whether a source could count its activity,
    /// and whether its counts needed a source that is not the one that gave them.
    pub(super) async fn check_address(
        &mut self,
        address: &str,
        a: &ct_core::AccountSummary,
        asked: &Asked<'_>,
    ) {
        let (fact_sources, tip) = (asked.fact_sources, asked.tip);
        // Never the source that gave the trace these facts, nor one reading the same service
        // (audit LA-5: TronGrid's node API counts from the lists TronGrid's reader counted).
        let by = answered_account(self.rec, address);
        let checkers: Vec<&dyn FactSource> = fact_sources
            .iter()
            .copied()
            .filter(|s| by.is_none_or(|b| !same_service(s.name(), b, FactKind::Address)))
            .collect();
        let left_out = checkers.len() < fact_sources.len();
        let sources = checkers.as_slice();
        let mut agree = 0;
        let mut contra = Vec::new();
        let mut unavailable = Vec::new();
        for s in sources {
            match s.is_contract(address).await {
                Ok(c) if c == a.is_contract => agree += 1,
                Ok(c) => {
                    contra.push(format!("{}: contract {c}", s.name()));
                }
                Err(ct_providers::ProviderError::Unsupported(_)) => {}
                Err(e) => unavailable.push(e.to_string()),
            }
        }
        self.out.addresses.checked += 1;
        let what = format!(
            "recorded as {}a contract",
            if a.is_contract { "" } else { "not " }
        );
        // The busy-wallet band the trace's counts put it in, as every counting source sees it;
        // its progress said every [`COUNT_STEP`] movements counted.
        let bands = {
            let start = self.work_done;
            let budget = account_work(a);
            let mut tick = |units: u64| {
                let before = self.work_done.max(start + budget);
                self.work_done += units;
                // A count past its estimate: the rest of the work is no less than it was.
                self.work_total += self.work_done.saturating_sub(before);
                self.report(CheckStep::Addresses);
            };
            activity_bands(address, a, sources, tip, &mut tick).await
        };
        // Counts left unchecked because only their own source could count them are this
        // address's finding below, not the trace's gap.
        let counts_needed = !bands.moot && !left_out;
        // Its code hash and the name in its verified source (ADR-0024).
        let code = code_checks(address, a, sources).await;
        for n in bands.notes.iter().chain(&code.notes) {
            self.note(Severity::Note, address, n.clone());
        }
        let mut wrong = code.wrong;
        let mut why = Vec::new();
        if !contra.is_empty() && agree == 0 {
            wrong.insert(0, format!("{what}; {}", contra.join("; ")));
        } else if !contra.is_empty() {
            why.push(format!(
                "{what}; the sources disagree: {}",
                contra.join("; ")
            ));
        } else if agree == 0 && unavailable.is_empty() && left_out {
            why.push(format!(
                "{what}; not checked: no source other than {}, which gave the trace these facts, checks it",
                by.unwrap_or_default()
            ));
        } else if agree == 0 {
            why.push(format!("contract check: {}", unavailable.join("; ")));
        }
        if !bands.counted && !bands.moot && left_out {
            why.push(format!(
                "activity: recorded {} transactions and {} token transfers; not checked: no source other than {}, which gave the trace these counts, counts it",
                a.tx_count,
                a.token_transfer_count,
                by.unwrap_or_default()
            ));
        }
        why.extend(bands.problems);
        why.extend(code.problems);
        if !wrong.is_empty() {
            self.out.addresses.mismatched += 1;
            wrong.extend(why);
            self.note(Severity::Mismatch, address, wrong.join("; "));
        } else if !why.is_empty() {
            self.out.addresses.unverified += 1;
            self.note(Severity::Unverified, address, why.join("; "));
        } else {
            self.out.addresses.agreed += 1;
        }
        self.activity.counted |= bands.counted;
        self.activity.needed |= counts_needed;
    }

    /// Balances the trace read at blocks to place ether its source does not list (ADR-0026):
    /// each read again from a source other than the one the trace used. Address facts.
    pub(super) async fn check_balances(
        &mut self,
        balances: &'p [(&'p String, &'p String)],
        asked: &Asked<'_>,
    ) {
        for (key, read) in balances {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Balances);
            let m = self.mark();
            self.balance_checked |= self.check_balance(key, read, asked.fact_sources).await;
            self.settle(&m, Fact::Balance(key, read));
            self.worked(BALANCE_WORK);
            self.report(CheckStep::Balances);
        }
    }

    /// One balance at a block (`address|block`), counted and noted; true when a source
    /// answered for it, or failed to.
    pub(super) async fn check_balance(
        &mut self,
        key: &str,
        read: &str,
        sources: &[&dyn FactSource],
    ) -> bool {
        let Some((address, block)) = key
            .rsplit_once('|')
            .and_then(|(a, b)| Some((a, b.parse::<u64>().ok()?)))
        else {
            self.out.addresses.checked += 1;
            self.out.addresses.mismatched += 1;
            self.note(
                Severity::Mismatch,
                key,
                "not a balance key (address|block)".into(),
            );
            return false;
        };
        let Ok(read) = read.parse::<u128>() else {
            self.out.addresses.checked += 1;
            self.out.addresses.mismatched += 1;
            self.note(
                Severity::Mismatch,
                address,
                format!("balance {read:?} is not a number"),
            );
            return false;
        };
        let mut seen = None;
        let mut why = Vec::new();
        for s in sources {
            match s.balance_at(address, block).await {
                Ok(b) => {
                    seen = Some((s.name(), b));
                    break;
                }
                Err(ct_providers::ProviderError::Unsupported(_)) => {}
                Err(e) => why.push(format!("{}: {e}", s.name())),
            }
        }
        if seen.is_none() && why.is_empty() {
            return false;
        }
        self.out.addresses.checked += 1;
        match seen {
            Some((_, b)) if b == read => self.out.addresses.agreed += 1,
            Some((name, b)) => {
                self.out.addresses.mismatched += 1;
                self.note(
                    Severity::Mismatch,
                    address,
                    format!("balance after block {block}: the trace read {read}, {name} says {b}"),
                );
            }
            None => {
                self.out.addresses.unverified += 1;
                self.note(
                    Severity::Unverified,
                    address,
                    format!(
                        "balance after block {block} not checked: {}",
                        why.join("; ")
                    ),
                );
            }
        }
        true
    }
}
