//! A swap service's own list of the swaps it finished, as SideShift publishes it and this
//! project saves it (ADR-0128, ADR-0143). A row is the service's statement: what came in and
//! what went out, to the last digit, without an address or a transaction.

/// One side of a listed swap, in the service's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedCoin {
    pub coin: String,
    pub network: String,
    /// In whole coins, as the service wrote it ("0.0315").
    pub amount: String,
}

impl ListedCoin {
    /// The amount in base units of a coin of `decimals`. `None` where it has more digits after
    /// the point than the coin, or is no amount: it then equals no payment.
    pub fn units(&self, decimals: u8) -> Option<u128> {
        let (whole, part) = self.amount.split_once('.').unwrap_or((&self.amount, ""));
        let part = part.trim_end_matches('0');
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        let zeros = usize::from(decimals).checked_sub(part.len())?;
        if whole.is_empty() || !digits(whole) || !digits(part) {
            return None;
        }
        format!("{whole}{part}{}", "0".repeat(zeros)).parse().ok()
    }
}

/// A finished swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSwap {
    /// When it was ordered, unix seconds.
    pub created: u64,
    pub paid_in: ListedCoin,
    pub paid_out: ListedCoin,
}

/// The swaps saved for a time, and the stretches of time in which none is missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedSwapList {
    pub swaps: Vec<ListedSwap>,
    /// First and last second, unix time: every swap that finished between them is held.
    pub whole: Vec<(u64, u64)>,
}

impl SavedSwapList {
    /// Whether every swap that finished from `from` to `to` is in the list.
    pub fn covers(&self, from: u64, to: u64) -> bool {
        self.whole.iter().any(|(a, b)| *a <= from && to <= *b)
    }

    /// Whether the list was still being saved without a hole at `from` when last read, and that
    /// was before `to`: the swap may be in it soon.
    pub fn still_to_come(&self, from: u64, to: u64) -> bool {
        let last = self.whole.iter().max_by_key(|(_, b)| *b);
        last.is_some_and(|(a, b)| *a <= from && *b < to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(amount: &str, decimals: u8) -> Option<u128> {
        let c = ListedCoin {
            coin: "X".into(),
            network: "x".into(),
            amount: amount.into(),
        };
        c.units(decimals)
    }

    #[test]
    fn an_amount_is_read_to_the_last_digit_or_not_at_all() {
        assert_eq!(units("0.0315", 8), Some(3_150_000));
        assert_eq!(units("100", 6), Some(100_000_000));
        assert_eq!(units("86.50", 1), Some(865));
        assert_eq!(units("0.1", 0), None);
        assert_eq!(units("0.0000001", 6), None);
        for bad in ["", ".5", "-1", "1e5", "1.2.3", "1,5", " 1"] {
            assert_eq!(units(bad, 8), None, "{bad}");
        }
        assert_eq!(units(&"9".repeat(40), 18), None);
    }

    #[test]
    fn a_time_is_covered_only_inside_one_stretch() {
        let list = SavedSwapList {
            swaps: Vec::new(),
            whole: vec![(100, 200), (300, 400)],
        };
        assert!(list.covers(100, 200) && list.covers(310, 320));
        assert!(!list.covers(150, 310) && !list.covers(99, 120));
        assert!(list.still_to_come(350, 450));
        assert!(!list.still_to_come(150, 250) && !list.still_to_come(350, 390));
    }
}
