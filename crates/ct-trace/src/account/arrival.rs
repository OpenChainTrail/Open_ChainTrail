//! Where a bridge deposit arrived (ADR-0026): each deposit a trace recorded is looked up on
//! the chain it went to by the transaction its own records derive (`BridgeDeposit::arrival`),
//! never by amount or time. A withdrawal from a rollup is looked up on Ethereum by what its
//! portal or outbox knows it by (`BridgeDeposit::withdrawal`, ADR-0027). An arrival is a fact
//! of that chain; the trace there is a new trace, started at the recipient.

use async_trait::async_trait;
use ct_core::{ArrivalOutcome, BridgeArrival, BridgeDeposit, Chain};

use super::report::{AccountTraceReport, BridgeOutcome};

/// Reads what the chain a deposit went to shows for it.
#[async_trait]
pub trait ArrivalReader: Send + Sync {
    /// `Unknown` (with the reason) when it cannot tell, including when the chain cannot be
    /// read.
    async fn arrival(&self, deposit: &BridgeDeposit) -> ArrivalOutcome;
}

/// Readers of the chains bridged funds reach, one per chain (Alchemy): the rollups for
/// deposits from Ethereum (ADR-0026), Ethereum for withdrawals (ADR-0027).
pub struct BridgeArrivals {
    readers: Vec<ct_providers::Alchemy>,
}

impl BridgeArrivals {
    pub fn new(readers: Vec<ct_providers::Alchemy>) -> Self {
        BridgeArrivals { readers }
    }

    fn reader(&self, chain: Chain) -> Option<&ct_providers::Alchemy> {
        self.readers
            .iter()
            .find(|a| ct_providers::AccountProvider::chain(*a) == chain)
    }
}

impl BridgeArrivals {
    /// Where USDC burned by Circle's CCTP was minted (ADR-0117).
    async fn cctp(&self, d: &BridgeDeposit) -> ArrivalOutcome {
        let to = d.to_chain.as_ref().and_then(|c| ct_core::cctp_chain(c.id));
        let Some(there) = to else {
            return ArrivalOutcome::Unknown {
                reason: ct_providers::alchemy::underived_reason(d),
            };
        };
        let Some(reader) = self.reader(there) else {
            return ArrivalOutcome::Unknown {
                reason: format!("{} is not read here", there.display_name()),
            };
        };
        let from = d
            .cctp
            .as_ref()
            .and_then(|m| ct_core::cctp_chain(u64::from(m.from_domain)));
        let here = from.and_then(|c| self.reader(c));
        match ct_providers::alchemy::cctp_arrival(d, here, reader).await {
            Ok(o) => o,
            Err(e) => ArrivalOutcome::Unknown {
                reason: format!("{} could not be read: {e}", there.display_name()),
            },
        }
    }
}

#[async_trait]
impl ArrivalReader for BridgeArrivals {
    async fn arrival(&self, d: &BridgeDeposit) -> ArrivalOutcome {
        if let Some(w) = &d.withdrawal {
            let Some(reader) = self.reader(w.chain) else {
                return ArrivalOutcome::Unknown {
                    reason: format!("{} is not read here", w.chain.display_name()),
                };
            };
            return match reader.finalization(d).await {
                Ok(o) => o,
                Err(e) => ArrivalOutcome::Unknown {
                    reason: format!("{} could not be read: {e}", w.chain.display_name()),
                },
            };
        }
        if d.cctp.is_some() {
            return self.cctp(d).await;
        }
        let Some(r) = &d.arrival else {
            return ArrivalOutcome::Unknown {
                reason: ct_providers::alchemy::underived_reason(d),
            };
        };
        let Some(reader) = self.reader(r.chain) else {
            return ArrivalOutcome::Unknown {
                reason: format!("{} is not read here", r.chain.display_name()),
            };
        };
        match reader.arrival(d).await {
            Ok(o) => o,
            Err(e) => ArrivalOutcome::Unknown {
                reason: format!("{} could not be read: {e}", r.chain.display_name()),
            },
        }
    }
}

/// Look up every deposit the report recorded on the chain it went to, and keep each
/// arrival's outcome with its bridge exit. Returns the arrivals found (for the recording,
/// so "Verify facts" can check them on that chain).
pub async fn read_arrivals(
    report: &mut AccountTraceReport,
    reader: &dyn ArrivalReader,
) -> Vec<BridgeArrival> {
    let mut found = Vec::new();
    for lead in &mut report.leads {
        for exit in &mut lead.bridge_exits {
            let BridgeOutcome::Recorded {
                deposit, identical, ..
            } = &exit.outcome
            else {
                continue;
            };
            // Identical records each have their own transaction there (derived from their
            // position, or their own withdrawal id): which one is this transfer's is not
            // known, so none is read as its arrival.
            let cctp = deposit
                .cctp
                .as_ref()
                .and(deposit.to_chain.as_ref())
                .and_then(|c| ct_core::cctp_chain(c.id));
            let there = match (&deposit.withdrawal, &deposit.arrival) {
                (Some(w), _) => Some(("withdrawals", w.chain)),
                (None, Some(r)) => Some(("deposits", r.chain)),
                (None, None) => cctp.map(|c| ("burns", c)),
            };
            if *identical > 0
                && let Some((what, there)) = there
            {
                exit.arrival = Some(ArrivalOutcome::Unknown {
                    reason: format!(
                        "the transaction has {} identical {what}, each with its own transaction \
                         on {}: which of them is this transfer's is not known",
                        identical + 1,
                        there.display_name()
                    ),
                });
                continue;
            }
            let o = reader.arrival(deposit).await;
            if let ArrivalOutcome::Arrived(a) = &o
                && !found.contains(a)
            {
                found.push(a.clone());
            }
            exit.arrival = Some(o);
        }
    }
    found
}

/// The chains read for the arrivals of a trace on `chain`: those its bridges lead to that this
/// app reads, and the chain itself, whose other burns say whether a CCTP mint can be another's
/// (ADR-0117).
pub fn arrival_chains(chain: Chain) -> &'static [Chain] {
    match chain {
        Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base => &[
            Chain::Ethereum,
            Chain::Arbitrum,
            Chain::Optimism,
            Chain::Base,
        ],
        _ => &[],
    }
}
