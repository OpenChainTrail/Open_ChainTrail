//! What ether and bitcoin were worth at a time: the two Uniswap V3 pools that trade them against
//! Tether at 0.05%, as they stood at the block of that time.

use std::collections::BTreeMap;

use ct_core::Chain;
use serde_json::json;

use super::Alchemy;
use super::between::{Clock, WITHIN};
use crate::error::Result;
use crate::prices::{Prices, of_root, read, unsupported, word};

/// Wrapped ether (18 decimals) in Tether (6), and wrapped bitcoin (8) in Tether.
const ETHER_POOL: &str = "0x11b815efb8f581194ae79006d24e0d814b7697f6";
const BITCOIN_POOL: &str = "0x56534741cd8b152df6d48adf7ac51f75169a83b2";
/// `slot0()`: the square root of the price is its first word.
const SLOT0: &str = "0x3850c7bd";
/// Seconds from one block of Ethereum to the next.
const SLOT: u64 = 12;

impl Alchemy {
    pub(super) async fn read_prices(&self, time: u64) -> Result<Prices> {
        if self.net.chain != Chain::Ethereum {
            return Err(unsupported(&self.name));
        }
        let mut clock = Clock {
            chain: self,
            known: BTreeMap::new(),
            within: WITHIN,
        };
        let tip = self.tip().await?;
        clock.ask(tip).await?;
        let found = clock.before(time).await?;
        let at = clock.known.get(&found).copied().unwrap_or(time);
        // A slot without a block shifts this by one: a price of seconds later.
        let block = (found + time.saturating_sub(at) / SLOT).min(tip);
        let own = self.pool_price(ETHER_POOL, 12, block).await?;
        let bitcoin = self.pool_price(BITCOIN_POOL, 2, block).await?;
        Ok(Prices {
            own,
            bitcoin: Some(bitcoin),
        })
    }

    async fn pool_price(&self, pool: &str, apart: i32, block: u64) -> Result<f64> {
        let ask = json!([{"to": pool, "data": SLOT0}, format!("0x{block:x}")]);
        let answer = self.call("eth_call", ask).await?;
        let root = answer.as_str().and_then(word);
        read(&self.name, root.and_then(|r| of_root(r, apart)))
    }
}
