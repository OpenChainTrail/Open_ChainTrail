//! Six chains read only for what the payer's own address got there (ADR-0184, tests 97, 112, 114 and 117): money that arrives is
//! found, and a trace neither starts nor goes on there.

use std::sync::Arc;

use ct_heuristics::own_address::Worth::{self, Bitcoin, Dollar, Ether};
use ct_providers::alchemy::elsewhere::{ArrivedReader, Elsewhere, ElsewhereReader};
use ct_providers::{HttpClient, KeySource};

/// A coin compared there: its contract, what it is called, its decimals and what it is worth by.
pub(super) type Coin = (&'static str, &'static str, u8, Worth);

/// Ether itself, where it is the chain's own coin.
pub(super) const ETHER: Coin = ("", "ETH", 18, Ether);

const BNB: [Coin; 5] = [
    (
        "0x55d398326f99059ff775485246999027b3197955",
        "USDT",
        18,
        Dollar,
    ),
    (
        "0x8ac76a51cc950d9822d68b83fe1ad97b32cd580d",
        "USDC",
        18,
        Dollar,
    ),
    (
        "0x1af3f329e8be154074d8769d1ffa4ee058b1dbc3",
        "DAI",
        18,
        Dollar,
    ),
    (
        "0x2170ed0880ac9a755fd29b2688956bd959f933f8",
        "ETH",
        18,
        Ether,
    ),
    (
        "0x7130d2a12b9bcbfae4f2634d864a1ee1ce3ead9c",
        "BTCB",
        18,
        Bitcoin,
    ),
];
const POLYGON: [Coin; 6] = [
    (
        "0x3c499c542cef5e3811e1192ce70d8cc03d5c3359",
        "USDC",
        6,
        Dollar,
    ),
    (
        "0x2791bca1f2de4661ed88a30c99a7a9449aa84174",
        "USDC.e",
        6,
        Dollar,
    ),
    (
        "0xc2132d05d31c914a87c6611c10748aeb04b58e8f",
        "USDT",
        6,
        Dollar,
    ),
    (
        "0x8f3cf7ad23cd3cadbd9735aff958023239c6a063",
        "DAI",
        18,
        Dollar,
    ),
    (
        "0x7ceb23fd6bc0add59e62ac25578270cff1b9f619",
        "WETH",
        18,
        Ether,
    ),
    (
        "0x1bfd67037b42cf73acf2047067bd4f2c47d9bfd6",
        "WBTC",
        8,
        Bitcoin,
    ),
];
const AVALANCHE: [Coin; 8] = [
    (
        "0xb97ef9ef8734c71904d8002f8b6bc66dd9c48a6e",
        "USDC",
        6,
        Dollar,
    ),
    (
        "0xa7d7079b0fead91f3e65f86e8915cb59c1a4c664",
        "USDC.e",
        6,
        Dollar,
    ),
    (
        "0x9702230a8ea53601f5cd2dc00fdbc13d4df4a8c7",
        "USDT",
        6,
        Dollar,
    ),
    (
        "0xc7198437980c041c805a1edcba50c1ce5db95118",
        "USDT.e",
        6,
        Dollar,
    ),
    (
        "0xd586e7f844cea2f87f50152665bcbc2c279d8d70",
        "DAI.e",
        18,
        Dollar,
    ),
    (
        "0x49d5c2bdffac6ce2bfdb6640f4f80f226bc10bab",
        "WETH.e",
        18,
        Ether,
    ),
    (
        "0x152b9d0fdc40c096757f570a51e494bd4b943e50",
        "BTC.b",
        8,
        Bitcoin,
    ),
    (
        "0x50b7545627a5162f82a992c33b87adc75187b218",
        "WBTC.e",
        8,
        Bitcoin,
    ),
];
const LINEA: [Coin; 5] = [
    (
        "0x176211869ca2b568f2a7d4ee941e073a821ee1ff",
        "USDC",
        6,
        Dollar,
    ),
    (
        "0xa219439258ca9da29e9cc4ce5596924745e12b93",
        "USDT",
        6,
        Dollar,
    ),
    (
        "0x4af15ec2a0bd43db75dd04e62faa3b8ef36b00d5",
        "DAI",
        18,
        Dollar,
    ),
    (
        "0xe5d7c2a44ffddf6b295a15c148167daaaf5cf34f",
        "WETH",
        18,
        Ether,
    ),
    (
        "0x3aab2285ddcddad8edf438c1bab47e1a9d05a9b4",
        "WBTC",
        8,
        Bitcoin,
    ),
];

const UNICHAIN: [Coin; 4] = [
    (
        "0x078d782b760474a361dda0af3839290b0ef57ad6",
        "USDC",
        6,
        Dollar,
    ),
    (
        "0x9151434b16b9763660705744891fa906f660ecc5",
        "USDT0",
        6,
        Dollar,
    ),
    (
        "0x4200000000000000000000000000000000000006",
        "WETH",
        18,
        Ether,
    ),
    (
        "0x0555e30da8f98308edb960aa94c0db47230d2b9c",
        "WBTC",
        8,
        Bitcoin,
    ),
];

const SCROLL: [Coin; 3] = [
    (
        "0x06efdbff2a14a7c8e15944d1f4a48f9f95f663a4",
        "USDC",
        6,
        Dollar,
    ),
    (
        "0xf55bec9cafdbe8730f096aa55dad6d22d44099df",
        "USDT",
        6,
        Dollar,
    ),
    (
        "0x5300000000000000000000000000000000000004",
        "WETH",
        18,
        Ether,
    ),
];

const CHAINS: [(Elsewhere, &[Coin]); 6] = [
    (
        Elsewhere {
            name: "BNB Chain",
            host: "bnb-mainnet.g.alchemy.com",
            ether: false,
        },
        &BNB,
    ),
    (
        Elsewhere {
            name: "Polygon",
            host: "polygon-mainnet.g.alchemy.com",
            ether: false,
        },
        &POLYGON,
    ),
    (
        Elsewhere {
            name: "Avalanche",
            host: "avax-mainnet.g.alchemy.com",
            ether: false,
        },
        &AVALANCHE,
    ),
    (
        Elsewhere {
            name: "Linea",
            host: "linea-mainnet.g.alchemy.com",
            ether: true,
        },
        &LINEA,
    ),
    (
        Elsewhere {
            name: "Unichain",
            host: "unichain-mainnet.g.alchemy.com",
            ether: true,
        },
        &UNICHAIN,
    ),
    (
        Elsewhere {
            name: "Scroll",
            host: "scroll-mainnet.g.alchemy.com",
            ether: true,
        },
        &SCROLL,
    ),
];

/// One of them with its reader.
pub(crate) struct Further {
    pub(super) name: &'static str,
    pub(super) coins: &'static [Coin],
    pub(super) reader: Box<dyn ArrivedReader>,
}

impl Further {
    /// All six, read with the key that reads Ethereum.
    pub(crate) fn all(http: &HttpClient, key: &KeySource) -> Vec<Further> {
        Self::each(|of| Box::new(ElsewhereReader::new(of, Arc::clone(key), http.clone())))
    }

    pub(super) fn each(reader: impl Fn(Elsewhere) -> Box<dyn ArrivedReader>) -> Vec<Further> {
        CHAINS
            .iter()
            .map(|(of, coins)| Further {
                name: of.name,
                coins,
                reader: reader(*of),
            })
            .collect()
    }

    pub(super) fn tokens(&self) -> Vec<&'static str> {
        self.coins.iter().map(|c| c.0).collect()
    }

    /// The coin of this contract (`None`: ether).
    pub(super) fn coin(&self, contract: Option<&str>) -> Option<Coin> {
        let Some(contract) = contract else {
            return Some(ETHER);
        };
        self.coins.iter().find(|c| c.0 == contract).copied()
    }
}
