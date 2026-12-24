//! NEAR's public ledger, read for one payment into NEAR Intents (ADR-0125), from FastNEAR's
//! index of it. No key.
//!
//! Four short steps, two requests at a time at most:
//! 1. the coin's credits to the service from the payment's time on, of exactly its amount
//!    (`/v0/transfers`), and those transactions (`/v0/transactions`): the one whose record
//!    names the payment by its own id is the payment's;
//! 2. the movements of the account it was credited to, followed by [`follow_intents`];
//! 3. the withdrawals' transactions, for the address each says is to be paid;
//! 4. for a withdrawal to Bitcoin, the later transaction in which the ledger names the Bitcoin
//!    transaction that pays it.
//!
//! A record is taken only from the contract whose record it is, and only from a step that
//! succeeded: anyone can write a text that looks like one into a transaction of their own.
//! What the other chain shows for a payment out is read from that chain by the caller.

use std::collections::BTreeSet;
use std::sync::Arc;

use ct_core::{
    Asset, IntentsCredit, IntentsMove, IntentsOut, IntentsRecord, IntentsRun, IntentsTo,
    IntentsWay, follow_intents, hot_address, intents_coin, intents_tokens,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, Transport};

pub const NEAR_TRANSFERS_HOST: &str = "transfers.main.fastnear.com";
pub const NEAR_TX_HOST: &str = "tx.main.fastnear.com";
const SOURCE: &str = "NEAR's ledger (FastNEAR)";

/// The service's contract, the owner of its bridge's coins, and the contracts of the bridge
/// that carries Bitcoin.
const INTENTS: &str = "intents.near";
const BRIDGE: &str = "omft.near";
const BTC_CONNECTOR: &str = "btc-connector.bridge.near";
const OMNI_BRIDGE: &str = "omni.bridge.near";
const NBTC: &str = "nep141:nbtc.bridge.near";

/// Rows of one page, the most the index gives.
const PAGE_ROWS: usize = 100;
/// Pages of credits looked through for one payment, and of its account's movements.
const CREDIT_PAGES: usize = 4;
const ACCOUNT_PAGES: usize = 3;
/// Transactions asked for in one request, the most the index gives.
const TX_BATCH: usize = 20;
/// How long after a payment its credit is looked for.
const CREDIT_WITHIN_SECS: u64 = 24 * 3_600;
/// How long before it: a Bitcoin block may state a time up to two hours ahead of the clock.
const CLOCK_AHEAD_SECS: u64 = 2 * 3_600;
/// Movements of the account from this long before the credit are read too, so that a swap still
/// open from an earlier payment is seen.
const BEFORE_CREDIT_SECS: u64 = 3_600;
/// How long after a withdrawal the ledger names the Bitcoin transaction that pays it, at most.
const NAMED_WITHIN_SECS: u64 = 6 * 3_600;

/// A payment asked about: its id on its own chain, the coin, the whole amount and its time.
#[derive(Debug, Clone)]
pub struct IntentsPayment<'a> {
    /// A transaction hash; on Bitcoin the output, `txid@vout`.
    pub id: &'a str,
    pub coin: &'a Asset,
    pub amount: u128,
    /// Unix seconds.
    pub at: u64,
}

/// The answer for one payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IntentsFound {
    Recorded(Box<IntentsRecord>),
    /// The ledger credits no such payment to the service in the day after it.
    NotCredited,
    /// More payments of the coin came in that day than are looked through.
    TooMany,
}

pub struct NearLedger {
    transport: Arc<dyn Transport>,
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    transfers: Vec<Row>,
    resume_token: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    /// Nanoseconds since 1970.
    block_timestamp: String,
    transaction_id: Option<String>,
    account_id: String,
    asset_id: String,
    /// Signed: negative out of the account.
    amount: String,
    other_account_id: Option<String>,
    start_of_block_balance: Option<String>,
    human_amount: Option<f64>,
}

#[derive(Deserialize)]
struct Transactions {
    #[serde(default)]
    transactions: Vec<Tx>,
}

#[derive(Deserialize)]
struct Tx {
    transaction: TxHead,
    #[serde(default)]
    receipts: Vec<Receipt>,
}

#[derive(Deserialize)]
struct TxHead {
    hash: String,
}

/// One step of a transaction: the contract that ran and what it wrote.
#[derive(Deserialize)]
struct Receipt {
    receipt: ReceiptHead,
    execution_outcome: Execution,
}

#[derive(Deserialize)]
struct ReceiptHead {
    receiver_id: String,
}

#[derive(Deserialize)]
struct Execution {
    outcome: Outcome,
}

#[derive(Deserialize)]
struct Outcome {
    #[serde(default)]
    logs: Vec<String>,
    status: Value,
}

fn bad(detail: impl Into<String>) -> ProviderError {
    ProviderError::BadResponse {
        source_name: SOURCE.to_string(),
        detail: detail.into(),
    }
}

/// A name or address out of the ledger: bounded, printable, without spaces, so an answer
/// cannot put anything else on screen.
fn word(s: &str, what: &str) -> Result<String> {
    if s.is_empty() || s.len() > 200 || !s.bytes().all(|b| (0x21..0x7f).contains(&b)) {
        return Err(bad(format!("{what} is not a plain word")));
    }
    Ok(s.to_string())
}

fn whole(s: &str, what: &str) -> Result<u128> {
    s.parse()
        .map_err(|_| bad(format!("{what} is not a whole number")))
}

/// The decimals of a coin from one amount stated both in base units and in whole coins;
/// `None` where the two do not fit any.
fn decimals(raw: u128, coins: Option<f64>) -> Option<u8> {
    let coins = coins?.abs();
    if raw == 0 || !coins.is_finite() || coins <= 0.0 {
        return None;
    }
    let d = (raw as f64 / coins).log10().round();
    let fits = (0.0..=30.0).contains(&d)
        && ((raw as f64 / 10f64.powi(d as i32)) / coins - 1.0).abs() < 1e-6;
    fits.then_some(d as u8)
}

impl Row {
    fn at_ns(&self) -> Result<u64> {
        self.block_timestamp
            .parse()
            .map_err(|_| bad("a time that is not a number"))
    }

    /// The amount without its sign, and whether it came in.
    fn signed(&self) -> Result<(u128, bool)> {
        let (digits, incoming) = match self.amount.strip_prefix('-') {
            Some(d) => (d, false),
            None => (self.amount.as_str(), true),
        };
        Ok((whole(digits, "an amount")?, incoming))
    }

    /// The row as a movement inside the service; `None` for one of the account's own coins
    /// held outside it.
    fn as_move(&self) -> Result<Option<IntentsMove>> {
        let Some(token) = self.asset_id.strip_prefix("nep245:intents.near:") else {
            return Ok(None);
        };
        let tx = self
            .transaction_id
            .as_deref()
            .ok_or_else(|| bad("a movement without its transaction"))?;
        let (amount, incoming) = self.signed()?;
        let held = self
            .start_of_block_balance
            .as_deref()
            .ok_or_else(|| bad("a movement without the balance before it"))?;
        Ok(Some(IntentsMove {
            tx: word(tx, "a transaction's name")?,
            at: self.at_ns()? / 1_000_000_000,
            token: word(token, "a coin's name")?,
            amount,
            incoming,
            other: self
                .other_account_id
                .as_deref()
                .map(|o| word(o, "an account's name"))
                .transpose()?,
            held_before: whole(held, "a balance")?,
            decimals: decimals(amount, self.human_amount),
        }))
    }
}

/// One record a contract wrote in a step that succeeded.
struct Event {
    contract: String,
    /// `nep141 ft_transfer`, `dip4 ft_withdraw`, …; for a record without that form, its name.
    name: String,
    data: Value,
}

impl Tx {
    /// Every record of the transaction, in order.
    fn events(&self) -> Vec<Event> {
        let mut out = Vec::new();
        for r in &self.receipts {
            let status = &r.execution_outcome.outcome.status;
            let done =
                status.get("SuccessValue").is_some() || status.get("SuccessReceiptId").is_some();
            if !done {
                continue;
            }
            for log in &r.execution_outcome.outcome.logs {
                let contract = r.receipt.receiver_id.clone();
                if let Some(text) = log.strip_prefix("EVENT_JSON:") {
                    let Ok(v) = serde_json::from_str::<Value>(text) else {
                        continue;
                    };
                    let (Some(standard), Some(event)) =
                        (v["standard"].as_str(), v["event"].as_str())
                    else {
                        continue;
                    };
                    for d in v["data"].as_array().into_iter().flatten() {
                        out.push(Event {
                            contract: contract.clone(),
                            name: format!("{standard} {event}"),
                            data: d.clone(),
                        });
                    }
                } else if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(log) {
                    // The second bridge writes `{"InitTransferEvent":{…}}`.
                    for (name, data) in o {
                        out.push(Event {
                            contract: contract.clone(),
                            name,
                            data,
                        });
                    }
                }
            }
        }
        out
    }

    /// Whether the transaction credits a payment with this id, as the bridge that saw it
    /// writes it: for Bitcoin the output added to its wallet, otherwise the paying
    /// transaction in the note the bridge's own account passes the coin on with.
    fn credits(&self, id: &PaymentId, token: &str) -> bool {
        let contract = token.strip_prefix("nep141:").unwrap_or(token);
        self.events().iter().any(|e| match e.name.as_str() {
            "bridge utxo_added" => {
                token == NBTC
                    && e.contract == BTC_CONNECTOR
                    && e.data["utxo_storage_keys"]
                        .as_array()
                        .is_some_and(|k| k.iter().any(|k| k.as_str() == Some(id.output.as_str())))
            }
            "nep141 ft_transfer" => {
                e.contract == contract
                    && e.data["old_owner_id"] == BRIDGE
                    && e.data["new_owner_id"] == INTENTS
                    && e.data["memo"]
                        .as_str()
                        .and_then(|m| m.strip_prefix("BRIDGED_FROM:"))
                        .and_then(|m| serde_json::from_str::<Value>(m).ok())
                        .and_then(|m| m["txHash"].as_str().map(plain_hash))
                        .is_some_and(|h| h == id.tx)
            }
            _ => false,
        })
    }

    /// The account inside the service this transaction credited with exactly this much of the
    /// coin; `None` when none was, or more than one.
    fn credited(&self, token: &str, amount: u128) -> Option<String> {
        let amount = amount.to_string();
        let mut found = self.events().into_iter().filter_map(|e| {
            let ours = e.contract == INTENTS
                && e.name == "nep245 mt_mint"
                && e.data["token_ids"].as_array()?.first()?.as_str()? == token
                && e.data["amounts"].as_array()?.first()?.as_str()? == amount;
            ours.then(|| e.data["owner_id"].as_str().map(str::to_string))
                .flatten()
        });
        let first = found.next()?;
        found.next().is_none().then_some(first)
    }
}

/// A payment's id in the two forms the ledger writes.
struct PaymentId {
    /// The transaction, lower-case hex without `0x`.
    tx: String,
    /// On Bitcoin the output, `txid@vout`.
    output: String,
}

fn plain_hash(s: &str) -> String {
    let s = s.strip_prefix("0x").unwrap_or(s);
    s.to_ascii_lowercase()
}

impl PaymentId {
    fn parse(id: &str) -> Result<PaymentId> {
        let (tx, vout) = match id.split_once('@') {
            Some((tx, vout)) => (tx, Some(vout)),
            None => (id, None),
        };
        let tx = plain_hash(tx);
        let is_hash = tx.len() == 64 && tx.bytes().all(|b| b.is_ascii_hexdigit());
        if !is_hash || vout.is_some_and(|v| v.parse::<u32>().is_err()) {
            return Err(ProviderError::InvalidInput("not a payment's id".into()));
        }
        let output = vout.map_or(String::new(), |v| format!("{tx}@{v}"));
        Ok(PaymentId { tx, output })
    }
}

/// Where the withdrawal `event` says the coin is to be paid.
fn destination(event: &Event, token: &str) -> Result<IntentsTo> {
    let d = &event.data;
    let receiver = d["receiver_id"].as_str().unwrap_or_default();
    let on = |code: &str, address: &str| -> Result<IntentsTo> {
        Ok(IntentsTo::Chain {
            code: word(code, "a chain's code")?.to_ascii_lowercase(),
            address: word(address, "a recipient")?,
        })
    };
    let coin = intents_coin(token);
    match event.name.as_str() {
        "dip4 ft_withdraw" => {
            // The service's own bridge: the coin's contract is told whom to pay.
            if let Some(to) = d["memo"]
                .as_str()
                .and_then(|m| m.strip_prefix("WITHDRAW_TO:"))
            {
                return match coin {
                    Some(c) if token.strip_prefix("nep141:") == Some(receiver) => on(&c.chain, to),
                    _ => Ok(IntentsTo::Unread),
                };
            }
            if receiver == OMNI_BRIDGE {
                let msg = d["msg"].as_str().unwrap_or_default();
                let v: Value = serde_json::from_str(msg).unwrap_or_default();
                return match v["recipient"].as_str().and_then(|r| r.split_once(':')) {
                    Some((code, to)) => on(code, to),
                    None => Ok(IntentsTo::Unread),
                };
            }
            Ok(IntentsTo::Near(word(receiver, "a recipient")?))
        }
        "dip4 mt_withdraw" => {
            // The other bridge writes the recipient in the memo, or in the message to the
            // contract that also pays the recipient's first fee.
            let msg = d["msg"].as_str().unwrap_or_default();
            let v: Value = serde_json::from_str(msg).unwrap_or_default();
            let to = d["memo"].as_str().or_else(|| v["receiver_id"].as_str());
            match (coin, to) {
                (Some(c), Some(to)) if receiver.ends_with(".hot.tg") => {
                    match hot_address(&c.chain, to) {
                        Some(a) => on(&c.chain, &a),
                        None => Ok(IntentsTo::Unread),
                    }
                }
                _ => Ok(IntentsTo::Unread),
            }
        }
        "dip4 native_withdraw" => Ok(IntentsTo::Near(word(receiver, "a recipient")?)),
        _ => Ok(IntentsTo::Unread),
    }
}

/// The record of the withdrawal that movement `m` out of `account` is; `None` for a movement
/// that pays the bridge's own fee.
fn withdrawal<'a>(events: &'a [Event], account: &str, m: &IntentsMove) -> Option<&'a Event> {
    let amount = m.amount.to_string();
    events.iter().find(|e| {
        let d = &e.data;
        if e.contract != INTENTS || d["account_id"] != account {
            return false;
        }
        match e.name.as_str() {
            "dip4 ft_withdraw" => {
                d["amount"] == amount && d["token"].as_str() == m.token.strip_prefix("nep141:")
            }
            "dip4 mt_withdraw" => {
                let contract = d["token"].as_str().unwrap_or_default();
                let ids = d["token_ids"].as_array().into_iter().flatten();
                let amounts = d["amounts"].as_array().into_iter().flatten();
                ids.zip(amounts).any(|(id, a)| {
                    *a == amount
                        && id
                            .as_str()
                            .is_some_and(|id| m.token == format!("nep245:{contract}:{id}"))
                })
            }
            "dip4 native_withdraw" => d["amount"] == amount && m.token == "nep141:wrap.near",
            _ => false,
        }
    })
}

impl NearLedger {
    pub fn new(http: HttpClient) -> Self {
        Self::with_transport(Arc::new(http))
    }

    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        NearLedger { transport }
    }

    async fn post<T: serde::de::DeserializeOwned>(
        &self,
        host: &str,
        path: &str,
        body: &Value,
    ) -> Result<T> {
        let url = format!("https://{host}{path}");
        let text = self
            .transport
            .post_json_text(host, &url, &body.to_string())
            .await?;
        serde_json::from_str(&text).map_err(|e| bad(e.to_string()))
    }

    /// One page of transfers; the token for the next one where there is more.
    async fn transfers(
        &self,
        query: &Value,
        next: Option<&str>,
    ) -> Result<(Vec<Row>, Option<String>)> {
        let mut body = query.clone();
        if let Some(t) = next {
            body["resume_token"] = json!(t);
        }
        let page: Page = self
            .post(NEAR_TRANSFERS_HOST, "/v0/transfers", &body)
            .await?;
        let asked = query["account_id"].as_str().unwrap_or_default();
        if page.transfers.len() > PAGE_ROWS || page.transfers.iter().any(|r| r.account_id != asked)
        {
            return Err(bad("rows that were not asked for"));
        }
        // A short page is the last one, whatever token comes with it.
        let full = page.transfers.len() == PAGE_ROWS;
        Ok((page.transfers, page.resume_token.filter(|_| full)))
    }

    async fn transactions(&self, hashes: &[String]) -> Result<Vec<Tx>> {
        let mut out: Vec<Tx> = Vec::new();
        for batch in hashes.chunks(TX_BATCH) {
            let body = json!({ "tx_hashes": batch });
            let got: Transactions = self.post(NEAR_TX_HOST, "/v0/transactions", &body).await?;
            if got
                .transactions
                .iter()
                .any(|t| !batch.contains(&t.transaction.hash))
            {
                return Err(bad("a transaction that was not asked for"));
            }
            out.extend(got.transactions);
        }
        Ok(out)
    }

    /// What the ledger states of a payment into NEAR Intents.
    pub async fn record(&self, p: &IntentsPayment<'_>) -> Result<IntentsFound> {
        let id = PaymentId::parse(p.id)?;
        let mut unread = false;
        for token in intents_tokens(p.coin) {
            match self.credit(&id, &token, p).await? {
                Credit::Found(c) => {
                    let way = self.way(&c).await?;
                    let record = IntentsRecord { credit: c, way };
                    return Ok(IntentsFound::Recorded(Box::new(record)));
                }
                Credit::None => {}
                Credit::Unread => unread = true,
            }
        }
        Ok(if unread {
            IntentsFound::TooMany
        } else {
            IntentsFound::NotCredited
        })
    }

    /// The credit of the payment under one name of its coin.
    async fn credit(&self, id: &PaymentId, token: &str, p: &IntentsPayment<'_>) -> Result<Credit> {
        let early = if id.output.is_empty() {
            60
        } else {
            CLOCK_AHEAD_SECS
        };
        let query = json!({
            "account_id": INTENTS,
            "direction": "receiver",
            "asset_id": token,
            "min_amount": p.amount.to_string(),
            "from_timestamp_ms": p.at.saturating_sub(early).saturating_mul(1000),
            "to_timestamp_ms": p.at.saturating_add(CREDIT_WITHIN_SECS).saturating_mul(1000),
            "limit": PAGE_ROWS,
        });
        let mut next: Option<String> = None;
        for _ in 0..CREDIT_PAGES {
            let (rows, more) = self.transfers(&query, next.as_deref()).await?;
            let mut same: Vec<(String, u64)> = Vec::new();
            for r in &rows {
                let (amount, incoming) = r.signed()?;
                if amount == p.amount
                    && incoming
                    && let Some(tx) = &r.transaction_id
                    && !same.iter().any(|(t, _)| t == tx)
                {
                    same.push((word(tx, "a transaction's name")?, r.at_ns()?));
                }
            }
            let hashes: Vec<String> = same.iter().map(|(t, _)| t.clone()).collect();
            for tx in self.transactions(&hashes).await? {
                if !tx.credits(id, token) {
                    continue;
                }
                let hash = &tx.transaction.hash;
                let Some((_, at)) = same.iter().find(|(t, _)| t == hash) else {
                    continue;
                };
                let account = tx
                    .credited(token, p.amount)
                    .ok_or_else(|| bad("a credit without one account"))?;
                return Ok(Credit::Found(IntentsCredit {
                    tx: hash.clone(),
                    at: at / 1_000_000_000,
                    account: word(&account, "an account's name")?,
                    token: token.to_string(),
                    amount: p.amount,
                }));
            }
            next = more;
            if next.is_none() {
                return Ok(Credit::None);
            }
        }
        Ok(Credit::Unread)
    }

    /// What became of a credited payment.
    async fn way(&self, credit: &IntentsCredit) -> Result<IntentsWay> {
        let query = json!({
            "account_id": credit.account,
            "from_timestamp_ms": credit.at.saturating_sub(BEFORE_CREDIT_SECS).saturating_mul(1000),
            "limit": PAGE_ROWS,
        });
        let mut moves: Vec<IntentsMove> = Vec::new();
        let mut next: Option<String> = None;
        let mut run = IntentsRun::ReadOn;
        for _ in 0..ACCOUNT_PAGES {
            let (rows, more) = self.transfers(&query, next.as_deref()).await?;
            for r in &rows {
                moves.extend(r.as_move()?);
            }
            run = follow_intents(credit, &moves, more.is_some());
            next = more;
            // A busy account's page may end before the credit: read on for that too.
            let unfinished = matches!(run, IntentsRun::ReadOn | IntentsRun::NotThere);
            if !unfinished || next.is_none() {
                break;
            }
        }
        let (left, inside, pending) = match run {
            IntentsRun::Followed {
                left,
                inside,
                pending,
            } => (left, inside, pending),
            // Not there after its whole history was read: the index lags behind itself.
            IntentsRun::NotThere if next.is_none() => {
                return Err(bad("the account's movements do not hold the payment"));
            }
            IntentsRun::Mixed | IntentsRun::ReadOn | IntentsRun::NotThere => {
                return Ok(IntentsWay::Mixed);
            }
        };
        let hashes: Vec<String> = left
            .iter()
            .map(|&i| moves[i].tx.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let txs = self.transactions(&hashes).await?;
        let mut outs = Vec::new();
        for i in left {
            let m = &moves[i];
            let tx = txs
                .iter()
                .find(|t| t.transaction.hash == m.tx)
                .ok_or_else(|| bad("a withdrawal whose transaction is not there"))?;
            let events = tx.events();
            let Some(event) = withdrawal(&events, &credit.account, m) else {
                continue;
            };
            let to = destination(event, &m.token)?;
            let paid_by = if m.token == NBTC
                && matches!(&to, IntentsTo::Chain { code, .. } if code == "btc")
            {
                self.paid_on_bitcoin(&events, m).await?
            } else {
                None
            };
            outs.push(IntentsOut {
                tx: m.tx.clone(),
                at: m.at,
                token: m.token.clone(),
                amount: m.amount,
                decimals: m.decimals,
                to,
                paid_by,
            });
        }
        let inside: BTreeSet<String> = inside
            .into_iter()
            .filter_map(|i| moves[i].other.clone())
            .collect();
        Ok(IntentsWay::Followed {
            outs,
            inside: inside.into_iter().collect(),
            pending,
        })
    }

    /// The Bitcoin transaction the ledger names for a withdrawal: the bridge numbers each one,
    /// and the later step that builds the Bitcoin transaction repeats the number. `None` where
    /// it has not been built yet.
    async fn paid_on_bitcoin(&self, events: &[Event], m: &IntentsMove) -> Result<Option<String>> {
        let numbers: Vec<u64> = events
            .iter()
            .filter(|e| e.contract == OMNI_BRIDGE && e.name == "InitTransferEvent")
            .filter(|e| e.data["transfer_message"]["amount"] == m.amount.to_string())
            .filter_map(|e| e.data["transfer_message"]["origin_nonce"].as_u64())
            .collect();
        let [number] = numbers[..] else {
            return Ok(None);
        };
        let query = json!({
            "account_id": OMNI_BRIDGE,
            "direction": "sender",
            "asset_id": NBTC,
            "min_amount": m.amount.to_string(),
            "from_timestamp_ms": m.at.saturating_mul(1000),
            "to_timestamp_ms": m.at.saturating_add(NAMED_WITHIN_SECS).saturating_mul(1000),
            "limit": PAGE_ROWS,
        });
        let (rows, _) = self.transfers(&query, None).await?;
        let mut hashes: Vec<String> = Vec::new();
        for r in &rows {
            if r.signed()?.0 == m.amount
                && let Some(tx) = &r.transaction_id
                && !hashes.contains(tx)
            {
                hashes.push(word(tx, "a transaction's name")?);
            }
        }
        hashes.truncate(TX_BATCH);
        for tx in self.transactions(&hashes).await? {
            let events = tx.events();
            let same = events.iter().any(|e| {
                e.contract == OMNI_BRIDGE
                    && e.data["transfer_message"]["origin_nonce"].as_u64() == Some(number)
            });
            let named = events.iter().find_map(|e| {
                (e.contract == BTC_CONNECTOR && e.name == "bridge generate_btc_pending_info")
                    .then(|| e.data["btc_pending_id"].as_str().map(plain_hash))
                    .flatten()
            });
            if let (true, Some(id)) = (same, named) {
                return Ok(Some(PaymentId::parse(&id)?.tx));
            }
        }
        Ok(None)
    }
}

/// The search for a payment's credit under one name of its coin.
enum Credit {
    Found(IntentsCredit),
    None,
    /// The credits of that day are more than are looked through.
    Unread,
}

#[cfg(test)]
mod tests;
