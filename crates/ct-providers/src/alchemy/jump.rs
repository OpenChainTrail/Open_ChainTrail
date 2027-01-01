//! Ether a contract paid an address, found by the jump of its balance: on these chains no free list shows it
//! (ADR-0184, TRACING.md §4.15; the balance as in ADR-0026).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

use ct_core::Address;
use futures_util::future::try_join_all;
use serde_json::json;

use super::Alchemy;
use super::between::Clock;
use super::elsewhere::Arrived;
use crate::error::Result;
use crate::evm::hex_u64;

/// When the balance is read, in seconds from the payment: closer together where most arrive.
const MOMENTS: [i64; 15] = [
    -16, 0, 5, 10, 20, 30, 45, 60, 90, 150, 210, 300, 450, 900, 1_800,
];
/// The blocks of three of them are looked up, those between are where an even pace puts them.
const LOOKED_UP: [i64; 3] = [-16, 300, 1_800];
/// How exact the looked-up ones are, in seconds.
const EXACT: u64 = 2;

impl Alchemy {
    /// The first payment of ether of `wanted` wei that raised the balance of `address` from shortly before `at` to half
    /// an hour after it, named by the one transaction of that block whose events name the address. `None`: no such
    /// jump, or not one such transaction.
    pub(super) async fn read_ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        let mut clock = Clock {
            chain: self,
            known: BTreeMap::new(),
            within: EXACT,
        };
        clock.ask(self.tip().await?).await?;
        let mut known = Vec::new();
        for s in LOOKED_UP {
            known.push((s, clock.before(at.saturating_add_signed(s)).await?));
        }
        let block = |s: i64| {
            let i = usize::from(s > LOOKED_UP[1]);
            let ((s0, b0), (s1, b1)) = (known[i], known[i + 1]);
            b0 + b1.saturating_sub(b0) * (s - s0).unsigned_abs() / (s1 - s0).unsigned_abs()
        };
        let mut blocks: Vec<u64> = MOMENTS.iter().map(|s| block(*s)).collect();
        blocks.dedup();
        let held =
            try_join_all(blocks.iter().map(|b| self.balance_after(address, Some(*b)))).await?;
        for (b, h) in blocks.windows(2).zip(held.windows(2)) {
            let Some(rise) = h[1].checked_sub(h[0]).filter(|r| wanted.contains(r)) else {
                continue;
            };
            let (mut lo, mut hi) = (b[0], b[1]);
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                let now = self.balance_after(address, Some(mid)).await?;
                if now.saturating_sub(h[0]) > rise / 2 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            if let Some(tx) = self.names(address, hi).await? {
                return Ok(Some(Arrived {
                    tx,
                    contract: None,
                    raw: rise,
                    time: clock.ask(hi).await?,
                }));
            }
        }
        Ok(None)
    }

    /// The one transaction of `block` whose events name `address`.
    async fn names(&self, address: &Address, block: u64) -> Result<Option<String>> {
        let b = format!("0x{block:x}");
        let v = self
            .call("eth_getLogs", json!([{"fromBlock": b, "toBlock": b}]))
            .await?;
        let logs = v
            .as_array()
            .ok_or_else(|| self.bad("eth_getLogs: no list"))?;
        let bare = address
            .as_str()
            .trim_start_matches("0x")
            .to_ascii_lowercase();
        let mut txs = BTreeSet::new();
        for l in logs {
            if hex_u64(&l["blockNumber"]) != Some(block) {
                return Err(self.bad(format!("eth_getLogs of {block}: another block")));
            }
            let topics = l["topics"].as_array().into_iter().flatten();
            let mut said = topics.chain([&l["data"]]).filter_map(|t| t.as_str());
            if said.any(|t| t.to_ascii_lowercase().contains(&bare)) {
                txs.extend(l["transactionHash"].as_str().map(str::to_ascii_lowercase));
            }
        }
        Ok(txs.pop_first().filter(|_| txs.is_empty()))
    }
}
