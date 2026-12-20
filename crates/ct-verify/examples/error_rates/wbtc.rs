//! Change detection (ADR-0096): the payments the WBTC Factory contract on Ethereum states.
//!
//! A merchant that wants WBTC pays bitcoin to the deposit address the custodian set for it and
//! files a mint request naming that address and the Bitcoin transaction; the custodian
//! approves it. A merchant that returns WBTC burns it, and the custodian pays bitcoin to the
//! address the merchant set and confirms the burn request with the Bitcoin transaction. So for
//! every approved request the ledger itself says which output of a Bitcoin transaction is the
//! payment: the one to the request's address. In a transaction of two outputs the other one
//! is what the sender kept.
//!
//! Every request is read with `getMintRequest(n)` / `getBurnRequest(n)` at one block from two
//! nodes of different operators (publicnode and Cloudflare's gateway, no key), which must give
//! the same bytes; every transaction an approved request names is read from
//! mempool.space and blockstream.info, which must agree. Which requests are cases is decided
//! by the offline test from what is stored (`wbtc_rows` in `tests/error_rates.rs`), not here.

use super::*;
use serde_json::{Value, json};
use sha3::{Digest as _, Keccak256};

/// The contract's source: the request's fields and who writes each.
const FACTORY_SOL: Pin = Pin {
    id: "wbtc-factory-sol",
    url: "https://raw.githubusercontent.com/WrappedBTC/bitcoin-token-smart-contracts/41dc747a4649b524b583e93f734351a331e766d4/ethereum/contracts/factory/Factory.sol",
    sha256: "9b8024edd40ce052e6561e60b7ea5a6909c9e2f1785c662400fb7ea570625f97",
    dated: "2019-01-24",
};
/// Lines the measurement relies on: what the address and the transaction id of a request are,
/// that a mint request must name the custodian's deposit address for that merchant, and that
/// only the custodian writes a burn's transaction id.
const FACTORY_LINES: [&str; 4] = [
    "string btcDepositAddress; // custodian's btc address in mint, merchant's btc address in burn.",
    "require(compareStrings(btcDepositAddress, custodianBtcDepositAddress[msg.sender]), \"wrong btc deposit address\");",
    "function confirmBurnRequest(bytes32 requestHash, string btcTxid) external onlyCustodian returns (bool) {",
    "function confirmMintRequest(bytes32 requestHash) external onlyCustodian returns (bool) {",
];

const PUBLICNODE: &str = "ethereum-rpc.publicnode.com";
const CLOUDFLARE: &str = "cloudflare-eth.com";
/// The requests are read this many blocks below the tip, at one block, from both nodes
/// (publicnode answers for about the last hundred blocks only, so it is asked first).
const BLOCKS_BELOW_TIP: u64 = 12;
/// Calls per request (a JSON-RPC batch); Cloudflare's gateway takes at most 10.
const CLOUDFLARE_BATCH: usize = 10;
const BATCH: usize = 40;

fn selector(signature: &str) -> String {
    hex::encode(&Keccak256::digest(signature.as_bytes())[..4])
}

fn word(body: &[u8], k: usize) -> Result<&[u8], String> {
    body.get(32 * k..32 * k + 32)
        .ok_or_else(|| "a short answer".to_string())
}

fn uint(body: &[u8], k: usize) -> Result<u128, String> {
    let w = word(body, k)?;
    if w[..16].iter().any(|b| *b != 0) {
        return Err("a number too large".into());
    }
    Ok(u128::from_be_bytes(w[16..].try_into().unwrap()))
}

fn string(body: &[u8], k: usize) -> Result<String, String> {
    let at = uint(body, k)? as usize;
    let len = uint(body.get(at..).ok_or("a string outside the answer")?, 0)? as usize;
    let bytes = body
        .get(at + 32..at + 32 + len)
        .ok_or("a string outside the answer")?;
    String::from_utf8(bytes.to_vec()).map_err(|_| "a string that is not text".to_string())
}

/// One request from the eight values `getMintRequest`/`getBurnRequest` return.
fn request(answer: &str, nonce: u64) -> Result<WbtcRequest, String> {
    let body = hex::decode(answer.trim_start_matches("0x")).map_err(|e| e.to_string())?;
    if uint(&body, 0)? != nonce as u128 {
        return Err(format!("request {nonce}: the answer is another request's"));
    }
    let requester = word(&body, 1)?;
    if requester[..12].iter().any(|b| *b != 0) {
        return Err(format!("request {nonce}: not an address"));
    }
    Ok(WbtcRequest {
        nonce,
        requester: format!("0x{}", hex::encode(&requester[12..])),
        amount: uint(&body, 2)?.to_string(),
        address: string(&body, 3)?,
        txid: string(&body, 4)?,
        timestamp: uint(&body, 5)? as u64,
        status: string(&body, 6)?,
        unread: None,
    })
}

impl Builder {
    /// One JSON-RPC request.
    async fn rpc(&self, host: &str, url: &str, body: &Value) -> Result<Value, String> {
        let mut last = String::new();
        for attempt in 0..5u64 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_secs(5 * attempt)).await;
            }
            match self.web.post(url).json(body).send().await {
                Ok(r) if r.status().is_success() => match r.json::<Value>().await {
                    Ok(v) => return Ok(v),
                    Err(_) => last = format!("{host}: an answer that is not JSON"),
                },
                Ok(r) => last = format!("{host}: HTTP {}", r.status()),
                Err(_) => last = format!("{host}: no answer"),
            }
        }
        Err(last)
    }

    /// `eth_call` of each `data` on the Factory at `block`, one result per call.
    async fn factory_calls(
        &self,
        host: &str,
        url: &str,
        data: &[String],
        block: u64,
        batch: usize,
    ) -> Result<Vec<String>, String> {
        let call = |id: usize, d: &String| {
            json!({"jsonrpc": "2.0", "id": id, "method": "eth_call",
                   "params": [{"to": WBTC_FACTORY, "data": format!("0x{d}")}, format!("0x{block:x}")]})
        };
        let mut out: Vec<Option<String>> = vec![None; data.len()];
        for round in 0..4u64 {
            let todo: Vec<usize> = (0..data.len()).filter(|k| out[*k].is_none()).collect();
            if todo.is_empty() {
                break;
            }
            if round > 0 {
                tokio::time::sleep(Duration::from_secs(10 * round)).await;
            }
            for chunk in todo.chunks(batch) {
                let answers = if batch == 1 {
                    vec![
                        self.rpc(host, url, &call(chunk[0], &data[chunk[0]]))
                            .await?,
                    ]
                } else {
                    let body: Vec<Value> = chunk.iter().map(|k| call(*k, &data[*k])).collect();
                    match self.rpc(host, url, &Value::Array(body)).await? {
                        Value::Array(a) => a,
                        _ => Vec::new(),
                    }
                };
                for a in answers {
                    if let (Some(id), Some(result)) = (a["id"].as_u64(), a["result"].as_str())
                        && (id as usize) < out.len()
                    {
                        out[id as usize] = Some(result.to_string());
                    }
                }
                tokio::time::sleep(Duration::from_millis(if batch == 1 { 400 } else { 1500 }))
                    .await;
            }
        }
        out.into_iter()
            .enumerate()
            .map(|(k, r)| r.ok_or_else(|| format!("{host}: no answer to call {k}")))
            .collect()
    }

    pub(crate) async fn wbtc(&self) -> Result<(), String> {
        let nodes = [
            (PUBLICNODE, format!("https://{PUBLICNODE}")),
            (CLOUDFLARE, format!("https://{CLOUDFLARE}")),
        ];
        let source = String::from_utf8(self.pinned(FACTORY_SOL.url, FACTORY_SOL.sha256).await?)
            .map_err(|e| e.to_string())?;
        for line in FACTORY_LINES {
            if !source.contains(line) {
                return Err(format!("Factory.sol does not hold the line: {line}"));
            }
        }

        let tip = self
            .rpc(
                PUBLICNODE,
                &nodes[0].1,
                &json!({"jsonrpc": "2.0", "id": 1, "method": "eth_blockNumber", "params": []}),
            )
            .await?;
        let tip = u64::from_str_radix(
            tip["result"]
                .as_str()
                .ok_or("no block number")?
                .trim_start_matches("0x"),
            16,
        )
        .map_err(|e| e.to_string())?;
        let block = tip - BLOCKS_BELOW_TIP;
        eprintln!("WBTC Factory at Ethereum block {block}");

        // Both nodes, call by call the same bytes.
        let both = async |data: &[String]| -> Result<Vec<String>, String> {
            let a = self
                .factory_calls(PUBLICNODE, &nodes[0].1, data, block, BATCH)
                .await?;
            let b = self
                .factory_calls(CLOUDFLARE, &nodes[1].1, data, block, CLOUDFLARE_BATCH)
                .await?;
            if a != b {
                return Err(format!(
                    "{PUBLICNODE} and {CLOUDFLARE} differ on the Factory's state at block {block}"
                ));
            }
            Ok(a)
        };
        let lengths = both(&[
            selector("getMintRequestsLength()"),
            selector("getBurnRequestsLength()"),
        ])
        .await?;
        let length = |a: &str| -> Result<u64, String> {
            let body = hex::decode(a.trim_start_matches("0x")).map_err(|e| e.to_string())?;
            Ok(uint(&body, 0)? as u64)
        };
        let (n_mints, n_burns) = (length(&lengths[0])?, length(&lengths[1])?);
        eprintln!("{n_mints} mint requests, {n_burns} burn requests");
        // Every request in one pass per node, so the block is still recent when the last is
        // asked.
        let mut data = Vec::new();
        for (name, n) in [
            ("getMintRequest(uint256)", n_mints),
            ("getBurnRequest(uint256)", n_burns),
        ] {
            let sel = selector(name);
            data.extend((0..n).map(|k| format!("{sel}{k:064x}")));
        }
        let answers = both(&data).await?;
        let list = |answers: &[String]| {
            answers
                .iter()
                .enumerate()
                .map(|(k, a)| request(a, k as u64))
                .collect::<Result<Vec<_>, _>>()
        };
        let mut mints = list(&answers[..n_mints as usize])?;
        let mut burns = list(&answers[n_mints as usize..])?;
        eprintln!("every request read, the same from both nodes");

        // The transactions: each approved request's, once, from both hosts. Kept in the
        // temporary folder as the run goes, so a stopped run carries on.
        let progress = std::env::temp_dir().join("ct-error-rates-wbtc.jsonl");
        let mut read: BTreeMap<String, Result<CTx, String>> = BTreeMap::new();
        if let Ok(text) = std::fs::read_to_string(&progress) {
            for line in text.lines() {
                if let Ok((txid, r)) = serde_json::from_str::<(String, Result<CTx, String>)>(line) {
                    read.insert(txid, r);
                }
            }
            eprintln!("{} transactions already read", read.len());
        }
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&progress)
            .map_err(|e| e.to_string())?;
        let mut txs: BTreeMap<String, CTx> = BTreeMap::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let total = mints.len() + burns.len();
        for (k, r) in mints.iter_mut().chain(burns.iter_mut()).enumerate() {
            if r.status != "approved" {
                continue;
            }
            let Some(txid) = wbtc_txid(&r.txid) else {
                continue;
            };
            if !seen.insert(txid.clone()) {
                continue;
            }
            let result = match read.get(&txid) {
                Some(r) => r.clone(),
                None => {
                    let result = self.wbtc_tx(&txid).await?;
                    writeln!(log, "{}", serde_json::to_string(&(&txid, &result)).unwrap())
                        .map_err(|e| e.to_string())?;
                    if k % 25 == 0 {
                        eprintln!("  request {k} of {total}");
                    }
                    result
                }
            };
            match result {
                Ok(tx) => {
                    txs.insert(txid, tx);
                }
                Err(why) => r.unread = Some(why),
            }
        }

        let corpus = WbtcCorpus {
            read: today(),
            sources: vec![SourceFile {
                id: FACTORY_SOL.id.into(),
                url: FACTORY_SOL.url.into(),
                sha256: FACTORY_SOL.sha256.into(),
                dated: FACTORY_SOL.dated.into(),
            }],
            factory: WBTC_FACTORY.into(),
            block,
            nodes: vec![PUBLICNODE.into(), CLOUDFLARE.into()],
            mints,
            burns,
            txs,
        };
        let digest = write_gz(WBTC, &corpus);
        eprintln!(
            "{WBTC}: {} mint and {} burn requests, {} transactions (SHA-256 {digest})",
            corpus.mints.len(),
            corpus.burns.len(),
            corpus.txs.len()
        );
        let _ = std::fs::remove_file(&progress);
        Ok(())
    }

    /// The transaction as both hosts give it, stored form; or why there is none to store.
    async fn wbtc_tx(&self, txid: &str) -> Result<Result<CTx, String>, String> {
        // A host that does not know the transaction says so at once: no retries for that.
        if let Err(ct_providers::ProviderError::NotFound(_)) = self.mp.tx(txid).await {
            return Ok(Err("mempool.space knows no such transaction".into()));
        }
        Ok(match self.agreed_tx(txid).await? {
            Err(why) => Err(why),
            Ok(tx) if tx.block.is_none() => Err("not confirmed".into()),
            Ok(tx) => {
                let c = compact(&tx);
                if expand(&c) != tx {
                    return Err(format!("{txid}: the stored form does not give it back"));
                }
                Ok(c)
            }
        })
    }
}
