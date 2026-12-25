//! What TRX was worth at a time: the last trade before it in the SunSwap V3 pool that trades
//! wrapped TRX against Tether. The pool trades every few seconds; both coins have 6 decimals.

use serde::Deserialize;

use super::TronGrid;
use crate::error::Result;
use crate::prices::{Prices, of_root, read};

const POOL: &str = "TSUUVjysXV8YqHytSNjfkNXnnB49QDvZpx";
/// A trade longer before the time than this says nothing about it, in seconds.
const STALE: u64 = 1_800;

#[derive(Deserialize)]
struct Trades {
    data: Vec<Trade>,
}

#[derive(Deserialize)]
struct Trade {
    /// Milliseconds.
    block_timestamp: u64,
    result: After,
}

/// The pool after the trade.
#[derive(Deserialize)]
struct After {
    #[serde(rename = "sqrtPriceX96")]
    root: String,
}

impl TronGrid {
    pub(super) async fn read_prices(&self, time: u64) -> Result<Prices> {
        let last: Trades = self
            .get(&format!(
                "/v1/contracts/{POOL}/events?event_name=Swap&only_confirmed=true\
                 &order_by=block_timestamp,desc&max_block_timestamp={}&limit=1",
                time.saturating_mul(1_000)
            ))
            .await?;
        let fresh = |t: &&Trade| time.saturating_sub(STALE) <= t.block_timestamp / 1_000;
        let root = last.data.first().filter(fresh);
        let root = root.and_then(|t| t.result.root.parse::<f64>().ok());
        Ok(Prices {
            own: read(&self.name, root.and_then(|r| of_root(r, 0)))?,
            bitcoin: None,
        })
    }
}
