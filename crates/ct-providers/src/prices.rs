//! What a chain's coin was worth in dollars at a time, read from the ledger itself: the price a
//! pool of a decentralised exchange stood at (ADR-0134). No price service is asked, so nobody
//! new learns of a lookup. An estimate for matching payments by their worth, within about 0.05%
//! of the market on the days it was compared. A page may show it beside a payment as an estimate
//! (ADR-0164); it is never part of a trace's amounts.

use crate::error::{ProviderError, Result};

/// Dollars a coin was worth at a time.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prices {
    /// The chain's own coin.
    pub own: f64,
    /// Bitcoin, where the chain has a pool for it (Ethereum).
    pub bitcoin: Option<f64>,
}

/// The price of a pool's first coin in its second, from the square root its contract keeps
/// (times 2^96), `apart` being the decimals of the first less those of the second.
pub(crate) fn of_root(root: f64, apart: i32) -> Option<f64> {
    let price = (root / 2f64.powi(96)).powi(2) * 10f64.powi(apart);
    (price.is_finite() && price > 0.0).then_some(price)
}

/// A 32-byte word of a contract's answer as a number, no more exact than an estimate needs.
pub(crate) fn word(hex: &str) -> Option<f64> {
    let digits = hex.strip_prefix("0x")?.get(..64)?;
    digits
        .chars()
        .try_fold(0.0, |n, c| Some(n * 16.0 + f64::from(c.to_digit(16)?)))
}

pub(crate) fn unsupported(name: &str) -> ProviderError {
    ProviderError::Unsupported(format!("{name} does not say what a coin was worth"))
}

/// A price as read, or an error naming the source.
pub(crate) fn read(name: &str, price: Option<f64>) -> Result<f64> {
    price.ok_or_else(|| ProviderError::BadResponse {
        source_name: name.to_string(),
        detail: "a pool's answer without a price".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_the_square_of_the_root() {
        // A root of 2 (times 2^96), both coins of the same decimals; then 18 against 6.
        let two = 2f64.powi(97);
        assert_eq!(of_root(two, 0), Some(4.0));
        assert_eq!(of_root(two, 12), Some(4e12));
        assert_eq!(of_root(0.0, 0), None, "an empty pool has no price");
        assert_eq!(of_root(f64::NAN, 0), None);
    }

    #[test]
    fn a_word_is_read_from_the_start_of_an_answer() {
        let answer = format!("0x{:064x}{}", 1u128 << 100, "f".repeat(64));
        assert_eq!(word(&answer), Some(2f64.powi(100)));
        assert_eq!(word("0x"), None);
        assert_eq!(word(&"1".repeat(66)), None);
        assert_eq!(word(&format!("0x{}", "z".repeat(64))), None);
    }
}
