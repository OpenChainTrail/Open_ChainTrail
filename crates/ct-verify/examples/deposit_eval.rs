//! Measures the account deposit check (TRACING.md §4.5 rule 15, ADR-0053) on addresses whose
//! holder is known: an exchange's own list of its deposit addresses (positives) and
//! perpetrators' addresses as their sources list them (negatives).
//!
//! ```sh
//! CT_ALCHEMY_KEY=… [CT_TRONGRID_KEY=… CT_TRONSCAN_KEY=…] cargo run -p ct-verify --example deposit_eval -- \
//!     <sample.jsonl> <results.jsonl> [cache.sqlite]
//! ```
//!
//! Each sample line is `{"set": …, "chain": "ethereum"|"tron", "address": …, "token": …|null}`.
//! Each result line adds the check's answer with the built-in labels on (`labels`) and off
//! (`no_labels`). Reads go through the app's own readers and a cache (so a second run, after
//! the rule changes, reads nothing new); one sample at a time, the readers' own pacing.
//! The sample lists are kept out of the repository (a held-out set beside the code would be
//! tuned on next time; ADR-0045).

use std::sync::Arc;

use ct_core::{Address, Chain};
use ct_providers::AccountProvider;
use ct_store::{CachePolicy, CachedAccount, Store};
use ct_trace::account::{AccountTraceConfig, deposit_probe};
use serde_json::{Value, json};

fn env_key(var: &str) -> Option<String> {
    std::env::var(var)
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| k.len() >= 8)
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sample, out, rest @ ..] = args.as_slice() else {
        return Err("usage: deposit_eval <sample.jsonl> <results.jsonl> [cache.sqlite]".into());
    };
    let cache = rest
        .first()
        .cloned()
        .unwrap_or_else(|| "deposit_eval_cache.sqlite".into());
    // Cached for a month: the measurement reads each history once and replays it after a
    // rule change.
    let policy = CachePolicy {
        volatile_ttl: std::time::Duration::from_secs(30 * 24 * 60 * 60),
        activity_ttl: std::time::Duration::from_secs(30 * 24 * 60 * 60),
    };
    let store = || Store::open(std::path::Path::new(&cache)).map_err(|e| e.to_string());

    let http = ct_providers::default_http_client().map_err(|e| e.to_string())?;
    let eth: Option<Box<dyn AccountProvider>> = match env_key("CT_ALCHEMY_KEY") {
        Some(k) => Some(Box::new(CachedAccount::new(
            ct_providers::evm_provider(
                Chain::Ethereum,
                http.clone(),
                Arc::new(move || Some(k.clone())),
            )
            .expect("Ethereum"),
            store()?,
            policy.clone(),
        ))),
        None => None,
    };
    let keys = ct_providers::HostKeys::default();
    ct_providers::set_tron_keys(
        &keys,
        env_key("CT_TRONGRID_KEY"),
        env_key("CT_TRONSCAN_KEY"),
    );
    let tron_http = ct_providers::http_client_with_keys(keys).map_err(|e| e.to_string())?;
    let tron: Box<dyn AccountProvider> = Box::new(CachedAccount::new(
        ct_providers::tron_provider(tron_http),
        store()?,
        policy,
    ));
    let labels = ct_labels::LabelIndex::with_builtin().map_err(|e| e.to_string())?;

    let done: std::collections::HashSet<String> = std::fs::read_to_string(out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .map(|v| format!("{}|{}|{}", v["chain"], v["address"], v["token"]))
        .collect();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(sample).map_err(|e| e.to_string())?;
    let all = text.lines().count().saturating_sub(done.len());
    let mut units = ct_providers::allowance::watch(&format!("{all} addresses to read"), &[]);
    for (n, line) in text.lines().enumerate() {
        let s: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let id = format!("{}|{}|{}", s["chain"], s["address"], s["token"]);
        if done.contains(&id) {
            continue;
        }
        let (chain, provider) = match s["chain"].as_str() {
            Some("ethereum") => match &eth {
                Some(p) => (Chain::Ethereum, p.as_ref()),
                None => return Err("set CT_ALCHEMY_KEY for Ethereum samples".into()),
            },
            Some("tron") => (Chain::Tron, tron.as_ref()),
            other => return Err(format!("unknown chain {other:?}")),
        };
        let address = Address::parse(chain, s["address"].as_str().unwrap_or_default())
            .map_err(|e| e.to_string())?;
        let token = match s["token"].as_str() {
            Some(t) => Some(Address::parse(chain, t).map_err(|e| e.to_string())?),
            None => None,
        };
        let with = deposit_probe(
            provider,
            &labels,
            &address,
            token.as_ref(),
            AccountTraceConfig::default(),
        )
        .await;
        let without = deposit_probe(
            provider,
            &ct_trace::NoLabels,
            &address,
            token.as_ref(),
            AccountTraceConfig::default(),
        )
        .await;
        let mut r = s.clone();
        r["labels"] = json!(with);
        r["no_labels"] = json!(without);
        use std::io::Write;
        writeln!(file, "{r}").map_err(|e| e.to_string())?;
        eprintln!(
            "{n}: {} {} {} / {}",
            s["set"].as_str().unwrap_or_default(),
            s["address"].as_str().unwrap_or_default(),
            with.outcome,
            without.outcome
        );
        units.case_done(all);
    }
    Ok(())
}
