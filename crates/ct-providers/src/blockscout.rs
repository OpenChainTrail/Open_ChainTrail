//! Ethereum from Blockscout's own service (`api.blockscout.com`) with the user's free key: what is
//! asked when Alchemy does not answer (ADR-0193).
//!
//! The reader is Alchemy's ([`crate::alchemy`]), with every check it makes, over another
//! transport: node calls go to Blockscout's node unchanged, and the one list it is built on
//! (`alchemy_getAssetTransfers`) is made here from Blockscout's lists. So a history read here is
//! checked as strictly as one read there.
//!
//! **Only payments since January 2024.** Blockscout's lists have holes before block
//! [`FIRST_BLOCK`], and say nothing of them (measured 2026-12-31). A question that needs older
//! payments ends with [`ProviderError::BeforeBackup`]; an address counts as older when its nonce,
//! its balance or any listed payment shows that it was in use before that block.
//!
//! What its lists need:
//! - calls inside a transaction that failed can be listed as good: each one's receipt is read;
//! - a token list does not say which log a payment is, and can hold a row twice: each payment is
//!   looked for in the receipt, which gives its amount and its log;
//! - block [`UNREAD_BLOCK`] was never read for payments made by contracts: they are kept in the
//!   program ([`UNREAD_ROWS`]);
//! - for any other block it has not read yet, the service says so, and the question fails. The newest
//!   blocks are always so, so the chain is read up to [`TRAILS`] blocks before its end.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use ct_core::Chain;
use serde_json::{Value, json};

use crate::alchemy::{Alchemy, NO_TOKEN};
use crate::error::{ProviderError, Result};
use crate::evm::{self, hex_u64};
use crate::http::{HostKeys, HttpClient, Transport};
use crate::window::Dir;

/// The only host the key goes to.
pub const BLOCKSCOUT_HOST: &str = "api.blockscout.com";
const LISTS: &str = "https://api.blockscout.com/v2/api?chain_id=1";
const NODE: &str = "https://api.blockscout.com/1/json-rpc";

/// The first block whose payments are all listed (2024-01-13): from here on 5,246 ether payments,
/// 7,323 made by contracts and 3,243 in USDT were the same as Alchemy's, and so were 31,796 and
/// 9,678 more drawn afterwards (ADR-0193). The last hole seen is of December 2023.
pub const FIRST_BLOCK: u64 = 19_000_000;
/// The one block since then whose payments by contracts the service never read (September 2025).
const UNREAD_BLOCK: u64 = 23_397_594;
/// Its time.
const UNREAD_TIME: u64 = 1_758_290_555;
/// Its 51 payments by contracts, as Alchemy lists them: transaction, place in its calls, sender,
/// recipient, wei.
const UNREAD_ROWS: &str = include_str!("blockscout/block_23397594.json");
/// How many blocks before the newest one the lists are read to, about six minutes: payments by
/// contracts were not there yet 3 blocks behind, and were 30 behind.
const TRAILS: u64 = 30;
/// Calls one request may hold (the service refuses six).
const BATCH: usize = 5;
/// Rows asked for at once, and for a block that holds more: the most it gives.
const ROWS: usize = 1_000;
const MOST_ROWS: usize = 10_000;
/// Stretches of blocks read for one question at most.
const MOST_STRETCHES: usize = 40;
/// Rows a history page asks for: each transaction's receipt is read, five to a request.
const PAGE_ROWS: usize = 200;
/// Stretches and receipts kept while a question goes on.
const KEPT_STRETCHES: usize = 64;
const KEPT_RECEIPTS: usize = 2_000;

/// What a question about older payments says, in place of an answer.
pub const ONLY_SINCE_2024: &str = "Alchemy is not answering, and the backup (Blockscout) only has payments since January 2024. Try again later.";

/// Send `key` to Blockscout from now on; `None` removes it.
pub fn set_blockscout_key(keys: &HostKeys, key: Option<String>) {
    let value = key.map(|k| format!("Bearer {}", k.trim()));
    keys.set(BLOCKSCOUT_HOST, "Authorization", value);
}

/// Whether `key` can be a Blockscout API key (`proapi_…`).
pub fn is_blockscout_key(key: &str) -> bool {
    (12..=200).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Ethereum from Blockscout, as the source that stands in for Alchemy. It answers "not offered"
/// while `http` has no key for it.
pub fn stand_in(http: HttpClient) -> Alchemy {
    let keys = http.keys().clone();
    reader(Arc::new(http), move || keys.has(BLOCKSCOUT_HOST))
}

/// [`stand_in`] over any transport; `keyed`: whether there is a key now.
pub fn reader(
    transport: Arc<dyn Transport>,
    keyed: impl Fn() -> bool + Send + Sync + 'static,
) -> Alchemy {
    // The key itself is the client's to send: the reader only learns whether there is one.
    let key = Arc::new(move || keyed().then(|| "kept by the client".to_string()));
    let lists = Arc::new(Blockscout::new(transport));
    Alchemy::with_transport(BLOCKSCOUT_HOST, NODE, key, lists)
        .with_page_rows(PAGE_ROWS)
        .unpaced()
        .standing_in()
}

/// Whether Blockscout accepts the key `http` sends, with one request.
pub async fn check_key(http: &HttpClient) -> Result<()> {
    Blockscout::new(Arc::new(http.clone())).newest().await?;
    Ok(())
}

/// One of the service's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum List {
    Sent,
    ByContracts,
    Tokens,
}

impl List {
    fn action(self) -> &'static str {
        match self {
            List::Sent => "txlist",
            List::ByContracts => "txlistinternal",
            List::Tokens => "tokentx",
        }
    }
}

/// One payment, in the words of Alchemy's Transfers API.
#[derive(Debug, Clone)]
struct Payment {
    block: u64,
    time: u64,
    hash: String,
    /// What follows the hash in `uniqueId`.
    place: String,
    list: List,
    from: String,
    to: Option<String>,
    token: Option<String>,
    /// `0x` hex; of a token's row not confirmed yet, decimal.
    value: String,
    /// Of a token's row: which one it is among the same payments of its transaction.
    nth: usize,
}

impl Payment {
    fn is_zero(&self) -> bool {
        self.value
            .trim_start_matches("0x")
            .bytes()
            .all(|b| b == b'0')
    }

    fn row(&self) -> Value {
        let category = match self.list {
            List::Sent => "external",
            List::ByContracts => "internal",
            List::Tokens => "erc20",
        };
        json!({
            "blockNum": format!("0x{:x}", self.block), "hash": self.hash,
            "uniqueId": format!("{}{}", self.hash, self.place), "category": category,
            "from": self.from, "to": self.to,
            "rawContract": {"value": self.value, "address": self.token},
            "metadata": {"blockTimestamp": iso(self.time)},
        })
    }
}

/// Every payment of one list (from and to one address, or of a block) in the blocks from `low` to
/// `high`, in listing order.
#[derive(Debug, Clone)]
struct Stretch {
    low: u64,
    high: u64,
    rows: Arc<Vec<Payment>>,
}

/// Which list of whom a stretch is of.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Of {
    list: List,
    address: Option<String>,
    token: Option<String>,
    newest_first: bool,
}

/// A question to `alchemy_getAssetTransfers`.
struct Asked {
    lists: Vec<List>,
    from: Option<String>,
    to: Option<String>,
    token: Option<String>,
    low: u64,
    high: u64,
    dir: Dir,
    without_zero: bool,
    rows: usize,
    /// Rows are only counted, or are a whole block's, of whose transactions the caller knows which
    /// succeeded: no receipts needed.
    as_listed: bool,
    /// Rows the answers before gave already (the page key).
    given: usize,
}

struct Blockscout {
    http: Arc<dyn Transport>,
    stretches: Mutex<Vec<(Of, Stretch)>>,
    receipts: Mutex<HashMap<String, Value>>,
}

fn unavailable(detail: impl Into<String>) -> ProviderError {
    ProviderError::Unavailable {
        source_name: BLOCKSCOUT_HOST.into(),
        detail: detail.into(),
    }
}

fn bad(detail: impl Into<String>) -> ProviderError {
    ProviderError::BadResponse {
        source_name: BLOCKSCOUT_HOST.into(),
        detail: detail.into(),
    }
}

/// `2025-09-19T14:02:35Z`.
fn iso(time: u64) -> String {
    let t = ct_core::time::format_utc(time);
    format!("{}T{}Z", &t[..10], &t[11..19])
}

/// The number a list writes as decimal text.
fn number(row: &Value, field: &str) -> Result<u64> {
    row[field]
        .as_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| bad(format!("a row with {field} {}", row[field])))
}

fn text<'v>(row: &'v Value, field: &str) -> Option<&'v str> {
    row[field].as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn lower(row: &Value, field: &str) -> Result<String> {
    text(row, field)
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| bad(format!("a row with {field} {}", row[field])))
}

fn wei(row: &Value) -> Result<String> {
    row["value"]
        .as_str()
        .and_then(|s| s.parse::<u128>().ok())
        .map(|v| format!("0x{v:x}"))
        .ok_or_else(|| bad(format!("a row with value {}", row["value"])))
}

/// A row of the list of sent transactions; `None` for one that failed.
fn sent(row: &Value) -> Result<Option<Payment>> {
    let good = match (text(row, "isError"), text(row, "txreceipt_status")) {
        (Some("0"), Some("1")) => true,
        (Some("1"), _) | (_, Some("0")) => false,
        (e, s) => {
            return Err(bad(format!(
                "a transaction with isError {e:?}, status {s:?}"
            )));
        }
    };
    if !good {
        return Ok(None);
    }
    Ok(Some(Payment {
        block: number(row, "blockNumber")?,
        time: number(row, "timeStamp")?,
        hash: lower(row, "hash")?,
        place: ":external".into(),
        list: List::Sent,
        from: lower(row, "from")?,
        to: text(row, "to").map(str::to_ascii_lowercase),
        token: None,
        value: wei(row)?,
        nth: 0,
    }))
}

/// A row of the list of payments by contracts; `None` where no ether moved: a failed call, one
/// that runs another contract's code in place, the transaction's own call, or nothing sent.
fn by_contract(row: &Value) -> Result<Option<Payment>> {
    let index = number(row, "index")?;
    let moves = match text(row, "isError") {
        Some("0") => !matches!(
            text(row, "callType"),
            Some("delegatecall" | "staticcall" | "callcode")
        ),
        Some("1") => false,
        e => return Err(bad(format!("a call with isError {e:?}"))),
    };
    let value = wei(row)?;
    if !moves || index == 0 || value == "0x0" {
        return Ok(None);
    }
    Ok(Some(Payment {
        block: number(row, "blockNumber")?,
        time: number(row, "timeStamp")?,
        hash: lower(row, "transactionHash")?,
        place: format!(":internal:{index}"),
        list: List::ByContracts,
        from: lower(row, "from")?,
        // A contract made with ether in it is named in a field of its own.
        to: Some(lower(row, "to").or_else(|_| lower(row, "contractAddress"))?),
        token: None,
        value,
        nth: 0,
    }))
}

/// The payments of [`UNREAD_BLOCK`] from and to `address` (all: `None`).
fn unread_block(address: Option<&str>) -> Vec<Payment> {
    let rows: Vec<[String; 5]> = serde_json::from_str(UNREAD_ROWS).expect("a list in the program");
    rows.into_iter()
        .filter(|[_, _, from, to, _]| address.is_none_or(|a| a == from || a == to))
        .map(|[hash, path, from, to, value]| Payment {
            block: UNREAD_BLOCK,
            time: UNREAD_TIME,
            hash,
            place: format!(":internal:{path}"),
            list: List::ByContracts,
            from,
            to: Some(to),
            token: None,
            value: format!(
                "0x{:x}",
                value.parse::<u128>().expect("a list in the program")
            ),
            nth: 0,
        })
        .collect()
}

impl Blockscout {
    fn new(http: Arc<dyn Transport>) -> Self {
        Blockscout {
            http,
            stretches: Mutex::new(Vec::new()),
            receipts: Mutex::new(HashMap::new()),
        }
    }

    /// Node calls in requests of [`BATCH`], answered in their order, each with its `result` or `error`.
    async fn node(&self, calls: &[(&str, Value)]) -> Result<Vec<Value>> {
        let mut out = Vec::with_capacity(calls.len());
        for chunk in calls.chunks(BATCH) {
            let body: Vec<Value> = chunk
                .iter()
                .enumerate()
                .map(|(i, (m, p))| json!({"jsonrpc": "2.0", "id": i, "method": m, "params": p}))
                .collect();
            let said = self
                .http
                .post_json_text(BLOCKSCOUT_HOST, NODE, &Value::Array(body).to_string())
                .await?;
            let Ok(Value::Array(items)) = serde_json::from_str(&said) else {
                return Err(bad("a batch answered with no list"));
            };
            for (i, (method, _)) in chunk.iter().enumerate() {
                let item = items.iter().find(|v| v["id"].as_u64() == Some(i as u64));
                let item = item.ok_or_else(|| bad(format!("a batch without its answer {i}")))?;
                // What it says of an address that held no ether up to that block.
                let none_held = *method == "eth_getBalance"
                    && item["error"]["message"].as_str() == Some("Balance not found");
                out.push(if none_held {
                    json!({"result": "0x0"})
                } else {
                    item.clone()
                });
            }
        }
        Ok(out)
    }

    /// [`Self::node`], where an error of one call is an error of all.
    async fn results(&self, calls: &[(&str, Value)]) -> Result<Vec<Value>> {
        let said = self.node(calls).await?;
        said.into_iter()
            .zip(calls)
            .map(|(mut v, (method, _))| match v.get("error") {
                Some(e) => Err(bad(format!("{method}: {e}"))),
                None => v
                    .get_mut("result")
                    .map(Value::take)
                    .ok_or_else(|| bad(format!("{method}: an answer without a result"))),
            })
            .collect()
    }

    /// The newest block the lists are read to.
    async fn newest(&self) -> Result<u64> {
        let v = self.results(&[("eth_blockNumber", json!([]))]).await?;
        let tip = hex_u64(&v[0]).ok_or_else(|| bad(format!("eth_blockNumber: {}", v[0])))?;
        Ok(tip.saturating_sub(TRAILS))
    }

    /// The receipts of `hashes`, each of a transaction in a block.
    async fn receipts(&self, hashes: &BTreeSet<String>) -> Result<HashMap<String, Value>> {
        let mut out = HashMap::new();
        {
            let kept = self.receipts.lock().unwrap_or_else(PoisonError::into_inner);
            for h in hashes {
                if let Some(r) = kept.get(h) {
                    out.insert(h.clone(), r.clone());
                }
            }
        }
        let calls: Vec<(&str, Value)> = hashes
            .iter()
            .filter(|h| !out.contains_key(*h))
            .map(|h| ("eth_getTransactionReceipt", json!([h])))
            .collect();
        for (call, r) in calls.iter().zip(self.results(&calls).await?) {
            let hash = call.1[0].as_str().unwrap_or_default().to_string();
            if r.is_null() {
                continue;
            }
            let mut kept = self.receipts.lock().unwrap_or_else(PoisonError::into_inner);
            if kept.len() >= KEPT_RECEIPTS {
                kept.clear();
            }
            kept.insert(hash.clone(), r.clone());
            out.insert(hash, r);
        }
        Ok(out)
    }

    /// One answer of a list: its rows, and whether the service says that it has read every block
    /// asked for.
    async fn list(
        &self,
        of: &Of,
        (low, high): (u64, u64),
        rows: usize,
    ) -> Result<(Vec<Value>, bool)> {
        let mut url = format!(
            "{LISTS}&module=account&action={}&startblock={low}&endblock={high}&page=1&offset={rows}&sort={}",
            of.list.action(),
            if of.newest_first { "desc" } else { "asc" },
        );
        for (name, value) in [("address", &of.address), ("contractaddress", &of.token)] {
            if let Some(v) = value {
                url.push_str(&format!("&{name}={v}"));
            }
        }
        let said = self.http.get_text(BLOCKSCOUT_HOST, &url).await?;
        let mut v: Value =
            serde_json::from_str(&said).map_err(|e| bad(format!("{}: {e}", of.list.action())))?;
        let message = v["message"]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let all_read = match v["status"].as_str() {
            Some("1") => true,
            Some("0") if message.starts_with("no ") && message.ends_with("found") => true,
            Some("2") if message.contains("not yet been processed") => false,
            _ => return Err(unavailable(format!("{}: {message}", of.list.action()))),
        };
        match crate::alchemy::take(&mut v, "result") {
            Value::Array(list) => Ok((list, all_read)),
            Value::Null if message.starts_with("no ") => Ok((Vec::new(), all_read)),
            _ => Err(bad(format!("{}: no list", of.list.action()))),
        }
    }

    /// The stretch of a list that begins at block `at` and goes no further than `end`.
    async fn stretch(&self, of: &Of, at: u64, end: u64) -> Result<Stretch> {
        {
            let kept = self
                .stretches
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let holds = |s: &Stretch| s.low <= at && at <= s.high;
            if let Some((_, s)) = kept.iter().find(|(o, s)| o == of && holds(s)) {
                return Ok(s.clone());
            }
        }
        let s = self.read_stretch(of, at, end).await?;
        let mut kept = self
            .stretches
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if kept.len() >= KEPT_STRETCHES {
            kept.remove(0);
        }
        kept.push((of.clone(), s.clone()));
        Ok(s)
    }

    async fn read_stretch(&self, of: &Of, at: u64, mut end: u64) -> Result<Stretch> {
        if of.list == List::ByContracts {
            if at == UNREAD_BLOCK {
                return Ok(Stretch {
                    low: at,
                    high: at,
                    rows: Arc::new(unread_block(of.address.as_deref())),
                });
            }
            if at.min(end) < UNREAD_BLOCK && UNREAD_BLOCK <= at.max(end) {
                end = if of.newest_first {
                    UNREAD_BLOCK + 1
                } else {
                    UNREAD_BLOCK - 1
                };
            }
        }
        let asked = (at.min(end), at.max(end));
        let mut full = ROWS;
        let (mut rows, last) = loop {
            let (rows, all_read) = self.list(of, asked, full).await?;
            if !all_read {
                return Err(unavailable(
                    "it has not read every block asked for yet: payments could be missing",
                ));
            }
            let mut before = at;
            for r in &rows {
                let b = number(r, "blockNumber")?;
                let in_order = if of.newest_first {
                    b <= before
                } else {
                    b >= before
                };
                if !in_order || b < asked.0 || b > asked.1 {
                    return Err(bad(format!("{}: block {b} out of order", of.list.action())));
                }
                before = b;
            }
            if rows.len() < full {
                break (rows, None);
            }
            // The last block may go on: complete up to the one before it.
            let first = number(&rows[0], "blockNumber")?;
            if first != before {
                break (rows, Some(before));
            }
            if full == MOST_ROWS {
                return Err(unavailable(format!(
                    "more than {MOST_ROWS} payments in block {first}: more than can be listed"
                )));
            }
            full = MOST_ROWS;
        };
        let end = match last {
            None => end,
            Some(b) if of.newest_first => b + 1,
            Some(b) => b - 1,
        };
        if let Some(b) = last {
            rows.retain(|r| number(r, "blockNumber").is_ok_and(|x| x != b));
        }
        let (low, high) = (at.min(end), at.max(end));
        let payments = match of.list {
            List::Sent => rows
                .iter()
                .filter_map(|r| sent(r).transpose())
                .collect::<Result<_>>()?,
            List::ByContracts => rows
                .iter()
                .filter_map(|r| by_contract(r).transpose())
                .collect::<Result<_>>()?,
            List::Tokens => token_rows(&rows)?,
        };
        Ok(Stretch {
            low,
            high,
            rows: Arc::new(payments),
        })
    }

    /// Whether `address` was in use before [`FIRST_BLOCK`], as far as `lists` ask: its nonce or a
    /// balance then, or a payment listed. All three: a list can have a hole, and a balance can
    /// have been spent.
    async fn in_use_before(&self, address: &str, asked: &Asked) -> Result<bool> {
        let then = format!("0x{:x}", FIRST_BLOCK - 1);
        let mut calls = vec![
            ("eth_getTransactionCount", json!([address, then])),
            ("eth_getBalance", json!([address, then])),
        ];
        if let Some(t) = &asked.token {
            let data = format!("0x70a08231{:0>64}", address.trim_start_matches("0x"));
            calls.push(("eth_call", json!([{"to": t, "data": data}, then])));
        }
        for (i, v) in self.node(&calls).await?.iter().enumerate() {
            let said = v["result"].as_str().and_then(|s| s.strip_prefix("0x"));
            match said {
                // A token made later has no balance to give then.
                Some("") if i == 2 => {}
                None if i == 2 && v.get("error").is_some() => {}
                Some(hex) if !hex.is_empty() => {
                    if hex.bytes().any(|b| b != b'0') {
                        return Ok(true);
                    }
                }
                _ => return Err(bad(format!("{}: {v}", calls[i].0))),
            }
        }
        for list in &asked.lists {
            let of = Of {
                list: *list,
                address: Some(address.to_string()),
                token: asked.token.clone(),
                newest_first: true,
            };
            // That some old block was never read is said of every address: it tells nothing.
            let (rows, _) = self.list(&of, (0, FIRST_BLOCK - 1), 1).await?;
            if !rows.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn asked(&self, q: &Value) -> Result<Asked> {
        let block = |field: &str| match q[field].as_str() {
            Some("latest") | None => Ok(None),
            Some(_) => hex_u64(&q[field])
                .map(Some)
                .ok_or_else(|| ProviderError::InvalidInput(format!("{field} {}", q[field]))),
        };
        let lists = q["category"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| match c.as_str()? {
                "external" => Some(List::Sent),
                "internal" => Some(List::ByContracts),
                "erc20" => Some(List::Tokens),
                _ => None,
            })
            .collect();
        let named = |field: &str| text(q, field).map(str::to_ascii_lowercase);
        let tokens = q["contractAddresses"].as_array().map_or(0, Vec::len);
        if tokens > 1 {
            return Err(ProviderError::Unsupported(
                "Blockscout: several tokens at once".into(),
            ));
        }
        let (from, to) = (named("fromAddress"), named("toAddress"));
        Ok(Asked {
            lists,
            as_listed: q["withMetadata"] == false || (from.is_none() && to.is_none()),
            from,
            to,
            token: q["contractAddresses"][0]
                .as_str()
                .map(str::to_ascii_lowercase),
            low: block("fromBlock")?.unwrap_or(0),
            high: match block("toBlock")? {
                Some(b) => b,
                None => self.newest().await?,
            },
            dir: match q["order"].as_str() {
                Some("desc") => Dir::Desc,
                _ => Dir::Asc,
            },
            without_zero: q["excludeZeroValue"].as_bool() != Some(false),
            rows: q["maxCount"]
                .as_str()
                .and_then(evm::hex_str_u128)
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(ROWS),
            given: text(q, "pageKey").and_then(|k| k.parse().ok()).unwrap_or(0),
        })
    }

    /// The answer to `alchemy_getAssetTransfers`, made from the lists.
    async fn transfers(&self, q: &Value) -> Result<Value> {
        let asked = self.asked(q).await?;
        // Of two sides, the one that is not the wrapped ether contract has the shorter lists.
        let sides = [&asked.from, &asked.to];
        let address = sides
            .into_iter()
            .flatten()
            .find(|a| *a != evm::WETH)
            .or(asked.from.as_ref())
            .cloned();
        let older = asked.low < FIRST_BLOCK;
        if older && (asked.high < FIRST_BLOCK || address.is_none()) {
            return Err(before_backup());
        }
        // Oldest first, the older payments come first: whether there are any is asked at once.
        if let (true, Dir::Asc, Some(a)) = (older, asked.dir, &address)
            && self.in_use_before(a, &asked).await?
        {
            return Err(before_backup());
        }
        let low = asked.low.max(FIRST_BLOCK);
        let (mut at, end) = match asked.dir {
            Dir::Asc => (low, asked.high),
            Dir::Desc => (asked.high, low),
        };
        let mut all: Vec<Payment> = Vec::new();
        let mut to_skip = asked.given;
        let mut given = asked.given;
        let mut more = low <= asked.high;
        let mut stretches = 0;
        while more && all.len() < asked.rows {
            if stretches == MOST_STRETCHES {
                return Err(unavailable(
                    "more payments than can be listed for one question",
                ));
            }
            stretches += 1;
            let (rows, reach) = self.next_rows(&asked, address.as_deref(), at, end).await?;
            let skip = to_skip.min(rows.len());
            to_skip -= skip;
            let mut rest = &rows[skip..];
            while !rest.is_empty() && all.len() < asked.rows {
                let (part, after) = rest.split_at(rest.len().min(asked.rows - all.len()));
                given += part.len();
                all.extend(if asked.as_listed {
                    part.to_vec()
                } else {
                    self.confirmed(part, asked.token.is_some()).await?
                });
                rest = after;
            }
            more = reach != end || !rest.is_empty();
            at = match asked.dir {
                Dir::Asc => reach + 1,
                Dir::Desc => reach.saturating_sub(1),
            };
        }
        // Newest first, the older payments come last: a full answer is given first, and what
        // lies before it is the next question's.
        if let (true, Dir::Desc, Some(a)) = (older && !more, asked.dir, &address) {
            if all.len() == asked.rows {
                more = true;
            } else if self.in_use_before(a, &asked).await? {
                return Err(before_backup());
            }
        }
        let rows: Vec<Value> = all.iter().map(Payment::row).collect();
        let mut out = json!({ "transfers": rows });
        if more {
            out["pageKey"] = json!(given.to_string());
        }
        Ok(out)
    }

    /// The payments asked for from block `at` on, and the block they are complete to: the least
    /// far of the lists.
    async fn next_rows(
        &self,
        asked: &Asked,
        address: Option<&str>,
        at: u64,
        end: u64,
    ) -> Result<(Vec<Payment>, u64)> {
        let newest_first = asked.dir == Dir::Desc;
        let mut reach = end;
        let mut read = Vec::new();
        for list in &asked.lists {
            let of = Of {
                list: *list,
                address: address.map(str::to_string),
                token: asked.token.clone(),
                newest_first,
            };
            let s = self.stretch(&of, at, end).await?;
            reach = if newest_first {
                reach.max(s.low)
            } else {
                reach.min(s.high)
            };
            read.push(s);
        }
        let (low, high) = (at.min(reach), at.max(reach));
        let is = |want: &Option<String>, side: Option<&String>| {
            want.as_ref().is_none_or(|w| side == Some(w))
        };
        let mut rows: Vec<Payment> = read
            .iter()
            .flat_map(|s| s.rows.iter())
            .filter(|p| p.block >= low && p.block <= high)
            .filter(|p| is(&asked.from, Some(&p.from)) && is(&asked.to, p.to.as_ref()))
            .filter(|p| !(asked.without_zero && p.is_zero()))
            .cloned()
            .collect();
        if newest_first {
            rows.sort_by_key(|p| std::cmp::Reverse(p.block));
        } else {
            rows.sort_by_key(|p| p.block);
        }
        Ok((rows, reach))
    }

    /// `rows` as the receipts of their transactions have them: without the calls of a transaction
    /// that failed (what such a call moved went back), and each token payment with its amount and
    /// the number of its log. One listed more often than it was logged is a repeated row.
    async fn confirmed(&self, rows: &[Payment], one_token: bool) -> Result<Vec<Payment>> {
        let hashes: BTreeSet<String> = rows
            .iter()
            .filter(|p| p.list != List::Sent)
            .map(|p| p.hash.clone())
            .collect();
        let receipts = self.receipts(&hashes).await?;
        let mut out = Vec::with_capacity(rows.len());
        for p in rows {
            if p.list == List::Sent {
                out.push(p.clone());
                continue;
            }
            let receipt = receipts
                .get(&p.hash)
                .filter(|r| hex_u64(&r["blockNumber"]) == Some(p.block))
                .ok_or_else(|| bad(format!("{}: no receipt in its block", p.hash)))?;
            match receipt["status"].as_str() {
                Some("0x1") => {}
                Some("0x0") => continue,
                s => return Err(bad(format!("{}: receipt status {s:?}", p.hash))),
            }
            if p.list == List::ByContracts {
                out.push(p.clone());
                continue;
            }
            let same: Vec<_> = token_logs(receipt)
                .into_iter()
                .filter(|(_, token, from, to, value)| {
                    Some(token) == p.token.as_ref()
                        && from == &p.from
                        && Some(to) == p.to.as_ref()
                        && decimal(value).as_ref() == Some(&p.value)
                })
                .collect();
            if let Some((index, _, _, _, value)) = same.get(p.nth) {
                out.push(Payment {
                    place: format!(":log:{index}"),
                    value: value.clone(),
                    ..p.clone()
                });
            } else if same.is_empty() && one_token {
                return Err(bad(format!(
                    "{}: a token payment its receipt lacks",
                    p.hash
                )));
            }
        }
        Ok(out)
    }

    /// The answer to `alchemy_getTokenMetadata`.
    async fn token(&self, contract: &str) -> Result<Value> {
        let url = format!("{LISTS}&module=token&action=getToken&contractaddress={contract}");
        let said = self.http.get_text(BLOCKSCOUT_HOST, &url).await?;
        let v: Value = serde_json::from_str(&said).map_err(|e| bad(format!("getToken: {e}")))?;
        let r = &v["result"];
        if v["status"].as_str() == Some("1") && r.is_object() {
            let decimals = text(r, "decimals").and_then(|d| d.parse::<u8>().ok());
            return Ok(json!({"result": {"symbol": r["symbol"], "decimals": decimals}}));
        }
        let message = v["message"].as_str().unwrap_or_default();
        if message.to_ascii_lowercase().contains("not found") {
            return Ok(json!({"error": {"message": NO_TOKEN}}));
        }
        Err(unavailable(format!("getToken: {message}")))
    }

    /// The answer to one call, with its `result` or `error`; `None`: the node's to answer.
    async fn made_here(&self, method: &str, params: &Value) -> Result<Option<Value>> {
        Ok(Some(match method {
            "alchemy_getAssetTransfers" => {
                json!({"result": self.transfers(&params[0]).await?})
            }
            "alchemy_getTokenMetadata" => {
                self.token(params[0].as_str().unwrap_or_default()).await?
            }
            "eth_blockNumber" => json!({"result": format!("0x{:x}", self.newest().await?)}),
            m if m.starts_with("alchemy_") => {
                return Err(ProviderError::Unsupported(format!("Blockscout: {m}")));
            }
            _ => return Ok(None),
        }))
    }

    async fn answer(&self, calls: &[Value]) -> Result<Vec<Value>> {
        let hashes: BTreeSet<String> = calls
            .iter()
            .filter(|c| c["method"] == "eth_getTransactionReceipt")
            .filter_map(|c| c["params"][0].as_str().map(str::to_string))
            .collect();
        let receipts = self.receipts(&hashes).await?;
        let mut out = vec![Value::Null; calls.len()];
        let mut node: Vec<(usize, (&str, Value))> = Vec::new();
        for (i, c) in calls.iter().enumerate() {
            let method = c["method"].as_str().unwrap_or_default();
            if method == "eth_getTransactionReceipt" {
                let r = c["params"][0].as_str().and_then(|h| receipts.get(h));
                out[i] = json!({"result": r});
            } else if let Some(v) = self.made_here(method, &c["params"]).await? {
                out[i] = v;
            } else {
                node.push((i, (method, c["params"].clone())));
            }
        }
        let asked: Vec<(&str, Value)> = node.iter().map(|(_, c)| c.clone()).collect();
        for ((i, _), v) in node.iter().zip(self.node(&asked).await?) {
            out[*i] = v;
        }
        for (v, c) in out.iter_mut().zip(calls) {
            v["id"] = c["id"].clone();
        }
        Ok(out)
    }
}

fn before_backup() -> ProviderError {
    ProviderError::BeforeBackup(ONLY_SINCE_2024.into())
}

/// The token payments of a receipt: log number, contract, sender, recipient, amount (`0x` hex).
fn token_logs(receipt: &Value) -> Vec<(u64, String, String, String, String)> {
    let side = |l: &Value, i: usize| {
        let word = l["topics"][i].as_str()?.get(26..66)?;
        Some(format!("0x{}", word.to_ascii_lowercase()))
    };
    let logs = receipt["logs"].as_array().into_iter().flatten();
    logs.filter(|l| evm::transfer_log(Chain::Ethereum, l).is_some())
        .filter_map(|l| {
            Some((
                hex_u64(&l["logIndex"])?,
                l["address"].as_str()?.to_ascii_lowercase(),
                side(l, 1)?,
                side(l, 2)?,
                l["data"].as_str()?.get(..66)?.to_ascii_lowercase(),
            ))
        })
        .collect()
}

/// A `0x` hex number of any length as decimal text.
fn decimal(hex: &str) -> Option<String> {
    let mut digits = vec![0u32];
    for c in hex.strip_prefix("0x")?.chars() {
        let mut carry = c.to_digit(16)?;
        for d in &mut digits {
            carry += *d * 16;
            *d = carry % 10;
            carry /= 10;
        }
        while carry > 0 {
            digits.push(carry % 10);
            carry /= 10;
        }
    }
    Some(digits.iter().rev().map(u32::to_string).collect())
}

/// The rows of the token list: the amount as the list writes it (decimal), and as its place which
/// one it is among the same payments of its transaction, until the receipt gives both
/// ([`Blockscout::confirmed`]). Left out: a row without an amount (no coin), and wrapped ether made
/// or given back, which the list shows as a payment from or to nobody and the chain logs otherwise.
fn token_rows(rows: &[Value]) -> Result<Vec<Payment>> {
    const NOBODY: &str = "0x0000000000000000000000000000000000000000";
    let mut before: HashMap<(String, String, String, String, String), u32> = HashMap::new();
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let (from, to) = (lower(r, "from")?, lower(r, "to")?);
        let token = lower(r, "contractAddress")?;
        let Some(value) = text(r, "value").map(str::to_string) else {
            continue;
        };
        if token == evm::WETH && (from == NOBODY || to == NOBODY) {
            continue;
        }
        let hash = lower(r, "hash")?;
        let same = (
            hash.clone(),
            token.clone(),
            from.clone(),
            to.clone(),
            value.clone(),
        );
        let nth = before.entry(same).or_default();
        out.push(Payment {
            block: number(r, "blockNumber")?,
            time: number(r, "timeStamp")?,
            hash,
            place: format!(":{token}:{from}:{to}:{value}:{nth}"),
            list: List::Tokens,
            from,
            to: Some(to),
            token: Some(token),
            value,
            nth: *nth as usize,
        });
        *nth += 1;
    }
    Ok(out)
}

#[async_trait]
impl Transport for Blockscout {
    async fn get_text(&self, source_name: &str, _: &str) -> Result<String> {
        Err(ProviderError::Unsupported(source_name.into()))
    }

    /// Answers a request to Alchemy's endpoint. The key given is not used: the client sends the
    /// one saved for the host.
    async fn post_json_text_bearer(&self, _: &str, _: &str, body: &str, _: &str) -> Result<String> {
        let asked: Value = serde_json::from_str(body).map_err(|e| bad(e.to_string()))?;
        Ok(match asked {
            Value::Array(calls) => Value::Array(self.answer(&calls).await?),
            one => self.answer(std::slice::from_ref(&one)).await?.remove(0),
        }
        .to_string())
    }
}

#[cfg(test)]
mod tests;
