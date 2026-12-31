//! Relay's own records on Ethereum and the rollups (ADR-0180): the payments into its depository a
//! receipt states, and the transactions of a few seconds whose call data ends with a payment's number.
//! No list of Alchemy's says what call data holds: among what one address was paid the few transactions are
//! read one by one, otherwise the blocks of those seconds whole.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, RelayAsked, RelayOrder, relay_answers, relay_order};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde_json::{Value, json};

use super::between::Clock;
use super::{Alchemy, BATCH};
use crate::account::{normalize_tx_hash, require_chain};
use crate::error::{ProviderError, Result};
use crate::evm::hex_u64;
use crate::window::Dir;

/// Blocks read at most for one question: the seconds asked for hold far fewer on every chain.
const BLOCKS: u64 = 600;
/// Requests of [`BATCH`] blocks at once (the pace between them stays).
const AT_ONCE: usize = 4;
/// Payments to one address read at most: the seconds asked for hold a few, for all but busy wallets.
const LISTED: usize = 100;
/// How far before a time the block found for it may be, in seconds.
const WITHIN: u64 = 3;

impl Alchemy {
    pub(super) async fn read_relay_orders(&self, hash: &str) -> Result<Vec<RelayOrder>> {
        let chain = self.net.chain;
        let hash = normalize_tx_hash(chain, hash)?;
        let r = self
            .call("eth_getTransactionReceipt", json!([hash]))
            .await?;
        if r.is_null() {
            return Err(ProviderError::NotFound(format!(
                "transaction {hash} on {}",
                self.name
            )));
        }
        let logs = r["logs"]
            .as_array()
            .ok_or_else(|| self.bad(format!("{hash}: receipt without logs")))?;
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        Ok(logs
            .iter()
            .filter_map(|l| {
                let topic = text(&l["topics"][0]);
                relay_order(chain, &text(&l["address"]), &topic, &text(&l["data"]))
            })
            .collect())
    }

    pub(super) async fn read_relay_payouts(&self, asked: &RelayAsked) -> Result<Vec<String>> {
        let tip = self.tip().await?;
        let mut clock = Clock {
            chain: self,
            known: BTreeMap::new(),
            within: WITHIN,
        };
        let newest = clock.ask(tip).await?;
        let start = clock.before(asked.from).await?;
        let end = if newest <= asked.to {
            tip
        } else {
            // At most [`WITHIN`] before this, so after the last second.
            clock.before(asked.to.saturating_add(WITHIN + 1)).await?
        };
        if let Some(to) = &asked.reached {
            require_chain(self.net.chain, to)?;
            return self.answers_to(to, (start, end, tip), asked).await;
        }
        if end.saturating_sub(start) > BLOCKS {
            let seconds = asked.to.saturating_sub(asked.from);
            return Err(self.bad(format!("{} blocks in {seconds} seconds", end - start)));
        }
        let blocks: Vec<u64> = (start..=end).collect();
        let reads = blocks.chunks(BATCH).map(<[u64]>::to_vec);
        let found: Vec<Vec<String>> = stream::iter(reads)
            .map(|some| self.answers_in(some, asked))
            .buffered(AT_ONCE)
            .try_collect()
            .await?;
        Ok(found.concat())
    }

    /// Those among the transactions that paid `to`: one list says which these are.
    async fn answers_to(
        &self,
        to: &Address,
        (start, end, tip): (u64, u64, u64),
        asked: &RelayAsked,
    ) -> Result<Vec<String>> {
        let kinds = self.categories(&["external", "internal", "erc20"]);
        let filter = json!({"category": kinds, "excludeZeroValue": true, "toAddress": to.as_str()});
        let (rows, _) = self
            .list(&filter, Dir::Asc, Some(start), Some(end), tip, LISTED)
            .await?;
        let of = rows
            .into_iter()
            .filter(|r| (asked.from..=asked.to).contains(&r.time));
        let hashes: BTreeSet<String> = of.map(|r| r.hash).collect();
        let calls: Vec<(&str, Value)> = hashes
            .iter()
            .map(|h| ("eth_getTransactionByHash", json!([h])))
            .collect();
        let mut found = Vec::new();
        for (hash, t) in hashes.iter().zip(self.batch(&calls).await?) {
            let input = t["input"].as_str();
            let input = input.ok_or_else(|| self.bad(format!("{hash}: no call data")))?;
            if relay_answers(input, &asked.number) {
                found.push(normalize_tx_hash(self.net.chain, hash)?);
            }
        }
        Ok(found)
    }

    /// Those among all the transactions of these blocks.
    async fn answers_in(&self, blocks: Vec<u64>, asked: &RelayAsked) -> Result<Vec<String>> {
        let calls: Vec<(&str, Value)> = blocks
            .iter()
            .map(|b| ("eth_getBlockByNumber", json!([format!("0x{b:x}"), true])))
            .collect();
        let mut found = Vec::new();
        for (b, block) in blocks.iter().zip(self.batch(&calls).await?) {
            let time = hex_u64(&block["timestamp"]);
            let txs = block["transactions"].as_array();
            let txs = txs.filter(|_| hex_u64(&block["number"]) == Some(*b));
            let (Some(time), Some(txs)) = (time, txs) else {
                return Err(self.bad(format!("block {b} without its time and transactions")));
            };
            if !(asked.from..=asked.to).contains(&time) {
                continue;
            }
            for t in txs {
                let (Some(hash), Some(input)) = (t["hash"].as_str(), t["input"].as_str()) else {
                    return Err(self.bad(format!("block {b}: a transaction without call data")));
                };
                if relay_answers(input, &asked.number) {
                    found.push(normalize_tx_hash(self.net.chain, hash)?);
                }
            }
        }
        Ok(found)
    }
}
