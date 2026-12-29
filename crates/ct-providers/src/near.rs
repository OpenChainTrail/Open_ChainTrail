//! NEAR's public ledger, read for one payment into NEAR Intents (ADR-0125), from FastNEAR's
//! index of it. No key.
//!
//! Four short steps, one request after another:
//! 1. the coin's credits to the service from the payment's time on, of exactly its amount
//!    (`/v0/transfers`), and those transactions (`/v0/transactions`): the one whose record
//!    names the payment by its own id is the payment's;
//! 2. the movements of the account it was credited to, followed by [`follow_intents`];
//! 3. the withdrawals' transactions, for the address each says is to be paid;
//! 4. for a withdrawal to Bitcoin, the later transaction in which the ledger names the Bitcoin
//!    transaction that pays it.
//!
//! A bitcoin paid in stays unspent at the address made for the payment until the bridge needs it,
//! hours or days after the service has paid out for it. Whether a coin is one of those is asked of
//! the bridge's own contract ([`NearLedger::waiting`]), through FastNEAR's public node.
//!
//! A record is taken only from the contract whose record it is, and only from a step that
//! succeeded: anyone can write a text that looks like one into a transaction of their own.
//! What the other chain shows for a payment out is read from that chain by the caller.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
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
pub const NEAR_RPC_HOST: &str = "rpc.mainnet.fastnear.com";
const SOURCE: &str = "NEAR's ledger (FastNEAR)";

/// The service's contract, the owner of its bridge's coins, and the contracts of the bridge
/// that carries Bitcoin.
const INTENTS: &str = "intents.near";
const BRIDGE: &str = "omft.near";
const BTC_CONNECTOR: &str = "btc-connector.bridge.near";
const OMNI_BRIDGE: &str = "omni.bridge.near";
const NBTC: &str = "nep141:nbtc.bridge.near";
/// The bridge that carries coins of further chains, and its contract that also pays a
/// recipient's first fee.
const HOT_BRIDGE: &str = "v2_1.omni.hot.tg";
const HOT_REFUEL: &str = "bridge-refuel.hot.tg";
/// NEAR's own coin, in which a bridge's fee is paid.
const NEAR_COIN: &str = "nep141:wrap.near";
/// How the service's own bridge writes whom to pay.
const WITHDRAW_TO: &str = "WITHDRAW_TO:";

/// Rows of one page, the most the index gives.
const PAGE_ROWS: usize = 100;
/// Two credits of one payment are written within this long of each other: pages are read on that
/// far past the first, to see that there is no second.
const TWIN_WITHIN_SECS: u64 = 600;
/// Pages of credits looked through for one payment, and of its account's movements.
const CREDIT_PAGES: usize = 4;
const ACCOUNT_PAGES: usize = 3;
/// Payments out said for one payment in; an account that made more is a busy one.
const MAX_OUTS: usize = 20;
/// Transactions asked for in one request, the most the index gives.
const TX_BATCH: usize = 20;
/// Coins asked about in one request to the bridge's contract.
const COINS_ASKED: usize = 20;
/// How long after a payment its credit is looked for. Measured on 2026-12-24: 65 to 78 seconds
/// after the block on Ethereum, 5 to 10 on Base and Arbitrum, 1 to 15 minutes on Bitcoin.
const CREDIT_WITHIN_SECS: u64 = 24 * 3_600;
/// How long before the payment's own time the search begins: a Bitcoin block may state a time
/// ahead of the clock, by a few minutes as a rule and two hours at most.
const CLOCKS_APART_SECS: u64 = 60;
const BITCOIN_AHEAD_SECS: u64 = 10 * 60;
const BITCOIN_AHEAD_MAX_SECS: u64 = 2 * 3_600;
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
    /// Which credit is the payment's is not known: the reason in plain words.
    Unclear(&'static str),
}

const TOO_MANY: &str = "more payments of this coin came in after it than are looked through";
const TWO_CREDITS: &str = "one transaction paid the service twice in the same amount, and the ledger does not say \
     which credit is this payment's";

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

/// A node's answer to a contract's view call: what the contract returned, byte by byte.
#[derive(Deserialize)]
struct Viewed {
    result: Option<ViewResult>,
}

#[derive(Deserialize)]
struct ViewResult {
    result: Option<Vec<u8>>,
}

/// A coin in the bridge's Bitcoin wallet, as its contract keeps it. `path`: what the coin's
/// address was made from; the contract's own name for a coin that is its change.
#[derive(Deserialize)]
struct HeldCoin {
    path: String,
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
    /// Absent while the step has not run.
    execution_outcome: Option<Execution>,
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
    /// Unix seconds.
    fn at(&self) -> Result<u64> {
        let ns: u64 = self
            .block_timestamp
            .parse()
            .map_err(|_| bad("a time that is not a number"))?;
        Ok(ns / 1_000_000_000)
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
            at: self.at()?,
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
            let Some(Execution { outcome }) = &r.execution_outcome else {
                continue;
            };
            let done = ["SuccessValue", "SuccessReceiptId"]
                .iter()
                .any(|k| outcome.status.get(k).is_some());
            if !done {
                continue;
            }
            for log in &outcome.logs {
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

/// An address or account the ledger says is to be paid; `None` for a text no address could be.
fn payee(s: &str) -> Option<String> {
    word(s, "a recipient").ok()
}

/// Where the withdrawal `event` says the coin is to be paid.
fn destination(event: &Event, token: &str) -> IntentsTo {
    let d = &event.data;
    let text = |field: &str| d[field].as_str().unwrap_or_default();
    let message: Value = serde_json::from_str(text("msg")).unwrap_or_default();
    let on = |code: &str, address: &str| -> Option<IntentsTo> {
        Some(IntentsTo::Chain {
            code: payee(code)?.to_ascii_lowercase(),
            address: payee(address)?,
        })
    };
    let receiver = text("receiver_id");
    let coin = intents_coin(token);
    let to = match event.name.as_str() {
        // The service's own bridge: the coin's contract is told whom to pay.
        "dip4 ft_withdraw" if text("memo").starts_with(WITHDRAW_TO) => coin
            .filter(|_| token.strip_prefix("nep141:") == Some(receiver))
            .and_then(|c| on(&c.chain, &text("memo")[WITHDRAW_TO.len()..])),
        "dip4 ft_withdraw" if receiver == OMNI_BRIDGE => message["recipient"]
            .as_str()
            .and_then(|r| r.split_once(':'))
            .and_then(|(code, to)| on(code, to)),
        "dip4 ft_withdraw" | "dip4 native_withdraw" => payee(receiver).map(IntentsTo::Near),
        // The other bridge writes the recipient in the memo, or in the message to its contract
        // that also pays the recipient's first fee.
        "dip4 mt_withdraw" => {
            let to = match receiver {
                HOT_BRIDGE => d["memo"].as_str(),
                HOT_REFUEL => message["receiver_id"].as_str(),
                _ => None,
            };
            coin.zip(to)
                .and_then(|(c, to)| on(&c.chain, &hot_address(&c.chain, to)?))
        }
        _ => None,
    };
    to.unwrap_or(IntentsTo::Unread)
}

/// Whom movement `m` out of `account` paid, by the records of its own transaction; `None` for
/// the bridge's fee for the withdrawal beside it, bought for the payment on the way. `nth`:
/// how many movements of the same coin and amount came before it in that transaction.
fn paid_to(events: &[Event], account: &str, m: &IntentsMove, nth: usize) -> Option<IntentsTo> {
    let amount = m.amount.to_string();
    let contract = m.token.strip_prefix("nep141:");
    let own = || {
        events
            .iter()
            .filter(|e| e.contract == INTENTS && e.data["account_id"] == account)
    };
    let mut withdrawals = own().filter(|e| {
        let d = &e.data;
        match e.name.as_str() {
            "dip4 ft_withdraw" => d["amount"] == amount && d["token"].as_str() == contract,
            "dip4 mt_withdraw" => {
                let contract = d["token"].as_str().unwrap_or_default();
                let ids = d["token_ids"].as_array().into_iter().flatten();
                let amounts = d["amounts"].as_array().into_iter().flatten();
                ids.zip(amounts).any(|(id, a)| {
                    let id = id.as_str().unwrap_or_default();
                    *a == amount && m.token == format!("nep245:{contract}:{id}")
                })
            }
            "dip4 native_withdraw" => d["amount"] == amount && m.token == NEAR_COIN,
            _ => false,
        }
    });
    if let Some(e) = withdrawals.nth(nth) {
        return Some(destination(e, &m.token));
    }
    if m.token == NEAR_COIN
        && own().any(|e| e.name == "dip4 storage_deposit" && e.data["amount"] == amount)
    {
        return None;
    }
    // Without a record of the service's own (its first months, and a withdrawal an account asks
    // its contract for directly), the coin's contract wrote where the coin went: given back to
    // its bridge with the address to pay, or to an account on NEAR.
    let coin = intents_coin(&m.token);
    let mut gone = events.iter().filter_map(|e| {
        let d = &e.data;
        if Some(e.contract.as_str()) != contract || d["amount"] != amount {
            return None;
        }
        match e.name.as_str() {
            "nep141 ft_burn" if d["owner_id"] == INTENTS => {
                let to = d["memo"].as_str()?.strip_prefix(WITHDRAW_TO)?;
                Some(IntentsTo::Chain {
                    code: coin.as_ref()?.chain.clone(),
                    address: payee(to)?,
                })
            }
            "nep141 ft_transfer" if d["old_owner_id"] == INTENTS => {
                let to = d["new_owner_id"].as_str().filter(|to| *to != OMNI_BRIDGE)?;
                payee(to).map(IntentsTo::Near)
            }
            _ => None,
        }
    });
    match (gone.next(), gone.next()) {
        (Some(to), None) => Some(to),
        _ => Some(IntentsTo::Unread),
    }
}

impl NearLedger {
    pub fn new(http: HttpClient) -> Self {
        Self::with_transport(Arc::new(http))
    }

    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        NearLedger { transport }
    }

    /// One small request, to try a key with.
    pub async fn answers(&self) -> Result<()> {
        let query = json!({ "account_id": INTENTS, "limit": 1 });
        self.transfers(&query, None).await.map(drop)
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
            let there = |h: &String| got.transactions.iter().any(|t| &t.transaction.hash == h);
            if !batch.iter().all(there) {
                return Err(bad("a transaction is missing from the answer"));
            }
            out.extend(got.transactions);
        }
        Ok(out)
    }

    /// Which of these Bitcoin coins (`txid@vout`) lie unspent at an address the service's bridge
    /// made for a payment, by the bridge's own contract. One request, at most [`COINS_ASKED`] coins.
    pub async fn waiting(&self, coins: &[String]) -> Result<BTreeSet<String>> {
        let coins = &coins[..coins.len().min(COINS_ASKED)];
        for c in coins {
            PaymentId::parse(c)?;
        }
        if coins.is_empty() {
            return Ok(BTreeSet::new());
        }
        let question = json!({ "utxo_storage_keys": coins }).to_string();
        let body = json!({
            "jsonrpc": "2.0",
            "id": "1",
            "method": "query",
            "params": {
                "request_type": "call_function",
                "finality": "final",
                "account_id": BTC_CONNECTOR,
                "method_name": "list_utxos",
                "args_base64": STANDARD.encode(question),
            },
        });
        let answer: Viewed = self.post(NEAR_RPC_HOST, "/", &body).await?;
        let bytes = answer
            .result
            .and_then(|r| r.result)
            .ok_or_else(|| bad("the bridge's contract did not answer"))?;
        let held: BTreeMap<String, Option<HeldCoin>> =
            serde_json::from_slice(&bytes).map_err(|e| bad(e.to_string()))?;
        if held.keys().any(|k| !coins.contains(k)) {
            return Err(bad("a coin that was not asked for"));
        }
        let paid_in = |c: &Option<HeldCoin>| c.as_ref().is_some_and(|c| c.path != BTC_CONNECTOR);
        Ok(held
            .into_iter()
            .filter(|(_, c)| paid_in(c))
            .map(|(id, _)| id)
            .collect())
    }

    /// What the ledger states of a payment into NEAR Intents.
    pub async fn record(&self, p: &IntentsPayment<'_>) -> Result<IntentsFound> {
        let id = PaymentId::parse(p.id)?;
        let late = p.at.saturating_add(CREDIT_WITHIN_SECS);
        // Where a Bitcoin block states a time ahead of the clock, the credit may come before
        // it: looked for only when it does not come after.
        let windows = if id.output.is_empty() {
            vec![(p.at.saturating_sub(CLOCKS_APART_SECS), late)]
        } else {
            let from = p.at.saturating_sub(BITCOIN_AHEAD_SECS);
            vec![
                (from, late),
                (p.at.saturating_sub(BITCOIN_AHEAD_MAX_SECS), from),
            ]
        };
        let mut unclear = None;
        for window in windows {
            for token in intents_tokens(p.coin) {
                match self.credit(&id, &token, p.amount, window).await? {
                    Credit::Found(credit) => {
                        let way = self.way(&credit).await?;
                        let record = IntentsRecord { credit, way };
                        return Ok(IntentsFound::Recorded(Box::new(record)));
                    }
                    Credit::None => {}
                    Credit::Unclear(why) => unclear = Some(why),
                }
            }
        }
        Ok(unclear.map_or(IntentsFound::NotCredited, IntentsFound::Unclear))
    }

    /// The credit of the payment under one name of its coin, in a window of the ledger.
    async fn credit(
        &self,
        id: &PaymentId,
        token: &str,
        paid: u128,
        (from, to): (u64, u64),
    ) -> Result<Credit> {
        let query = json!({
            "account_id": INTENTS,
            "direction": "receiver",
            "asset_id": token,
            "min_amount": paid.to_string(),
            "from_timestamp_ms": from.saturating_mul(1000),
            "to_timestamp_ms": to.saturating_mul(1000),
            "limit": PAGE_ROWS,
        });
        let mut next: Option<String> = None;
        let mut found: Option<IntentsCredit> = None;
        // One page more than for the credit itself: for a second one on the page after it.
        for page in 0..=CREDIT_PAGES {
            if page == CREDIT_PAGES && found.is_none() {
                break;
            }
            let (rows, more) = self.transfers(&query, next.as_deref()).await?;
            let mut same: BTreeMap<String, u64> = BTreeMap::new();
            for r in &rows {
                if r.signed()? == (paid, true)
                    && let Some(tx) = &r.transaction_id
                    // Read with the page before.
                    && found.as_ref().is_none_or(|c| &c.tx != tx)
                {
                    same.insert(word(tx, "a transaction's name")?, r.at()?);
                }
            }
            let hashes: Vec<String> = same.keys().cloned().collect();
            for tx in self.transactions(&hashes).await? {
                let hash = &tx.transaction.hash;
                let (true, Some(&at)) = (tx.credits(id, token), same.get(hash)) else {
                    continue;
                };
                let account = tx.credited(token, paid);
                let (Some(account), None) = (account, &found) else {
                    return Ok(Credit::Unclear(TWO_CREDITS));
                };
                found = Some(IntentsCredit {
                    tx: hash.clone(),
                    at,
                    account: word(&account, "an account's name")?,
                    token: token.to_string(),
                    amount: paid,
                });
            }
            next = more;
            // The rows are in the order of time.
            let end = rows.last().map(Row::at).transpose()?;
            let past = |c: &IntentsCredit| end.is_none_or(|e| e.abs_diff(c.at) > TWIN_WITHIN_SECS);
            if next.is_none() || found.as_ref().is_some_and(past) {
                return Ok(found.map_or(Credit::None, Credit::Found));
            }
        }
        Ok(Credit::Unclear(TOO_MANY))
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
            } if left.len() <= MAX_OUTS => (left, inside, pending),
            // Not there after all of its movements were read: an answer that contradicts the
            // one that named the credit.
            IntentsRun::NotThere if next.is_none() => {
                return Err(bad("the account's movements do not hold the payment"));
            }
            _ => return Ok(IntentsWay::Mixed),
        };
        let outs = self.outs(credit, &moves, &left).await?;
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

    /// The payments out that the movements `left` are, each with the address its own
    /// transaction says is to be paid.
    async fn outs(
        &self,
        credit: &IntentsCredit,
        moves: &[IntentsMove],
        left: &[usize],
    ) -> Result<Vec<IntentsOut>> {
        let hashes: BTreeSet<String> = left.iter().map(|&i| moves[i].tx.clone()).collect();
        let hashes: Vec<String> = hashes.into_iter().collect();
        let txs = self.transactions(&hashes).await?;
        let mut outs = Vec::new();
        for (k, m) in left.iter().map(|&i| &moves[i]).enumerate() {
            let tx = txs
                .iter()
                .find(|t| t.transaction.hash == m.tx)
                .ok_or_else(|| bad("a withdrawal whose transaction is not there"))?;
            let events = tx.events();
            let same = |o: &IntentsMove| (&o.tx, &o.token, o.amount) == (&m.tx, &m.token, m.amount);
            let nth = left[..k].iter().filter(|&&i| same(&moves[i])).count();
            let Some(to) = paid_to(&events, &credit.account, m, nth) else {
                continue;
            };
            let on_bitcoin = matches!(&to, IntentsTo::Chain { code, .. } if code == "btc");
            let paid_by = if on_bitcoin && m.token == NBTC {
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
        Ok(outs)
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
    Unclear(&'static str),
}

#[cfg(test)]
mod tests;
