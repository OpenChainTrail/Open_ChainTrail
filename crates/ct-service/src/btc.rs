//! The Bitcoin commands: an address, a transaction, a trace and one finished before.

use ct_core::{Address, Chain, Claim, Label, ScriptType};
use ct_heuristics::btc::{TxShape, classify, detect_change, is_peel_step};
use ct_labels::LabelIndex;
use ct_providers::bitcoin::normalize_txid;
use ct_trace::btc::{key_label_in, key_twins_in};
use ct_trace::{Progress, TraceConfig};

use crate::error::Result;
use crate::label_commands::label_view;
use crate::requests::{check_as_of, normalize_trail};
use crate::views::*;
use crate::waits::Waits;
use crate::{AppService, app_build, app_version, now_secs};
use crate::{
    evidence, label_notes, payout_chain, payout_match, pays_into, recent, remake, start_payment,
    swaps, verify,
};

/// What the address's keys say of it (`l`), unless one of its own labels says as much.
pub(crate) fn key_name_view(
    labels: &LabelIndex,
    address: &Address,
    l: Label,
) -> Option<KeyNameView> {
    let confidence = l.claim.confidence();
    let known = labels
        .all(address)
        .into_iter()
        .any(|r| r.entity == l.entity && r.confidence >= confidence);
    let Claim::Inference {
        heuristic,
        evidence,
        ..
    } = l.claim
    else {
        return None;
    };
    (!known).then_some(KeyNameView {
        entity: l.entity,
        category: l.category,
        confidence,
        rule: heuristic,
        evidence,
    })
}

/// The other addresses of one key, as the address pages list them. The rollups' are left out:
/// their address is the same text as Ethereum's.
pub(crate) fn same_key_views(twins: Vec<Address>) -> Vec<SameKeyView> {
    twins
        .into_iter()
        .filter(|a| !Chain::ROLLUPS.contains(&a.chain()))
        .map(|a| SameKeyView {
            chain: a.chain(),
            address: a.to_string(),
        })
        .collect()
}

/// Those of `sources` that answered a request of `sent`, in their order: what a trace says it was
/// read from. `None`: none was asked (everything was in the local cache).
fn answered(sources: &[String], sent: &ct_providers::RequestList) -> Option<String> {
    let gave = |s: &&String| (sent.requests.iter()).any(|r| r.host == **s && r.sha256.is_some());
    let names: Vec<&str> = sources.iter().filter(gave).map(String::as_str).collect();
    (!names.is_empty()).then(|| names.join(", "))
}

impl AppService {
    pub async fn btc_address(&self, req: AddressRequest) -> Result<AddressView> {
        let _work = self.work();
        ct_providers::one_round(self.btc_address_read(req)).await
    }

    async fn btc_address_read(&self, req: AddressRequest) -> Result<AddressView> {
        let address = Address::parse(Chain::Bitcoin, &req.address)?;
        let summary = self.provider.address_summary(&address).await?;
        // Older pages go on from the last transaction already shown (the page
        // showed the 50 newest and nothing else).
        let from = req.after.as_deref().map(normalize_txid).transpose()?;
        let mut txs = Vec::new();
        // The history ended: a page came back empty.
        let mut ended = false;
        for _ in 0..req.pages.clamp(1, 20) {
            let after = txs
                .last()
                .map(|t: &ct_core::UtxoTx| t.txid.clone())
                .or_else(|| from.clone());
            let page = self
                .provider
                .address_txs(&address, after.as_deref())
                .await?;
            if page.is_empty() {
                ended = true;
                break;
            }
            txs.extend(page);
        }
        let transactions = txs
            .iter()
            .map(|t| {
                let received = t
                    .outputs
                    .iter()
                    .filter(|o| o.address.as_ref() == Some(&address))
                    .map(|o| o.value)
                    .fold(0, u64::saturating_add);
                let sent = t
                    .inputs
                    .iter()
                    .filter(|i| i.address.as_ref() == Some(&address))
                    .map(|i| i.value)
                    .fold(0, u64::saturating_add);
                TxBrief {
                    txid: t.txid.clone(),
                    height: t.block.as_ref().map(|b| b.height),
                    time: t.block.as_ref().map(|b| b.time),
                    net: received as i64 - sent as i64,
                    fee: t.fee,
                    inputs: t.inputs.len(),
                    outputs: t.outputs.len(),
                    paid_to: if sent > received {
                        (0u32..)
                            .zip(&t.outputs)
                            .filter(|(_, o)| o.value > 0 && o.address.as_ref() != Some(&address))
                            .map(|(vout, _)| vout)
                            .collect()
                    } else {
                        Vec::new()
                    },
                }
            })
            .collect::<Vec<_>>();
        let labels = self.labels();
        Ok(AddressView {
            address: address.to_string(),
            chain: Chain::Bitcoin,
            balance: summary.balance() as u64,
            // From the newest, the count says whether older ones are left; further back only
            // an empty page does.
            more: !ended && (from.is_some() || (transactions.len() as u64) < summary.tx_count),
            labels: labels
                .all(&address)
                .into_iter()
                .map(|r| label_view(&r))
                .collect(),
            swap_vault: crate::swap_vault::on_page(&labels, &address, &txs, Vec::new()),
            by_key: key_label_in(&**labels, &address, &txs)
                .and_then(|l| key_name_view(&labels, &address, l)),
            same_key: same_key_views(key_twins_in(&address, &txs)),
            summary,
            transactions,
        })
    }

    pub async fn btc_tx(&self, req: TxRequest) -> Result<TxView> {
        let _work = self.work();
        ct_providers::one_round(self.btc_tx_read(req)).await
    }

    async fn btc_tx_read(&self, req: TxRequest) -> Result<TxView> {
        let txid = normalize_txid(&req.txid)?;
        let tx = self.provider.tx(&txid).await?;
        let spends = self.provider.outspends(&txid).await?;
        let labels = self.labels();
        let label_of = |a: Option<&Address>| {
            a.and_then(|a| labels.all(a).into_iter().next().map(|r| label_view(&r)))
        };
        let shape = classify(&tx);
        let change = detect_change(&tx);
        let peel = is_peel_step(&tx, change.as_ref());
        Ok(TxView {
            txid: tx.txid.clone(),
            block: tx.block.clone(),
            fee: tx.fee,
            vsize: tx.vsize,
            total_in: tx.total_in(),
            total_out: tx.total_out(),
            shape: shape_view(&shape),
            change: change.map(|c| ChangeView {
                output: c.output,
                confidence: c.confidence,
                evidence: c.evidence,
            }),
            peel,
            inputs: tx
                .inputs
                .iter()
                .map(|i| InputView {
                    address: i.address.as_ref().map(ToString::to_string),
                    value: i.value,
                    script_type: i.script_type.as_ref().map(script_name),
                    prev_txid: i.prev_txid.clone(),
                    prev_vout: i.prev_vout,
                    coinbase: i.is_coinbase,
                    label: label_of(i.address.as_ref()),
                })
                .collect(),
            outputs: tx
                .outputs
                .iter()
                .map(|o| {
                    let s = spends.get(o.index as usize);
                    OutputView {
                        index: o.index,
                        address: o.address.as_ref().map(ToString::to_string),
                        value: o.value,
                        script_type: script_name(&o.script_type),
                        label: label_of(o.address.as_ref()),
                        spendable: o.script_type.is_spendable(),
                        spent: s.is_some_and(|s| s.spent),
                        spent_by: s.and_then(|s| s.spending_txid.clone()),
                        spent_height: s.and_then(|s| s.block.as_ref().map(|b| b.height)),
                    }
                })
                .collect(),
        })
    }

    pub async fn btc_trace(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
    ) -> Result<TraceView> {
        self.btc_trace_stoppable(req, progress, &std::sync::atomic::AtomicBool::new(false))
            .await
    }

    /// As [`Self::btc_trace`]; setting `stop` ends the trace early: what was found so far is
    /// reported and the branches still open are "not followed: trace stopped by you".
    pub async fn btc_trace_stoppable(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<TraceView> {
        let work = self.work();
        let key = recent::key("btc", &req);
        // Every request the trace sends is noted for its evidence bundle (ADR-0060), with the
        // answers as received, of which those naming the report's transactions are held
        // (ADR-0072).
        let log = ct_providers::RequestLog::keeping_answers();
        let waits = Waits::new(&log, progress);
        let mut on_progress = |p: Progress| waits.report(p);
        let run = self.btc_trace_run(req, &mut on_progress, stop);
        let mut view = waits
            .during(ct_providers::with_request_log(&log, run))
            .await?;
        if let Some(data) = &mut view.data {
            let sent = log.list();
            if let Some(answered) = answered(&self.provider.sources(), &sent) {
                data.source = answered;
            }
            data.requests = Some(sent);
            self.hold_answers(&log, data.evidence.as_deref(), &view.report);
        }
        // A trace the user stopped is not the answer to its request: never shown again as one.
        if !stop.load(std::sync::atomic::Ordering::Relaxed) {
            self.recent.put_bitcoin(key.clone(), &view, &self.evidence);
        }
        self.keep_nothing_forgotten(&work, key, view.data.as_mut());
        Ok(view)
    }

    /// The result of this request if it was traced since the app started, as it was traced
    /// then (`generated_at` says when); nothing is read. `None`: trace it.
    pub fn btc_trace_recall(&self, req: TraceRequest) -> Option<TraceView> {
        self.recent.bitcoin(recent::key("btc", &req))
    }

    async fn btc_trace_run(
        &self,
        req: TraceRequest,
        progress: &mut (dyn FnMut(Progress) + Send),
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<TraceView> {
        let seed = remake::bitcoin_seed(&req)?;
        let config = TraceConfig {
            direction: req.direction,
            max_hops: req
                .max_hops
                .unwrap_or_else(|| TraceConfig::usual_hops(req.direction))
                .clamp(1, 100),
            max_txs: req
                .max_txs
                .unwrap_or_else(|| TraceConfig::usual_txs(req.direction, 1 + req.more.len()))
                .clamp(1, 5_000),
            min_amount: req.min_sats,
            check_addresses: req.check_addresses.unwrap_or(true),
            // A share of 0 is passed on (and refused), never read as "the whole output".
            seed_share: req.share_sats,
            mixed_in: req.mixed_in.as_deref().map(normalize_txid).transpose()?,
            continued_from: req
                .continued_from
                .as_deref()
                .map(normalize_trail)
                .transpose()?,
            as_of_height: req.as_of_height,
            change_card: true,
            batch_runs: true,
            change_home: true,
            past_start: req.past_start,
            ..TraceConfig::default()
        };
        // The tip before the first request (ADR-0088): every answer the trace reads is given
        // after it, so "Verify facts" judges a spend or a confirmation against it, not against
        // the tip read as the trace ends.
        let start_height = match req.as_of_height {
            Some(h) => {
                check_as_of(h, self.provider.tip_height().await.ok())?;
                Some(h)
            }
            None => self.provider.tip_height().await.ok(),
        };
        let labels = self.labels();
        let provider = ct_providers::bitcoin::Stoppable::new(self.provider.as_ref(), stop);
        // What the next coins need is fetched while the trace waits for the one it follows.
        let ahead = ct_providers::ahead::ReadAhead::new(&provider);
        // Everything the trace reads is kept, so its facts can be verified (ADR-0016).
        let recorder = ct_trace::testing::Recorder::new(&ahead);
        // Every label looked up is kept with the recording: a replay reads them from it
        // (ADR-0088 part B), whatever the packs hold by then.
        let recorded_labels = recorder.labels(&labels.index);
        let report =
            ct_trace::trace_bitcoin(&recorder, &recorded_labels, seed, config, progress).await?;
        let graph = ct_trace::graph::build(&report);
        let generated_at = now_secs();
        let tip_height = self.provider.tip_height().await.ok();
        let mut recording = recorder.into_recording();
        recording.tip_height = req.as_of_height.or(tip_height);
        recording.start_height = start_height;
        // Possibly a service's payout chain on the way (ADR-0098): beside the report.
        let payout_chains = payout_chain::found(&report, &recording.txs);
        // A labelled crime's money divided by a round share (ADR-0144): beside the report.
        let splits = crate::splits::found(&labels.index, &report, &recording.txs);
        // Busy ends whose own payments go to one exchange's published wallets (ADR-0100):
        // one page each, which can also show a swap network's vault (ADR-0148), read beside the trace's facts, never among them.
        let (pays_into, swap_vaults) =
            pays_into::at_busy_bitcoin_ends(&provider, &labels, &report, req.as_of_height).await;
        // Payments into a service that swaps across chains and what it paid out for them
        // (ADR-0104, ADR-0125): beside the report. Not for a trace as of an earlier block, nor
        // one the user stopped.
        let swaps = match &self.swap_records {
            Some(records)
                if req.as_of_height.is_none()
                    && !stop.load(std::sync::atomic::Ordering::Relaxed) =>
            {
                let readers = self.swap_readers(records);
                swaps::of_bitcoin(&readers, &labels, &report, &recording.txs, now_secs()).await
            }
            _ => Vec::new(),
        };
        // Payments into FixedFloat or SideShift and what was possibly paid out for them
        // (ADR-0134): beside the report too, and not as of an earlier block.
        let payout_matches = if req.as_of_height.is_none() {
            let found = payout_match::bitcoin_deposits(&labels, &report, &recording.txs);
            let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
            let readers = payout_match::Readers {
                bitcoin: &provider,
                ..self.payout_readers(&stopped)
            };
            payout_match::notes(&readers, &labels, found, now_secs()).await
        } else {
            Vec::new()
        };
        // Who paid the start transactions: the addresses they spent from.
        let paid_by: Vec<ct_core::Address> = {
            let mut seeds: Vec<&str> = report
                .seed_outputs
                .iter()
                .map(|o| o.txid.as_str())
                .collect();
            seeds.dedup();
            seeds
                .iter()
                .filter_map(|t| recording.txs.get(*t))
                .flat_map(|t| t.inputs.iter().filter_map(|i| i.address.clone()))
                .collect()
        };
        // The payment the trace starts at and each transfer's own amount, for its reports.
        let start_payers = start_payment::bitcoin_payers(&report, &recording.txs);
        let output_values = start_payment::bitcoin_output_values(&report, &recording.txs);
        // What a check of its answer only checks (ADR-0093).
        let answer = verify::bitcoin_answer_facts(&report, &recording);
        let evidence = self.evidence.put(evidence::Evidence::Bitcoin { recording });
        self.evidence.set_answer(&evidence, answer);
        let data = TraceData {
            app_version: app_version(),
            build: app_build(),
            chain: Chain::Bitcoin,
            source: self.provider.name().to_string(),
            tip_height,
            cached: self.cache_path.is_some(),
            labels: self.label_data(&labels),
            as_of_height: req.as_of_height,
            evidence: Some(evidence),
            requests: None,
        };
        // What the label data says of the start and of the sanctions labels' dates (review
        // 5, findings 6 and 8): beside the report, never in it.
        let label_notes = label_notes::bitcoin(&labels, &report, paid_by.iter());
        Ok(TraceView {
            report,
            graph,
            generated_at,
            data: Some(data),
            label_notes,
            payout_chains,
            splits,
            swap_vaults,
            pays_into,
            swaps,
            payout_matches,
            start_payers,
            output_values,
        })
    }
}

fn script_name(s: &ScriptType) -> String {
    match s {
        ScriptType::P2pk => "p2pk".into(),
        ScriptType::P2pkh => "p2pkh".into(),
        ScriptType::P2sh => "p2sh".into(),
        ScriptType::P2wpkh => "p2wpkh".into(),
        ScriptType::P2wsh => "p2wsh".into(),
        ScriptType::P2tr => "p2tr".into(),
        ScriptType::Multisig => "multisig".into(),
        ScriptType::OpReturn => "op_return".into(),
        ScriptType::Other(o) => o.clone(),
    }
}

fn shape_view(shape: &TxShape) -> ShapeView {
    let (kind, coinjoin_confidence, evidence) = match shape {
        TxShape::Coinbase => ("coinbase", None, vec![]),
        TxShape::CoinJoin(i) => ("coinjoin", Some(i.confidence), i.evidence.clone()),
        TxShape::WhirlpoolTx0(i) => ("whirlpool_tx0", Some(i.confidence), i.evidence.clone()),
        TxShape::Consolidation { .. } => ("consolidation", None, vec![]),
        TxShape::BatchPayout { .. } => ("batch_payout", None, vec![]),
        TxShape::Simple => ("simple", None, vec![]),
    };
    ShapeView {
        kind: kind.into(),
        description: shape.describe(),
        service_confidence: shape.service_confidence(),
        coinjoin_confidence,
        evidence,
    }
}

#[cfg(test)]
mod tests {
    use super::answered;

    /// A trace said "from mempool.space" also where another source had answered for it.
    #[test]
    fn a_trace_names_the_sources_that_answered() {
        let sources = ct_providers::BitcoinProvider::sources(
            &ct_providers::default_bitcoin_provider().unwrap(),
        );
        let request = |host: &str, answered: bool| ct_providers::RequestRecord {
            at_ms: 0,
            host: host.into(),
            method: "GET".into(),
            status: if answered { 200 } else { 0 },
            bytes: 0,
            sha256: answered.then(String::new),
        };
        let list = |requests| ct_providers::RequestList {
            requests,
            not_listed: 0,
        };
        let sent = list(vec![
            request("mempool.emzy.de", true),
            request("mempool.space", false),
            request("blockstream.info", true),
            request("api.trongrid.io", true),
        ]);
        let said = answered(&sources, &sent);
        assert_eq!(said.as_deref(), Some("blockstream.info, mempool.emzy.de"));
        assert_eq!(answered(&sources, &list(Vec::new())), None);
    }
}
