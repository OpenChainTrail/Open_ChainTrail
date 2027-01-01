//! Deposit-address detection on Tron (ADR-0096 part B): addresses OKX's own reserve files
//! list as its own with a small USDT balance, which are customers' deposit addresses as a rule
//! (the built-in set `list-114`, ADR-0062).
//!
//! A fixed number of addresses is drawn from the set in hash order. On each, the deposit
//! check (TRACING.md §4.5 rule 15) is run alone on the address's USDT history, as a forward
//! trace that reached it would run it, labels off, through the app's own keyless reader up to
//! one block; everything it read is recorded and checked by "Check secondary source" against TronGrid's
//! node and ZAN's. The offline test replays each recording and decides the row.

use super::*;
use ct_providers::AccountProvider;
use ct_trace::account::testing::{AccountRecorder, AccountReplay, UpTo};
use ct_trace::account::{AccountTraceConfig, deposit_probe};
use ct_verify::account::FactSource;

/// Transactions a recording may hold for "Check secondary source" to check it here.
const MAX_TO_CHECK: usize = 60;

fn recorded(probe: &ct_trace::account::DepositProbe) -> String {
    match probe.confidence {
        Some(c) => format!("{}, {c:?}", probe.outcome),
        None => probe.outcome.clone(),
    }
}

/// Blocks below the tip the histories are read up to (Tron: about a minute).
const BELOW_TIP: u64 = 20;

impl Builder {
    pub(crate) async fn okx_tron(&self) -> Result<(), String> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(OKX_TRON_SET);
        let set = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if set.is_empty() || set.len() % 20 != 0 {
            return Err(format!("{OKX_TRON_SET}: not 20-byte records"));
        }
        let mut order: Vec<String> = set.chunks(20).map(hex::encode).collect();
        let population = order.len() as u64;
        order.sort_by_cached_key(|r| draw_order("okx-tron", r));
        order.truncate(OKX_TRON_SAMPLE);

        let http = ct_providers::default_http_client().map_err(|e| e.to_string())?;
        let tron = ct_providers::tron_provider(http.clone());
        let sources: Vec<Box<dyn FactSource>> = vec![
            Box::new(ct_verify::account::tron::TronNode::trongrid(http.clone())),
            Box::new(ct_verify::account::tron::TronNode::zan(
                std::sync::Arc::new(http),
            )),
        ];
        let refs: Vec<&dyn FactSource> = sources.iter().map(|s| s.as_ref()).collect();
        let token = Address::parse(Chain::Tron, TRON_USDT).map_err(|e| e.to_string())?;
        let tip = retry(|| tron.tip_height()).await? - BELOW_TIP;
        let config = AccountTraceConfig {
            as_of_height: Some(tip),
            ..AccountTraceConfig::default()
        };

        // Kept in the temporary folder as the run goes, so a stopped run carries on.
        let progress = std::env::temp_dir().join("ct-error-rates-okx-tron.jsonl");
        let mut done: BTreeMap<String, Result<OkxTronCase, String>> = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(&progress) {
            for line in text.lines() {
                if let Ok((a, r)) =
                    serde_json::from_str::<(String, Result<OkxTronCase, String>)>(line)
                {
                    done.insert(a, r);
                }
            }
            eprintln!("{} addresses already read", done.len());
        }
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&progress)
            .map_err(|e| e.to_string())?;

        let mut drawn = Vec::new();
        let mut cases = Vec::new();
        let mut excluded = Vec::new();
        for (k, record) in order.iter().enumerate() {
            // A Tron address: Base58Check of 0x41 and the 20 bytes.
            let mut bytes = vec![0x41];
            bytes.extend(hex::decode(record).map_err(|e| e.to_string())?);
            let address =
                Address::parse(Chain::Tron, &bs58::encode(bytes).with_check().into_string())
                    .map_err(|e| e.to_string())?;
            let a = address.as_str().to_string();
            drawn.push(a.clone());
            let result = match done.get(&a) {
                Some(r) => r.clone(),
                None => {
                    let r = self
                        .okx_tron_case(&tron, &refs, &address, &token, &config)
                        .await?;
                    writeln!(log, "{}", serde_json::to_string(&(&a, &r)).unwrap())
                        .map_err(|e| e.to_string())?;
                    r
                }
            };
            match result {
                Ok(c) => {
                    eprintln!("{} of {}: {a}: {}", k + 1, order.len(), c.recorded);
                    cases.push(c);
                }
                Err(reason) => {
                    eprintln!("{} of {}: {a}: left out: {reason}", k + 1, order.len());
                    excluded.push(Exclusion { key: a, reason });
                }
            }
        }
        let corpus = OkxTronCorpus {
            read: today(),
            set_sha256: sha256_hex(&set),
            population,
            token: TRON_USDT.into(),
            sample_size: OKX_TRON_SAMPLE,
            drawn,
            cases,
            excluded,
        };
        let digest = write_gz(OKX_TRON, &corpus);
        eprintln!(
            "{OKX_TRON}: {} cases, {} left out (SHA-256 {digest})",
            corpus.cases.len(),
            corpus.excluded.len()
        );
        let _ = std::fs::remove_file(&progress);
        Ok(())
    }

    async fn okx_tron_case(
        &self,
        tron: &dyn AccountProvider,
        sources: &[&dyn FactSource],
        address: &Address,
        token: &Address,
        config: &AccountTraceConfig,
    ) -> Result<Result<OkxTronCase, String>, String> {
        let tip = config.as_of_height.expect("a block");
        let up_to = UpTo::new(tron, tip);
        let rec = AccountRecorder::new(&up_to);
        let probe = deposit_probe(&rec, &NoLabels, address, Some(token), config.clone()).await;
        if probe.outcome == "history_error" {
            return Ok(Err(format!(
                "the reader could not read its history: {}",
                probe.evidence.join("; ")
            )));
        }
        let mut recording = rec.into_recording();
        recording.tip_height = Some(tip);
        recording.history_source = Some(up_to.history_source());
        recording.tx_source = Some(up_to.name().to_string());
        // The replay from the recording alone must say the same.
        let replay = AccountReplay::new(recording.clone());
        let again = deposit_probe(&replay, &NoLabels, address, Some(token), config.clone()).await;
        if serde_json::to_value(&again).ok() != serde_json::to_value(&probe).ok() {
            return Err(format!(
                "{address}: the replay differs from the live check ({} / {})",
                again.outcome, probe.outcome
            ));
        }
        // "Check secondary source" on a keyless Tron source takes about a second a transaction: a
        // recording that holds more is kept unchecked, and says so.
        let mut all: BTreeSet<&str> = recording.txs.keys().map(|k| k.as_str()).collect();
        for page in recording.history.values() {
            all.extend(page.transfers.iter().map(|t| t.tx_hash.as_str()));
            all.extend(page.fees.iter().map(|f| f.tx_hash.as_str()));
        }
        if all.len() > MAX_TO_CHECK {
            return Ok(Ok(OkxTronCase {
                address: address.as_str().to_string(),
                config: config.clone(),
                recording: recording.clone(),
                recorded: recorded(&probe),
                checked_by: Vec::new(),
                notes: vec![format!(
                    "not checked by a second source: the recording holds {} transactions, over \
                     the {MAX_TO_CHECK} the check reads here",
                    all.len()
                )],
            }));
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let v = ct_verify::account::verify_account_recording(&recording, sources, now, &mut |_| {})
            .await;
        let wrong: Vec<String> = v
            .findings
            .iter()
            .filter(|f| f.severity == ct_verify::Severity::Mismatch)
            .map(|f| format!("{}: {}", f.subject, f.detail))
            .collect();
        if !wrong.is_empty() {
            return Ok(Err(format!(
                "a second source contradicts the reader: {}",
                wrong.join("; ")
            )));
        }
        let notes: Vec<String> = v
            .findings
            .iter()
            .map(|f| format!("{:?} {}: {}", f.severity, f.subject, f.detail))
            .chain(v.gaps.iter().map(|g| format!("gap: {g}")))
            .collect();
        Ok(Ok(OkxTronCase {
            address: address.as_str().to_string(),
            config: config.clone(),
            recording,
            recorded: recorded(&probe),
            checked_by: v.sources.clone(),
            notes,
        }))
    }
}
