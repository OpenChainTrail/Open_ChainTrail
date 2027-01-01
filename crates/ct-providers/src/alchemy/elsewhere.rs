//! What one address got between two times on a chain this app reads for nothing else (BNB Chain, Polygon,
//! Avalanche, Linea, Unichain, Scroll): no histories, no pages, no traces there (ADR-0184, TRACING.md §4.15).

use std::ops::RangeInclusive;
use std::sync::Arc;

use ct_core::{Address, Chain};
use serde_json::{Value, json};

use super::between::{Clock, WITHIN};
use super::{Alchemy, take};
use crate::account::KeySource;
use crate::error::{ProviderError, Result};
use crate::evm::{self, hex_u64};
use crate::http::{HttpClient, Transport};

/// Rows asked for: an address that got more in the time gets such sums all the time.
const ROWS: usize = 1_000;

/// A chain read only for what an address got there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elsewhere {
    pub name: &'static str,
    /// Alchemy's host for it: the key goes only here.
    pub host: &'static str,
    /// Whether the chain's own coin is ether, and so is read too.
    pub ether: bool,
}

/// One payment to the address asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrived {
    pub tx: String,
    /// The token's contract, lower case; `None` for ether.
    pub contract: Option<String>,
    pub raw: u128,
    /// Unix seconds.
    pub time: u64,
}

/// A reader of such a chain.
#[async_trait::async_trait]
pub trait ArrivedReader: Send + Sync {
    /// What `address` got from `from` to `to` (Unix seconds) of ether, where that is the chain's own coin, and of
    /// these tokens. An error where that is more than one page.
    async fn arrived(
        &self,
        address: &str,
        tokens: &[&str],
        from: u64,
        to: u64,
    ) -> Result<Vec<Arrived>>;

    /// The first ether of `wanted` wei the address got around `at` that no list shows, by the jump of its balance;
    /// `None` too where ether is not the chain's own coin.
    async fn ether_jump(
        &self,
        address: &str,
        at: u64,
        wanted: RangeInclusive<u128>,
    ) -> Result<Option<Arrived>>;

    /// Who sent a transaction, lower case.
    async fn sender(&self, tx: &str) -> Result<String>;
}

pub struct ElsewhereReader {
    of: Elsewhere,
    /// Only its requests, pacing and blocks are used; nothing of Ethereum's.
    node: Alchemy,
}

impl ElsewhereReader {
    pub fn new(of: Elsewhere, key: KeySource, http: HttpClient) -> Self {
        Self::with_transport(of, key, Arc::new(http))
    }

    pub fn with_transport(of: Elsewhere, key: KeySource, transport: Arc<dyn Transport>) -> Self {
        let url = format!("https://{}/v2", of.host);
        let node = Alchemy::with_transport(of.host, url, key, transport);
        ElsewhereReader { of, node }
    }

    /// No pacing: for saved answers in tests.
    pub fn unpaced(mut self) -> Self {
        self.node = self.node.unpaced();
        self
    }

    /// A row: its payment, and its block where the list says no time (Linea's).
    fn row(&self, r: &Value, address: &str) -> Result<Option<(Arrived, Option<u64>)>> {
        let bad = || self.node.bad(format!("alchemy_getAssetTransfers row: {r}"));
        let word = |v: &Value| v.as_str().map(str::to_ascii_lowercase);
        if word(&r["to"]).as_deref() != Some(address) {
            return Err(bad());
        }
        let contract = match r["category"].as_str() {
            Some("external") if self.of.ether => None,
            Some("erc20") => Some(word(&r["rawContract"]["address"]).ok_or_else(bad)?),
            _ => return Err(bad()),
        };
        let value = r["rawContract"]["value"].as_str().ok_or_else(bad)?;
        // Beyond 128 bits: no sum of a coin that is compared.
        let Some(raw) = evm::hex_str_u128(value) else {
            return Ok(None);
        };
        let tx = word(&r["hash"]).ok_or_else(bad)?;
        let (time, block) = match r["metadata"]["blockTimestamp"].as_str() {
            Some(t) => (evm::iso_utc_seconds(t).ok_or_else(bad)?, None),
            None => (0, Some(hex_u64(&r["blockNum"]).ok_or_else(bad)?)),
        };
        let paid = Arrived {
            tx,
            contract,
            raw,
            time,
        };
        Ok(Some((paid, block)))
    }
}

#[async_trait::async_trait]
impl ArrivedReader for ElsewhereReader {
    async fn arrived(
        &self,
        address: &str,
        tokens: &[&str],
        from: u64,
        to: u64,
    ) -> Result<Vec<Arrived>> {
        self.node.need_key()?;
        let address = address.to_ascii_lowercase();
        let mut clock = Clock::of(&self.node, WITHIN);
        clock.ask(self.node.tip().await?).await?;
        let start = clock.before(from.saturating_sub(1)).await?;
        let end = clock.before(to.saturating_add(WITHIN + 1)).await?;
        let mut category = vec!["erc20"];
        if self.of.ether {
            category.push("external");
        }
        let asked = json!([{
            "fromBlock": format!("0x{start:x}"),
            "toBlock": format!("0x{end:x}"),
            "toAddress": address,
            "category": category,
            "contractAddresses": tokens,
            "excludeZeroValue": true,
            "withMetadata": true,
            "maxCount": format!("0x{ROWS:x}"),
        }]);
        let mut v = self.node.call("alchemy_getAssetTransfers", asked).await?;
        if take(&mut v, "pageKey")
            .as_str()
            .is_some_and(|k| !k.is_empty())
        {
            return Err(ProviderError::Unsupported(
                "more payments than are read for one question".into(),
            ));
        }
        let rows = v["transfers"]
            .as_array()
            .ok_or_else(|| self.node.bad("alchemy_getAssetTransfers: no list"))?;
        let mut out = Vec::new();
        for r in rows {
            let Some((mut paid, block)) = self.row(r, &address)? else {
                continue;
            };
            if let Some(b) = block {
                paid.time = match clock.known.get(&b) {
                    Some(t) => *t,
                    None => clock.ask(b).await?,
                };
            }
            if (from..=to).contains(&paid.time) {
                out.push(paid);
            }
        }
        Ok(out)
    }

    async fn ether_jump(
        &self,
        address: &str,
        at: u64,
        wanted: RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        if !self.of.ether {
            return Ok(None);
        }
        self.node.need_key()?;
        let address = Address::parse(Chain::Ethereum, address)
            .map_err(|e| ProviderError::InvalidInput(e.to_string()))?;
        self.node.read_ether_jump(&address, at, &wanted).await
    }

    async fn sender(&self, tx: &str) -> Result<String> {
        let v = self
            .node
            .call("eth_getTransactionByHash", json!([tx]))
            .await?;
        v["from"]
            .as_str()
            .map(str::to_ascii_lowercase)
            .ok_or_else(|| self.node.bad(format!("eth_getTransactionByHash: {v}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHO: &str = "0x1111111111111111111111111111111111111111";
    const COIN: &str = "0x2222222222222222222222222222222222222222";
    /// The first block's time; one block a second after it.
    const BEGIN: u64 = 1_790_000_000;

    /// A chain of 10,000 blocks that answers in the form the service does; on Linea rows carry no time.
    struct Node {
        timed: bool,
        more: bool,
    }

    #[async_trait::async_trait]
    impl Transport for Node {
        async fn get_text(&self, _: &str, url: &str) -> Result<String> {
            panic!("asked {url}")
        }

        async fn post_json_text_bearer(
            &self,
            _: &str,
            url: &str,
            body: &str,
            key: &str,
        ) -> Result<String> {
            assert_eq!(
                (url, key),
                ("https://linea-mainnet.g.alchemy.com/v2", "KEY")
            );
            let asked: Value = serde_json::from_str(body).unwrap();
            let Some(batch) = asked.as_array() else {
                return Ok(self.answer(&asked).to_string());
            };
            Ok(Value::from_iter(batch.iter().map(|q| self.answer(q))).to_string())
        }
    }

    impl Node {
        fn answer(&self, q: &Value) -> Value {
            let p = &q["params"][0];
            let result = match q["method"].as_str().unwrap() {
                "eth_blockNumber" => json!("0x2710"),
                "eth_getBlockByNumber" => {
                    let block = hex_u64(p).unwrap();
                    json!({"timestamp": format!("0x{:x}", BEGIN + block)})
                }
                "eth_getTransactionByHash" => json!({"from": WHO.to_uppercase().replace('X', "x")}),
                "alchemy_getAssetTransfers" => {
                    assert_eq!(p["toAddress"], WHO);
                    let (from, to) = (&p["fromBlock"], &p["toBlock"]);
                    assert!(hex_u64(from).unwrap() < 5_000 && hex_u64(to).unwrap() > 5_100);
                    let row = |block: u64, category: &str, value: &str| {
                        let metadata = json!({"blockTimestamp": "2026-09-21T15:36:40.000Z"});
                        json!({
                            "blockNum": format!("0x{block:x}"), "hash": format!("0x{block:064x}"), "to": WHO,
                            "category": category,
                            "rawContract": {"value": value, "address": (category == "erc20").then_some(COIN)},
                            "metadata": if self.timed { metadata } else { Value::Null },
                        })
                    };
                    let beyond = format!("0x1{}", "0".repeat(40));
                    let rows = [
                        row(5_050, "external", "0x64"),
                        row(5_060, "erc20", "0xc8"),
                        row(5_070, "erc20", &beyond),
                        row(5_200, "erc20", "0xc8"),
                    ];
                    json!({"transfers": rows, "pageKey": if self.more { "next" } else { "" }})
                }
                // 900 wei came in block 5,040, and two events of one transaction there name the address.
                "eth_getBalance" => {
                    let after = hex_u64(&q["params"][1]).unwrap() >= 5_040;
                    json!(if after { "0x3e8" } else { "0x64" })
                }
                "eth_getTransactionCount" => json!("0x1"),
                "eth_getLogs" => {
                    assert_eq!(
                        (&p["fromBlock"], &p["toBlock"]),
                        (&json!("0x13b0"), &json!("0x13b0"))
                    );
                    let log = |tx: &str, topic: &str, data: &str| {
                        json!({
                            "blockNumber": "0x13b0", "transactionHash": tx, "topics": [topic], "data": data,
                        })
                    };
                    let word = format!("0x{}{}", "0".repeat(24), &WHO[2..]);
                    let second = if self.more { "0xbb" } else { "0xAA" };
                    json!([
                        log("0xaa", &word, "0x"),
                        log(second, "0x01", &word),
                        log("0xcc", "0x02", "0x")
                    ])
                }
                other => panic!("asked {other}"),
            };
            json!({"jsonrpc": "2.0", "id": q["id"], "result": result})
        }
    }

    fn reader(timed: bool, more: bool) -> ElsewhereReader {
        let of = Elsewhere {
            name: "Linea",
            host: "linea-mainnet.g.alchemy.com",
            ether: true,
        };
        let key: KeySource = Arc::new(|| Some("KEY".into()));
        ElsewhereReader::with_transport(of, key, Arc::new(Node { timed, more })).unpaced()
    }

    async fn asked(r: &ElsewhereReader) -> Result<Vec<Arrived>> {
        r.arrived(WHO, &[COIN], BEGIN + 5_000, BEGIN + 5_100).await
    }

    #[tokio::test]
    async fn what_arrived_in_the_time_is_read_with_the_blocks_times_where_the_list_has_none() {
        let list = asked(&reader(false, false)).await.unwrap();
        let what: Vec<_> = list
            .iter()
            .map(|p| (p.contract.as_deref(), p.raw, p.time - BEGIN))
            .collect();
        assert_eq!(what, [(None, 100, 5_050), (Some(COIN), 200, 5_060)]);
        let sender = reader(false, false).sender(&list[0].tx).await.unwrap();
        assert_eq!(sender, WHO);
        // With times in the list those are taken: 15:36:40 is 5,000 seconds after the first block here.
        let list = asked(&reader(true, false)).await.unwrap();
        assert!(!list.is_empty() && list.iter().all(|p| p.time == list[0].time));
    }

    #[tokio::test]
    async fn ether_no_list_shows_is_found_by_the_jump_of_the_balance() {
        let asked = async |r: ElsewhereReader, wanted| {
            r.ether_jump(WHO, BEGIN + 5_030, wanted).await.unwrap()
        };
        let found = asked(reader(false, false), 800..=1_100).await.unwrap();
        let what = (
            found.tx.as_str(),
            found.contract,
            found.raw,
            found.time - BEGIN,
        );
        assert_eq!(what, ("0xaa", None, 900, 5_040));
        // Another sum, and two transactions that may have brought it: nothing is said.
        assert_eq!(asked(reader(false, false), 1_000..=1_100).await, None);
        assert_eq!(asked(reader(false, true), 800..=1_100).await, None);
    }

    #[tokio::test]
    async fn more_than_a_page_is_no_answer() {
        assert!(matches!(
            asked(&reader(false, true)).await,
            Err(ProviderError::Unsupported(_))
        ));
    }
}
