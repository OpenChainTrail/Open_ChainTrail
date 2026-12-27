//! Reads what the naming note (ADR-0100, TRACING.md §4.5a) is measured on: busy wallets whose
//! holder a label states, each with the first page of its history of one token as the app's
//! reader gives it, and every label of each counterparty on that page.
//!
//! ```sh
//! [CT_TRONGRID_KEY=… CT_TRONSCAN_KEY=…] [CT_ALCHEMY_KEY=…] cargo run -p ct-verify --example name_eval -- \
//!     <sample.jsonl> <results.jsonl> [cache.sqlite] [most requests] [all]
//! ```
//!
//! Each sample line is `{"set": …, "truth": …, "kind": …, "half": …, "chain": "tron", "address": …}`;
//! `"chain": "ethereum"` lines are read with the Alchemy key, and `"token"` names another token's
//! contract (without it USDT on Tron, ether on Ethereum).
//! Each result line adds the address's facts (`contract`, `activity`) and, for a busy address
//! that is no contract, `first` (the oldest page of its history of that asset) and `recent` (its
//! newest page, that asset's rows only): each row `[incoming, other address, amount, time]`, and
//! `labels`, every label of every other address named. Reads go through the app's own
//! readers and a cache, one address at a time at the reader's own pace; the run stops once it
//! has sent `most requests` (2,500 unless given) and carries on where it stopped when run again.
//! With `all` every address that is no contract is read, busy or not, the first page only
//! (`recent` stays empty).

use ct_core::{Address, Chain, HistoryPage};
use ct_providers::AccountProvider;
use ct_providers::requests::{RequestLog, with_request_log};
use ct_store::{CachePolicy, CachedAccount, Store};
use serde_json::{Value, json};

const TRON_USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
/// The busy-wallet level (TRACING.md §4.5 rule 14, `ACCOUNT_SERVICE_MEDIUM`).
const BUSY: u64 = 1_000;

fn env_key(var: &str) -> Option<String> {
    std::env::var(var)
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| k.len() >= 8)
}

fn rows(page: &HistoryPage, wallet: &Address, token: Option<&Address>) -> Vec<Value> {
    page.transfers
        .iter()
        .filter(|t| t.asset.contract.as_ref() == token)
        .filter(|t| t.from != t.to && (&t.from == wallet || &t.to == wallet))
        .map(|t| {
            let incoming = &t.to == wallet;
            let other = if incoming { &t.from } else { &t.to };
            json!([
                incoming,
                other.to_string(),
                t.amount.raw.to_string(),
                t.time
            ])
        })
        .collect()
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sample, out, rest @ ..] = args.as_slice() else {
        return Err(
            "usage: name_eval <sample.jsonl> <results.jsonl> [cache.sqlite] [most requests]".into(),
        );
    };
    let cache = rest
        .first()
        .cloned()
        .unwrap_or_else(|| "name_eval_cache.sqlite".into());
    let most: usize = match rest.get(1) {
        Some(n) => n.parse().map_err(|_| "most requests: a number")?,
        None => 2_500,
    };
    // `all` as a fifth word: every address that is no contract is read, busy or not, and
    // only the first page of its history.
    let every = rest.get(2).is_some_and(|w| w == "all");
    let month = std::time::Duration::from_secs(30 * 24 * 60 * 60);
    let keys = ct_providers::HostKeys::default();
    ct_providers::set_tron_keys(
        &keys,
        env_key("CT_TRONGRID_KEY"),
        env_key("CT_TRONSCAN_KEY"),
    );
    let http = ct_providers::http_client_with_keys(keys).map_err(|e| e.to_string())?;
    let tron = CachedAccount::new(
        ct_providers::tron_provider(http),
        Store::open(std::path::Path::new(&cache)).map_err(|e| e.to_string())?,
        CachePolicy {
            volatile_ttl: month,
            activity_ttl: month,
        },
    );
    // Ethereum through the app's reader too, where its key is set (ADR-0100, addendum).
    let eth = match env_key("CT_ALCHEMY_KEY") {
        Some(k) => Some(CachedAccount::new(
            ct_providers::evm_provider(
                Chain::Ethereum,
                ct_providers::default_http_client().map_err(|e| e.to_string())?,
                std::sync::Arc::new(move || Some(k.clone())),
            )
            .ok_or("no Ethereum reader")?,
            Store::open(std::path::Path::new(&cache)).map_err(|e| e.to_string())?,
            CachePolicy {
                volatile_ttl: month,
                activity_ttl: month,
            },
        )),
        None => None,
    };
    let labels = ct_labels::LabelIndex::with_builtin().map_err(|e| e.to_string())?;
    let tron_usdt = Address::parse(Chain::Tron, TRON_USDT).map_err(|e| e.to_string())?;

    let done: std::collections::HashSet<String> = std::fs::read_to_string(out)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| {
            v["address"]
                .as_str()
                .map(|a| format!("{a}{}", v["token"].as_str().unwrap_or_default()))
        })
        .collect();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .map_err(|e| e.to_string())?;
    let log = RequestLog::new();
    let text = std::fs::read_to_string(sample).map_err(|e| e.to_string())?;
    let all = text.lines().count().saturating_sub(done.len());
    let mut units = ct_providers::allowance::watch(&format!("{all} addresses to read"), &[]);
    for (n, line) in text.lines().enumerate() {
        let s: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let text = s["address"].as_str().unwrap_or_default();
        // One line per address and asset: a second asset of the same address is its own line.
        let key = format!("{text}{}", s["token"].as_str().unwrap_or_default());
        if done.contains(&key) {
            continue;
        }
        let sent = log.list().requests.len();
        if sent >= most {
            eprintln!("stopped at {sent} requests; run again to carry on");
            break;
        }
        let (chain, reader): (Chain, &dyn AccountProvider) = match s["chain"].as_str() {
            Some("tron") => (Chain::Tron, &tron),
            Some("ethereum") => match &eth {
                Some(e) => (Chain::Ethereum, e),
                None => return Err("set CT_ALCHEMY_KEY for Ethereum lines".into()),
            },
            _ => return Err(format!("line {n}: only Tron and Ethereum are read")),
        };
        let address = Address::parse(chain, text).map_err(|e| e.to_string())?;
        // The asset whose history is read: the line's `token`, else USDT on Tron and ether
        // on Ethereum.
        let token = match s["token"].as_str() {
            Some(t) => Some(Address::parse(chain, t).map_err(|e| e.to_string())?),
            None if chain == Chain::Tron => Some(tron_usdt.clone()),
            None => None,
        };
        let token = token.as_ref();
        let mut r = s.clone();
        let read = with_request_log(&log, async {
            let summary = reader.account(&address).await?;
            let activity = summary.tx_count.max(summary.token_transfer_count);
            let pages = if summary.is_contract {
                None
            } else if every {
                // The first page alone, whatever the activity: what the rule reads.
                Some((
                    reader.history(&address, token, None).await?,
                    HistoryPage::default(),
                ))
            } else if activity >= BUSY {
                Some((
                    reader.history(&address, token, None).await?,
                    reader.recent(&address, None).await?,
                ))
            } else {
                None
            };
            Ok::<_, ct_providers::ProviderError>((summary.is_contract, activity, pages))
        })
        .await;
        match read {
            Ok((contract, activity, pages)) => {
                r["contract"] = json!(contract);
                r["activity"] = json!(activity);
                if let Some((first, recent)) = pages {
                    let first = rows(&first, &address, token);
                    let recent = rows(&recent, &address, token);
                    let mut named = serde_json::Map::new();
                    for row in first.iter().chain(&recent) {
                        let other = row[1].as_str().unwrap_or_default();
                        if named.contains_key(other) {
                            continue;
                        }
                        let Ok(a) = Address::parse(chain, other) else {
                            continue;
                        };
                        let all: Vec<Value> = labels
                            .all(&a)
                            .iter()
                            .map(|l| {
                                json!({
                                    "pack": l.pack_id,
                                    "entity": l.entity,
                                    "category": l.category,
                                    "confidence": l.confidence,
                                    "basis": l.basis,
                                    "role": l.role,
                                })
                            })
                            .collect();
                        if !all.is_empty() {
                            named.insert(other.to_string(), Value::Array(all));
                        }
                    }
                    r["first"] = json!(first);
                    r["recent"] = json!(recent);
                    r["labels"] = Value::Object(named);
                }
            }
            // The message can name the address; it never holds a key (the client sends keys
            // in a header).
            Err(e) => r["error"] = json!(ct_providers::redact_ids(&e.to_string())),
        }
        use std::io::Write;
        writeln!(file, "{r}").map_err(|e| e.to_string())?;
        eprintln!(
            "{n}: {} activity {} rows {} / {} (requests so far {})",
            s["set"].as_str().unwrap_or_default(),
            r["activity"],
            r["first"].as_array().map_or(0, Vec::len),
            r["recent"].as_array().map_or(0, Vec::len),
            log.list().requests.len()
        );
        units.case_done(all);
    }
    Ok(())
}
