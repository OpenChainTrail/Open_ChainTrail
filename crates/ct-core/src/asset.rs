//! Assets: a chain's native coin or a token contract on it.

use serde::{Deserialize, Serialize};

use crate::address::Address;
use crate::chain::Chain;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Asset {
    pub chain: Chain,
    pub symbol: String,
    pub decimals: u8,
    /// Token contract; `None` for the native coin.
    pub contract: Option<Address>,
}

impl Asset {
    pub fn native(chain: Chain) -> Asset {
        Asset {
            chain,
            symbol: chain.native_symbol().to_string(),
            decimals: chain.native_decimals(),
            contract: None,
        }
    }

    /// A token as its contract names itself. Whoever deployed the contract wrote the symbol, so what
    /// it hides is written out ([`crate::text::given_name`]): it can neither turn round the text
    /// beside it nor pass for another token.
    pub fn token(chain: Chain, contract: Address, symbol: &str, decimals: u8) -> Asset {
        Asset {
            chain,
            symbol: crate::text::given_name(symbol),
            decimals,
            contract: Some(contract),
        }
    }

    pub fn is_native(&self) -> bool {
        self.contract.is_none()
    }

    /// Tokens the project explicitly targets (see ADR-0003). Contract addresses are the
    /// issuers' official deployments.
    pub fn well_known_tokens() -> Vec<Asset> {
        let t = |chain, addr: &str, sym, dec| {
            Asset::token(
                chain,
                Address::parse(chain, addr).expect("hard-coded address is valid"),
                sym,
                dec,
            )
        };
        vec![
            t(
                Chain::Ethereum,
                "0xdac17f958d2ee523a2206206994597c13d831ec7",
                "USDT",
                6,
            ),
            t(
                Chain::Ethereum,
                "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
                "USDC",
                6,
            ),
            t(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "USDT", 6),
            // Circle's native USDC on the rollups (ADR-0026; not the bridged "USDC.e").
            t(
                Chain::Arbitrum,
                "0xaf88d065e77c8cc2239327c5edb3a432268e5831",
                "USDC",
                6,
            ),
            t(
                Chain::Optimism,
                "0x0b2c639c533813f4aa9d7837caf62653d097ff85",
                "USDC",
                6,
            ),
            t(
                Chain::Base,
                "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913",
                "USDC",
                6,
            ),
        ]
    }

    /// Look up a well-known token by contract.
    pub fn well_known(contract: &Address) -> Option<Asset> {
        Self::well_known_tokens()
            .into_iter()
            .find(|a| a.contract.as_ref() == Some(contract))
    }

    /// The issuer freeze lists of the official tokens on `chain` (ADR-0051): which contract
    /// call says an address is on the list, and which event of the contract put it there.
    pub fn freeze_lists(chain: Chain) -> Vec<FreezeList> {
        Self::well_known_tokens()
            .into_iter()
            .filter(|a| a.chain == chain)
            .filter_map(|asset| {
                let (issuer, call, event) = match asset.symbol.as_str() {
                    // Tether's TetherToken: `mapping(address => bool) public isBlackListed`,
                    // `event AddedBlackList(address _user)` (the address is not indexed).
                    "USDT" => ("Tether", USDT_IS_BLACK_LISTED, USDT_ADDED_BLACK_LIST),
                    // Circle's FiatToken: `isBlacklisted(address)`,
                    // `event Blacklisted(address indexed _account)`.
                    "USDC" => ("Circle", USDC_IS_BLACKLISTED, USDC_BLACKLISTED),
                    _ => return None,
                };
                Some(FreezeList {
                    asset,
                    issuer,
                    call,
                    event,
                })
            })
            .collect()
    }
}

/// `isBlackListed(address)`: USDT on Ethereum and Tron.
pub const USDT_IS_BLACK_LISTED: &str = "e47d6060";
/// `AddedBlackList(address)`.
pub const USDT_ADDED_BLACK_LIST: &str =
    "42e160154868087d6bfdc0ca23d96a1c1cfa32f1b72ba9ba27b69b98a0d819dc";
/// `isBlacklisted(address)`: USDC (Circle's FiatToken).
pub const USDC_IS_BLACKLISTED: &str = "fe575a87";
/// `Blacklisted(address)`.
pub const USDC_BLACKLISTED: &str =
    "ffa4e6181777692565cf28528fc88fd1516ea86b56da075235fa575af6a4b855";

/// Whether an address is on an issuer's freeze list, as read from the token contract (ADR-0051).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeState {
    pub listed: bool,
    /// The block the answer is for; `None`: the node's latest state (Tron).
    pub block: Option<u64>,
    /// For a listed address where the chain answers historic calls: where the list changed
    /// from "not listed" to "listed" (a listing, not necessarily the latest one).
    pub listing: Option<FreezeListing>,
}

/// A block where an address was put on a freeze list, and the transaction that did it when
/// that block's listing event names the address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeListing {
    pub block: u64,
    /// Unix time of the block.
    pub time: Option<i64>,
    pub tx_hash: Option<String>,
}

/// An issuer's freeze list in an official token contract (ADR-0051).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeList {
    pub asset: Asset,
    /// Who keeps the list: "Tether", "Circle".
    pub issuer: &'static str,
    /// The 4-byte selector of the call that answers whether an address is listed (hex, no `0x`).
    pub call: &'static str,
    /// The event (topic 0, hex, no `0x`) the contract emits when it lists an address.
    pub event: &'static str,
}

impl FreezeList {
    /// Whether the listing event's address sits in a topic (indexed) or in the data.
    pub fn event_address_indexed(&self) -> bool {
        self.event == USDC_BLACKLISTED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natives() {
        let btc = Asset::native(Chain::Bitcoin);
        assert_eq!((btc.symbol.as_str(), btc.decimals), ("BTC", 8));
        assert!(btc.is_native());
        assert_eq!(Asset::native(Chain::Ethereum).decimals, 18);
        assert_eq!(Asset::native(Chain::Tron).decimals, 6);
    }

    #[test]
    fn well_known_lookup() {
        let usdt = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
        assert_eq!(Asset::well_known(&usdt).unwrap().symbol, "USDT");
        let usdc = Address::parse(
            Chain::Ethereum,
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
        )
        .unwrap();
        assert_eq!(Asset::well_known(&usdc).unwrap().symbol, "USDC");
    }

    #[test]
    fn a_token_that_hides_characters_in_its_name_shows_them() {
        let at = |s: &str| {
            let c = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
            Asset::token(Chain::Tron, c, s, 6).symbol
        };
        assert_eq!(at("USDT"), "USDT");
        assert_eq!(at("US\u{200B}DT"), "US<U+200B>DT");
        assert_eq!(at("\u{202E}TDSU"), "<U+202E>TDSU");
        // Whatever comes in, an imported case takes it.
        for s in ["a\u{2067}b\nc", &"\u{202E}".repeat(500), &"é".repeat(500)] {
            let shown = at(s);
            assert_eq!(crate::text::hidden_char(&shown), None);
            assert!(
                shown.chars().count() <= crate::text::GIVEN_NAME_MAX + 1,
                "{shown}"
            );
        }
    }

    #[test]
    fn freeze_lists_of_the_official_tokens() {
        let eth = Asset::freeze_lists(Chain::Ethereum);
        let names: Vec<_> = eth
            .iter()
            .map(|f| (f.issuer, f.asset.symbol.as_str(), f.call))
            .collect();
        assert_eq!(
            names,
            [
                ("Tether", "USDT", "e47d6060"),
                ("Circle", "USDC", "fe575a87")
            ]
        );
        assert!(!eth[0].event_address_indexed() && eth[1].event_address_indexed());
        assert_eq!(Asset::freeze_lists(Chain::Tron)[0].issuer, "Tether");
        for c in Chain::ROLLUPS {
            assert_eq!(Asset::freeze_lists(c).len(), 1, "{c:?}: Circle's USDC");
        }
        assert!(Asset::freeze_lists(Chain::Bitcoin).is_empty());
    }
}
