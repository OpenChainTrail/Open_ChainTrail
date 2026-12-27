//! Forward: whether the wallet that spent a coin pays many people, one small batch after
//! another (TRACING.md §3.4b, ADR-0156). The rule itself is
//! [`ct_heuristics::btc::batch_chain`]; here its payments are read and the wallet is named.

use ct_core::{Confidence, EntityCategory, Label, UtxoTx};
use ct_heuristics::btc::BatchRun;
use ct_heuristics::btc::batch_chain::BATCH_RUN_STEPS;

use super::{Tracer, inconsistent, label_evidence, stop_reason};
use crate::report::StopReason;

/// A wallet that pays many people in batches.
#[derive(Debug, Clone)]
pub(super) struct BatchPayer {
    /// The one service that labels name on the coins its payments spent.
    pub(super) label: Option<Label>,
    pub(super) evidence: Vec<String>,
}

impl Tracer<'_> {
    /// The wallet that made `tx`, where its payments from `tx` on reach the receivers of a
    /// batch payout. Never at the start of the trace, nor for a labelled perpetrator's own
    /// payments. `Err`: a payment of the run could not be read.
    pub(super) async fn batch_payer(
        &mut self,
        tx: &UtxoTx,
        exempt: bool,
    ) -> Result<Option<BatchPayer>, StopReason> {
        if !self.config.batch_runs || exempt || self.config.stop_confidence > Confidence::Medium {
            return Ok(None);
        }
        if let Some(found) = self.batch_payers.get(&tx.txid) {
            return Ok(found.clone());
        }
        let found = self.batch_run(tx).await?;
        self.batch_payers.insert(tx.txid.clone(), found.clone());
        Ok(found)
    }

    async fn batch_run(&mut self, tx: &UtxoTx) -> Result<Option<BatchPayer>, StopReason> {
        let Some(mut run) = BatchRun::start(tx) else {
            return Ok(None);
        };
        let mut payments = vec![tx.clone()];
        loop {
            let last = payments.last().expect("begins with one");
            if self.not_the_wallets(last) {
                return Ok(None);
            }
            if run.reached() {
                break;
            }
            let Some(vout) = BatchRun::goes_on_at(last) else {
                return Ok(None);
            };
            if payments.len() > BATCH_RUN_STEPS {
                return Ok(None);
            }
            let from = last.txid.clone();
            let spend = (self.spend_of(&from, vout).await).map_err(|e| unread(&e))?;
            let Some(next) = spend.spending_txid.filter(|_| spend.spent) else {
                return Ok(None);
            };
            let Some(next) = self.looked_at(&next).await? else {
                return Ok(None);
            };
            if inconsistent(&next) || !run.join(last, &next) {
                return Ok(None);
            }
            payments.push(next);
        }
        if run.may_be_one_holder() {
            return Ok(None);
        }
        let label = self.payer_named(&payments);
        let mut evidence = vec![
            format!(
                "this payment and the next {} of the same wallet pay {} different addresses, at most {} in one",
                payments.len() - 1,
                run.receivers(),
                run.largest
            ),
            "each of them spends the largest output of the one before within 24 hours and is put \
             together the same way: likely one wallet"
                .into(),
            format!("the payments: {}", run.payments.join(", ")),
            "what it pays belongs to the people it pays, so the trace does not follow it".into(),
            "the other reading, one owner dividing their own money, is not ruled out: that often \
             makes equal amounts or addresses all of one type, and here neither is so"
                .into(),
        ];
        match &label {
            Some(l) => {
                evidence.push(format!(
                    "one of these payments spends a coin of {}",
                    l.address
                ));
                evidence.push(label_evidence(l));
            }
            None => evidence.push("nothing shows whose wallet it is".into()),
        }
        Ok(Some(BatchPayer { label, evidence }))
    }

    /// A payment that labels show to be a perpetrator's or a listed person's own.
    fn not_the_wallets(&self, tx: &UtxoTx) -> bool {
        self.perpetrator_inputs(tx)
            .is_some_and(|(_, n, d)| n * 2 >= d)
            || tx
                .input_addresses()
                .iter()
                .any(|a| self.start_addresses.contains(*a))
    }

    /// A payment of the run, read outside the trace's budget as a sample is. `None` where that
    /// allowance is used up: the rule is then not asked, and the coin followed as without it.
    async fn looked_at(&mut self, txid: &str) -> Result<Option<UtxoTx>, StopReason> {
        if let Some(t) = self.txs.get(txid).or_else(|| self.samples.get(txid)) {
            return Ok(Some(t.clone()));
        }
        if self.samples.len() as u32 >= self.config.max_txs {
            return Ok(None);
        }
        let t = (self.provider.tx(txid).await).map_err(|e| unread(&e))?;
        self.keys.note(&t);
        self.samples.insert(txid.to_string(), t.clone());
        Ok(Some(t))
    }

    /// The one service named by labels on the addresses the payments spent from (TRACING.md
    /// §3.4b); `None` where they name two, or where such a label can stand on other people's
    /// addresses.
    fn payer_named(&self, payments: &[UtxoTx]) -> Option<Label> {
        let mut best: Option<Label> = None;
        for a in payments.iter().flat_map(|t| t.input_addresses()) {
            let Some(l) = self.label_of(a).filter(|l| self.stops_at(l)) else {
                continue;
            };
            if matches!(
                l.category,
                EntityCategory::Mixer | EntityCategory::MiningPool | EntityCategory::Sanctioned
            ) {
                return None;
            }
            match &best {
                Some(b) if !b.entity.eq_ignore_ascii_case(&l.entity) => return None,
                Some(b) if b.claim.confidence() >= l.claim.confidence() => {}
                _ => best = Some(l),
            }
        }
        best
    }
}

fn unread(e: &ct_providers::ProviderError) -> StopReason {
    stop_reason(
        e,
        "could not read the next payments of the wallet that spent this",
    )
}
