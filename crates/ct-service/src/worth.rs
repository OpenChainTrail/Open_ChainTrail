//! What a traced payment's coin was worth in dollars when the payment was made (ADR-0164): one
//! price for a trace, asked for by the page once the trace is there. An estimate to read
//! amounts by. No trace, share, lead or check uses it, and a price that is slow, refused or
//! missing leaves the trace as it is.

use std::time::Duration;

use ct_core::{Address, Asset, Chain};
use ct_providers::coin_price::{BitcoinPrice, COIN_PRICE_HOST, CoinPrices};
use ct_providers::{AccountProvider, Network, ProviderError};

use crate::views::{WorthHow, WorthRequest, WorthView};
use crate::{AppService, Result};

/// Longest wait for a price.
const PATIENCE: Duration = Duration::from_secs(25);

/// Which price tells a coin's worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coin {
    Bitcoin,
    /// A coin meant to be worth a dollar.
    Dollar,
    /// The own coin of this chain (a rollup's ether is Ethereum's).
    Own(Chain),
}

fn coin(chain: Chain, contract: Option<&Address>) -> Option<Coin> {
    let own = if chain == Chain::Bitcoin {
        Coin::Bitcoin
    } else if chain == Chain::Tron {
        Coin::Own(Chain::Tron)
    } else {
        Coin::Own(Chain::Ethereum)
    };
    let Some(contract) = contract else {
        return Some(own);
    };
    if Network::of(chain).is_some_and(|n| n.weth9 == Some(contract.as_str())) {
        return Some(own);
    }
    // Every token of that list is USDT or USDC, from its issuer's own contract.
    Asset::well_known(contract).map(|_| Coin::Dollar)
}

/// Dollars as whole millionths; `None` for a price no coin here can have.
fn micros(usd: f64) -> Option<u64> {
    let m = (usd * 1e6).round();
    (1.0..1e15).contains(&m).then_some(m as u64)
}

fn view(usd: f64, how: WorthHow, source: &str) -> Option<WorthView> {
    Some(WorthView {
        usd_micros: micros(usd)?,
        how,
        source: source.into(),
    })
}

async fn bitcoin(
    prices: &CoinPrices,
    time: u64,
) -> std::result::Result<Option<WorthView>, ProviderError> {
    Ok(prices.bitcoin_at(time).await?.and_then(|p| match p {
        BitcoinPrice::Hour { usd, time } => view(usd, WorthHow::Hour { time }, COIN_PRICE_HOST),
        BitcoinPrice::Between { usd, from, to } => {
            view(usd, WorthHow::Between { from, to }, COIN_PRICE_HOST)
        }
    }))
}

async fn own(
    reader: &dyn AccountProvider,
    chain: Chain,
    time: u64,
) -> std::result::Result<Option<WorthView>, ProviderError> {
    let price = reader.prices_at(time).await?.own;
    let pool = if chain == Chain::Tron {
        "SunSwap"
    } else {
        "Uniswap"
    };
    Ok(view(price, WorthHow::Pool { time }, pool))
}

/// The dollar price of `coin` at `time`. `hosts`: those the trace itself was read from; no other
/// one learns of the question about a bitcoin.
async fn read(
    coin: Coin,
    time: u64,
    hosts: &[String],
    prices: &CoinPrices,
    accounts: &[Box<dyn AccountProvider>],
) -> std::result::Result<Option<WorthView>, ProviderError> {
    match coin {
        Coin::Dollar => Ok(view(1.0, WorthHow::Assumed, "")),
        Coin::Bitcoin if hosts.iter().any(|h| h == COIN_PRICE_HOST) => bitcoin(prices, time).await,
        Coin::Bitcoin => Ok(None),
        Coin::Own(chain) => match accounts.iter().find(|p| p.chain() == chain) {
            Some(p) => own(p.as_ref(), chain, time).await,
            None => Ok(None),
        },
    }
}

/// A price that failed or took too long is none: nothing waits for it and nothing says an error.
async fn or_none(
    read: impl Future<Output = std::result::Result<Option<WorthView>, ProviderError>>,
) -> Option<WorthView> {
    match tokio::time::timeout(PATIENCE, read).await {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => {
            tracing::info!(
                "a coin's worth was not read: {}",
                ct_providers::redact_ids(&e.to_string())
            );
            None
        }
        Err(_) => None,
    }
}

impl AppService {
    /// What a trace's coin was worth when the traced payment was made; `None`: not known, or not
    /// asked.
    pub async fn coin_worth(&self, req: WorthRequest) -> Result<Option<WorthView>> {
        let contract = req
            .contract
            .as_deref()
            .map(|c| Address::parse(req.chain, c).map_err(crate::ServiceError::from))
            .transpose()?;
        let Some(coin) = coin(req.chain, contract.as_ref()) else {
            return Ok(None);
        };
        let prices = CoinPrices::new(self.http()?);
        Ok(or_none(read(coin, req.time, &req.hosts, &prices, &self.accounts)).await)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use ct_core::Chain;
    use ct_providers::http::Transport;

    /// Answers every question about a price with one of that hour, and counts them.
    #[derive(Default)]
    struct Hourly(AtomicU32);

    #[async_trait::async_trait]
    impl Transport for Hourly {
        async fn get_text(&self, _: &str, url: &str) -> ct_providers::Result<String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            let time = url.rsplit('=').next().unwrap();
            Ok(format!(r#"{{"prices":[{{"time":{time},"USD":50000.5}}]}}"#))
        }
    }

    #[tokio::test]
    async fn only_a_host_the_trace_was_read_from_is_asked() {
        let asked = Arc::new(Hourly::default());
        let prices = CoinPrices::with_transport(asked.clone());
        let ask = async |hosts: &[&str]| {
            let hosts: Vec<String> = hosts.iter().map(|h| h.to_string()).collect();
            read(Coin::Bitcoin, 1_700_000_000, &hosts, &prices, &[])
                .await
                .unwrap()
        };
        assert_eq!(
            ask(&["blockstream.info", "enterprise.blockstream.info"]).await,
            None
        );
        assert_eq!(ask(&[]).await, None);
        assert_eq!(asked.0.load(Ordering::SeqCst), 0);
        let v = ask(&["blockstream.info", "mempool.space"]).await.unwrap();
        assert_eq!(
            (v.usd_micros, v.source.as_str()),
            (50_000_500_000, "mempool.space")
        );
        assert_eq!(
            v.how,
            WorthHow::Hour {
                time: 1_700_000_000
            }
        );
        assert_eq!(asked.0.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_dollar_coin_is_an_assumption_and_asks_nobody() {
        let asked = Arc::new(Hourly::default());
        let prices = CoinPrices::with_transport(asked.clone());
        let v = read(Coin::Dollar, 1, &["mempool.space".into()], &prices, &[]).await;
        let v = v.unwrap().unwrap();
        assert_eq!(
            (v.usd_micros, v.how, v.source.as_str()),
            (1_000_000, WorthHow::Assumed, "")
        );
        assert_eq!(asked.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_coin_is_told_by_its_contract() {
        let of = |chain, c: &str| coin(chain, Some(&Address::parse(chain, c).unwrap()));
        let own = Some(Coin::Own(Chain::Ethereum));
        assert_eq!(coin(Chain::Bitcoin, None), Some(Coin::Bitcoin));
        assert_eq!(coin(Chain::Tron, None), Some(Coin::Own(Chain::Tron)));
        assert_eq!(coin(Chain::Base, None), own);
        assert_eq!(
            of(
                Chain::Ethereum,
                "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2"
            ),
            own
        );
        assert_eq!(
            of(
                Chain::Ethereum,
                "0xdac17f958d2ee523a2206206994597c13d831ec7"
            ),
            Some(Coin::Dollar)
        );
        assert_eq!(
            of(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            Some(Coin::Dollar)
        );
        // Any other token, whatever it calls itself.
        assert_eq!(
            of(
                Chain::Ethereum,
                "0x000000000000000000000000000000000000dead"
            ),
            None
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_or_slow_price_is_none() {
        struct Fails;
        #[async_trait::async_trait]
        impl Transport for Fails {
            async fn get_text(&self, _: &str, _: &str) -> ct_providers::Result<String> {
                Err(ProviderError::NotFound("price".into()))
            }
        }
        let prices = CoinPrices::with_transport(Arc::new(Fails));
        let hosts = ["mempool.space".to_string()];
        assert_eq!(
            or_none(read(Coin::Bitcoin, 5, &hosts, &prices, &[])).await,
            None
        );
        assert_eq!(or_none(std::future::pending()).await, None);
        // No reader for the chain (no key given).
        let none = read(Coin::Own(Chain::Ethereum), 5, &hosts, &prices, &[]).await;
        assert_eq!(none.unwrap(), None);
    }

    #[test]
    fn a_price_no_coin_can_have_is_none() {
        for usd in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e12] {
            assert_eq!(micros(usd), None, "{usd}");
        }
        assert_eq!(micros(0.25), Some(250_000));
    }
}
