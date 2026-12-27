//! Histories the trace did not read because a source said they are too long (ADR-0118): their
//! transfers counted at another source.

use ct_providers::TransfersPast;
use ct_trace::CheckStep;

use crate::report::Severity;

use super::plan::long_work;
use super::run::{AccountRun, Asked, Fact};
use super::sources::{FactKind, same_service};

/// Transfers an address may make to itself in such a history: a source lists them, the trace leaves
/// them out (TRACING.md §4). The checker's own number; a test holds it to the engine's.
const TO_ITSELF: u32 = 100;

impl<'p> AccountRun<'_, 'p> {
    /// Each history said to be too long, counted. Address facts.
    pub(super) async fn check_long_histories(
        &mut self,
        long: &'p [(&'p String, &'p TransfersPast)],
        asked: &Asked<'_>,
    ) {
        for (key, past) in long {
            if self.should_stop() {
                break;
            }
            self.report(CheckStep::Addresses);
            let m = self.mark();
            self.check_long(key, past, asked).await;
            self.settle(&m, Fact::Long(key, past));
            self.worked(long_work(past));
            self.report(CheckStep::Addresses);
        }
    }

    /// One of them (`address|token`), counted and noted: more transfers with others than the
    /// trace reads, up to the tip it ended at, by a source other than the one that said so.
    pub(super) async fn check_long(&mut self, key: &str, past: &TransfersPast, asked: &Asked<'_>) {
        self.out.addresses.checked += 1;
        let Some((address, token)) = key.split_once('|') else {
            self.out.addresses.mismatched += 1;
            let what = "not the key of a history (address|token)";
            self.note(Severity::Mismatch, key, what.into());
            return;
        };
        let limit = past.listed.saturating_sub(TO_ITSELF);
        let n = u64::from(limit) + 1;
        // Counted before a payment, or up to the block the trace ended at.
        let (until, when) = match past.before {
            Some(b) => (
                asked.tip.min(b.saturating_sub(1)),
                format!(" before block {b}"),
            ),
            None => (asked.tip, String::new()),
        };
        let (mut fewer, mut why) = (Vec::new(), Vec::new());
        for s in asked.fact_sources {
            if same_service(s.name(), &past.source, FactKind::Address) {
                continue;
            }
            match s.transfers_at_least(address, token, n, until).await {
                Ok(true) => {
                    self.out.addresses.agreed += 1;
                    return;
                }
                Ok(false) => fewer.push(s.name().to_string()),
                Err(ct_providers::ProviderError::Unsupported(_)) => {}
                Err(e) => why.push(format!("{}: {e}", s.name())),
            }
        }
        // Two indexes that disagree on a count prove neither wrong: said as not checked, as
        // the activity counts are.
        self.out.addresses.unverified += 1;
        let detail = if !fewer.is_empty() {
            format!(
                "more than {limit} transfers of {token}{when} by {}'s list; {} lists fewer",
                past.source,
                fewer.join(", ")
            )
        } else if why.is_empty() {
            format!(
                "more than {limit} transfers of {token}{when} by {}'s list: no other source counts them",
                past.source
            )
        } else {
            format!(
                "more than {limit} transfers of {token}{when} not checked: {}",
                why.join("; ")
            )
        };
        self.note(Severity::Unverified, address, detail);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_room_for_transfers_to_itself_is_the_engines() {
        assert_eq!(super::TO_ITSELF, ct_trace::account::SELF_TRANSFER_ROOM);
    }
}
