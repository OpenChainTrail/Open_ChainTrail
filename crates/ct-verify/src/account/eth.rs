//! Ethereum: a node's view of each transaction, from one of these endpoints. None checks a
//! fact it gave the trace itself (`check/`):
//!
//! - **Alchemy** with the user's free key: an archive node (every receipt) plus its Transfers
//!   API for internal transfers, whole address histories and activity counts
//!   (`eth/alchemy.rs`); it checks traces read before Ethereum came from Alchemy (ADR-0023).
//!   The key ends the request URL; only `eth/keyed.rs` knows it, and takes it out of every
//!   answer and error.
//! - **Infura** with the user's free key (ADR-0023), the second source for traces read from
//!   Alchemy: an archive node without traces (`eth/infura.rs`). Transactions from its own
//!   transaction, receipt and block; internal transfers by balance arithmetic, native
//!   histories by nonce and balance at the window's ends (both in `check/`, from
//!   [`FactSource::balance_at`] and [`FactSource::nonce_at`]); token histories by `eth_getLogs`
//!   within the trace's block window. The key ends the request URL (the only way Infura takes
//!   it), hidden the same way.
//! - **A public JSON-RPC node** (free, no key): top-level transfers, token events and fees,
//!   not internal transfers (public nodes do not serve traces). Free public nodes keep only
//!   recent history: a transaction they cannot find is "not available", never "not on the
//!   chain", unless the block the trace names is available and lacks it.

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{Chain, TransferKind};
use ct_providers::{HttpClient, ProviderError, Result, Transport};
use serde_json::{Value, json};

use super::facts::{
    Activity, BurnsAsked, Delivery, FactSource, HistoryFacts, Move, Sees, Span, TxFacts,
    VerifiedName, hex_u128, word_address,
};

pub(crate) const ZERO_ADDRESS: &str = "0x0000000000000000000000000000000000000000";

const TRANSFER_TOPIC: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";
/// Wrapped ether (WETH9) and its `Deposit(dst, wad)` and `Withdrawal(src, wad)` events: no
/// `Transfer` event, read as WETH moved from the contract to `dst` and from `src` to the
/// contract, as the trace reads them (wrapping is ether to the contract, WETH back).
pub(crate) const WETH: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";
const DEPOSIT_TOPIC: &str = "0xe1fffcc4923d04b559f4d29a8bfc6cda04eb5b0d3c460751c2402c5c5cc9109c";
const WITHDRAWAL_TOPIC: &str = "0x7fcf532c15f0a6db0bd6d0e038bea71d30d808c7d98cb3bf7268a95bf5081b65";

mod alchemy;
mod bridges;
pub(crate) mod cctp;
mod hop;
mod infura;
mod keyed;
mod synapse;
pub(crate) mod withdrawals;
mod wormhole;
mod zksync;

use keyed::KeyedNode;

pub use infura::INFURA_API;

/// Alchemy's Ethereum mainnet endpoint; the user's key follows the last slash.
pub const ALCHEMY_API: &str = "https://eth-mainnet.g.alchemy.com/v2/";

enum Endpoint {
    Rpc {
        url: String,
    },
    /// A JSON-RPC archive node with the Transfers API.
    Alchemy(KeyedNode),
    /// A JSON-RPC archive node without traces (Infura).
    Infura(KeyedNode),
}

pub struct EthRpc {
    /// Ethereum or one of its rollups (ADR-0026).
    chain: Chain,
    name: String,
    endpoint: Endpoint,
    transport: Arc<dyn Transport>,
    /// Where contract names are looked up (Sourcify, ADR-0024); `None`: names not checked.
    names: Option<Arc<dyn Transport>>,
}

/// Sourcify's API for a contract on Ethereum mainnet (ADR-0024): the verifier's own request.
pub const SOURCIFY_API: &str = "https://sourcify.dev/server/v2/contract/1/";
/// The same for any chain: the chain id and the address follow.
const SOURCIFY_BASE: &str = "https://sourcify.dev/server/v2/contract/";
pub const SOURCIFY_HOST: &str = "sourcify.dev";

/// Whether a string looks like an Infura API key (32 hexadecimal digits, seen 2026-12-08).
pub fn is_infura_key(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether a string looks like an Alchemy API key: 20 to 64 letters, digits, `-` or `_`
/// (keys of 32 characters, and newer ones starting `alch_`, seen 2026-12-07).
pub fn is_alchemy_key(key: &str) -> bool {
    (20..=64).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl EthRpc {
    pub fn new(
        name: impl Into<String>,
        url: impl Into<String>,
        transport: Arc<dyn Transport>,
    ) -> Self {
        EthRpc {
            chain: Chain::Ethereum,
            name: name.into(),
            endpoint: Endpoint::Rpc { url: url.into() },
            transport,
            names: None,
        }
    }

    /// ethereum-rpc.publicnode.com: free, no key; receipts for about the last week only.
    pub fn publicnode(http: HttpClient) -> Self {
        Self::new(
            "ethereum-rpc.publicnode.com",
            "https://ethereum-rpc.publicnode.com",
            Arc::new(http),
        )
    }

    /// Alchemy with the user's key: an archive node (every receipt, and the code an address
    /// held at a block) plus its Transfers API (internal transfers, histories, counts).
    pub fn alchemy_with(
        base: impl Into<String>,
        key: impl Into<String>,
        transport: Arc<dyn Transport>,
    ) -> Self {
        EthRpc {
            chain: Chain::Ethereum,
            name: "eth-mainnet.g.alchemy.com".into(),
            endpoint: Endpoint::Alchemy(KeyedNode::new(base, key)),
            transport,
            names: None,
        }
    }

    pub fn alchemy(key: impl Into<String>, http: HttpClient) -> Self {
        Self::alchemy_with(ALCHEMY_API, key, Arc::new(http))
    }

    /// Infura with the user's key: an archive node (receipts, balances, nonces, code at any
    /// block, `eth_getLogs` over at most 10,000 blocks a query), no traces.
    pub fn infura_with(
        base: impl Into<String>,
        key: impl Into<String>,
        transport: Arc<dyn Transport>,
    ) -> Self {
        EthRpc {
            chain: Chain::Ethereum,
            name: "mainnet.infura.io".into(),
            endpoint: Endpoint::Infura(KeyedNode::new(base, key)),
            transport,
            names: None,
        }
    }

    pub fn infura(key: impl Into<String>, http: HttpClient) -> Self {
        Self::infura_with(INFURA_API, key, Arc::new(http))
    }

    /// Infura's node for `chain` (Ethereum or a rollup, ADR-0026) with the user's key;
    /// `None` for Bitcoin and Tron.
    pub fn infura_on(chain: Chain, key: impl Into<String>, http: HttpClient) -> Option<Self> {
        let host = infura_host(chain)?;
        Some(Self::infura_with(format!("https://{host}/v3/"), key, Arc::new(http)).on_chain(chain))
    }

    /// Answers are `chain`'s (Ethereum or a rollup): its name becomes the chain's Infura host.
    pub fn on_chain(mut self, chain: Chain) -> Self {
        self.chain = chain;
        if let (Endpoint::Infura(_), Some(host)) = (&self.endpoint, infura_host(chain)) {
            self.name = host.to_string();
        }
        self
    }

    /// The chain's WETH9-like contract (`Deposit`/`Withdrawal` logs, no `Transfer`).
    fn weth(&self) -> Option<&'static str> {
        weth9(self.chain)
    }

    /// Look contract names up on Sourcify (its verified sources) through `transport`.
    pub fn with_names(mut self, transport: Arc<dyn Transport>) -> Self {
        self.names = Some(transport);
        self
    }

    fn bad(&self, detail: impl Into<String>) -> ProviderError {
        ProviderError::BadResponse {
            source_name: self.name.clone(),
            detail: detail.into(),
        }
    }

    /// The chain this source reads.
    pub fn chain(&self) -> Chain {
        self.chain
    }

    /// The source's name, for messages.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A JSON-RPC call for the other checks of this crate (`account::freeze`).
    pub(crate) async fn call_for(&self, method: &str, params: Value) -> Result<Value> {
        self.call(method, params).await
    }

    /// A JSON-RPC call: its result, or an error.
    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let v = self.rpc(method, params).await?;
        self.call_result(v, method)
    }

    /// A call's `result`; its `error` as the source being unavailable.
    fn call_result(&self, v: Value, method: &str) -> Result<Value> {
        if let Some(e) = v.get("error") {
            let source_name = self.name.clone();
            let detail = format!("{method}: {}", e["message"].as_str().unwrap_or("error"));
            // A node that refuses for the moment (a limit, an internal error) may answer later.
            // Pruned or archive-only history is unavailable here, not absent from the chain.
            return Err(
                if matches!(e["code"].as_i64(), Some(-32005 | -32603 | 429)) {
                    ProviderError::Unavailable {
                        source_name,
                        detail,
                    }
                } else {
                    ProviderError::NotHeld {
                        source_name,
                        detail,
                    }
                },
            );
        }
        Ok(v["result"].clone())
    }

    /// A JSON-RPC call's whole answer (`result` or `error`).
    async fn rpc(&self, method: &str, params: Value) -> Result<Value> {
        let body =
            json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        let answer = match &self.endpoint {
            Endpoint::Alchemy(node) | Endpoint::Infura(node) => {
                node.post(&self.transport, &self.name, &body).await
            }
            Endpoint::Rpc { url } => self.transport.post_json_text(&self.name, url, &body).await,
        };
        let text = answer.map_err(|e| match e {
            ProviderError::RateLimited(_) => ProviderError::RateLimited(self.name.clone()),
            ProviderError::Rejected { status, body, .. } => ProviderError::Rejected {
                source_name: self.name.clone(),
                status,
                body,
            },
            e if e.is_transient() => ProviderError::Unavailable {
                source_name: self.name.clone(),
                detail: e.to_string(),
            },
            e => ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: e.to_string(),
            },
        })?;
        serde_json::from_str::<Value>(&text).map_err(|e| self.bad(format!("{method}: {e}")))
    }

    /// Past state (balances, nonces) only from archive nodes: a free public node keeps about a
    /// week of it, so it is not asked.
    fn archive(&self, what: &str) -> Result<()> {
        match self.endpoint {
            Endpoint::Alchemy(_) | Endpoint::Infura(_) => Ok(()),
            Endpoint::Rpc { .. } => {
                Err(ProviderError::Unsupported(format!("{}: {what}", self.name)))
            }
        }
    }

    /// The latest block, as a check that the source (and its key) works.
    pub async fn check(&self) -> Result<u64> {
        let v = self.call("eth_blockNumber", json!([])).await?;
        Ok(self.num(&v, "eth_blockNumber")? as u64)
    }

    /// Internal transfers of a transaction (Alchemy): `None` from a plain node.
    async fn internal(&self, hash: &str, block: u64) -> Result<Option<Vec<Move>>> {
        match &self.endpoint {
            Endpoint::Alchemy(_) => self.alchemy_internal(hash, block).await.map(Some),
            Endpoint::Rpc { .. } | Endpoint::Infura(_) => Ok(None),
        }
    }

    fn num(&self, v: &Value, what: &str) -> Result<u128> {
        v.as_str()
            .and_then(hex_u128)
            .ok_or_else(|| self.bad(format!("{what}: not a number: {v}")))
    }

    fn addr(v: &Value) -> Option<String> {
        let s = v.as_str()?.to_ascii_lowercase();
        (s.len() == 42 && s.starts_with("0x")).then_some(s)
    }
}

/// The OP Stack L2 standard bridge and its delivery events (ADR-0026):
/// `ETHBridgeFinalized(address indexed from, address indexed to, uint256 amount, bytes)` and
/// `ERC20BridgeFinalized(address indexed localToken, address indexed remoteToken, address
/// indexed from, address to, uint256 amount, bytes)`.
const OP_L2_STANDARD_BRIDGE: &str = "0x4200000000000000000000000000000000000010";
const ETH_BRIDGE_FINALIZED: &str =
    "0x31b2166ff604fc5672ea5df08a78081d2bc6d746cadce880747f3643d819e83d";
const ERC20_BRIDGE_FINALIZED: &str =
    "0xd59c65b35445225835c83f50b6ede06a7be047d22e357073e250d9af537518cd";

/// What a log records as delivered when it is the L2 standard bridge's delivery event.
pub(crate) fn op_bridge_delivery(l: &Value) -> Option<Delivery> {
    if l["removed"].as_bool() == Some(true)
        || l["address"].as_str()?.to_ascii_lowercase() != OP_L2_STANDARD_BRIDGE
    {
        return None;
    }
    let topics: Vec<String> = l["topics"]
        .as_array()?
        .iter()
        .filter_map(|t| t.as_str().map(str::to_ascii_lowercase))
        .collect();
    let data = l["data"].as_str()?.strip_prefix("0x")?;
    let word = |i: usize| data.get(i * 64..i * 64 + 64).map(|w| format!("0x{w}"));
    let address = |w: &str| word_address(w).map(|a| format!("0x{}", hex::encode(a)));
    match topics.first().map(String::as_str) {
        Some(ETH_BRIDGE_FINALIZED) if topics.len() == 3 => Some(Delivery {
            to: address(&topics[2])?,
            amount: hex_u128(&word(0)?)?,
            token: None,
        }),
        Some(ERC20_BRIDGE_FINALIZED) if topics.len() == 4 => Some(Delivery {
            to: address(&word(0)?)?,
            amount: hex_u128(&word(1)?)?,
            token: Some(address(&topics[1])?),
        }),
        _ => None,
    }
}

/// Infura's host for an EVM chain (the verifier's own list, ADR-0026).
pub fn infura_host(chain: Chain) -> Option<&'static str> {
    match chain {
        Chain::Ethereum => Some("mainnet.infura.io"),
        Chain::Arbitrum => Some("arbitrum-mainnet.infura.io"),
        Chain::Optimism => Some("optimism-mainnet.infura.io"),
        Chain::Base => Some("base-mainnet.infura.io"),
        Chain::Bitcoin | Chain::Tron => None,
    }
}

/// The chain's WETH9-like wrapped ether: Ethereum's WETH9, the OP Stack predeploy. Arbitrum's
/// wrapped ether mints and burns with `Transfer` logs (an ordinary token).
pub(crate) fn weth9(chain: Chain) -> Option<&'static str> {
    match chain {
        Chain::Ethereum => Some(WETH),
        Chain::Optimism | Chain::Base => Some("0x4200000000000000000000000000000000000006"),
        _ => None,
    }
}

/// The fee a receipt shows on `chain`, by the verifier's own reading: gas used × effective
/// price, plus the blob fee; on OP Stack chains plus the L1 data fee. Transactions from
/// Ethereum (OP Stack deposits `0x7e`, Arbitrum ether deposits `0x64`) pay none. `None` where
/// it is not worked out here (Arbitrum's retryables, an OP Stack operator fee): not compared.
fn receipt_fee(chain: Chain, r: &Value, num: impl Fn(&Value) -> Option<u128>) -> Option<u128> {
    let kind = r["type"].as_str().unwrap_or("0x0");
    let op = matches!(chain, Chain::Optimism | Chain::Base);
    if (op && kind == "0x7e") || (chain == Chain::Arbitrum && kind == "0x64") {
        return Some(0);
    }
    if chain == Chain::Arbitrum && ["0x65", "0x66", "0x68", "0x69", "0x6a"].contains(&kind) {
        return None;
    }
    let gas = num(&r["gasUsed"])?;
    let price = num(&r["effectiveGasPrice"])?;
    let blob = match (num(&r["blobGasUsed"]), num(&r["blobGasPrice"])) {
        (Some(u), Some(p)) => u.checked_mul(p)?,
        _ => 0,
    };
    let l1 = if op {
        if ["operatorFeeScalar", "operatorFeeConstant"]
            .iter()
            .any(|f| num(&r[*f]).is_some_and(|v| v > 0))
        {
            return None;
        }
        num(&r["l1Fee"]).unwrap_or(0)
    } else {
        0
    };
    gas.checked_mul(price)?.checked_add(blob)?.checked_add(l1)
}

/// A token movement a log shows: an ERC-20 `Transfer`, or a `Deposit` (WETH from the
/// contract to `dst`) or `Withdrawal` (from `src` to the contract) of `weth`, the chain's
/// WETH9-like contract.
pub(crate) fn log_move(weth: Option<&str>, l: &Value) -> Option<Move> {
    let topics: Vec<&str> = l["topics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let token = EthRpc::addr(&l["address"])?;
    let data = l["data"].as_str()?;
    let amount = || hex_u128(data).filter(|_| data.len() == 66);
    let a = |w: &str| word_address(w).map(|b| format!("0x{}", hex::encode(b)));
    let is_weth = weth == Some(token.as_str());
    let (from, to, amount) = match topics.as_slice() {
        [TRANSFER_TOPIC, f, to] => a(f).zip(a(to)).zip(amount()).map(|((f, to), x)| (f, to, x)),
        [DEPOSIT_TOPIC, to] if is_weth => a(to).zip(amount()).map(|(to, x)| (token.clone(), to, x)),
        [WITHDRAWAL_TOPIC, f] if is_weth => a(f).zip(amount()).map(|(f, x)| (f, token.clone(), x)),
        _ => None,
    }?;
    Some(Move {
        kind: TransferKind::Token,
        from,
        to,
        token: Some(token),
        amount,
    })
}

fn check_address(a: &str) -> Result<String> {
    let a = a.to_ascii_lowercase();
    if a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(a)
    } else {
        Err(ProviderError::InvalidInput(format!(
            "not an Ethereum address: {a}"
        )))
    }
}

fn check_hash(h: &str) -> Result<String> {
    let h = h.to_ascii_lowercase();
    if h.len() == 66 && h.starts_with("0x") && h[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(h)
    } else {
        Err(ProviderError::InvalidInput(format!(
            "not an Ethereum transaction hash: {h}"
        )))
    }
}

#[async_trait]
impl FactSource for EthRpc {
    fn name(&self) -> &str {
        &self.name
    }

    fn chain(&self) -> Chain {
        self.chain
    }

    /// The sender: the account whose key signed it. A transaction the rollup made itself carries
    /// no signature, so it has no signer here.
    async fn signer(&self, hash: &str) -> Result<Option<String>> {
        let hash = check_hash(hash)?;
        let t = self.call("eth_getTransactionByHash", json!([hash])).await?;
        if t.is_null() {
            return Ok(None);
        }
        let signed = |f: &str| {
            let n = t[f].as_str().and_then(|n| n.strip_prefix("0x"));
            n.is_some_and(|n| n.bytes().any(|b| b != b'0'))
        };
        if t["blockNumber"].is_null() || !signed("r") || !signed("s") {
            return Ok(None);
        }
        let from = t["from"].as_str();
        let from = from.ok_or_else(|| self.bad(format!("{hash}: no sender")))?;
        Ok(Some(from.to_ascii_lowercase()))
    }

    async fn tx(&self, hash: &str, block: Option<u64>) -> Result<Option<TxFacts>> {
        let hash = check_hash(hash)?;
        let t = self.call("eth_getTransactionByHash", json!([hash])).await?;
        if t.is_null() {
            // Unknown here: absent from the chain only if the named block is available and
            // does not hold it.
            let Some(b) = block else {
                return Err(ProviderError::NotHeld {
                    source_name: self.name.clone(),
                    detail: format!("{hash}: not in this node's history"),
                });
            };
            let blk = self
                .call("eth_getBlockByNumber", json!([format!("0x{b:x}"), false]))
                .await?;
            let holds = blk["transactions"].as_array().is_some_and(|txs| {
                txs.iter()
                    .any(|x| x.as_str().map(str::to_ascii_lowercase) == Some(hash.clone()))
            });
            if blk.is_null() || holds {
                return Err(ProviderError::NotHeld {
                    source_name: self.name.clone(),
                    detail: format!("{hash}: not in this node's transaction index"),
                });
            }
            return Ok(None);
        }
        let r = self
            .call("eth_getTransactionReceipt", json!([hash]))
            .await?;
        if r.is_null() {
            return Err(ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: format!(
                    "{hash}: no receipt here (beyond this node's history, or unconfirmed)"
                ),
            });
        }
        let height = self.num(&r["blockNumber"], "blockNumber")? as u64;
        let blk = self
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{height:x}"), false]),
            )
            .await?;
        if blk["hash"] != r["blockHash"] {
            return Err(self.bad(format!("{hash}: receipt and block disagree (reorganised?)")));
        }
        let time = self.num(&blk["timestamp"], "timestamp")? as u64;
        // Receipts before Byzantium (block 4,370,000) carry a state root, not a status: whether
        // the transaction succeeded is not in them, so it is not guessed.
        let Some(status) = r["status"].as_str() else {
            return Err(ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: format!("{hash}: its receipt has no status (before Byzantium)"),
            });
        };
        let success = status == "0x1";
        let fee = receipt_fee(self.chain, &r, |v| v.as_str().and_then(hex_u128));
        // On Ethereum every fee is worked out here; on a rollup one that is not (a retryable,
        // an operator fee) is not compared.
        if fee.is_none() && self.chain == Chain::Ethereum {
            return Err(self.bad(format!("{hash}: fee not readable from the receipt")));
        }
        let from = Self::addr(&t["from"]);
        let mut moves = Vec::new();
        // An OP Stack deposit mints `mint` wei to its sender before its call runs, whether
        // the call succeeds or not (the portal took the ether on Ethereum; ADR-0026).
        if self.chain.is_op_stack() && t["type"].as_str() == Some("0x7e") {
            let mint = match &t["mint"] {
                Value::Null => 0,
                v => self.num(v, "mint")?,
            };
            if let (Some(f), true) = (from.clone(), mint > 0) {
                moves.push(Move {
                    kind: TransferKind::Internal,
                    from: ZERO_ADDRESS.into(),
                    to: f,
                    token: None,
                    amount: mint,
                });
            }
        }
        let value = self.num(&t["value"], "value")?;
        if success && value > 0 {
            let to = Self::addr(&t["to"]).or_else(|| Self::addr(&r["contractAddress"]));
            if let (Some(f), Some(to)) = (from.clone(), to) {
                moves.push(Move {
                    kind: TransferKind::Native,
                    from: f,
                    to,
                    token: None,
                    amount: value,
                });
            }
        }
        if success {
            moves.extend(
                r["logs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| log_move(self.weth(), l)),
            );
        }
        let internal = if success {
            self.internal(&hash, height).await?
        } else {
            Some(Vec::new())
        };
        let sees_internal = internal.is_some();
        // Without internal transfers, an OP Stack chain's L2 standard bridge still records
        // each ether payout it makes in the call that pays (`ETHBridgeFinalized`; a failed
        // payment reverts it).
        let delivered: Vec<Move> = if success && !sees_internal && self.chain.is_op_stack() {
            r["logs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(op_bridge_delivery)
                .filter(|d| d.token.is_none())
                .map(|d| Move {
                    kind: TransferKind::Internal,
                    from: OP_L2_STANDARD_BRIDGE.into(),
                    to: d.to,
                    token: None,
                    amount: d.amount,
                })
                .collect()
        } else {
            Vec::new()
        };
        // Bridge deposits are records of Ethereum's side (ADR-0025), withdrawals to Ethereum
        // of the rollups' (ADR-0027).
        let logs = r["logs"].as_array().map(Vec::as_slice).unwrap_or_default();
        let deposits = match (self.chain, success) {
            (Chain::Ethereum, true) => {
                let read = self
                    .confirm_zk_chains(bridges::deposits(logs), height)
                    .await?;
                let read = self.confirm_synapse(read, logs, height).await?;
                let mut read = self.hop_tokens(read, height).await?;
                read.extend(self.wormhole_deposits(logs, height).await?);
                read.extend(cctp::burns(self.chain, logs, time));
                read.sort_by_key(|d| d.index);
                Some(read)
            }
            (Chain::Arbitrum | Chain::Optimism | Chain::Base, true) => {
                let mut read = withdrawals::withdrawals(self.chain, logs);
                read.extend(cctp::burns(self.chain, logs, time));
                read.sort_by_key(|d| d.index);
                Some(read)
            }
            (Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base, false) => {
                Some(Vec::new())
            }
            _ => None,
        };
        moves.extend(internal.into_iter().flatten());
        Ok(Some(TxFacts {
            unaddressed: None,
            block_height: height,
            time: Some(time),
            tx_index: Some(self.num(&r["transactionIndex"], "transactionIndex")? as u32),
            success,
            from,
            fee,
            moves,
            sees: Sees {
                native: true,
                internal: sees_internal,
                token: true,
            },
            deposits,
            delivered,
        }))
    }

    async fn cctp_burns_like(&self, asked: BurnsAsked<'_>) -> Result<usize> {
        // Only Infura's node searches events over a range (`eth/infura.rs`).
        if !matches!(self.endpoint, Endpoint::Infura(_)) {
            return Err(ProviderError::Unsupported(format!(
                "{}: event search",
                self.name
            )));
        }
        self.burns_like(&asked).await
    }

    async fn is_contract(&self, address: &str) -> Result<bool> {
        let code = self.call("eth_getCode", json!([address, "latest"])).await?;
        let code = code.as_str().unwrap_or("0x");
        // An account delegating to code (EIP-7702) is still a key holder's account.
        let delegated = code.starts_with("0xef0100") && code.len() == 2 + 46;
        Ok(code != "0x" && !delegated)
    }

    async fn receipt_logs(&self, hash: &str) -> Result<Vec<Value>> {
        let hash = check_hash(hash)?;
        let r = self
            .call("eth_getTransactionReceipt", json!([hash]))
            .await?;
        if r.is_null() {
            return Err(ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: format!("{hash}: no receipt here"),
            });
        }
        if r["transactionHash"]
            .as_str()
            .map(str::to_ascii_lowercase)
            .as_deref()
            != Some(hash.as_str())
        {
            return Err(self.bad(format!(
                "{hash}: the node answered for {}",
                r["transactionHash"]
            )));
        }
        Ok(r["logs"].as_array().cloned().unwrap_or_default())
    }

    async fn call_data(&self, hash: &str) -> Result<String> {
        let hash = check_hash(hash)?;
        let t = self.call("eth_getTransactionByHash", json!([hash])).await?;
        if t.is_null() {
            return Err(ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: format!("{hash}: not in this node's history"),
            });
        }
        let its = t["hash"]
            .as_str()
            .is_some_and(|h| h.eq_ignore_ascii_case(&hash));
        match t["input"].as_str().filter(|_| its) {
            Some(input) => Ok(input.to_ascii_lowercase()),
            None => Err(self.bad(format!("{hash}: no call data"))),
        }
    }

    async fn bridge_delivery(&self, hash: &str, index: u32) -> Result<Option<Delivery>> {
        if !self.chain.is_op_stack() {
            return Ok(None);
        }
        let hash = check_hash(hash)?;
        let r = self
            .call("eth_getTransactionReceipt", json!([hash]))
            .await?;
        if r.is_null() {
            return Err(ProviderError::NotHeld {
                source_name: self.name.clone(),
                detail: format!("{hash}: no receipt here"),
            });
        }
        let Some(l) = r["logs"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|l| l["logIndex"].as_str().and_then(hex_u128) == Some(u128::from(index)))
        else {
            return Ok(None);
        };
        Ok(op_bridge_delivery(l))
    }

    async fn code_hash(&self, address: &str) -> Result<Option<String>> {
        let a = check_address(address)?;
        let code = self.call("eth_getCode", json!([a, "latest"])).await?;
        let code = code
            .as_str()
            .ok_or_else(|| self.bad(format!("eth_getCode for {a}: {code}")))?
            .to_ascii_lowercase();
        let delegated = code.starts_with("0xef0100") && code.len() == 2 + 46;
        if code == "0x" || delegated {
            return Ok(None);
        }
        keccak_hex(&code)
            .map(Some)
            .ok_or_else(|| self.bad(format!("eth_getCode for {a}: not hex")))
    }

    async fn verified_name(&self, address: &str) -> Result<Option<VerifiedName>> {
        let Some(names) = &self.names else {
            return Err(ProviderError::Unsupported(format!(
                "{}: contract names",
                self.name
            )));
        };
        let a = check_address(address)?;
        let id = self.chain.evm_chain_id().unwrap_or(1);
        let url = format!(
            "{SOURCIFY_BASE}{id}/{a}?fields=compilation.name,runtimeBytecode.onchainBytecode"
        );
        let text = match names.get_text(SOURCIFY_HOST, &url).await {
            Ok(t) => t,
            Err(ProviderError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        let bad = |d: String| ProviderError::BadResponse {
            source_name: SOURCIFY_HOST.into(),
            detail: d,
        };
        let v: Value = serde_json::from_str(&text).map_err(|e| bad(format!("{a}: {e}")))?;
        if !v["match"].is_string() {
            return Ok(None);
        }
        let name = v["compilation"]["name"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .ok_or_else(|| bad(format!("{a}: no contract name")))?;
        let code = v["runtimeBytecode"]["onchainBytecode"]
            .as_str()
            .ok_or_else(|| bad(format!("{a}: no on-chain code")))?;
        let code_hash = keccak_hex(&code.to_ascii_lowercase())
            .ok_or_else(|| bad(format!("{a}: on-chain code is not hex")))?;
        Ok(Some(VerifiedName {
            name: name.to_string(),
            code_hash,
            source: SOURCIFY_HOST.into(),
        }))
    }

    async fn balance_at(&self, address: &str, block: u64) -> Result<u128> {
        self.archive("balances")?;
        let a = check_address(address)?;
        let v = self
            .call("eth_getBalance", json!([a, format!("0x{block:x}")]))
            .await?;
        self.num(&v, "eth_getBalance")
    }

    async fn token_balance_at(&self, address: &str, token: &str, block: u64) -> Result<u128> {
        self.archive("token balances")?;
        let a = check_address(address)?;
        let t = check_address(token)?;
        // balanceOf(address)
        let data = format!("0x70a08231{:0>64}", a.trim_start_matches("0x"));
        let v = self
            .call(
                "eth_call",
                json!([{"to": t, "data": data}, format!("0x{block:x}")]),
            )
            .await?;
        let s = v.as_str().unwrap_or_default();
        if s.len() != 66 {
            return Err(self.bad(format!("{t}: balanceOf of {a} answered {v}")));
        }
        hex_u128(s).ok_or_else(|| self.bad(format!("{t}: balance of {a} too large: {s}")))
    }

    async fn nonce_at(&self, address: &str, block: u64) -> Result<u64> {
        self.archive("nonces")?;
        let a = check_address(address)?;
        let v = self
            .call(
                "eth_getTransactionCount",
                json!([a, format!("0x{block:x}")]),
            )
            .await?;
        u64::try_from(self.num(&v, "eth_getTransactionCount")?)
            .map_err(|_| self.bad(format!("{a}: nonce {v}")))
    }

    /// Alchemy: its Transfers API (`eth/alchemy.rs`); Infura: token histories from logs
    /// (`eth/infura.rs`). A plain node cannot list an address's history.
    async fn history(
        &self,
        address: &str,
        token: Option<&str>,
        span: Span,
    ) -> Result<HistoryFacts> {
        match &self.endpoint {
            Endpoint::Alchemy(_) => self.alchemy_history(address, token, span).await,
            // Token histories from its logs; native ones by balance and nonce (`check/balances.rs`).
            Endpoint::Infura(_) if token.is_some() => {
                self.log_history(address, token.unwrap_or_default(), span)
                    .await
            }
            Endpoint::Rpc { .. } | Endpoint::Infura(_) => Err(ProviderError::Unsupported(format!(
                "{}: address histories",
                self.name
            ))),
        }
    }

    /// Alchemy only (`eth/alchemy.rs`): a plain node cannot count an address's activity.
    async fn activity_at_least(
        &self,
        address: &str,
        kind: Activity,
        n: u64,
        to_block: u64,
    ) -> Result<bool> {
        match &self.endpoint {
            Endpoint::Alchemy(_) => {
                self.alchemy_activity_at_least(address, kind, n, to_block)
                    .await
            }
            Endpoint::Rpc { .. } | Endpoint::Infura(_) => Err(ProviderError::Unsupported(format!(
                "{}: activity counts",
                self.name
            ))),
        }
    }
}

/// Keccak-256 of `0x…` hex bytes, as `0x` + 64 hex digits; `None` if it is not hex.
fn keccak_hex(code: &str) -> Option<String> {
    use sha3::{Digest, Keccak256};
    let bytes = hex::decode(code.trim_start_matches("0x")).ok()?;
    Some(format!("0x{}", hex::encode(Keccak256::digest(&bytes))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The receipt of an Optimism transaction as Infura answered it (saved for
    /// `tests/rollup_verify.rs`): its first log, index `0x0`, is a token transfer.
    fn saved_receipt() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/inf_op_unlisted.json"
        );
        let saved: serde_json::Map<String, Value> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let hash = "0x9ba6ee4e5a0b0adf3788fbf438c2dcbac7b7e58b0cef96865bda103034cd87b1";
        let (_, answer) = saved
            .iter()
            .find(|(k, _)| k.contains("eth_getTransactionReceipt") && k.contains(hash))
            .unwrap();
        let v: Value = serde_json::from_str(answer.as_str().unwrap()).unwrap();
        v["result"].clone()
    }

    #[test]
    fn the_first_log_of_a_receipt_is_read_with_index_zero() {
        let r = saved_receipt();
        let first = &r["logs"][0];
        assert_eq!(first["logIndex"], "0x0");
        assert_eq!(bridges::parse(first).unwrap().index, 0);
        assert_eq!(bridges::parse(&r["logs"][1]).unwrap().index, 1);
        let m = log_move(None, first).unwrap();
        assert_eq!(m.amount, 0x8_bbab_287f);
        assert_eq!(m.token.as_deref(), first["address"].as_str());
        // An index that is no number is no log: never one read as index 0.
        let mut l = first.clone();
        l["logIndex"] = json!("0x");
        assert!(bridges::parse(&l).is_none());
    }

    /// Hand-made from the saved transfer above: its amount set to zero. The log is a transfer
    /// of nothing, stated as such; the checker asks no history for it (`check/` compares
    /// amounts above zero, as the app's reader keeps them).
    #[test]
    fn a_transfer_log_of_zero_is_a_move_of_zero() {
        let mut l = saved_receipt()["logs"][0].clone();
        l["data"] = json!(format!("0x{}", "0".repeat(64)));
        assert_eq!(log_move(None, &l).unwrap().amount, 0);
        // Data that is not one word states no amount: no move, never a zero.
        l["data"] = json!("0x");
        assert_eq!(log_move(None, &l), None);
        l["data"] = json!(format!("0x{}", "0".repeat(128)));
        assert_eq!(log_move(None, &l), None);
    }

    /// Hand-made in the event's layout (ADR-0026): a delivery of zero is read as zero, not
    /// as no event.
    #[test]
    fn a_bridge_delivery_of_zero_is_read_as_zero() {
        let to = "5e903981f9c8fce6c2c48214e3c8056de91c291b";
        let topic = |a: &str| format!("0x{}{a}", "0".repeat(24));
        let l = |amount: &str| {
            json!({
                "address": OP_L2_STANDARD_BRIDGE,
                "topics": [ETH_BRIDGE_FINALIZED, topic(&"1".repeat(40)), topic(to)],
                "data": format!("0x{amount:0>64}{}", "0".repeat(64)),
                "logIndex": "0x0",
            })
        };
        let d = op_bridge_delivery(&l("0")).unwrap();
        assert_eq!((d.to, d.amount, d.token), (format!("0x{to}"), 0, None));
        assert_eq!(
            op_bridge_delivery(&l("17cd9d4ffec000")).unwrap().amount,
            6_700_000_000_000_000
        );
    }
}
