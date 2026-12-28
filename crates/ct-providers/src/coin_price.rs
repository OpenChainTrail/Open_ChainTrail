//! What a bitcoin was worth in dollars around a time, from mempool.space's own price history
//! (ADR-0164). Only a time is sent. An estimate to read an amount by; no trace uses it.
//!
//! The history keeps a price an hour since December 2022, one a day from March 2022 and one a week
//! before; an answer now and then lacks a later day's hours. Between two daily or weekly prices
//! the value is taken on the line from one to the other.

use std::sync::Arc;

use serde::Deserialize;

use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, Transport};

pub const COIN_PRICE_HOST: &str = "mempool.space";
const URL: &str = "https://mempool.space/api/v1/historical-price?currency=USD&timestamp=";
/// A price this close before the time stands for it.
const HOUR: u64 = 3_900;
const DAY: u64 = 86_400;
/// Two prices further apart than this say too little of a time between them.
const WEEK: u64 = 7 * 86_400;
/// The larger of two such prices is at most this many times the smaller; between others nothing
/// is said.
const MOST_APART: f64 = 1.2;

/// Dollars a bitcoin was worth, and how closely in time that is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BitcoinPrice {
    /// The price of the hour, kept at this time.
    Hour { usd: f64, time: u64 },
    /// Worked out between the prices kept for these two times, a day or a week apart.
    Between { usd: f64, from: u64, to: u64 },
}

pub struct CoinPrices {
    transport: Arc<dyn Transport>,
}

#[derive(Deserialize)]
struct Answer {
    prices: Vec<Kept>,
}

#[derive(Deserialize, Clone, Copy)]
struct Kept {
    time: u64,
    #[serde(rename = "USD")]
    usd: f64,
}

/// The price of `time` from the last one kept before it and the next one after.
fn between(time: u64, a: Kept, b: Kept) -> Option<BitcoinPrice> {
    let whole = b
        .time
        .checked_sub(a.time)
        .filter(|w| (1..=WEEK).contains(w))?;
    (a.time <= time && time <= b.time).then_some(())?;
    (a.usd.max(b.usd) <= a.usd.min(b.usd) * MOST_APART).then_some(())?;
    let part = (time - a.time) as f64 / whole as f64;
    Some(BitcoinPrice::Between {
        usd: a.usd + (b.usd - a.usd) * part,
        from: a.time,
        to: b.time,
    })
}

impl CoinPrices {
    pub fn new(http: HttpClient) -> Self {
        Self::with_transport(Arc::new(http))
    }

    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        CoinPrices { transport }
    }

    /// The last price kept at or before `time`; `None` where there is none.
    async fn kept_before(&self, time: u64) -> Result<Option<Kept>> {
        let text = self
            .transport
            .get_text(COIN_PRICE_HOST, &format!("{URL}{time}"))
            .await?;
        let answer: Answer =
            serde_json::from_str(&text).map_err(|e| ProviderError::BadResponse {
                source_name: COIN_PRICE_HOST.into(),
                detail: e.to_string(),
            })?;
        // A time before the first price is answered with a price of nothing.
        Ok(answer.prices.first().copied().filter(|p| {
            p.time <= time && p.time > 0 && p.usd.is_finite() && p.usd > 0.0 && p.usd < 1e9
        }))
    }

    /// `Ok(None)`: no price is kept close enough to `time`.
    pub async fn bitcoin_at(&self, time: u64) -> Result<Option<BitcoinPrice>> {
        let Some(a) = self.kept_before(time).await? else {
            return Ok(None);
        };
        if time - a.time <= HOUR {
            return Ok(Some(BitcoinPrice::Hour {
                usd: a.usd,
                time: a.time,
            }));
        }
        // One a day where the next is a day on, else one a week.
        for step in [DAY, WEEK] {
            if time - a.time > step {
                continue;
            }
            let b = self.kept_before(a.time.saturating_add(step)).await?;
            if let Some(b) = b.filter(|b| b.time >= time) {
                return Ok(between(time, a, b));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::Damaged;
    use std::path::PathBuf;

    fn saved() -> CoinPrices {
        let set = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/coin_price/bitcoin.index.json");
        struct Saved(std::collections::BTreeMap<String, String>);
        #[async_trait::async_trait]
        impl Transport for Saved {
            async fn get_text(&self, _: &str, url: &str) -> Result<String> {
                let known = self.0.get(url).cloned();
                known.ok_or_else(|| ProviderError::NotFound(url.into()))
            }
        }
        CoinPrices::with_transport(Arc::new(Saved(Damaged::index(&set))))
    }

    #[tokio::test]
    async fn a_price_of_the_hour_and_one_between_two_weeks() {
        let p = saved();
        assert_eq!(
            p.bitcoin_at(1_797_000_000).await.unwrap(),
            Some(BitcoinPrice::Hour {
                usd: 46_574.0,
                time: 1_796_997_600
            })
        );
        // 14 July 2017: a dollar price that day of about 2,311 (Bitstamp, that hour).
        let Some(BitcoinPrice::Between { usd, from, to }) =
            p.bitcoin_at(1_500_000_000).await.unwrap()
        else {
            panic!("a price between two weekly ones")
        };
        assert_eq!((from, to), (1_499_904_000, 1_500_508_800));
        assert!((usd - 2_354.9).abs() < 0.1, "{usd}");
        assert!((usd / 2_311.0 - 1.0).abs() < 0.03);
    }

    #[test]
    fn nothing_is_said_between_prices_far_apart() {
        let kept = |time, usd| Kept { time, usd };
        let at = |a, b| between(1_000, a, b);
        assert!(at(kept(0, 100.0), kept(2_000, 120.0)).is_some());
        assert!(at(kept(0, 100.0), kept(2_000, 121.0)).is_none());
        assert!(at(kept(0, 121.0), kept(2_000, 100.0)).is_none());
        assert!(at(kept(0, 100.0), kept(WEEK + 1, 100.0)).is_none());
        assert!(
            at(kept(0, 100.0), kept(999, 100.0)).is_none(),
            "both before"
        );
        assert!(at(kept(1_000, 1.0), kept(1_000, 1.0)).is_none());
    }

    #[tokio::test]
    async fn daily_prices_are_used_where_there_are_some() {
        struct Every(u64);
        #[async_trait::async_trait]
        impl Transport for Every {
            async fn get_text(&self, _: &str, url: &str) -> Result<String> {
                let asked: u64 = url.rsplit('=').next().unwrap().parse().unwrap();
                let time = asked - asked % self.0;
                Ok(format!(
                    r#"{{"prices":[{{"time":{time},"USD":{}}}]}}"#,
                    10_000 + time / DAY
                ))
            }
        }
        let time = 100 * WEEK + DAY / 2;
        for step in [DAY, WEEK] {
            let p = CoinPrices::with_transport(Arc::new(Every(step)));
            let Some(BitcoinPrice::Between { usd, from, to }) = p.bitcoin_at(time).await.unwrap()
            else {
                panic!("a price between two")
            };
            assert_eq!((from, to), (100 * WEEK, 100 * WEEK + step));
            assert!((usd - 10_700.5).abs() < 1e-6, "{usd}");
        }
    }

    #[tokio::test]
    async fn a_time_without_a_close_price_has_none() {
        struct Says(&'static str);
        #[async_trait::async_trait]
        impl Transport for Says {
            async fn get_text(&self, _: &str, _: &str) -> Result<String> {
                Ok(self.0.into())
            }
        }
        let ask = async |text| {
            CoinPrices::with_transport(Arc::new(Says(text)))
                .bitcoin_at(2_000_000)
                .await
        };
        assert_eq!(ask(r#"{"prices":[]}"#).await.unwrap(), None);
        for (time, usd) in [("0", "5"), ("3000000", "5"), ("2000000", "0"), ("1", "5")] {
            let text = format!(r#"{{"prices":[{{"time":{time},"USD":{usd}}}]}}"#);
            assert_eq!(ask(text.leak()).await.unwrap(), None, "{time} {usd}");
        }
        assert!(ask("<html>").await.is_err());
    }
}
