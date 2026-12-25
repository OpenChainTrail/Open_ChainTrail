//! What "possibly paid out on another chain" (TRACING.md §4.10, ADR-0134) was measured on,
//! recomputed offline: every payment into FixedFloat and SideShift on Bitcoin, Ethereum and
//! Tron from 10 to 12 December 2026, and every payment the two made in those days. The rule
//! was fixed before the matches of these days were made (`FROZEN` in the study's own notes).
//!
//! No list says which payout belongs to which deposit, so two things stand in for one:
//! - **By chance.** The same rule with the deposits' clock set 3, 5 and 7 hours back and
//!   forth. Whatever it names then is wrong, so that many of the real answers may be.
//! - **Customers paid at their own address.** Where the service pays the depositor's own
//!   address, in another coin on the same chain and of the same worth, the answer is known.
//!
//! The files hold no address: customers are numbers drawn at random.

use std::collections::HashMap;
use std::io::Read;

use ct_heuristics::payout_match::{
    Market, PAYOUT_MATCH_AROUND, PAYOUT_MATCH_CHANCE, PAYOUT_MATCH_MIN_DOLLARS, PaidIn, Payout,
    PerCoin, SwapCoin, SwapService, chances, coins_to_count, payout_match,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;

fn read<T: DeserializeOwned>(name: &str) -> T {
    let path = format!(
        "{}/tests/payout_match/{name}.json.gz",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut text = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(path).unwrap())
        .read_to_string(&mut text)
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn coin(name: &str) -> SwapCoin {
    match name {
        "usdt_tron" => SwapCoin::UsdtTron,
        "usdt_ethereum" => SwapCoin::UsdtEthereum,
        "usdc_ethereum" => SwapCoin::UsdcEthereum,
        "ether" => SwapCoin::Ether,
        "bitcoin" => SwapCoin::Bitcoin,
        "trx" => SwapCoin::Trx,
        other => panic!("coin {other}"),
    }
}

fn per_coin<T: Copy, U>(of: &HashMap<String, T>, then: impl Fn(T) -> U, none: U) -> PerCoin<U>
where
    U: Copy,
{
    let mut out = [none; 6];
    for (name, value) in of {
        out[coin(name) as usize] = then(*value);
    }
    out
}

// --- The study's own cases ------------------------------------------------------------------

#[derive(Deserialize)]
struct Case {
    name: String,
    service: SwapService,
    coin: String,
    dollars: f64,
    price: HashMap<String, f64>,
    often: HashMap<String, f64>,
    /// Coin, amount, seconds after the deposit.
    payouts: Vec<(String, f64, f64)>,
    /// Which payout, and its chance.
    expected: Vec<(usize, f64)>,
    said: bool,
}

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[test]
fn the_studys_cases_get_the_chances_its_reference_gives() {
    let cases: Cases = read("cases");
    assert_eq!(cases.cases.len(), 8);
    for c in &cases.cases {
        let paid = PaidIn {
            coin: coin(&c.coin),
            dollars: c.dollars,
        };
        let market = Market {
            price: per_coin(&c.price, Some, None),
            often: per_coin(&c.often, |n| n, 0.0),
            until: PAYOUT_MATCH_AROUND,
        };
        let payouts: Vec<Payout> = c
            .payouts
            .iter()
            .map(|(name, amount, after)| Payout {
                coin: coin(name),
                amount: *amount,
                after: *after,
            })
            .collect();
        let got = chances(c.service, &paid, &payouts, &market);
        for (i, chance) in &c.expected {
            assert!(
                (got[*i] - chance).abs() < 1.5e-6,
                "{}: {} {chance}",
                c.name,
                got[*i]
            );
        }
        let more = got.iter().filter(|x| **x > 1e-5).count();
        assert!(
            more <= c.expected.len().max(4),
            "{}: {more} payouts",
            c.name
        );
        let said = payout_match(c.service, &paid, &payouts, &market);
        assert_eq!(said.is_some(), c.said, "{}", c.name);
        if let Some((i, _)) = said {
            assert_eq!(i, c.expected[0].0, "{}", c.name);
        }
    }
}

// --- Three days of payments -----------------------------------------------------------------

#[derive(Deserialize)]
struct Days {
    service: SwapService,
    /// Coin, amount, unix seconds, dollars, number of the payer (0: a busy one).
    deposits: Vec<(String, f64, f64, f64, u32)>,
    /// Coin, amount, unix seconds, number of the address paid; oldest first.
    payouts: Vec<(String, f64, f64, u32)>,
}

#[derive(Deserialize)]
struct Prices {
    /// The first minute, then dollars minute by minute.
    minutes: HashMap<String, (f64, Vec<f64>)>,
}

impl Prices {
    /// The price at a second: each minute's in its middle, joined by lines.
    fn at(&self, time: f64) -> PerCoin<Option<f64>> {
        let mut out = [Some(1.0); 6];
        for (name, (first, prices)) in &self.minutes {
            let last = prices.len() - 1;
            let x = ((time - first - 30.0) / 60.0).clamp(0.0, last as f64);
            let i = (x.floor() as usize).min(last - 1);
            let part = x - i as f64;
            out[coin(name) as usize] = Some(prices[i] * (1.0 - part) + prices[i + 1] * part);
        }
        out
    }
}

struct Measured {
    deposits: usize,
    /// Payout named and its chance, by deposit.
    named: Vec<Option<(usize, f64)>>,
}

/// The rule on every deposit of $100 and more, its clock set `shift` seconds on.
fn run(days: &Days, prices: &Prices, shift: f64) -> Measured {
    let times: Vec<f64> = days.payouts.iter().map(|p| p.2).collect();
    let coins: Vec<SwapCoin> = days.payouts.iter().map(|p| coin(&p.0)).collect();
    let one = |d: &(String, f64, f64, f64, u32)| -> Option<(usize, f64)> {
        let at = d.2 + shift;
        let from = times.partition_point(|t| *t < at - PAYOUT_MATCH_AROUND);
        let to = times.partition_point(|t| *t <= at + PAYOUT_MATCH_AROUND);
        let payouts: Vec<Payout> = (from..to)
            .map(|i| Payout {
                coin: coins[i],
                amount: days.payouts[i].1,
                after: times[i] - at,
            })
            .collect();
        let paid = PaidIn {
            coin: coin(&d.0),
            dollars: d.3,
        };
        let market = Market {
            price: prices.at(d.2),
            often: days.service.often(),
            until: PAYOUT_MATCH_AROUND,
        };
        let named = payout_match(days.service, &paid, &payouts, &market);
        // What the app reads first, the minutes after the deposit, never hides an answer.
        let near = |p: &&Payout| (-60.0..p.coin.looked_for()).contains(&p.after);
        let near: Vec<Payout> = payouts.iter().filter(near).copied().collect();
        let count = coins_to_count(days.service, &paid, &near, &market);
        let (i, chance) = named?;
        assert!(count.contains(&payouts[i].coin), "{paid:?}");
        // Payouts of the other coins further around change nothing.
        let read: Vec<Payout> = payouts
            .iter()
            .filter(|p| count.contains(&p.coin) || near.contains(p))
            .copied()
            .collect();
        let again = payout_match(days.service, &paid, &read, &market).unwrap();
        assert!((again.1 - chance).abs() < 1e-9, "{paid:?}");
        Some((from + i, chance))
    };
    let deposits: Vec<_> = days.deposits.iter().collect();
    let threads = std::thread::available_parallelism().map_or(2, usize::from);
    let size = deposits.len().div_ceil(threads);
    let one = &one;
    let named = std::thread::scope(|s| {
        let parts: Vec<_> = deposits
            .chunks(size)
            .map(|part| s.spawn(move || part.iter().map(|d| one(d)).collect::<Vec<_>>()))
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    Measured {
        deposits: days
            .deposits
            .iter()
            .filter(|d| d.3 >= PAYOUT_MATCH_MIN_DOLLARS)
            .count(),
        named,
    }
}

impl Measured {
    fn said(&self, least: f64) -> usize {
        self.named
            .iter()
            .flatten()
            .filter(|(_, c)| *c >= least)
            .count()
    }
}

/// Answers for the customers paid at their own address: right, another payout, none.
fn own_address(days: &Days, prices: &Prices, m: &Measured, least: f64) -> [usize; 3] {
    let mut paid_to: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, p) in days.payouts.iter().enumerate() {
        paid_to.entry(p.3).or_default().push(i);
    }
    let mut out = [0; 3];
    for (d, named) in days.deposits.iter().zip(&m.named) {
        if d.3 < PAYOUT_MATCH_MIN_DOLLARS || d.4 == 0 {
            continue;
        }
        let price = prices.at(d.2);
        let same = |i: &&usize| {
            let p = &days.payouts[**i];
            let (a, b) = (coin(&d.0), coin(&p.0));
            let worth = p.1 * price[b as usize].unwrap() / d.3;
            let after = p.2 - d.2;
            a.chain() == b.chain()
                && a != b
                && after > -60.0
                && after < 3_600.0
                && worth > 0.972
                && worth < 1.005
        };
        let own: Vec<usize> = paid_to
            .get(&d.4)
            .map_or(Vec::new(), |i| i.iter().filter(same).copied().collect());
        let [only] = own[..] else { continue };
        match named.filter(|(_, c)| *c >= least) {
            Some((i, _)) if i == only => out[0] += 1,
            Some(_) => out[1] += 1,
            None => out[2] += 1,
        }
    }
    out
}

/// Deposits, named at 95% and at 99%, and how many of each by chance (the mean of six clocks).
fn measure(name: &str) -> (Days, Prices, Measured, [f64; 2]) {
    let days: Days = read(name);
    let prices: Prices = read("prices");
    let real = run(&days, &prices, 0.0);
    let mut chance = [0.0; 2];
    for hours in [-7.0, -5.0, -3.0, 3.0, 5.0, 7.0] {
        let m = run(&days, &prices, hours * 3_600.0);
        chance[0] += m.said(PAYOUT_MATCH_CHANCE) as f64 / 6.0;
        chance[1] += m.said(0.99) as f64 / 6.0;
    }
    (days, prices, real, chance)
}

/// What was measured on one service: TRACING.md §4.10 states these numbers.
struct Stated {
    deposits: usize,
    /// Named with a chance of 95% and of 99%, and the tenths of a percent of each that the
    /// shifted clocks name too: at most so many are wrong.
    said: [usize; 2],
    by_chance: [u32; 2],
    /// Of the customers paid at their own address, at 95% and at 99%: the right payout,
    /// another one, none.
    own: [[usize; 3]; 2],
}

fn holds(name: &str, stated: &Stated) {
    let (days, prices, m, chance) = measure(name);
    let said = [m.said(PAYOUT_MATCH_CHANCE), m.said(0.99)];
    let part = |i: usize| (1_000.0 * chance[i] / said[i] as f64).ceil() as u32;
    let own = |least: f64| own_address(&days, &prices, &m, least);
    println!(
        "{} deposits, named {said:?}, by chance {chance:?}",
        m.deposits
    );
    assert_eq!(m.deposits, stated.deposits);
    assert_eq!(said, stated.said);
    assert_eq!([part(0), part(1)], stated.by_chance);
    assert_eq!([own(PAYOUT_MATCH_CHANCE), own(0.99)], stated.own);
}

#[test]
fn three_days_of_fixedfloat() {
    let stated = Stated {
        deposits: 7_260,
        said: [2_728, 1_728],
        by_chance: [34, 13],
        own: [[172, 2, 86], [119, 0, 141]],
    };
    holds("fixedfloat", &stated);
}

#[test]
fn three_days_of_sideshift() {
    let stated = Stated {
        deposits: 314,
        said: [63, 55],
        by_chance: [14, 4],
        own: [[5, 0, 4], [4, 0, 5]],
    };
    holds("sideshift", &stated);
}
