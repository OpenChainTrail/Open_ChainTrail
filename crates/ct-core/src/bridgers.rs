//! The note a Bitcoin payment into Bridgers, a swap service, carries, and the one its payments out carry
//! (ADR-0147, TRACING.md §4.12).
//!
//! Every payment to one of the service's two Bitcoin wallets holds `<id>:to:<coin>:<address>` in an
//! `OP_RETURN` output: which coin is wanted and the address to pay it to. Every Bitcoin payment out holds
//! `from:<amount><coin>:<address>`: what was paid in for it, and the address that paid. Both are data of the
//! Bitcoin ledger. The id is a few characters that come again and again: it tells no two payments apart.

use crate::{Address, Chain};

mod order;
pub use order::{BRIDGERS_TRON, BridgersOrder, bridgers_order, bridgers_order_payers};

/// The service's name.
pub const BRIDGERS: &str = "Bridgers";
/// The Bitcoin wallets it is paid at.
pub const BRIDGERS_PAID_AT: [&str; 2] = [
    "bc1qjn7e2xk99m4g4d4j3hszxqfh4uk585jq5m6dt7",
    "bc1q0fycgp9sta5a2m9weh4y4nc8u257l33p5tzykc",
];
/// The Bitcoin wallet it pays from.
pub const BRIDGERS_PAYS_FROM: &str = "bc1q8kaht9suldvmhpn9vcmtepsh53ne9q4fdcjrhy";

/// The wallet it pays out of on an account chain, where that was tested.
pub fn bridgers_payer(chain: Chain) -> Option<&'static str> {
    match chain {
        Chain::Ethereum => Some("0xc1d13492285eb664951e201bf7c80c7c6318a1b5"),
        Chain::Tron => Some("TJ4KeiGTvTX4wRUgLARiwr8rGLaurmVkdZ"),
        _ => None,
    }
}

/// A coin as the service's notes write it: `USDT(TRON)`, `USDC`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgersCoin {
    pub symbol: String,
    /// The chain it is on, where this app reads it.
    pub chain: Option<Chain>,
    pub chain_name: String,
    /// The coin on that chain, where the rule was tested on it: its contract (`None`: the chain's own coin)
    /// and its decimals.
    pub tested: Option<(Option<&'static str>, u8)>,
}

/// What a payment's note says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgersNote {
    /// On a payment into the service: pay this coin to this address.
    To { coin: BridgersCoin, address: String },
    /// On a payment out of it: made for this amount of this coin, paid in by this address.
    From {
        /// The amount as written, a decimal number.
        amount: String,
        coin: BridgersCoin,
        address: String,
    },
}

/// The longest coin name and address taken from a note.
const COIN_LONGEST: usize = 40;
const ADDRESS_LONGEST: usize = 120;

fn coin(text: &str) -> Option<BridgersCoin> {
    let plain = |s: &str, more: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    let (symbol, network) = match text.split_once('(') {
        Some((s, rest)) => (s, Some(rest.strip_suffix(')')?)),
        None => (text, None),
    };
    if text.len() > COIN_LONGEST
        || !plain(symbol, "._-$+")
        || !network.is_none_or(|n| plain(n, " ._-"))
    {
        return None;
    }
    let (chain, chain_name) = match (network, symbol) {
        (Some("ERC20"), _) | (None, "ETH" | "USDC") => (Some(Chain::Ethereum), ""),
        (Some("TRON"), _) | (None, "TRX") => (Some(Chain::Tron), ""),
        (Some("ARB"), _) => (Some(Chain::Arbitrum), ""),
        (Some("BASE"), _) => (Some(Chain::Base), ""),
        (None, "BTC") => (Some(Chain::Bitcoin), ""),
        (Some("BSC"), _) => (None, "BNB Smart Chain"),
        (Some("SOL"), _) | (None, "SOL") => (None, "Solana"),
        (Some("POL"), _) => (None, "Polygon"),
        (Some("C-Chain"), _) => (None, "Avalanche"),
        (Some("LINEA"), _) => (None, "Linea"),
        (Some(other), _) => (None, other),
        (None, "LTC") => (None, "Litecoin"),
        (None, "XRP") => (None, "the XRP Ledger"),
        (None, "DOGE") => (None, "Dogecoin"),
        (None, "BCH") => (None, "Bitcoin Cash"),
        (None, "SUI") => (None, "Sui"),
        (None, "TON") => (None, "TON"),
        (None, _) => (None, "a chain the note does not name"),
    };
    let tested = match (symbol, chain) {
        ("USDT", Some(Chain::Tron)) => Some((Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"), 6)),
        ("USDT", Some(Chain::Ethereum)) => {
            Some((Some("0xdac17f958d2ee523a2206206994597c13d831ec7"), 6))
        }
        ("USDC", Some(Chain::Ethereum)) => {
            Some((Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"), 6))
        }
        ("ETH", Some(Chain::Ethereum)) => Some((None, 18)),
        _ => None,
    };
    Some(BridgersCoin {
        symbol: symbol.to_string(),
        chain_name: chain.map_or(chain_name, |c| c.display_name()).to_string(),
        chain,
        tested,
    })
}

/// The address a note names, kept only if it can be one: of the chain, where this app reads that chain.
fn named(text: &str, coin: &BridgersCoin) -> Option<String> {
    let could_be = (4..=ADDRESS_LONGEST).contains(&text.len())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":_-.".contains(c));
    let of_chain = coin.chain.is_none_or(|c| Address::parse(c, text).is_ok());
    (could_be && of_chain).then(|| text.to_string())
}

/// The one coin known whose name starts with a digit, which would read as the amount's last.
const DIGIT_COIN: &str = "1INCH";

/// A payment's note taken apart; `None` for any other text.
pub fn bridgers_note(memo: &str) -> Option<BridgersNote> {
    if let Some(rest) = memo.strip_prefix("from:") {
        let (what, address) = rest.split_once(':')?;
        let digits = what
            .find(DIGIT_COIN)
            .or_else(|| what.find(|c: char| !c.is_ascii_digit() && c != '.'))
            .unwrap_or(what.len());
        let (amount, name) = what.split_at(digits);
        let number = amount.starts_with(|c: char| c.is_ascii_digit())
            && amount.ends_with(|c: char| c.is_ascii_digit())
            && amount.matches('.').count() <= 1
            && amount.chars().any(|c| ('1'..='9').contains(&c));
        let coin = coin(name).filter(|_| number)?;
        return Some(BridgersNote::From {
            address: named(address, &coin)?,
            amount: amount.to_string(),
            coin,
        });
    }
    let (_, rest) = memo.split_once(":to:")?;
    let (name, address) = rest.split_once(':')?;
    let coin = coin(name)?;
    Some(BridgersNote::To {
        address: named(address, &coin)?,
        coin,
    })
}

/// A decimal number in base units of a coin with `decimals`; further digits are left out. `None` where it is
/// no such number or too large.
pub fn decimal_units(text: &str, decimals: u8) -> Option<u128> {
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(part) {
        return None;
    }
    let places = usize::from(decimals);
    let part = &part[..part.len().min(places)];
    format!("{whole}{part:0<places$}").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up ids and addresses; the forms are those of real notes.
    const TRON: &str = "TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW";
    const EVM: &str = "0x00000000000000000000000000000000000000aa";

    #[test]
    fn a_payment_in_names_the_coin_and_the_address() {
        let Some(BridgersNote::To { coin, address }) =
            bridgers_note(&format!("aB3:to:USDT(TRON):{TRON}"))
        else {
            panic!()
        };
        assert_eq!(
            (coin.symbol.as_str(), coin.chain),
            ("USDT", Some(Chain::Tron))
        );
        assert_eq!(address, TRON);
        assert_eq!(coin.tested.map(|t| t.1), Some(6));
        for (name, chain, chain_name, tested) in [
            ("USDC", Some(Chain::Ethereum), "Ethereum", true),
            ("USDT(ERC20)", Some(Chain::Ethereum), "Ethereum", true),
            ("ETH", Some(Chain::Ethereum), "Ethereum", true),
            ("DAI(ERC20)", Some(Chain::Ethereum), "Ethereum", false),
            ("USDC(ARB)", Some(Chain::Arbitrum), "Arbitrum One", false),
            ("ETH(BASE)", Some(Chain::Base), "Base", false),
            ("USDT(BSC)", None, "BNB Smart Chain", false),
            ("USDT(C-Chain)", None, "Avalanche", false),
            ("ETH(Robinhood)", None, "Robinhood", false),
            ("LINK", None, "a chain the note does not name", false),
        ] {
            let Some(BridgersNote::To { coin, .. }) = bridgers_note(&format!("x1:to:{name}:{EVM}"))
            else {
                panic!("{name}")
            };
            assert_eq!((coin.chain, coin.chain_name.as_str()), (chain, chain_name));
            assert_eq!(coin.tested.is_some(), tested, "{name}");
        }
    }

    #[test]
    fn addresses_of_other_chains_are_kept_as_written() {
        for (name, address) in [
            (
                "BCH",
                "bitcoincash:qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq",
            ),
            (
                "USDT(TON)",
                "UQAA_a-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            ),
        ] {
            let note = bridgers_note(&format!("q:to:{name}:{address}"));
            assert!(
                matches!(&note, Some(BridgersNote::To { address: a, .. }) if a == address),
                "{note:?}"
            );
        }
    }

    #[test]
    fn a_payment_out_names_what_was_paid_in_and_by_whom() {
        let Some(BridgersNote::From {
            amount,
            coin,
            address,
        }) = bridgers_note(&format!("from:4100.811149USDT(TRON):{TRON}"))
        else {
            panic!()
        };
        assert_eq!((amount.as_str(), address.as_str()), ("4100.811149", TRON));
        assert_eq!(coin.chain, Some(Chain::Tron));
        assert_eq!(decimal_units(&amount, 6), Some(4_100_811_149));
        assert!(bridgers_note(&format!("from:0.0222ETH:{EVM}")).is_some());
        // A coin whose name starts with a digit: 100 of 1INCH, not 1001 of INCH.
        for (paid, want) in [("100", "100"), ("0.5", "0.5")] {
            let Some(BridgersNote::From { amount, coin, .. }) =
                bridgers_note(&format!("from:{paid}1INCH(ERC20):{EVM}"))
            else {
                panic!("{paid}")
            };
            assert_eq!((amount.as_str(), coin.symbol.as_str()), (want, "1INCH"));
        }
        assert_eq!(bridgers_note(&format!("from:1INCH(ERC20):{EVM}")), None);
    }

    #[test]
    fn any_other_text_is_no_note() {
        for memo in [
            "",
            "=:e:0x445eED1Ac16c0669c182fF2174E37cea7A069e65",
            "x:to:USDT(TRON)",
            "x:to::TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
            "x:to:USDT(TRON:TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
            // Not an address of the chain it is said to be on.
            "x:to:USDT(TRON):0x00000000000000000000000000000000000000aa",
            "x:to:USDT(BSC):0x<b>",
            "from:USDT(TRON):TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
            "from:1.2.3USDT(TRON):TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
            "from:0USDT(TRON):TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
            "from:5.USDT(TRON):TJCnKsPa7y5okkXvQAidZBzqx3QyQ6sxMW",
        ] {
            assert_eq!(bridgers_note(memo), None, "{memo}");
        }
    }

    #[test]
    fn decimals_as_base_units() {
        assert_eq!(decimal_units("108", 6), Some(108_000_000));
        assert_eq!(decimal_units("0.1234567", 6), Some(123_456));
        assert_eq!(decimal_units("5", 0), Some(5));
        for not in [
            "",
            ".5",
            "1e3",
            "-1",
            "99999999999999999999999999999999999999",
        ] {
            assert_eq!(decimal_units(not, 18), None, "{not}");
        }
    }
}
