//! Tron, parsed here independently of the readers: TronGrid's node API (`/wallet/…`) with its lists,
//! and another company's node (Alchemy's or ZAN's, ADR-0179).
//!
//! - Transactions: each node's own view, its raw bytes checked against the id. TronGrid's proves what is
//!   hashed; the other company's checks the rest.
//! - Whole histories: TRX by what the other node says the wallet held at both ends; a token by
//!   TronGrid's whole list of it, whose sum must be what the token's contract says the wallet holds.
//! - Activity counts: TronGrid's `/v1` lists.

mod second;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ct_core::{Chain, TransferKind};
use ct_providers::{HttpClient, ProviderError, Result, Transport};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::facts::{
    Activity, FactSource, LifeRow, Move, Sees, TxFacts, UnaddressedFact, hex_u128, word_address,
};

/// Milliseconds between Tron's block slots (java-tron's `BLOCK_PRODUCED_INTERVAL`).
const SLOT_MS: u64 = 3_000;

const TRANSFER_TOPIC: &str = "ddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

/// TronGrid's largest `/v1` list page.
const TRONGRID_PAGE: usize = 200;

/// Whether a transaction in a block executed, from its recorded result (`contractRet`) and
/// whether the virtual machine ran it (a contract call or creation). A system contract (a TRX
/// or TRC-10 transfer, a vote, a freeze) is in a block only once it executed: one that fails
/// its checks is refused, never recorded as failed. Its result was not written before the
/// virtual machine (October 2018), and two block producers wrote `DEFAULT` in June 2019
/// (a node leaves it out); any other value on a system
/// contract, or a contract call without a result, is an error, never a guess.
fn executed(source: &str, hash: &str, result: Option<&str>, vm: bool) -> Result<bool> {
    match (result, vm) {
        (Some("SUCCESS"), _) => Ok(true),
        (None | Some("DEFAULT"), false) => Ok(true),
        (None | Some("DEFAULT"), true) => Err(bad(
            source,
            format!("{hash}: a contract call without its result"),
        )),
        (Some(_), true) => Ok(false),
        (Some(r), false) => Err(bad(
            source,
            format!(
                "{hash}: a system contract recorded as {r}, which a block holds only once it executed"
            ),
        )),
    }
}

/// Contract types of the Bancor exchanges (TRX and TRC-10 tokens in a pool, ADR-0039).
const EXCHANGE_TYPES: [&str; 4] = [
    "ExchangeCreateContract",
    "ExchangeInjectContract",
    "ExchangeWithdrawContract",
    "ExchangeTransactionContract",
];

/// The TRX a Bancor exchange transaction moved between its sender and the exchange's pool,
/// from a node's own answers (token ids in hex: TRX is `5f`, the bytes of `"_"`), as
/// java-tron's actuators move it: a creation pays both of its balances; an injection pays
/// `quant` of the token it names and `exchange_inject_another_amount` of the pair's other
/// one; a withdrawal receives `quant` and `exchange_withdraw_another_amount`; a sale pays
/// `quant` and receives `exchange_received_amount`. `None`: no TRX moved (a pair of two
/// TRC-10 tokens) or not an exchange transaction.
async fn node_exchange_leg(
    transport: &dyn Transport,
    source: &str,
    node: &str,
    hash: &str,
) -> Result<Option<UnaddressedFact>> {
    let get = |path: String| async move {
        let body = transport.get_text(source, &format!("{node}{path}")).await?;
        serde_json::from_str::<Value>(&body).map_err(|e| bad(source, format!("{hash}: {e}")))
    };
    let t = get(format!("/wallet/gettransactionbyid?value={hash}")).await?;
    if t["txID"].as_str() != Some(hash) {
        return Err(bad(source, format!("{hash}: not in the node's answer")));
    }
    let c = &t["raw_data"]["contract"][0];
    let Some(kind) = c["type"].as_str() else {
        return Err(bad(source, format!("{hash}: no contract")));
    };
    if !EXCHANGE_TYPES.contains(&kind) {
        return Ok(None);
    }
    let v = &c["parameter"]["value"];
    let owner = v["owner_address"]
        .as_str()
        .and_then(tron_from_hex41)
        .ok_or_else(|| bad(source, format!("{hash}: no sender")))?;
    let trx = |x: &Value| x.as_str() == Some("5f");
    let num =
        |x: &Value, what: &str| u128_of(x).ok_or_else(|| bad(source, format!("{hash}: no {what}")));
    let leg = |inflow: bool, amount: u128| {
        Ok((amount > 0).then(|| UnaddressedFact {
            owner: owner.clone(),
            inflow,
            amount,
        }))
    };
    if kind == "ExchangeCreateContract" {
        return if trx(&v["first_token_id"]) {
            leg(false, num(&v["first_token_balance"], "first balance")?)
        } else if trx(&v["second_token_id"]) {
            leg(false, num(&v["second_token_balance"], "second balance")?)
        } else {
            Ok(None)
        };
    }
    let into = match kind {
        "ExchangeInjectContract" => Some(false),
        "ExchangeWithdrawContract" => Some(true),
        _ => None,
    };
    if trx(&v["token_id"]) {
        return leg(into.unwrap_or(false), num(&v["quant"], "amount")?);
    }
    let id = v["exchange_id"]
        .as_u64()
        .ok_or_else(|| bad(source, format!("{hash}: no exchange id")))?;
    let e = get(format!("/wallet/getexchangebyid?id={id}")).await?;
    if e["exchange_id"].as_u64() != Some(id) {
        return Err(bad(
            source,
            format!("exchange {id}: not in the node's answer"),
        ));
    }
    if !trx(&e["first_token_id"]) && !trx(&e["second_token_id"]) {
        return Ok(None);
    }
    let info = get(format!("/wallet/gettransactioninfobyid?value={hash}")).await?;
    let key = match into {
        None => "exchange_received_amount",
        Some(false) => "exchange_inject_another_amount",
        Some(true) => "exchange_withdraw_another_amount",
    };
    leg(into.unwrap_or(true), num(&info[key], key)?)
}

/// A block's timestamp (Unix ms) from a node's header-only block view; `None`: the node shows no
/// such block.
fn header_time_ms(source: &str, num: u64, b: &Value) -> Result<Option<u64>> {
    let raw = &b["block_header"]["raw_data"];
    // Block 0 has no number field.
    if raw["number"].as_u64().unwrap_or(0) != num {
        return Ok(None);
    }
    raw["timestamp"]
        .as_u64()
        .map(Some)
        .ok_or_else(|| bad(source, format!("block {num}: no timestamp")))
}

fn check_address(a: &str) -> Result<&str> {
    if a.len() == 34 && a.starts_with('T') && a.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(a)
    } else {
        Err(ProviderError::InvalidInput(format!(
            "not a Tron address: {a}"
        )))
    }
}

/// A Tron address from its 20-byte body (Base58Check of 0x41 + body).
pub fn tron_address(body: &[u8; 20]) -> String {
    let mut v = vec![0x41];
    v.extend_from_slice(body);
    bs58::encode(v).with_check().into_string()
}

/// A Tron address from hex with the 41 prefix.
fn tron_from_hex41(h: &str) -> Option<String> {
    let b = hex::decode(h).ok()?;
    if b.len() != 21 || b[0] != 0x41 {
        return None;
    }
    Some(tron_address(b[1..].try_into().ok()?))
}

fn check_hash(h: &str) -> Result<&str> {
    if h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(h)
    } else {
        Err(ProviderError::InvalidInput(format!(
            "not a Tron transaction hash: {h}"
        )))
    }
}

fn bad(source: &str, detail: impl Into<String>) -> ProviderError {
    ProviderError::BadResponse {
        source_name: source.to_string(),
        detail: detail.into(),
    }
}

/// The fields of one protobuf message, in order: (field number, value). Only what a Tron
/// transaction holds is read: varints and length-delimited fields, fixed-width ones skipped
/// over. `None` for bytes that are not a message.
fn pb_fields(mut b: &[u8]) -> Option<Vec<(u64, Pb<'_>)>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0u64;
        for i in 0..10 {
            let (byte, rest) = b.split_first()?;
            *b = rest;
            v |= u64::from(byte & 0x7f).checked_shl(7 * i)?;
            if byte & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut out = Vec::new();
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        let value = match tag & 7 {
            0 => Pb::Varint(varint(&mut b)?),
            2 => {
                let len = usize::try_from(varint(&mut b)?).ok()?;
                let (bytes, rest) = b.split_at_checked(len)?;
                b = rest;
                Pb::Bytes(bytes)
            }
            w @ (1 | 5) => {
                let (_, rest) = b.split_at_checked(if w == 1 { 8 } else { 4 })?;
                b = rest;
                Pb::Fixed
            }
            _ => return None,
        };
        out.push((tag >> 3, value));
    }
    Some(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pb<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Fixed,
}

fn pb_bytes<'a>(fields: &[(u64, Pb<'a>)], n: u64) -> Option<&'a [u8]> {
    fields.iter().find_map(|(f, v)| match v {
        Pb::Bytes(b) if *f == n => Some(*b),
        _ => None,
    })
}

/// A varint field; one the message leaves out is 0 (proto3).
fn pb_int(fields: &[(u64, Pb<'_>)], n: u64) -> i64 {
    fields
        .iter()
        .find_map(|(f, v)| match v {
            Pb::Varint(x) if *f == n => Some(*x as i64),
            _ => None,
        })
        .unwrap_or(0)
}

/// A field of a contract: its name in the node's JSON and its number in the protobuf message.
type JsonField = (&'static str, u64);

/// Where the three contract types whose fields make a movement keep them in their protobuf
/// message: (type, the JSON name and field number of the address paid, of the amount). The
/// owner is field 1 in all three (not in every other type, so it is compared for these only).
const MOVING_CONTRACTS: [(&str, JsonField, JsonField); 3] = [
    ("TransferContract", ("to_address", 2), ("amount", 3)),
    (
        "TriggerSmartContract",
        ("contract_address", 2),
        ("call_value", 3),
    ),
    (
        "ParticipateAssetIssueContract",
        ("to_address", 2),
        ("amount", 4),
    ),
];

/// The contract type of a loan of energy or bandwidth (ADR-0150).
const LOAN: &str = "DelegateResourceContract";

/// Whether the node's JSON rendering of a transaction's first contract says what its raw
/// bytes (already hashed to the id) say: the contract type, and for the types of
/// [`MOVING_CONTRACTS`] the owner, the address paid and the amount. `Err`: what differs.
/// For a loan of energy ([`LOAN`]) the lender and the receiver; for every other type only the
/// type is compared.
fn json_matches_raw(raw: &[u8], contract: &Value) -> std::result::Result<(), String> {
    let not_read = || "the raw transaction could not be read".to_string();
    // Transaction.raw: field 11 `contract` (the first); Contract: field 2 `parameter`, an
    // Any of 1 `type_url` and 2 `value`.
    let tx = pb_fields(raw).ok_or_else(not_read)?;
    let first = pb_fields(pb_bytes(&tx, 11).ok_or_else(not_read)?).ok_or_else(not_read)?;
    let any = pb_fields(pb_bytes(&first, 2).ok_or_else(not_read)?).ok_or_else(not_read)?;
    let url =
        std::str::from_utf8(pb_bytes(&any, 1).ok_or_else(not_read)?).map_err(|_| not_read())?;
    let kind = contract["type"].as_str().unwrap_or_default();
    if kind.is_empty() || url.rsplit(['.', '/']).next() != Some(kind) {
        return Err(format!(
            "contract type {kind:?} (the raw transaction: {url})"
        ));
    }
    let moving = MOVING_CONTRACTS.iter().find(|m| m.0 == kind);
    let (paid, paid_at) = match moving {
        Some((_, paid, _)) => *paid,
        // DelegateResourceContract: 1 owner_address, 2 resource, 3 balance, 4 receiver_address.
        None if kind == LOAN => ("receiver_address", 4),
        None => return Ok(()),
    };
    let message = pb_fields(pb_bytes(&any, 2).unwrap_or_default()).ok_or_else(not_read)?;
    let value = &contract["parameter"]["value"];
    for (name, at) in [("owner_address", 1), (paid, paid_at)] {
        let stated = value[name]
            .as_str()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let held = hex::encode(pb_bytes(&message, at).unwrap_or_default());
        if stated != held {
            return Err(format!("{name} {stated:?} (the raw transaction: {held:?})"));
        }
    }
    let Some((_, _, (amount, amount_at))) = moving else {
        return Ok(());
    };
    let stated = match &value[*amount] {
        Value::Null => Some(0),
        v => v.as_i64(),
    };
    let held = pb_int(&message, *amount_at);
    if stated != Some(held) {
        return Err(format!(
            "{amount} {} (the raw transaction: {held})",
            value[*amount]
        ));
    }
    Ok(())
}

/// The name [`TronNode::trongrid`] goes by. Its contract check (`/wallet/getcontract`) and
/// activity counts (the `/v1` lists) read the same service as the trace's TronGrid reader's
/// address facts, so they never check an address whose facts TronGrid gave.
pub const TRONGRID_NODE: &str = "api.trongrid.io (node API)";

/// The TronGrid full node API. The transaction's raw bytes are checked against its id
/// (SHA-256), and the fields a movement is made of are read against those bytes: the
/// contract type, and for `TransferContract`, `TriggerSmartContract` and
/// `ParticipateAssetIssueContract` the sender, the address paid and the amount, so these are
/// proved (for other contract types only the type is). Its effects (events, internal
/// transfers, fee, block) are the node's word.
///
/// With TronGrid's `/v1` account lists (`with_lists`; a plain java-tron node has none) it
/// also counts an address's activity for the busy-wallet check.
pub struct TronNode {
    name: String,
    base: String,
    transport: Arc<dyn Transport>,
    lists: bool,
    /// Another company's node than the one the trace reads.
    second: Option<second::Second>,
    page: usize,
    /// Counts so far, by (address, block): the busy-wallet check asks for 1,000, then 10,000.
    tallies: Mutex<HashMap<(String, u64), ActivityTally>>,
}

impl TronNode {
    /// A node API at `base`, for transactions and contract checks only.
    pub fn new(
        name: impl Into<String>,
        base: impl Into<String>,
        transport: Arc<dyn Transport>,
    ) -> Self {
        TronNode {
            name: name.into(),
            base: base.into().trim_end_matches('/').to_string(),
            transport,
            lists: false,
            second: None,
            page: TRONGRID_PAGE,
            tallies: Mutex::new(HashMap::new()),
        }
    }

    /// TronGrid, with its account lists.
    pub fn trongrid(http: HttpClient) -> Self {
        Self::new(TRONGRID_NODE, "https://api.trongrid.io", Arc::new(http)).with_lists()
    }

    /// Alchemy's node, whose key `transport` sends in a header: every transaction, with what contracts
    /// paid out, and past TRX balances.
    pub fn alchemy(transport: Arc<dyn Transport>) -> Self {
        let (name, base) = (
            ct_providers::ALCHEMY_TRON_HOST,
            ct_providers::ALCHEMY_TRON_URL,
        );
        TronNode {
            second: Some(second::ALCHEMY),
            ..Self::new(name, base, transport)
        }
    }

    /// ZAN's open node: no payments made by contracts, no past balances, about one request a second.
    pub fn zan(transport: Arc<dyn Transport>) -> Self {
        let (name, base) = (ct_providers::ZAN_HOST, ct_providers::ZAN_TRON_URL);
        TronNode {
            second: Some(second::ZAN),
            ..Self::new(name, base, transport)
        }
    }

    /// The node of another company to check with: Alchemy's where `keys` (those `http` sends) hold the
    /// user's key for it and it answers to that (Tron is switched on by app there), else ZAN's.
    pub async fn second(http: HttpClient, keys: &ct_providers::HostKeys) -> Self {
        let http: Arc<dyn Transport> = Arc::new(http);
        if keys.has(ct_providers::ALCHEMY_TRON_HOST) {
            let node = Self::alchemy(http.clone());
            if !matches!(node.answers().await, Err(ProviderError::Rejected { .. })) {
                return node;
            }
        }
        Self::zan(http)
    }

    /// Whether the node answers: its newest block, asked for.
    pub async fn answers(&self) -> Result<()> {
        self.get("/wallet/getblock?detail=false").await.map(drop)
    }

    /// Count activity from the `/v1` account lists this host serves (TronGrid's index).
    pub fn with_lists(mut self) -> Self {
        self.lists = true;
        self
    }

    /// Rows a list page (TronGrid gives at most 200, the default; smaller is for tests).
    pub fn with_page_size(mut self, rows: usize) -> Self {
        self.page = rows.clamp(1, TRONGRID_PAGE);
        self
    }

    async fn get(&self, path: &str) -> Result<Value> {
        if self.second.is_some() {
            return self.asked_again(path, None).await;
        }
        let url = format!("{}{path}", self.base);
        let body = self.transport.get_text(&self.name, &url).await?;
        serde_json::from_str(&body).map_err(|e| bad(&self.name, format!("{path}: {e}")))
    }

    /// The timestamp (Unix ms) of block `num`.
    pub async fn block_time_ms(&self, num: u64) -> Result<u64> {
        let path = format!("/wallet/getblock?id_or_num={num}&detail=false");
        let mut b = self.get(&path).await?;
        // One of several machines behind a public node can be some blocks behind the others.
        if self.second.is_some() && header_time_ms(&self.name, num, &b)?.is_none() {
            tokio::time::sleep(second::BEHIND).await;
            b = self.get(&path).await?;
        }
        header_time_ms(&self.name, num, &b)?.ok_or_else(|| {
            let why = format!("block {num}: not in the node's answer");
            bad(&self.name, why)
        })
    }

    /// The next page of the `/v1` list `list` (its path, and any filter of its own ending in
    /// `&`) of `address` up to block `to_block` (time
    /// `t_ms`), newest first, from `at`, which it moves on. Only solidified (irreversible)
    /// data.
    async fn next_page(
        &self,
        address: &str,
        list: &str,
        (to_block, t_ms): (u64, u64),
        at: &mut Cursor,
    ) -> Result<Vec<Value>> {
        // TronGrid compares the bounds by the second; the next block is 3 s later.
        let mut path = format!(
            "/v1/accounts/{address}/{list}only_confirmed=true&order_by=block_timestamp,desc&limit={}&max_timestamp={}",
            self.page,
            t_ms.saturating_add(999)
        );
        match at {
            Cursor::Start => {}
            Cursor::At(fp) => path.push_str(&format!("&fingerprint={fp}")),
            Cursor::End => return Ok(Vec::new()),
        }
        let mut v = self.get(&path).await?;
        if v["success"].as_bool() != Some(true) {
            return Err(bad(
                &self.name,
                format!(
                    "{path}: {}",
                    v["error"].as_str().unwrap_or("success: false")
                ),
            ));
        }
        let Some(Value::Array(mut rows)) = v.get_mut("data").map(Value::take) else {
            return Err(bad(&self.name, format!("{path}: no data")));
        };
        // A short page is the end, fingerprint or not.
        *at = match v["meta"]["fingerprint"].as_str().filter(|s| !s.is_empty()) {
            Some(fp) if rows.len() >= self.page => Cursor::At(fp.to_string()),
            _ => Cursor::End,
        };
        for r in &rows {
            if r["block_timestamp"].as_u64().is_none() {
                return Err(bad(&self.name, format!("{path}: a row without its time")));
            }
        }
        // Never trust the filter alone.
        rows.retain(|r| {
            r["block_timestamp"].as_u64().is_some_and(|t| t <= t_ms)
                && r["blockNumber"].as_u64().is_none_or(|b| b <= to_block)
        });
        Ok(rows)
    }

    /// Reads on until `tally` answers whether the address had `n` movements of `kind`. The
    /// TRC-20 list is read first: it serves both counts and its pages are lighter.
    async fn count(
        &self,
        address: &str,
        kind: Activity,
        n: usize,
        upto: (u64, u64),
        tally: &mut ActivityTally,
    ) -> Result<bool> {
        let name = self.name.as_str();
        let id = |r: &Value, field: &str| -> Result<String> {
            r[field]
                .as_str()
                .map(str::to_ascii_lowercase)
                .ok_or_else(|| bad(name, format!("a list row without its {field}")))
        };
        loop {
            let have = match kind {
                Activity::TokenTransfers => tally.transfers,
                Activity::Transactions => tally.ids.len(),
            };
            if have >= n {
                return Ok(true);
            }
            if !matches!(tally.trc20, Cursor::End) {
                let rows = self
                    .next_page(address, "transactions/trc20?", upto, &mut tally.trc20)
                    .await?;
                for r in rows
                    .iter()
                    .filter(|r| r["type"].as_str() == Some("Transfer"))
                {
                    tally.transfers += 1;
                    if let Some(token) = with_another(r, address) {
                        *tally.of_token.entry(token.to_string()).or_default() += 1;
                    }
                    tally.ids.insert(id(r, "transaction_id")?);
                }
            } else if kind == Activity::Transactions && !matches!(tally.txs, Cursor::End) {
                let rows = self
                    .next_page(address, "transactions?", upto, &mut tally.txs)
                    .await?;
                for r in rows.iter().filter(|r| counts_as_transaction(r, address)) {
                    tally.ids.insert(id(r, "txID")?);
                }
            } else {
                return Ok(false);
            }
        }
    }
}

/// Where a TronGrid list read continues.
#[derive(Debug, Default)]
enum Cursor {
    #[default]
    Start,
    At(String),
    End,
}

/// What has been counted of an address's activity up to one block, so that a larger count
/// goes on from a smaller one.
#[derive(Debug, Default)]
struct ActivityTally {
    /// Transactions: of the transaction list, and of the TRC-20 transfers.
    ids: HashSet<String>,
    /// TRC-20 `Transfer` rows.
    transfers: usize,
    /// Of those, each token's with another address ([`with_another`]).
    of_token: HashMap<String, u64>,
    trc20: Cursor,
    txs: Cursor,
}

/// The token of a TRC-20 list row, when it is a transfer between `address` and another address.
fn with_another<'r>(r: &'r Value, address: &str) -> Option<&'r str> {
    let (from, to) = (r["from"].as_str()?, r["to"].as_str()?);
    let ours =
        r["type"].as_str() == Some("Transfer") && from != to && (from == address || to == address);
    ours.then(|| r["token_info"]["address"].as_str())?
}

/// Whether a row of TronGrid's transaction list is one of the address's transactions as
/// the recorded count counts them: every one but a resource
/// delegation another account made to it (measured 2026-12-05 on five addresses).
fn counts_as_transaction(r: &Value, address: &str) -> bool {
    let c = &r["raw_data"]["contract"][0];
    let delegation = matches!(
        c["type"].as_str(),
        Some("DelegateResourceContract" | "UnDelegateResourceContract")
    );
    !delegation
        || c["parameter"]["value"]["owner_address"]
            .as_str()
            .and_then(tron_from_hex41)
            .as_deref()
            == Some(address)
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    id: String,
    /// "FAILED" where it failed.
    result: Option<String>,
    #[serde(default)]
    receipt: Receipt,
    #[serde(rename = "blockNumber")]
    block_number: Option<u64>,
    #[serde(rename = "blockTimeStamp")]
    block_time_ms: Option<u64>,
    #[serde(default)]
    fee: u128,
    #[serde(default)]
    log: Vec<Log>,
    #[serde(default)]
    internal_transactions: Vec<Internal>,
}

#[derive(Deserialize, Default)]
struct Receipt {
    result: Option<String>,
}

impl Info {
    /// The tokens its events moved and the TRX contracts paid out, added to `moves`.
    fn moved(&self, moves: &mut Vec<Move>) {
        for l in &self.log {
            if l.topics.len() != 3 || l.topics[0] != TRANSFER_TOPIC || l.data.len() != 64 {
                continue;
            }
            let (Some(f), Some(to), Some(token)) = (
                word_address(&l.topics[1]),
                word_address(&l.topics[2]),
                hex::decode(&l.address)
                    .ok()
                    .and_then(|b| <[u8; 20]>::try_from(b).ok()),
            ) else {
                continue;
            };
            let Some(amount) = hex_u128(&l.data) else {
                continue;
            };
            moves.push(Move {
                kind: TransferKind::Token,
                from: tron_address(&f),
                to: tron_address(&to),
                token: Some(tron_address(&token)),
                amount,
            });
        }
        for i in self.internal_transactions.iter().filter(|i| !i.rejected) {
            let (Some(f), Some(to)) = (tron_from_hex41(&i.caller_address), tron_from_hex41(&i.to))
            else {
                continue;
            };
            for v in &i.values {
                if v.token_id.is_none()
                    && let Some(a) = v.value.filter(|a| *a > 0)
                {
                    moves.push(Move {
                        kind: TransferKind::Internal,
                        from: f.clone(),
                        to: to.clone(),
                        token: None,
                        amount: a,
                    });
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Log {
    address: String,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    data: String,
}

#[derive(Deserialize)]
struct Internal {
    caller_address: String,
    #[serde(rename = "transferTo_address")]
    to: String,
    #[serde(default, rename = "callValueInfo")]
    values: Vec<CallValue>,
    #[serde(default)]
    rejected: bool,
}

#[derive(Deserialize)]
struct CallValue {
    #[serde(default, rename = "callValue")]
    value: Option<u128>,
    #[serde(default, rename = "tokenId")]
    token_id: Option<String>,
}

/// The account of the key behind a 65-byte signature (`r`, `s`, and which of the possible keys)
/// over the transaction id `hash`.
fn signed_by(hash: &str, signature: &str) -> Option<String> {
    use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
    let (id, made) = (hex::decode(hash).ok()?, hex::decode(signature).ok()?);
    let (rs, [v]) = made.split_at_checked(64)? else {
        return None;
    };
    let which = RecoveryId::from_byte(v.checked_sub(27).unwrap_or(*v))?;
    let key = VerifyingKey::recover_from_prehash(&id, &Signature::from_slice(rs).ok()?, which);
    let point = key.ok()?.to_sec1_point(false);
    let digest = <sha3::Keccak256 as sha3::Digest>::digest(&point.as_bytes()[1..]);
    Some(tron_address(digest[12..].try_into().ok()?))
}

impl TronNode {
    /// The transaction as the node renders it, and its raw bytes: the id is their SHA-256, so
    /// they are the chain's.
    async fn transaction(&self, hash: &str) -> Result<Option<(Value, Vec<u8>)>> {
        let t = self
            .get(&format!("/wallet/gettransactionbyid?value={hash}"))
            .await?;
        if t.as_object().is_some_and(|o| o.is_empty()) {
            if self.second.is_some() {
                return Err(self.not_held(hash));
            }
            return Ok(None);
        }
        let raw_hex = t["raw_data_hex"]
            .as_str()
            .ok_or_else(|| bad(&self.name, "no raw_data_hex"))?;
        let raw = hex::decode(raw_hex).map_err(|e| bad(&self.name, e.to_string()))?;
        if hex::encode(Sha256::digest(&raw)) != hash {
            return Err(bad(
                &self.name,
                format!("{hash}: raw transaction does not hash to its id"),
            ));
        }
        Ok(Some((t, raw)))
    }

    /// What the node says became of a transaction, and the block it is in.
    async fn info(&self, hash: &str) -> Result<(Info, u64)> {
        let info: Info = serde_json::from_value(
            self.get(&format!("/wallet/gettransactioninfobyid?value={hash}"))
                .await?,
        )
        .map_err(|e| bad(&self.name, format!("{hash} info: {e}")))?;
        match info.block_number {
            Some(block) => Ok((info, block)),
            None if self.second.is_some() => Err(self.not_held(hash)),
            None => Err(bad(&self.name, format!("{hash}: no block (unconfirmed?)"))),
        }
    }
}

#[async_trait]
impl FactSource for TronNode {
    fn name(&self) -> &str {
        &self.name
    }

    fn chain(&self) -> Chain {
        Chain::Tron
    }

    /// The account of the key that made the transaction's one signature: worked out from the
    /// signature and the id, which the raw bytes give, so nothing of it is the node's word.
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        let hash = check_hash(hash)?;
        let Some((t, _)) = self.transaction(hash).await? else {
            return Ok(None);
        };
        let made: Vec<&str> = t["signature"]
            .as_array()
            .map(|s| s.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let [one] = made.as_slice() else {
            return Ok(None);
        };
        signed_by(hash, one)
            .map(Some)
            .ok_or_else(|| bad(&self.name, format!("{hash}: its signature gives no key")))
    }

    /// The two addresses of a loan, read against the transaction's raw bytes; that it took
    /// effect is the node's word.
    async fn fee_loan(&self, hash: &str) -> Result<Option<(String, String)>> {
        let hash = check_hash(hash)?;
        let Some((t, raw)) = self.transaction(hash).await? else {
            return Ok(None);
        };
        let contract = &t["raw_data"]["contract"][0];
        json_matches_raw(&raw, contract).map_err(|why| {
            bad(
                &self.name,
                format!("{hash}: the transaction as the node renders it differs from its raw bytes: {why}"),
            )
        })?;
        let done = executed(&self.name, hash, t["ret"][0]["contractRet"].as_str(), false)?;
        if contract["type"].as_str() != Some(LOAN) || !done {
            return Ok(None);
        }
        let value = &contract["parameter"]["value"];
        let at = |field: &str| value[field].as_str().and_then(tron_from_hex41);
        match (at("owner_address"), at("receiver_address")) {
            (Some(lender), Some(receiver)) => Ok(Some((lender, receiver))),
            _ => Err(bad(
                &self.name,
                format!("{hash}: a loan without its addresses"),
            )),
        }
    }

    /// Its events are in the one answer on what became of it; the signed bytes hold none of them.
    async fn token_tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>> {
        let hash = check_hash(hash)?;
        let (info, block_height) = self.info(hash).await?;
        if info.id != hash {
            return Err(bad(
                &self.name,
                format!("{hash}: another transaction's answer"),
            ));
        }
        // Old or unclear results are read whole.
        if info.receipt.result.as_deref() != Some("SUCCESS") || info.result.is_some() {
            return self.tx(hash, block).await;
        }
        let mut moves = Vec::new();
        info.moved(&mut moves);
        Ok(Some(TxFacts {
            unaddressed: None,
            block_height,
            time: info.block_time_ms.map(|ms| ms / 1000),
            tx_index: None,
            success: true,
            from: None,
            fee: Some(info.fee),
            moves,
            sees: Sees {
                native: false,
                internal: self.second.is_none_or(|s| s.internal),
                token: true,
            },
            delivered: Vec::new(),
            deposits: None,
        }))
    }

    async fn tx(&self, hash: &str, _block: Option<u64>) -> Result<Option<TxFacts>> {
        let hash = check_hash(hash)?;
        let Some((t, raw)) = self.transaction(hash).await? else {
            return Ok(None);
        };
        let contract = &t["raw_data"]["contract"][0];
        // The fields below are read from the node's JSON: only as far as it says what the
        // hashed bytes say are they proved.
        json_matches_raw(&raw, contract).map_err(|why| {
            bad(
                &self.name,
                format!("{hash}: the transaction as the node renders it differs from its raw bytes: {why}"),
            )
        })?;
        let success = executed(
            &self.name,
            hash,
            t["ret"][0]["contractRet"].as_str(),
            matches!(
                contract["type"].as_str(),
                Some("TriggerSmartContract" | "CreateSmartContract")
            ),
        )?;
        let value = &contract["parameter"]["value"];
        let from = value["owner_address"].as_str().and_then(tron_from_hex41);
        let mut moves = Vec::new();
        if success {
            match contract["type"].as_str() {
                Some("TransferContract") => {
                    if let (Some(f), Some(to), Some(a)) = (
                        from.clone(),
                        value["to_address"].as_str().and_then(tron_from_hex41),
                        value["amount"].as_u64(),
                    ) {
                        moves.push(Move {
                            kind: TransferKind::Native,
                            from: f,
                            to,
                            token: None,
                            amount: a as u128,
                        });
                    }
                }
                // TRX paid for a TRC-10 token at its sale, to its issuer (ADR-0039).
                Some("ParticipateAssetIssueContract") => {
                    if let (Some(f), Some(to), Some(a)) = (
                        from.clone(),
                        value["to_address"].as_str().and_then(tron_from_hex41),
                        value["amount"].as_u64().filter(|a| *a > 0),
                    ) {
                        moves.push(Move {
                            kind: TransferKind::Native,
                            from: f,
                            to,
                            token: None,
                            amount: a as u128,
                        });
                    }
                }
                Some("TriggerSmartContract") => {
                    if let (Some(f), Some(to), Some(a)) = (
                        from.clone(),
                        value["contract_address"].as_str().and_then(tron_from_hex41),
                        value["call_value"].as_u64().filter(|a| *a > 0),
                    ) {
                        moves.push(Move {
                            kind: TransferKind::Native,
                            from: f,
                            to,
                            token: None,
                            amount: a as u128,
                        });
                    }
                }
                _ => {}
            }
        }
        let (info, block_height) = self.info(hash).await?;
        if success {
            info.moved(&mut moves);
        }
        // TRX through a Bancor exchange (ADR-0039), read by its own requests to the node.
        let unaddressed = match contract["type"].as_str() {
            Some(k) if success && EXCHANGE_TYPES.contains(&k) => {
                node_exchange_leg(self.transport.as_ref(), &self.name, &self.base, hash)
                    .await?
                    .into_iter()
                    .collect()
            }
            _ => Vec::new(),
        };
        Ok(Some(TxFacts {
            unaddressed: Some(unaddressed),
            block_height,
            time: info.block_time_ms.map(|ms| ms / 1000),
            tx_index: None,
            success,
            from,
            fee: Some(info.fee),
            moves,
            sees: Sees {
                native: true,
                internal: self.second.is_none_or(|s| s.internal),
                token: true,
            },
            deposits: None,
            delivered: Vec::new(),
        }))
    }

    async fn is_contract(&self, address: &str) -> Result<bool> {
        if !address.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(ProviderError::InvalidInput(format!(
                "not a Tron address: {address}"
            )));
        }
        let c = self
            .get(&format!("/wallet/getcontract?value={address}&visible=true"))
            .await?;
        Ok(c.get("contract_address").is_some())
    }

    /// Each block's time from the node's block headers (ADR-0093), reading as few headers as the
    /// chain allows: Tron makes one block per 3-second slot, each in a later slot than its
    /// parent and stamped with its slot's time (java-tron's DPoS rules), so two blocks whose
    /// times are exactly 3 seconds a block apart have every block between them in the slots
    /// between, and those blocks' times follow. Otherwise the blocks asked for between them are
    /// split at the middle one, whose header is read. Every header read must keep to that rule
    /// (times in whole slots, at least one slot a block): one that does not is an error, never
    /// a guess.
    async fn block_times(&self, blocks: &BTreeSet<u64>) -> Result<BTreeMap<u64, u64>> {
        let b: Vec<u64> = blocks.iter().copied().collect();
        let mut read: HashMap<u64, u64> = HashMap::new();
        let mut out: BTreeMap<u64, u64> = BTreeMap::new();
        if b.is_empty() {
            return Ok(out);
        }
        let mut stack = vec![(0usize, b.len() - 1)];
        while let Some((i, j)) = stack.pop() {
            for k in [i, j] {
                if let std::collections::hash_map::Entry::Vacant(e) = read.entry(b[k]) {
                    e.insert(self.block_time_ms(b[k]).await?);
                }
            }
            let (ti, tj) = (read[&b[i]], read[&b[j]]);
            if j <= i + 1 {
                continue;
            }
            let blocks_between = b[j] - b[i];
            let slots = tj
                .checked_sub(ti)
                .filter(|d| d % SLOT_MS == 0 && *d / SLOT_MS >= blocks_between)
                .map(|d| d / SLOT_MS)
                .ok_or_else(|| {
                    bad(
                        &self.name,
                        format!(
                            "blocks {} and {}: times {ti} and {tj} do not keep to 3-second slots",
                            b[i], b[j]
                        ),
                    )
                })?;
            if slots == blocks_between {
                for &n in &b[i + 1..j] {
                    out.insert(n, (ti + (n - b[i]) * SLOT_MS) / 1000);
                }
            } else {
                let m = i + (j - i) / 2;
                stack.push((i, m));
                stack.push((m, j));
            }
        }
        for (n, t) in read {
            out.insert(n, t / 1000);
        }
        Ok(out)
    }

    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        self.trx_at(address, block).await
    }

    async fn token_balance_now(&self, address: &str, token: &str) -> Result<u128> {
        self.token_now(address, token).await
    }

    async fn token_life(
        &self,
        address: &str,
        token: &str,
        most: usize,
    ) -> Result<Option<Vec<LifeRow>>> {
        self.token_rows(address, token, most).await
    }

    async fn counted_transactions(
        &self,
        address: &str,
        to_block: u64,
        n: usize,
    ) -> Result<Vec<String>> {
        let tallies = self.tallies.lock().unwrap();
        let Some(tally) = tallies.get(&(address.to_string(), to_block)) else {
            return Ok(Vec::new());
        };
        let mut ids: Vec<&String> = tally.ids.iter().collect();
        ids.sort_unstable();
        // Ids are hashes: evenly spaced in their order is a draw from the whole list.
        let step = (ids.len() / n.max(1)).max(1);
        Ok(ids.into_iter().step_by(step).take(n).cloned().collect())
    }

    /// Counted from TronGrid's lists as the reader counts:
    /// token transfers are the TRC-20 `Transfer` rows (not `Approval`); transactions are the
    /// distinct transactions of the transaction list (less resource delegations made to the
    /// address) and those in which it only receives a TRC-20 token, which that list leaves
    /// out.
    async fn transfers_at_least(
        &self,
        address: &str,
        token: &str,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        if !self.lists {
            return Err(ProviderError::Unsupported(format!(
                "{}: counts of one token's transfers",
                self.name
            )));
        }
        check_address(address)?;
        check_address(token)?;
        // The busy-wallet check may have counted enough of them already.
        let counted = {
            let tallies = self.tallies.lock().unwrap();
            let tally = tallies.get(&(address.to_string(), to_block));
            tally.and_then(|t| t.of_token.get(token).copied())
        };
        if counted.is_some_and(|have| have >= n) {
            return Ok(true);
        }
        let upto = (to_block, self.block_time_ms(to_block).await?);
        let list = format!("transactions/trc20?contract_address={token}&");
        let (mut at, mut have) = (Cursor::Start, 0u64);
        while have < n && !matches!(at, Cursor::End) {
            let rows = self.next_page(address, &list, upto, &mut at).await?;
            // Never trust the filter alone.
            let ours = rows
                .iter()
                .filter(|r| with_another(r, address) == Some(token));
            have += ours.count() as u64;
        }
        Ok(have >= n)
    }

    async fn activity_at_least(
        &self,
        address: &str,
        kind: Activity,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        if !self.lists {
            return Err(ProviderError::Unsupported(format!(
                "{}: activity counts",
                self.name
            )));
        }
        check_address(address)?;
        if n == 0 {
            return Ok(true);
        }
        let n = usize::try_from(n).unwrap_or(usize::MAX);
        let t = self.block_time_ms(to_block).await?;
        let key = (address.to_string(), to_block);
        // Taken out while counting (no lock across a request); a concurrent count of the
        // same address starts afresh, which is slower but as right.
        let mut tally = self
            .tallies
            .lock()
            .unwrap()
            .remove(&key)
            .unwrap_or_default();
        let r = self
            .count(address, kind, n, (to_block, t), &mut tally)
            .await;
        self.tallies.lock().unwrap().insert(key, tally);
        r
    }
}

fn u128_of(v: &Value) -> Option<u128> {
    match v {
        Value::Number(n) => n.as_u64().map(u128::from),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod raw_bytes {
    //! The node's JSON against the raw bytes, on one real transaction of each contract type
    //! whose fields make a movement (`/wallet/gettransactionbyid`, saved under
    //! `ct-providers/tests/fixtures/trongrid`: `early`, `tx_usdt`, `participate`, `between`).

    use super::json_matches_raw;
    use serde_json::{Value, json};

    const TRANSFER: &str = "0a029e4f22088aa09b07623e134b40a8f6a1dfc32c5a69080112650a2d747970652e676f6f676c65617069732e636f6d2f70726f746f636f6c2e5472616e73666572436f6e747261637412340a15410d0707963952f2fba59dd06f2b425ace40b492fe1215415e2cc2903c1b9718ad073bbd868a51ad6c85e21d18a0a7d68c58";
    const TRIGGER: &str = "0a02d1512208d3f5df3d20d53baa40e8e38fcba22d5aae01081f12a9010a31747970652e676f6f676c65617069732e636f6d2f70726f746f636f6c2e54726967676572536d617274436f6e747261637412740a15412e1934759faf93497d6742208e2e521f7043e2ff121541a614f803b6fd780986a42c78ec9c7f77e6ded13c2244a9059cbb000000000000000000000041e35aad402cd9c6c27fc0ed26cf3a3c2af4973b6e000000000000000000000000000000000000000000000000000000000000000a70fba18ccba22d900180c2d72f";
    const PARTICIPATE: &str = "0a02aa04220890e28de05e85435c40b087c7e3c32c5a7a080912760a3a747970652e676f6f676c65617069732e636f6d2f70726f746f636f6c2e506172746963697061746541737365744973737565436f6e747261637412380a154124a3c8d93af4f2a4317359b4d19f88a9e0c4d49e1215414d1ef8673f916debb7e2515a8f3ecaf2611034aa1a045345454420c0843d7080b0edff9ae1ee9d15";

    const LOAN: &str = "0a024385220846b5c3dfe061b6bd40a8ddbfbfaa345a730839126f0a35747970652e676f6f676c65617069732e636f6d2f70726f746f636f6c2e44656c65676174655265736f75726365436f6e747261637412360a15412a0bc323d8654fb825e303852b97b1ab1a17c04d10011880b095e4202215411458684fd958dd8375bb00003a158e573ff58c7e70fa90bcbfaa34";

    fn loan() -> Value {
        json!({"parameter": {"value": {
            "balance": 8800000000u64,
            "resource": "ENERGY",
            "receiver_address": "411458684fd958dd8375bb00003a158e573ff58c7e",
            "owner_address": "412a0bc323d8654fb825e303852b97b1ab1a17c04d"
        }, "type_url": "type.googleapis.com/protocol.DelegateResourceContract"}, "type": "DelegateResourceContract"})
    }

    fn transfer() -> Value {
        json!({"parameter": {"value": {
            "owner_address": "410d0707963952f2fba59dd06f2b425ace40b492fe",
            "to_address": "415e2cc2903c1b9718ad073bbd868a51ad6c85e21d",
            "amount": 23648900000u64
        }, "type_url": "type.googleapis.com/protocol.TransferContract"}, "type": "TransferContract"})
    }

    fn trigger() -> Value {
        json!({"parameter": {"value": {
            "owner_address": "412e1934759faf93497d6742208e2e521f7043e2ff",
            "contract_address": "41a614f803b6fd780986a42c78ec9c7f77e6ded13c",
            "data": "a9059cbb000000000000000000000041e35aad402cd9c6c27fc0ed26cf3a3c2af4973b6e000000000000000000000000000000000000000000000000000000000000000a"
        }, "type_url": "type.googleapis.com/protocol.TriggerSmartContract"}, "type": "TriggerSmartContract"})
    }

    fn participate() -> Value {
        json!({"parameter": {"value": {
            "owner_address": "4124a3c8d93af4f2a4317359b4d19f88a9e0c4d49e",
            "to_address": "414d1ef8673f916debb7e2515a8f3ecaf2611034aa",
            "asset_name": "53454544",
            "amount": 1000000
        }, "type_url": "type.googleapis.com/protocol.ParticipateAssetIssueContract"}, "type": "ParticipateAssetIssueContract"})
    }

    fn check(raw: &str, contract: &Value) -> Result<(), String> {
        json_matches_raw(&hex::decode(raw).unwrap(), contract)
    }

    #[test]
    fn the_real_renderings_say_what_their_bytes_say() {
        assert_eq!(check(TRANSFER, &transfer()), Ok(()));
        assert_eq!(check(TRIGGER, &trigger()), Ok(()));
        assert_eq!(check(PARTICIPATE, &participate()), Ok(()));
        assert_eq!(check(LOAN, &loan()), Ok(()));
    }

    #[test]
    fn a_rendering_that_differs_from_the_bytes_is_refused() {
        let changed = |mut c: Value, field: &str, to: Value| {
            c["parameter"]["value"][field] = to;
            c
        };
        let other = json!("41a614f803b6fd780986a42c78ec9c7f77e6ded13c");
        for (raw, c, what) in [
            (
                TRANSFER,
                changed(transfer(), "amount", json!(23648900001u64)),
                "amount",
            ),
            (
                TRANSFER,
                changed(transfer(), "amount", Value::Null),
                "amount",
            ),
            (
                TRANSFER,
                changed(transfer(), "to_address", other.clone()),
                "to_address",
            ),
            (
                TRANSFER,
                changed(transfer(), "owner_address", other.clone()),
                "owner_address",
            ),
            (
                LOAN,
                changed(loan(), "receiver_address", other.clone()),
                "receiver_address",
            ),
            (
                LOAN,
                changed(loan(), "owner_address", other.clone()),
                "owner_address",
            ),
            // A call that sends no TRX has no `call_value` in its bytes.
            (
                TRIGGER,
                changed(trigger(), "call_value", json!(5)),
                "call_value",
            ),
            (
                TRIGGER,
                changed(trigger(), "contract_address", json!("41")),
                "contract_address",
            ),
            (
                PARTICIPATE,
                changed(participate(), "amount", json!(1)),
                "amount",
            ),
            (
                PARTICIPATE,
                changed(participate(), "to_address", other),
                "to_address",
            ),
        ] {
            let why = check(raw, &c).unwrap_err();
            assert!(why.starts_with(what), "{why}");
        }
        // Another type's rendering for these bytes, and bytes that are no transaction.
        assert!(
            check(TRANSFER, &participate())
                .unwrap_err()
                .starts_with("contract type")
        );
        assert!(check(TRANSFER, &json!({})).is_err());
        assert!(check("ff", &transfer()).is_err());
        assert!(check(&TRANSFER[..TRANSFER.len() - 2], &transfer()).is_err());
    }

    #[test]
    fn other_contract_types_are_compared_by_type_only() {
        // The same bytes under a type name that is not one of the three: only the name counts,
        // and it must be the bytes' own.
        let mut c = transfer();
        c["type"] = json!("VoteWitnessContract");
        assert!(check(TRANSFER, &c).is_err());
        let vote = hex::encode({
            let url = b"type.googleapis.com/protocol.VoteWitnessContract";
            let mut any = vec![0x0a, url.len() as u8];
            any.extend(url);
            any.extend([0x12, 0x02, 0x0a, 0x00]);
            let mut contract = vec![0x08, 0x04, 0x12, any.len() as u8];
            contract.extend(any);
            let mut raw = vec![0x5a, contract.len() as u8];
            raw.extend(contract);
            raw
        });
        let stated = json!({"parameter": {"value": {"owner_address": "41ff"}}, "type": "VoteWitnessContract"});
        assert_eq!(check(&vote, &stated), Ok(()));
    }
}

#[cfg(test)]
mod results {
    use super::executed;

    #[test]
    fn a_result_is_read_by_who_ran_the_contract() {
        // A system contract in a block executed, recorded or not; a contract call can fail.
        for r in [Some("SUCCESS"), None, Some("DEFAULT")] {
            assert!(executed("s", "h", r, false).unwrap());
        }
        assert!(executed("s", "h", Some("SUCCESS"), true).unwrap());
        assert!(!executed("s", "h", Some("REVERT"), true).unwrap());
        assert!(!executed("s", "h", Some("OUT_OF_ENERGY"), true).unwrap());
        // Never a guess: a contract call without a result, a system contract "failed".
        assert!(executed("s", "h", None, true).is_err());
        assert!(executed("s", "h", Some("DEFAULT"), true).is_err());
        assert!(executed("s", "h", Some("REVERT"), false).is_err());
    }
}

#[cfg(test)]
mod tests {
    //! Block headers as a scripted chain has them.

    use std::sync::Mutex;

    use super::*;

    /// Block headers as a scripted chain has them: block `n` at `time(n)` ms; the blocks read.
    struct Headers {
        time: fn(u64) -> u64,
        read: Mutex<Vec<u64>>,
    }

    #[async_trait]
    impl Transport for Headers {
        async fn get_text(&self, _: &str, url: &str) -> Result<String> {
            let n: u64 = url
                .split("id_or_num=")
                .nth(1)
                .and_then(|r| r.split('&').next())
                .and_then(|n| n.parse().ok())
                .unwrap();
            self.read.lock().unwrap().push(n);
            Ok(format!(
                r#"{{"block_header":{{"raw_data":{{"number":{n},"timestamp":{}}}}}}}"#,
                (self.time)(n)
            ))
        }
    }

    fn headers(time: fn(u64) -> u64) -> (Arc<Headers>, TronNode) {
        let t = Arc::new(Headers {
            time,
            read: Mutex::new(Vec::new()),
        });
        let n = TronNode::new("node", "https://node.example", t.clone());
        (t, n)
    }

    #[tokio::test]
    async fn block_times_follow_from_the_slots_between_headers_read() {
        // Every slot filled up to block 1,000, then two slots missed (a maintenance period).
        fn time(n: u64) -> u64 {
            1_600_000_000_000 + n * SLOT_MS + if n > 1_000 { 2 * SLOT_MS } else { 0 }
        }
        let (t, n) = headers(time);
        let blocks: BTreeSet<u64> = [10, 20, 300, 999, 1_001, 1_500, 2_000].into();
        let got = n.block_times(&blocks).await.unwrap();
        // Every block dated as its own header says.
        for b in &blocks {
            assert_eq!(got[b], time(*b) / 1000, "block {b}");
        }
        assert_eq!(got.len(), blocks.len());
        // Fewer headers read than blocks: between two read 3 s a block apart, none is.
        let read = t.read.lock().unwrap().clone();
        assert!(read.len() < blocks.len(), "{read:?}");
        assert!(!read.contains(&20) || !read.contains(&300), "{read:?}");
    }

    #[tokio::test]
    async fn headers_off_the_slots_are_an_error_never_a_guess() {
        // Two blocks less than a slot apart a block: not Tron's rule; nothing is derived.
        fn time(n: u64) -> u64 {
            1_600_000_000_000 + n * 2_000
        }
        let (_, n) = headers(time);
        let e = n.block_times(&[10, 20, 30].into()).await.unwrap_err();
        assert!(e.to_string().contains("3-second slots"), "{e}");
        // A time not on a slot boundary from the first read.
        fn uneven(n: u64) -> u64 {
            1_600_000_000_000 + n * SLOT_MS + if n == 30 { 1_500 } else { 0 }
        }
        let (_, n) = headers(uneven);
        let e = n.block_times(&[10, 20, 30].into()).await.unwrap_err();
        assert!(e.to_string().contains("3-second slots"), "{e}");
    }
}
