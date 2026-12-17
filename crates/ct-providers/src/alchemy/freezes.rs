//! Whether an address is on an issuer's freeze list (ADR-0051): the token contract's own
//! answer (`isBlackListed`, `isBlacklisted`) at a fixed block, and for a listed address the
//! block where the list changed from "not listed" to "listed", found by bisecting historic
//! calls (about 25, as for finalizations, ADR-0027), with that block's listing event naming
//! the address (one block of `eth_getLogs`, which the free plan allows).
//!
//! The list can change both ways, so the change found is a listing, not necessarily the
//! latest one: the bisection keeps "listed" at its upper end and "not listed" just below its
//! lower end, so the block it ends on is one where the address was put on the list.

use ct_core::{Address, FreezeList, FreezeListing, FreezeState};
use serde_json::{Value, json};

use super::Alchemy;
use crate::Result;
use crate::evm::{hex_str_u128, hex_u64};

/// The call asking whether `holder` is listed: selector + the address in one word.
pub(crate) fn freeze_call(list: &FreezeList, holder: &Address) -> String {
    format!(
        "0x{}{:0>64}",
        list.call,
        holder.account_hex().unwrap_or_default()
    )
}

/// Whether `log` is `list`'s listing event naming `holder` (USDT carries the address in the
/// data, USDC in the first indexed topic).
pub(crate) fn names_holder(list: &FreezeList, holder: &Address, log: &Value) -> bool {
    if log["removed"].as_bool() == Some(true) {
        return false;
    }
    let word = format!("0x{:0>64}", holder.account_hex().unwrap_or_default());
    let topics: Vec<String> = log["topics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_ascii_lowercase))
        .collect();
    if topics.first().map(String::as_str) != Some(&format!("0x{}", list.event)) {
        return false;
    }
    if list.event_address_indexed() {
        topics.get(1) == Some(&word)
    } else {
        log["data"].as_str().map(str::to_ascii_lowercase).as_deref() == Some(word.as_str())
    }
}

impl Alchemy {
    /// Whether `holder` is listed as of `block`. Before the contract existed the call answers
    /// nothing (`0x`): not listed.
    async fn listed_at(&self, list: &FreezeList, holder: &Address, block: u64) -> Result<bool> {
        let token = list
            .asset
            .contract
            .as_ref()
            .ok_or_else(|| self.bad("a freeze list without a contract"))?;
        let v = self
            .call(
                "eth_call",
                json!([{"to": token.as_str(), "data": freeze_call(list, holder)}, format!("0x{block:x}")]),
            )
            .await?;
        let s = v
            .as_str()
            .ok_or_else(|| self.bad(format!("eth_call at {block}: {v}")))?;
        let h = s
            .strip_prefix("0x")
            .ok_or_else(|| self.bad(format!("eth_call at {block}: {s}")))?;
        if h.is_empty() {
            return Ok(false);
        }
        match hex_str_u128(s) {
            Some(0) if h.len() == 64 => Ok(false),
            Some(1) if h.len() == 64 => Ok(true),
            _ => Err(self.bad(format!(
                "{} freeze list at {block}: {s} is not a boolean",
                list.issuer
            ))),
        }
    }

    pub(super) async fn read_freeze_state(
        &self,
        list: &FreezeList,
        holder: &Address,
    ) -> Result<FreezeState> {
        self.need_key()?;
        if list.asset.chain != self.net.chain {
            return Err(self.bad(format!(
                "{}'s {} list is on {}, not {}",
                list.issuer,
                list.asset.symbol,
                list.asset.chain.display_name(),
                self.net.chain.display_name()
            )));
        }
        let tip = self.tip().await?;
        if !self.listed_at(list, holder, tip).await? {
            return Ok(FreezeState {
                listed: false,
                block: Some(tip),
                listing: None,
            });
        }
        let (mut lo, mut hi) = (0u64, tip);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.listed_at(list, holder, mid).await? {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let block = lo;
        let at = format!("0x{block:x}");
        let token = list.asset.contract.as_ref().map(Address::as_str);
        let logs = self
            .call(
                "eth_getLogs",
                json!([{"fromBlock": at, "toBlock": at, "address": token,
                        "topics": [format!("0x{}", list.event)]}]),
            )
            .await?;
        let tx_hash = logs
            .as_array()
            .into_iter()
            .flatten()
            .find(|l| names_holder(list, holder, l))
            .and_then(|l| l["transactionHash"].as_str())
            .map(str::to_ascii_lowercase);
        let header = self
            .call("eth_getBlockByNumber", json!([at, false]))
            .await?;
        let time = hex_u64(&header["timestamp"]).and_then(|t| i64::try_from(t).ok());
        Ok(FreezeState {
            listed: true,
            block: Some(tip),
            listing: Some(FreezeListing {
                block,
                time,
                tx_hash,
            }),
        })
    }
}
