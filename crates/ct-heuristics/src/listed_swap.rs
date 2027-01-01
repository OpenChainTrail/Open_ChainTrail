//! A payment into SideShift, found in the service's own public list of finished swaps by its
//! exact amount (`docs/TRACING.md` §4.11, ADR-0143).
//!
//! The list states each swap's two amounts to the last digit and when it was ordered, without an
//! address or a transaction. A payment into the service is taken for the one row with exactly
//! its amount (on Tron up to two base units more, which lay at the address before), in its coin,
//! ordered around that time; where two rows fit, for none. What came
//! out is then the row's statement, and on a chain this app reads, the one payment of exactly
//! that amount from the service's wallet soon after. That the row is this payment's is an
//! inference, however exact the amounts: "possibly", Medium, and never a step of a trace.

use ct_core::{Address, Asset, Chain, Confidence, ListedCoin, ListedSwap, SavedSwapList};

/// The heuristic's id in claims.
pub const PAYOUT_LISTED_HEURISTIC: &str = "service.payout_listed";
/// The row and the payments are records; that they belong together is not recorded.
pub const PAYOUT_LISTED_CONFIDENCE: Confidence = Confidence::Medium;
/// Seconds before a deposit's block in which its swap may have been ordered: a customer orders,
/// then pays, and a bitcoin payment waits for its block.
pub const PAYOUT_LISTED_BEFORE: u64 = 7_200;
/// Seconds after it: the service notes some swaps only when the coins are there.
pub const PAYOUT_LISTED_AFTER: u64 = 900;
/// Seconds after a deposit by which its swap has finished: only where the list is held without a
/// hole from the deposit up to here is anything read from it.
pub const PAYOUT_LISTED_DONE: u64 = 3_600;
/// Seconds after the deposit, or after the order where that is later, in which the service's
/// payment of the listed amount is looked for.
pub const PAYOUT_LISTED_PAID_WITHIN: u64 = 7_200;
/// Seconds before the deposit that payment may lie: two chains' clocks do not agree.
pub const PAYOUT_LISTED_CLOCKS: u64 = 60;
/// Base units a Tron row's amount may lie above the payment: there the list counts what the
/// address given holds, and the service leaves one unit behind when it empties one, while
/// strangers send others. Every row within it counts, so two are still no answer.
pub const PAYOUT_LISTED_TRON_OVER: u128 = 2;

/// A coin as the list writes it, and what it is on its chain.
struct Coin {
    coin: &'static str,
    network: &'static str,
    chain: Chain,
    contract: Option<&'static str>,
}

const fn coin(
    coin: &'static str,
    network: &'static str,
    chain: Chain,
    contract: Option<&'static str>,
) -> Coin {
    Coin {
        coin,
        network,
        chain,
        contract,
    }
}

/// The coins of the list that this app reads the payments of.
static COINS: [Coin; 13] = [
    coin("BTC", "bitcoin", Chain::Bitcoin, None),
    coin("ETH", "ethereum", Chain::Ethereum, None),
    coin(
        "USDT",
        "ethereum",
        Chain::Ethereum,
        Some("0xdac17f958d2ee523a2206206994597c13d831ec7"),
    ),
    coin(
        "USDC",
        "ethereum",
        Chain::Ethereum,
        Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"),
    ),
    coin(
        "DAI",
        "ethereum",
        Chain::Ethereum,
        Some("0x6b175474e89094c44da98b954eedeac495271d0f"),
    ),
    coin("TRX", "tron", Chain::Tron, None),
    coin(
        "USDT",
        "tron",
        Chain::Tron,
        Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
    ),
    coin("ETH", "base", Chain::Base, None),
    coin(
        "USDC",
        "base",
        Chain::Base,
        Some("0x833589fcd6edb6e08f4c7c32d4f71b54bda02913"),
    ),
    coin("ETH", "arbitrum", Chain::Arbitrum, None),
    coin(
        "USDC",
        "arbitrum",
        Chain::Arbitrum,
        Some("0xaf88d065e77c8cc2239327c5edb3a432268e5831"),
    ),
    coin("ETH", "optimism", Chain::Optimism, None),
    coin(
        "USDC",
        "optimism",
        Chain::Optimism,
        Some("0x0b2c639c533813f4aa9d7837caf62653d097ff85"),
    ),
];

/// Whether the list can hold swaps of this coin under a name known here.
pub fn is_listed(chain: Chain, contract: Option<&Address>) -> bool {
    named(chain, contract).is_some()
}

fn named(chain: Chain, contract: Option<&Address>) -> Option<&'static Coin> {
    let contract = contract.map(Address::as_str);
    COINS
        .iter()
        .find(|c| c.chain == chain && c.contract == contract)
}

/// The chain and the token's contract (`None`: the chain's own coin) of a coin of the list.
/// `None`: not a coin whose payments this app reads.
pub fn listed_coin(of: &ListedCoin) -> Option<(Chain, Option<Address>)> {
    let c = COINS
        .iter()
        .find(|c| c.coin == of.coin && c.network == of.network)?;
    let contract = match c.contract {
        Some(a) => Some(Address::parse(c.chain, a).ok()?),
        None => None,
    };
    Some((c.chain, contract))
}

/// Base units the listed amount paid in lies above a payment of `amount`: 0 except on Tron.
/// `None`: another coin, or an amount that is not this payment's.
pub fn listed_over(of: &ListedCoin, asset: &Asset, amount: u128) -> Option<u128> {
    let c = named(asset.chain, asset.contract.as_ref())?;
    if (c.coin, c.network) != (of.coin.as_str(), of.network.as_str()) {
        return None;
    }
    let most = match asset.chain {
        Chain::Tron => PAYOUT_LISTED_TRON_OVER,
        _ => 0,
    };
    let over = of.units(asset.decimals)?.checked_sub(amount)?;
    (over <= most).then_some(over)
}

/// Whether the list says exactly `amount` base units of this coin.
fn says(of: &ListedCoin, asset: &Asset, amount: u128) -> bool {
    named(asset.chain, asset.contract.as_ref()).is_some_and(|c| {
        (c.coin, c.network) == (of.coin.as_str(), of.network.as_str())
            && of.units(asset.decimals) == Some(amount)
    })
}

/// What the list says of a payment into the service.
#[derive(Debug, Clone, PartialEq)]
pub enum InList<'a> {
    /// One swap of this amount around that time ([`listed_over`]).
    One(&'a ListedSwap),
    /// This many: which one it is cannot be told.
    Several(usize),
    /// None, though none is missing from the list for that time.
    None,
    /// The list is not held without a hole for that time. `soon`: it is still being saved and may
    /// be later.
    NotHeld { soon: bool },
}

/// Looks a payment of `amount` base units, made at `time`, up in the list.
pub fn in_list<'a>(list: &'a SavedSwapList, asset: &Asset, amount: u128, time: u64) -> InList<'a> {
    let done = time.saturating_add(PAYOUT_LISTED_DONE);
    if !list.covers(time, done) {
        return InList::NotHeld {
            soon: list.still_to_come(time, done),
        };
    }
    let mut fit = around(list, time).filter(|s| listed_over(&s.paid_in, asset, amount).is_some());
    match (fit.next(), fit.count()) {
        (None, _) => InList::None,
        (Some(s), 0) => InList::One(s),
        (Some(_), more) => InList::Several(more + 1),
    }
}

/// The swaps that may have been ordered for a payment made at `time`.
fn around(list: &SavedSwapList, time: u64) -> impl Iterator<Item = &ListedSwap> {
    let first = time.saturating_sub(PAYOUT_LISTED_BEFORE);
    let last = time.saturating_add(PAYOUT_LISTED_AFTER);
    let swaps = list.swaps.iter();
    swaps.filter(move |s| (first..=last).contains(&s.created))
}

/// Whether the list gives a payment out of `paid` base units another payment in than one of
/// `amount` made at `time`: then it was not made for that one.
pub fn made_for_another(
    list: &SavedSwapList,
    (asset, amount, time): (&Asset, u128, u64),
    (paid_asset, paid): (&Asset, u128),
) -> bool {
    let mut its = around(list, time)
        .filter(|s| says(&s.paid_out, paid_asset, paid))
        .peekable();
    its.peek().is_some() && its.all(|s| listed_over(&s.paid_in, asset, amount).is_none())
}

/// The first and last second the service's payment for the listed swap is looked for in.
pub fn paid_between(swap: &ListedSwap, time: u64) -> (u64, u64) {
    let last = time.max(swap.created);
    (
        time.saturating_sub(PAYOUT_LISTED_CLOCKS),
        last.saturating_add(PAYOUT_LISTED_PAID_WITHIN),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u64 = 1_798_200_000;

    fn side(coin: &str, network: &str, amount: &str) -> ListedCoin {
        ListedCoin {
            coin: coin.into(),
            network: network.into(),
            amount: amount.into(),
        }
    }

    fn swap(created: u64, amount: &str, out: &str) -> ListedSwap {
        ListedSwap {
            created,
            paid_in: side("ETH", "ethereum", amount),
            paid_out: side("USDT", "tron", out),
        }
    }

    fn list(swaps: Vec<ListedSwap>) -> SavedSwapList {
        SavedSwapList {
            swaps,
            whole: vec![(T - 9_000, T + PAYOUT_LISTED_DONE)],
        }
    }

    fn ether() -> Asset {
        Asset::native(Chain::Ethereum)
    }

    fn usdt() -> Asset {
        let c = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
        Asset::token(Chain::Tron, c, "USDT", 6)
    }

    fn usdt_ethereum() -> Asset {
        let c = Address::parse(
            Chain::Ethereum,
            "0xdac17f958d2ee523a2206206994597c13d831ec7",
        )
        .unwrap();
        Asset::token(Chain::Ethereum, c, "USDT", 6)
    }

    const AMOUNT: u128 = 962_453_353_154_306_900;
    const TEXT: &str = "0.9624533531543069";

    #[test]
    fn is_listed_recognizes_listed_and_unlisted_coins() {
        assert!(is_listed(Chain::Bitcoin, None));
        let unlisted = Address::parse(
            Chain::Ethereum,
            "0x0000000000000000000000000000000000000001",
        )
        .unwrap();
        assert!(!is_listed(Chain::Ethereum, Some(&unlisted)));
    }

    #[test]
    fn one_row_of_exactly_the_amount_around_the_time_is_taken() {
        let l = list(vec![
            swap(T - 60, TEXT, "1436.546048"),
            swap(T - 60, "0.9624533531543068", "1"),
        ]);
        assert_eq!(in_list(&l, &ether(), AMOUNT, T), InList::One(&l.swaps[0]));
        assert_eq!(in_list(&l, &ether(), AMOUNT + 1, T), InList::None);
        // The same number of another coin is another payment.
        let arbitrum = Asset::native(Chain::Arbitrum);
        assert_eq!(in_list(&l, &arbitrum, AMOUNT, T), InList::None);
    }

    #[test]
    fn two_rows_of_the_amount_or_one_of_another_time_are_not() {
        let edge = [T - PAYOUT_LISTED_BEFORE, T + PAYOUT_LISTED_AFTER];
        let l = list(edge.map(|t| swap(t, TEXT, "5")).to_vec());
        assert_eq!(in_list(&l, &ether(), AMOUNT, T), InList::Several(2));
        let l = list(vec![
            swap(edge[0] - 1, TEXT, "5"),
            swap(edge[1] + 1, TEXT, "5"),
        ]);
        assert_eq!(in_list(&l, &ether(), AMOUNT, T), InList::None);
    }

    #[test]
    fn on_tron_the_list_counts_what_lay_at_the_address() {
        let row = |amount: &str| ListedSwap {
            created: T,
            paid_in: side("USDT", "tron", amount),
            paid_out: side("USDC", "tron", "99"),
        };
        let l = list(vec![row("100.000002")]);
        let at = |l: &SavedSwapList, amount| match in_list(l, &usdt(), amount, T) {
            InList::One(s) => listed_over(&s.paid_in, &usdt(), amount),
            _ => None,
        };
        assert_eq!(at(&l, 100_000_002), Some(0));
        assert_eq!(at(&l, 100_000_000), Some(2));
        assert_eq!(at(&l, 99_999_999), None);
        // Never less than was paid.
        assert_eq!(at(&l, 100_000_003), None);
        // The exact row may be a stranger's and the other one this payment's: no answer.
        let both = list(vec![row("100"), row("100.000001")]);
        assert_eq!(in_list(&both, &usdt(), 100_000_000, T), InList::Several(2));
        // The payout listed for this very payment is not another one's.
        let l = list(vec![ListedSwap {
            created: T,
            paid_in: side("USDT", "tron", "100.000001"),
            paid_out: side("ETH", "ethereum", "0.03"),
        }]);
        let out = (&ether(), 30_000_000_000_000_000);
        assert!(!made_for_another(&l, (&usdt(), 100_000_000, T), out));
        assert!(made_for_another(&l, (&usdt(), 100_000_002, T), out));
    }

    #[test]
    fn a_list_with_a_hole_at_that_time_says_nothing() {
        let mut l = list(vec![swap(T, TEXT, "5")]);
        let at = |l: &SavedSwapList| match in_list(l, &ether(), AMOUNT, T) {
            InList::NotHeld { soon } => Some(soon),
            _ => None,
        };
        assert_eq!(at(&l), None);
        l.whole = vec![(T - 100, T + PAYOUT_LISTED_DONE - 1)];
        assert_eq!(at(&l), Some(true));
        l.whole.push((T + 2_000, T + 9_000));
        assert_eq!(at(&l), Some(false));
        l.whole = vec![(T + 1, T + 9_000)];
        assert_eq!(at(&l), Some(false));
    }

    #[test]
    fn a_payment_out_listed_for_another_deposit_was_not_made_for_this_one() {
        let paid = (&usdt(), 5_000_000);
        let this = |amount| (ether(), amount, T);
        let l = list(vec![swap(T, TEXT, "5"), swap(T, "2", "6")]);
        let says = |a: u128, paid| {
            let (asset, amount, time) = this(a);
            made_for_another(&l, (&asset, amount, time), paid)
        };
        assert!(!says(AMOUNT, paid));
        assert!(says(AMOUNT + 1, paid));
        // Not in the list at all: nothing is said against it.
        assert!(!says(AMOUNT, (&usdt(), 7_000_000)));
    }

    #[test]
    fn payout_coin_and_amount_must_match_the_list() {
        let l = list(vec![swap(T, TEXT, "5")]);
        let not_this_payment = (&ether(), AMOUNT + 1, T);
        assert!(!made_for_another(
            &l,
            not_this_payment,
            (&usdt(), 5_000_001)
        ));
        assert!(!made_for_another(
            &l,
            not_this_payment,
            (&usdt_ethereum(), 5_000_000)
        ));
    }

    #[test]
    fn paid_between_uses_the_order_or_payment_time_and_saturates_at_zero() {
        let before = swap(T - 3_600, TEXT, "5");
        assert_eq!(
            paid_between(&before, T),
            (
                T.saturating_sub(PAYOUT_LISTED_CLOCKS),
                T.saturating_add(PAYOUT_LISTED_PAID_WITHIN)
            )
        );

        let after = swap(T + 3_600, TEXT, "5");
        assert_eq!(
            paid_between(&after, T),
            (
                T.saturating_sub(PAYOUT_LISTED_CLOCKS),
                (T + 3_600).saturating_add(PAYOUT_LISTED_PAID_WITHIN)
            )
        );
        assert_eq!(
            paid_between(&swap(0, TEXT, "5"), 0),
            (0, PAYOUT_LISTED_PAID_WITHIN)
        );
    }

    #[test]
    fn every_coin_is_found_both_ways() {
        for c in &COINS {
            let (chain, contract) = listed_coin(&side(c.coin, c.network, "1")).unwrap();
            assert_eq!(chain, c.chain);
            assert!(is_listed(chain, contract.as_ref()));
            let same = COINS
                .iter()
                .filter(|o| (o.coin, o.network) == (c.coin, c.network));
            assert_eq!(same.count(), 1);
        }
        assert_eq!(listed_coin(&side("SOL", "solana", "1")), None);
    }
}
