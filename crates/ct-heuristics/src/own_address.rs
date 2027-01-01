//! Following a payment into a bridge or swap service nobody can read to what probably came out of it: people move
//! money to themselves, so the payer's own address on another chain gets nearly the same worth soon after
//! (ADR-0184, TRACING.md §4.15). An inference, never a fact.
//!
//! How likely a receipt is the payment's is a table learned on four days of three chains without any answer
//! known: receipts in the hour after a payment against those in the hour before it, by coin, part that arrived,
//! time, size, and how often the address gets such sums anyway.

use std::sync::LazyLock;

use ct_core::{Chain, Confidence};

pub const OWN_ADDRESS_HEURISTIC: &str = "service.own_address";
/// A receipt may stand this long before the payment, in seconds: two chains' clocks, and bridges that pay
/// before the payment is in a block.
pub const OWN_ADDRESS_BEFORE: u64 = 30;
/// And this long after it.
pub const OWN_ADDRESS_AFTER: u64 = 3_600;
/// How far either side such receipts are counted, to see how often the address gets such sums anyway.
pub const OWN_ADDRESS_AROUND: u64 = 3_660;
/// What arrived, as a part of what was paid: at least.
pub const OWN_ADDRESS_LEAST: f64 = 0.8;
/// At most.
pub const OWN_ADDRESS_MOST: f64 = 1.1;
/// Payments worth less are not looked at.
pub const OWN_ADDRESS_MIN_DOLLARS: f64 = 50.0;
/// "Likely" from this chance on.
pub const OWN_ADDRESS_LIKELY: f64 = 0.95;
/// "Possibly" from this chance on; below it nothing is said.
pub const OWN_ADDRESS_POSSIBLY: f64 = 0.8;

const PARTS: [f64; 14] = [
    0.8, 0.9, 0.95, 0.97, 0.98, 0.99, 0.995, 0.998, 0.9995, 1.0002, 1.002, 1.005, 1.01, 1.1,
];
const TIMES: [f64; 8] = [0.0, 20.0, 60.0, 180.0, 420.0, 900.0, 1_800.0, 3_600.01];
const SIZES: [f64; 4] = [0.0, 200.0, 1_000.0, 10_000.0];
const OTHERS: [usize; 3] = [1, 3, 8];
const WIDTH: usize = SIZES.len() * (OTHERS.len() + 1);

static ODDS: LazyLock<Vec<f64>> = LazyLock::new(|| {
    let lines = include_str!("own_address/odds.txt").lines();
    let rows = lines.filter(|l| !l.starts_with('#'));
    rows.flat_map(|l| l.split(' ').skip(3))
        .map(|n| n.parse().unwrap_or(0.0))
        .collect()
});

/// What a coin is worth by: only these are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Worth {
    Dollar,
    Ether,
    Bitcoin,
}

/// The coins compared, by chain and contract (`None`: the chain's own coin).
const COINS: [(Chain, &str, Worth); 24] = {
    use Chain::{Arbitrum as A, Base as B, Ethereum as E, Optimism as O};
    use Worth::{Bitcoin, Dollar, Ether};
    [
        (E, "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", Dollar),
        (E, "0xdac17f958d2ee523a2206206994597c13d831ec7", Dollar),
        (E, "0x6b175474e89094c44da98b954eedeac495271d0f", Dollar),
        (E, "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2", Ether),
        (E, "0x2260fac5e5542a773aa44fbcfedf7c193bc2c599", Bitcoin),
        (A, "0xaf88d065e77c8cc2239327c5edb3a432268e5831", Dollar),
        (A, "0xff970a61a04b1ca14834a43f5de4533ebddb5cc8", Dollar),
        (A, "0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9", Dollar),
        (A, "0xda10009cbd5d07dd0cecc66161fc93d7c9000da1", Dollar),
        (A, "0x82af49447d8a07e3bd95bd0d56f35241523fbab1", Ether),
        (A, "0x2f2a2543b76a4166549f7aab2e75bef0aefc5b0f", Bitcoin),
        (B, "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913", Dollar),
        (B, "0xd9aaec86b65d86f6a7b5b1b0c42ffa531710b6ca", Dollar),
        (B, "0xfde4c96c8593536e31f229ea8f37b2ada2699bb2", Dollar),
        (B, "0x50c5725949a6f0c72e6c4a641f24049a917db0cb", Dollar),
        (B, "0x4200000000000000000000000000000000000006", Ether),
        (B, "0xcbb7c0000ab88b473b1f5afd9ef808440eed33bf", Bitcoin),
        (O, "0x0b2c639c533813f4aa9d7837caf62653d097ff85", Dollar),
        (O, "0x7f5c764cbc14f9669b88837ca1490cca17c31607", Dollar),
        (O, "0x94b008aa00579c1307b0ef2c499ad98a8ce58e58", Dollar),
        (O, "0x01bff41798a0bcf287b996046ca68b395dbc1071", Dollar),
        (O, "0xda10009cbd5d07dd0cecc66161fc93d7c9000da1", Dollar),
        (O, "0x4200000000000000000000000000000000000006", Ether),
        (O, "0x68f180fcce6836688e9084f035309e29bf0a2095", Bitcoin),
    ]
};

/// What this coin is worth by; `None` where it is not one of those compared.
pub fn worth_of(chain: Chain, contract: Option<&str>) -> Option<Worth> {
    let Some(contract) = contract else {
        return chain.is_evm().then_some(Worth::Ether);
    };
    let its = COINS
        .iter()
        .find(|c| c.0 == chain && c.1.eq_ignore_ascii_case(contract));
    its.map(|c| c.2)
}

/// The contracts compared on a chain.
pub fn contracts_of(chain: Chain) -> impl Iterator<Item = &'static str> {
    COINS.iter().filter(move |c| c.0 == chain).map(|c| c.1)
}

/// Something the payer's address got on another chain within [`OWN_ADDRESS_AROUND`] of the payment, worth
/// [`OWN_ADDRESS_LEAST`] to [`OWN_ADDRESS_MOST`] of it, and not by a transaction of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Receipt {
    /// Worth by the same as what was paid.
    pub same: bool,
    /// What arrived, as a part of what was paid.
    pub part: f64,
    /// Seconds after the payment.
    pub after: i64,
}

fn place(bounds: &[f64], x: f64) -> usize {
    bounds.partition_point(|b| *b <= x).saturating_sub(1)
}

fn odds(r: &Receipt, dollars: f64, others: usize) -> f64 {
    let in_time = -(OWN_ADDRESS_BEFORE as i64)..=OWN_ADDRESS_AFTER as i64;
    if !in_time.contains(&r.after) || !(OWN_ADDRESS_LEAST..=OWN_ADDRESS_MOST).contains(&r.part) {
        return 0.0;
    }
    let part = place(&PARTS, r.part).min(PARTS.len() - 2);
    let time = place(&TIMES, r.after.max(0) as f64).min(TIMES.len() - 2);
    let row = (usize::from(r.same) * (PARTS.len() - 1) + part) * (TIMES.len() - 1) + time;
    let column =
        place(&SIZES, dollars) * (OTHERS.len() + 1) + OTHERS.partition_point(|o| *o <= others);
    ODDS.get(row * WIDTH + column).copied().unwrap_or(0.0)
}

/// The receipt that answers a payment of this worth best, and the chance that it does; `all` holds every
/// receipt of [`OWN_ADDRESS_AROUND`] either side.
pub fn own_address(dollars: f64, all: &[Receipt]) -> Option<(usize, f64)> {
    if dollars.is_nan() || dollars < OWN_ADDRESS_MIN_DOLLARS {
        return None;
    }
    let others = all.len().saturating_sub(1);
    let odds: Vec<f64> = all.iter().map(|r| odds(r, dollars, others)).collect();
    let (best, of) = odds.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    Some((best, of / (1.0 + odds.iter().sum::<f64>())))
}

/// How sure a chance makes it: "likely", "possibly", or nothing said.
pub fn own_address_confidence(chance: f64) -> Option<Confidence> {
    if chance >= OWN_ADDRESS_LIKELY {
        Some(Confidence::Medium)
    } else {
        (chance >= OWN_ADDRESS_POSSIBLY).then_some(Confidence::Low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(part: f64, after: i64) -> Receipt {
        Receipt {
            same: true,
            part,
            after,
        }
    }

    #[test]
    fn the_table_is_whole() {
        assert_eq!(
            ODDS.len(),
            2 * (PARTS.len() - 1) * (TIMES.len() - 1) * WIDTH
        );
        assert!(
            ODDS.iter().all(|o| *o > 0.0),
            "{:?}",
            ODDS.iter().position(|o| *o <= 0.0)
        );
    }

    /// The chances the study's own program gives for the same receipts.
    #[test]
    fn the_chances_are_the_studys() {
        let of = |dollars, all: &[(bool, f64, i64)]| {
            let all = all
                .iter()
                .map(|&(same, part, after)| Receipt { same, part, after });
            own_address(dollars, &all.collect::<Vec<_>>()).unwrap()
        };
        let near = |(i, chance): (usize, f64), is: f64| i == 0 && (chance - is).abs() < 1e-9;
        assert!(near(of(1_500.0, &[(true, 0.999, 12)]), 0.9959016393442623));
        assert!(near(of(150.0, &[(false, 0.985, 200)]), 0.9378881987577639));
        assert!(near(
            of(25_000.0, &[(true, 1.1, 3_600)]),
            0.0009990009990009992
        ));
        let three = [(true, 0.999, 12), (true, 0.97, 500), (false, 1.003, -20)];
        assert!(near(of(900.0, &three), 0.9934935909923247));
    }

    #[test]
    fn nearly_the_same_sum_within_a_minute_is_likely_it_and_a_late_or_early_one_is_not() {
        let chance = |all: &[Receipt]| {
            own_address(1_500.0, all).map(|(i, c)| (i, own_address_confidence(c)))
        };
        assert_eq!(
            chance(&[got(0.999, 12)]),
            Some((0, Some(Confidence::Medium)))
        );
        assert_eq!(chance(&[got(0.82, 3_000)]), Some((0, None)));
        assert_eq!(chance(&[got(0.999, -31)]), Some((0, None)));
        assert_eq!(chance(&[]), None);
        assert_eq!(own_address(49.0, &[got(0.999, 12)]), None);
        assert_eq!(own_address(f64::NAN, &[got(0.999, 12)]), None);
    }

    #[test]
    fn two_that_fit_alike_or_an_address_that_gets_such_sums_all_the_time_make_it_less_likely() {
        let alone = own_address(1_500.0, &[got(0.999, 12)]).unwrap().1;
        let two = own_address(1_500.0, &[got(0.999, 12), got(0.999, 14)])
            .unwrap()
            .1;
        assert!(two <= 0.5, "{two}");
        let mut often = vec![got(0.999, 12)];
        often.extend((1..10).map(|i| got(0.93, -300 * i)));
        assert!(own_address(1_500.0, &often).unwrap().1 < alone);
    }

    #[test]
    fn coins_are_known_by_chain() {
        let usdc = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
        assert_eq!(worth_of(Chain::Ethereum, Some(usdc)), Some(Worth::Dollar));
        assert_eq!(worth_of(Chain::Base, Some(usdc)), None);
        assert_eq!(worth_of(Chain::Arbitrum, None), Some(Worth::Ether));
        assert_eq!(worth_of(Chain::Tron, None), None);
    }
}
