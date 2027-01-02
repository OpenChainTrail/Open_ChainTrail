//! A payment into a swap service, and which of the service's own payments was made for it
//! (`docs/TRACING.md` §4.10, ADR-0134).
//!
//! FixedFloat and SideShift take one coin and pay out another, often on another chain. No
//! ledger holds a record that joins the two payments. Arithmetic does, most of the time: such
//! a service pays out a fixed share of what came in, less a network fee, within minutes, from
//! one wallet per chain. This rule gives every payment out of the service's wallets its chance
//! of being the one made for a deposit: how well its amount and its time fit, against how many
//! payments of about that size the service makes anyway. The best one is named where its
//! chance is [`PAYOUT_MATCH_CHANCE`] or more; else nothing is said, which is more than half
//! the time.
//!
//! What it says is an inference from amounts and times: Medium at most, "possibly", and never
//! a step of a trace. The numbers are those of a study of December 2026, fixed before the days
//! they were measured on were read; `ct-verify/tests/payout_match.rs` measures them again on
//! those days.

use ct_core::{Address, Chain, Confidence};
use serde::{Deserialize, Serialize};

/// The heuristic's id in claims.
pub const PAYOUT_MATCH_HEURISTIC: &str = "service.payout_match";
/// The two payments are facts; that one was made for the other is arithmetic.
pub const PAYOUT_MATCH_CONFIDENCE: Confidence = Confidence::Medium;
/// Least chance at which a payout is named.
pub const PAYOUT_MATCH_CHANCE: f64 = 0.95;
/// Smallest deposit, in dollars, the rule is used on: smaller ones fit too many payouts.
pub const PAYOUT_MATCH_MIN_DOLLARS: f64 = 100.0;
/// Seconds before the deposit a payout may lie: two chains' clocks do not agree.
pub const PAYOUT_MATCH_BEFORE: f64 = 60.0;
/// Seconds after the deposit a payout is looked for, and the same for one in bitcoin, whose
/// block may be long in coming.
pub const PAYOUT_MATCH_AFTER: f64 = 1_200.0;
pub const PAYOUT_MATCH_AFTER_BITCOIN: f64 = 3_600.0;
/// Seconds either side of the deposit in which payouts of about its size are counted.
pub const PAYOUT_MATCH_AROUND: f64 = 6.0 * 3_600.0;

/// How likely it is that the payout is none of those looked at (another coin or chain, or
/// later), and how likely that it is one of them.
const NOT_SEEN: f64 = 0.4;
const SEEN: f64 = 0.6;
/// "About its size": this near to [`MIDDLE`] of the deposit's worth, and nearer where both
/// coins are dollars, because round sums crowd there.
const MIDDLE: f64 = 0.9925;
const ABOUT: f64 = 0.02;
const ABOUT_DOLLARS: f64 = 0.004;
/// Added to that count, so that none seen does not read as none possible.
const COUNT_AT_LEAST: f64 = 0.3;
/// A payout worth less or more than this part of the deposit is never the one.
const LEAST_PART: f64 = 0.90;
const MOST_PART: f64 = 1.08;
/// This part of the payouts lies evenly between these two shares rather than by the rate.
const EVEN: f64 = 0.03;
const EVEN_FROM: f64 = 0.96;
const EVEN_TO: f64 = 1.01;
/// Scores below this count as none.
const SCORE_AT_LEAST: f64 = 1e-3;
/// The square root of 2π, as the study's reference has it.
const ROOT_TWO_PI: f64 = 2.5066;
/// How long the service takes, by minutes since the deposit: of its payouts not in bitcoin,
/// this part comes up to here, from the step before.
const TAKES: [(f64, f64); 9] = [
    (-1.0, 0.0),
    (0.0, 0.02),
    (0.5, 0.18),
    (1.0, 0.24),
    (2.0, 0.28),
    (3.0, 0.10),
    (5.0, 0.07),
    (10.0, 0.06),
    (20.0, 0.05),
];
/// In bitcoin the wait is a block's: this many minutes on average, and this part in all.
const BITCOIN_WAIT: f64 = 14.0;
const BITCOIN_PART: f64 = 0.95;

/// A swap service whose rate and wallets are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SwapService {
    FixedFloat,
    SideShift,
}

/// A coin the services take and pay out, on the chains this app reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SwapCoin {
    UsdtTron,
    UsdtEthereum,
    UsdcEthereum,
    Ether,
    Bitcoin,
    Trx,
}

/// One value for each [`SwapCoin`], in the order of [`SwapCoin::ALL`].
pub type PerCoin<T> = [T; 6];

/// One of the rates a service pays at: `part` of its payouts lie around `rate` times the
/// deposit's worth, `spread` wide (a normal curve's standard deviation).
struct Rate {
    part: f64,
    rate: f64,
    spread: f64,
}

const fn rate(part: f64, rate: f64, spread: f64) -> Rate {
    Rate { part, rate, spread }
}

/// FixedFloat's floating rate (99.5%) and its fixed one (99%): against market prices of the
/// minute, and from dollars into dollars, where no price blurs them.
static FIXEDFLOAT: [Rate; 2] = [rate(0.85, 0.9945, 0.0011), rate(0.15, 0.9893, 0.0014)];
static FIXEDFLOAT_DOLLARS: [Rate; 2] = [rate(0.85, 0.9950, 0.000_18), rate(0.15, 0.9900, 0.000_18)];
static SIDESHIFT: [Rate; 1] = [rate(1.0, 0.9785, 0.0022)];
static SIDESHIFT_DOLLARS: [Rate; 1] = [rate(1.0, 0.9808, 0.0006)];

impl SwapCoin {
    pub const ALL: PerCoin<SwapCoin> = [
        SwapCoin::UsdtTron,
        SwapCoin::UsdtEthereum,
        SwapCoin::UsdcEthereum,
        SwapCoin::Ether,
        SwapCoin::Bitcoin,
        SwapCoin::Trx,
    ];

    /// The coin of a chain, by its token's contract (`None` for the chain's own coin).
    pub fn of(chain: Chain, contract: Option<&Address>) -> Option<SwapCoin> {
        SwapCoin::ALL
            .into_iter()
            .find(|c| c.chain() == chain && c.contract() == contract.map(Address::as_str))
    }

    pub fn chain(self) -> Chain {
        match self {
            SwapCoin::UsdtTron | SwapCoin::Trx => Chain::Tron,
            SwapCoin::UsdtEthereum | SwapCoin::UsdcEthereum | SwapCoin::Ether => Chain::Ethereum,
            SwapCoin::Bitcoin => Chain::Bitcoin,
        }
    }

    /// The token's contract, `None` for a chain's own coin.
    pub fn contract(self) -> Option<&'static str> {
        match self {
            SwapCoin::UsdtTron => Some("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            SwapCoin::UsdtEthereum => Some("0xdac17f958d2ee523a2206206994597c13d831ec7"),
            SwapCoin::UsdcEthereum => Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"),
            SwapCoin::Ether | SwapCoin::Bitcoin | SwapCoin::Trx => None,
        }
    }

    /// Whether it is a dollar token, taken as worth one dollar.
    pub fn is_dollar(self) -> bool {
        self.contract().is_some()
    }

    /// Seconds after a deposit in which its payout in this coin is looked for.
    pub fn looked_for(self) -> f64 {
        match self {
            SwapCoin::Bitcoin => PAYOUT_MATCH_AFTER_BITCOIN,
            _ => PAYOUT_MATCH_AFTER,
        }
    }

    fn at<T: Copy>(self, of: &PerCoin<T>) -> T {
        of[self as usize]
    }
}

impl SwapService {
    pub const ALL: [SwapService; 2] = [SwapService::FixedFloat, SwapService::SideShift];

    /// Its name, as the label data writes it.
    pub fn name(self) -> &'static str {
        match self {
            SwapService::FixedFloat => "FixedFloat",
            SwapService::SideShift => "SideShift",
        }
    }

    /// The address the service pays its customers on `chain` from, where it is known.
    /// FixedFloat's on Bitcoin and SideShift's on Tron were found by this rule; SideShift's
    /// own list of recent swaps then named the latter (ADR-0134), and showed that it pays from
    /// its Ethereum address on the rollups too (ADR-0143).
    pub fn pays_from(self, chain: Chain) -> Option<&'static str> {
        match (self, chain) {
            (SwapService::FixedFloat, Chain::Ethereum) => {
                Some("0x4e5b2e1dc63f6b91cb6cd759936495434c7e972f")
            }
            (SwapService::FixedFloat, Chain::Tron) => Some("TDoXUNZ6PajKuiUkcYg3EDSV9bnqGqsbcf"),
            (SwapService::FixedFloat, Chain::Bitcoin) => {
                Some("bc1qns9f7yfx3ry9lj6yz7c9er0vwa0ye2eklpzqfw")
            }
            (
                SwapService::SideShift,
                Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base,
            ) => Some("0xcdd37ada79f589c15bd4f8fd2083dc88e34a2af2"),
            (SwapService::SideShift, Chain::Tron) => Some("TBEkD71bkL7fNz2HuCeisRbtvwwT2JWaMr"),
            _ => None,
        }
    }

    /// The service a label's entity names. Label sources write the two names their own way.
    pub fn named(entity: &str) -> Option<SwapService> {
        let letters: String = entity
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        SwapService::ALL
            .into_iter()
            .find(|s| letters.starts_with(&s.name().to_ascii_lowercase()))
    }

    /// The service that pays its customers from `address`.
    pub fn paying_from(address: &Address) -> Option<SwapService> {
        SwapService::ALL
            .into_iter()
            .find(|s| s.pays_from(address.chain()) == Some(address.as_str()))
    }

    /// The first second the service is known to have paid at these rates: 1 August 2025 for
    /// FixedFloat, 1 January 2026 for SideShift. Nothing is said of a payment before.
    pub fn known_since(self) -> u64 {
        match self {
            SwapService::FixedFloat => 1_754_006_400,
            SwapService::SideShift => 1_767_225_600,
        }
    }

    /// How many payouts of each coin the service made in six days of December 2026: how likely
    /// each coin is before anything else is known. SideShift's in bitcoin were not found.
    pub fn often(self) -> PerCoin<f64> {
        match self {
            SwapService::FixedFloat => [8_551.0, 3_151.0, 1_579.0, 2_780.0, 8_158.0, 4_225.0],
            SwapService::SideShift => [375.0, 435.0, 283.0, 739.0, 0.0, 350.0],
        }
    }

    /// What it keeps of a payout for the network, in the coin paid out (December 2026).
    fn network_fee(self, coin: SwapCoin) -> f64 {
        match self {
            SwapService::FixedFloat => coin.at(&[0.29, 0.06, 0.07, 0.000_04, 0.000_005_3, 0.27]),
            SwapService::SideShift => 0.0,
        }
    }

    /// How densely its payouts lie at `part` of the deposit's worth.
    fn at_rate(self, part: f64, dollars: bool) -> f64 {
        let rates: &[Rate] = match (self, dollars) {
            (SwapService::FixedFloat, false) => &FIXEDFLOAT,
            (SwapService::FixedFloat, true) => &FIXEDFLOAT_DOLLARS,
            (SwapService::SideShift, false) => &SIDESHIFT,
            (SwapService::SideShift, true) => &SIDESHIFT_DOLLARS,
        };
        let by_rate: f64 = rates
            .iter()
            .map(|r| {
                let off = (part - r.rate) / r.spread;
                r.part * (-0.5 * off * off).exp() / (r.spread * ROOT_TWO_PI)
            })
            .sum();
        let evenly = if part > EVEN_FROM && part < EVEN_TO {
            EVEN / (EVEN_TO - EVEN_FROM)
        } else {
            0.0
        };
        (1.0 - EVEN) * by_rate + evenly
    }
}

/// How likely a payout is at `minutes` after its deposit, per minute.
fn at_minute(minutes: f64, coin: SwapCoin) -> f64 {
    if coin == SwapCoin::Bitcoin {
        let window = -PAYOUT_MATCH_BEFORE / 60.0..PAYOUT_MATCH_AFTER_BITCOIN / 60.0;
        if !window.contains(&minutes) {
            return 0.0;
        }
        return (-minutes.max(0.0) / BITCOIN_WAIT).exp() / BITCOIN_WAIT * BITCOIN_PART;
    }
    TAKES
        .windows(2)
        .find(|s| (s[0].0..s[1].0).contains(&minutes))
        .map_or(0.0, |s| s[1].1 / (s[1].0 - s[0].0))
}

/// A payment into the service.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaidIn {
    pub coin: SwapCoin,
    /// What it was worth, in dollars.
    pub dollars: f64,
}

/// A payment out of one of the service's wallets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Payout {
    pub coin: SwapCoin,
    /// In whole coins.
    pub amount: f64,
    /// Seconds after the deposit; negative before it.
    pub after: f64,
}

/// What a deposit and the service's payouts are judged by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Market {
    /// Dollars a coin was worth when the deposit was made. `None` where that, or the service's
    /// payouts in the coin, could not be read: the payout may then be one of those.
    pub price: PerCoin<Option<f64>>,
    /// [`SwapService::often`].
    pub often: PerCoin<f64>,
    /// Seconds after the deposit up to which payouts were read: [`PAYOUT_MATCH_AROUND`], or
    /// less where that is still to come. Never less than the longest wait
    /// ([`PAYOUT_MATCH_AFTER_BITCOIN`]).
    pub until: f64,
}

/// How one payout compares with the deposit.
struct Compared {
    part: f64,
    dollars: bool,
    /// In the time a payout for this deposit is looked for.
    in_time: bool,
}

fn compared(s: SwapService, paid: &PaidIn, p: &Payout, market: &Market) -> Option<Compared> {
    // A swap from a coin into itself is none.
    if p.coin == paid.coin {
        return None;
    }
    let price = p.coin.at(&market.price)?;
    Some(Compared {
        part: (p.amount + s.network_fee(p.coin)) * price / paid.dollars,
        dollars: paid.coin.is_dollar() && p.coin.is_dollar(),
        in_time: (-PAYOUT_MATCH_BEFORE..p.coin.looked_for()).contains(&p.after),
    })
}

fn about(dollars: bool) -> f64 {
    if dollars { ABOUT_DOLLARS } else { ABOUT }
}

/// The score of every payout, and how much speaks for none of them.
fn scores(s: SwapService, paid: &PaidIn, payouts: &[Payout], market: &Market) -> (Vec<f64>, f64) {
    // Payouts of about the deposit's size at other times: what comes by chance.
    let mut others: PerCoin<f64> = [0.0; 6];
    for p in payouts {
        let Some(c) = compared(s, paid, p, market) else {
            continue;
        };
        let near = (c.part - MIDDLE).abs() < about(c.dollars);
        if near && !c.in_time && p.after.abs() <= PAYOUT_MATCH_AROUND {
            others[p.coin as usize] += 1.0;
        }
    }
    let other_coins = || SwapCoin::ALL.into_iter().filter(|c| *c != paid.coin);
    let all: f64 = other_coins().map(|c| c.at(&market.often)).sum();
    let likely = |c: SwapCoin| SEEN * c.at(&market.often) / all.max(1.0);
    let none = NOT_SEEN
        + other_coins()
            .filter(|c| c.at(&market.price).is_none())
            .map(likely)
            .sum::<f64>();
    let score = |p: &Payout| {
        let c = compared(s, paid, p, market).filter(|c| c.in_time)?;
        if c.part <= LEAST_PART || c.part >= MOST_PART {
            return None;
        }
        let minutes =
            (PAYOUT_MATCH_AROUND + market.until - p.coin.looked_for() - PAYOUT_MATCH_BEFORE) / 60.0;
        let by_chance = (p.coin.at(&others) + COUNT_AT_LEAST) / minutes / (2.0 * about(c.dollars));
        let fit = s.at_rate(c.part, c.dollars) * at_minute(p.after / 60.0, p.coin);
        Some(likely(p.coin) * fit / by_chance).filter(|s| *s > SCORE_AT_LEAST)
    };
    let scores = payouts.iter().map(|p| score(p).unwrap_or(0.0)).collect();
    (scores, none)
}

/// The chance of each payout to be the one made for the deposit, in the payouts' order.
/// `payouts` holds the service's payments from [`PAYOUT_MATCH_AROUND`] before the deposit to
/// as long after it, in every coin `market` has a price for; those of the deposit's own coin
/// count for nothing.
pub fn chances(s: SwapService, paid: &PaidIn, payouts: &[Payout], market: &Market) -> Vec<f64> {
    let (scores, none) = scores(s, paid, payouts, market);
    let all = none + scores.iter().sum::<f64>();
    scores.iter().map(|x| x / all).collect()
}

/// The payout most likely made for the deposit and its chance, where that is
/// [`PAYOUT_MATCH_CHANCE`] or more and the deposit is worth [`PAYOUT_MATCH_MIN_DOLLARS`].
pub fn payout_match(
    s: SwapService,
    paid: &PaidIn,
    payouts: &[Payout],
    market: &Market,
) -> Option<(usize, f64)> {
    if paid.dollars.is_nan() || paid.dollars < PAYOUT_MATCH_MIN_DOLLARS {
        return None;
    }
    chances(s, paid, payouts, market)
        .into_iter()
        .enumerate()
        .find(|(_, chance)| *chance >= PAYOUT_MATCH_CHANCE)
}

/// What a named payout is measured by, for the words beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Its worth, the network's fee added, as a part of the deposit's.
    pub part: f64,
    /// How many other payouts in its coin were about the deposit's size.
    pub alike: usize,
}

/// How payout `i` fits the deposit; none where there is no such payout.
pub fn fit(
    s: SwapService,
    paid: &PaidIn,
    payouts: &[Payout],
    i: usize,
    market: &Market,
) -> Option<Fit> {
    let payout = payouts.get(i)?;
    let its = compared(s, paid, payout, market)?;
    let others = payouts.iter().enumerate();
    let alike = others.filter(|(n, p)| {
        let near = |c: Compared| (c.part - MIDDLE).abs() < about(c.dollars);
        *n != i
            && p.coin == payout.coin
            && p.after.abs() <= PAYOUT_MATCH_AROUND
            && compared(s, paid, p, market).is_some_and(near)
    });
    Some(Fit {
        part: its.part,
        alike: alike.count(),
    })
}

/// From the payouts in the minutes after the deposit alone: the coins whose payouts further
/// around must be counted before anything can be said, and none when nothing can be said
/// whatever they show. A count only ever lowers a payout's own chance; it may raise it by
/// lowering another coin's.
pub fn coins_to_count(
    s: SwapService,
    paid: &PaidIn,
    in_time: &[Payout],
    market: &Market,
) -> Vec<SwapCoin> {
    if paid.dollars.is_nan() || paid.dollars < PAYOUT_MATCH_MIN_DOLLARS {
        return Vec::new();
    }
    let (scores, none) = scores(s, paid, in_time, market);
    let of = |coin: SwapCoin| -> f64 {
        let its = in_time.iter().zip(&scores).filter(|(p, _)| p.coin == coin);
        its.map(|(_, score)| score).sum()
    };
    let possible = in_time
        .iter()
        .zip(&scores)
        .any(|(p, score)| *score >= PAYOUT_MATCH_CHANCE * (none + of(p.coin)));
    if !possible {
        return Vec::new();
    }
    SwapCoin::ALL.into_iter().filter(|c| of(*c) > 0.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn market() -> Market {
        Market {
            // USDT on Tron and Ethereum, USDC, ether, bitcoin, TRX.
            price: [
                Some(1.0),
                Some(1.0),
                Some(1.0),
                Some(1_500.0),
                Some(50_000.0),
                Some(0.27),
            ],
            often: SwapService::FixedFloat.often(),
            until: PAYOUT_MATCH_AROUND,
        }
    }

    fn out(coin: SwapCoin, amount: f64, after: f64) -> Payout {
        Payout {
            coin,
            amount,
            after,
        }
    }

    const TETHER_IN: PaidIn = PaidIn {
        coin: SwapCoin::UsdtEthereum,
        dollars: 4_321.77,
    };

    fn fixedfloat(payouts: &[Payout], market: &Market) -> Option<(usize, f64)> {
        payout_match(SwapService::FixedFloat, &TETHER_IN, payouts, market)
    }

    fn assert_near(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{actual} is not within 1e-9 of {expected}"
        );
    }

    #[test]
    fn payout_addresses_and_known_dates_match_each_service_and_chain() {
        let addresses = [
            (
                SwapService::FixedFloat,
                Chain::Bitcoin,
                Some("bc1qns9f7yfx3ry9lj6yz7c9er0vwa0ye2eklpzqfw"),
            ),
            (
                SwapService::FixedFloat,
                Chain::Ethereum,
                Some("0x4e5b2e1dc63f6b91cb6cd759936495434c7e972f"),
            ),
            (
                SwapService::FixedFloat,
                Chain::Tron,
                Some("TDoXUNZ6PajKuiUkcYg3EDSV9bnqGqsbcf"),
            ),
            (SwapService::FixedFloat, Chain::Arbitrum, None),
            (SwapService::FixedFloat, Chain::Optimism, None),
            (SwapService::FixedFloat, Chain::Base, None),
            (SwapService::SideShift, Chain::Bitcoin, None),
            (
                SwapService::SideShift,
                Chain::Ethereum,
                Some("0xcdd37ada79f589c15bd4f8fd2083dc88e34a2af2"),
            ),
            (
                SwapService::SideShift,
                Chain::Tron,
                Some("TBEkD71bkL7fNz2HuCeisRbtvwwT2JWaMr"),
            ),
            (
                SwapService::SideShift,
                Chain::Arbitrum,
                Some("0xcdd37ada79f589c15bd4f8fd2083dc88e34a2af2"),
            ),
            (
                SwapService::SideShift,
                Chain::Optimism,
                Some("0xcdd37ada79f589c15bd4f8fd2083dc88e34a2af2"),
            ),
            (
                SwapService::SideShift,
                Chain::Base,
                Some("0xcdd37ada79f589c15bd4f8fd2083dc88e34a2af2"),
            ),
        ];
        for (service, chain, expected) in addresses {
            assert_eq!(
                service.pays_from(chain),
                expected,
                "{service:?} on {chain:?}"
            );
            if let Some(address) = expected {
                let address = Address::parse(chain, address).unwrap();
                assert_eq!(
                    SwapService::paying_from(&address),
                    Some(service),
                    "{address}"
                );
            }
        }

        // Midnight UTC on the documented first days: 1 August 2025 and 1 January 2026.
        assert_eq!(SwapService::FixedFloat.known_since(), 1_754_006_400);
        assert_eq!(SwapService::SideShift.known_since(), 1_767_225_600);
    }

    #[test]
    fn side_shift_dollar_rate_and_even_part_match_the_table() {
        let service = SwapService::SideShift;
        // 98.08%: 97% * exp(0) / (0.06% * 2.5066) + 3% / 5% = 645.5639618.
        assert_near(service.at_rate(0.9808, true), 645.5639618074949);
        // 98.02%, one spread below: 97% * exp(-1/2) / (0.06% * 2.5066) + 3% / 5% = 391.7904172.
        assert_near(service.at_rate(0.9802, true), 391.7904172459442);
        // 98.20%, two spreads above: 97% * exp(-2) / (0.06% * 2.5066) + 3% / 5% = 87.8863804.
        assert_near(service.at_rate(0.9820, true), 87.8863804486313);

        // At 99%, the rate curve is negligible and the even part is 3% / 5% = 0.6.
        assert_near(service.at_rate(0.99, true), 0.6);
        for part in [0.959, 0.96, 1.01, 1.011] {
            assert_near(service.at_rate(part, true), 0.0);
        }
    }

    #[test]
    fn payout_waits_match_the_bitcoin_curve_and_other_coin_steps() {
        for minutes in [-1.5, -1.001, 60.0, 61.0] {
            assert_near(at_minute(minutes, SwapCoin::Bitcoin), 0.0);
        }
        // Before and at the deposit: .95 / 14 = .0678571429 per minute.
        // The first second looked at counts, as it does for every other coin.
        assert_near(at_minute(-1.0, SwapCoin::Bitcoin), 0.0678571428571429);
        assert_near(at_minute(-0.5, SwapCoin::Bitcoin), 0.0678571428571429);
        assert_near(at_minute(0.0, SwapCoin::Bitcoin), 0.0678571428571429);
        // At 1 minute: (.95 / 14) * exp(-1 / 14) = .0631792601.
        assert_near(at_minute(1.0, SwapCoin::Bitcoin), 0.0631792600513444);
        // At 14 minutes: (.95 / 14) * exp(-1) = .0249632478.
        assert_near(at_minute(14.0, SwapCoin::Bitcoin), 0.0249632477937764);
        assert!(at_minute(14.0, SwapCoin::Bitcoin) < at_minute(1.0, SwapCoin::Bitcoin));
        assert!(at_minute(1.0, SwapCoin::Bitcoin) < at_minute(0.0, SwapCoin::Bitcoin));

        let coin = SwapCoin::UsdtTron;
        assert_near(at_minute(-1.1, coin), 0.0);
        assert_near(at_minute(20.0, coin), 0.0);
        assert_near(at_minute(20.1, coin), 0.0);
        // Each interval's rate times its width is the table's part; those parts sum to 1.
        let intervals = [
            (1.0, -0.5, 0.02),
            (0.5, 0.25, 0.36),
            (0.5, 0.75, 0.48),
            (1.0, 1.5, 0.28),
            (1.0, 2.5, 0.10),
            (2.0, 4.0, 0.035),
            (5.0, 7.5, 0.012),
            (10.0, 15.0, 0.005),
        ];
        let mut total = 0.0;
        for (width, minute, expected_rate) in intervals {
            let actual_rate = at_minute(minute, coin);
            assert_near(actual_rate, expected_rate);
            total += width * actual_rate;
        }
        // .02 + .18 + .24 + .28 + .10 + .07 + .06 + .05 = 1.0.
        assert_near(total, 1.0);
    }

    #[test]
    fn the_payout_at_the_services_rate_minutes_later_is_named() {
        // 99.5% of 4,321.77 less 0.29 for the network, among payouts of other sizes.
        let payouts = [
            out(SwapCoin::Trx, 9_000.0, 40.0),
            out(SwapCoin::UsdtTron, 4_299.87, 95.0),
            out(SwapCoin::UsdtTron, 812.4, 100.0),
        ];
        let (i, chance) = fixedfloat(&payouts, &market()).unwrap();
        assert_eq!(i, 1);
        assert!(chance > 0.99 && chance < 1.0, "{chance}");
        // Its fixed rate, 99%, is known too; 98.1% is SideShift's.
        let fixed = [out(SwapCoin::UsdtTron, 4_321.77 * 0.99 - 0.29, 95.0)];
        assert!(fixedfloat(&fixed, &market()).is_some());
        let theirs = [out(SwapCoin::UsdtTron, 4_321.77 * 0.9808, 95.0)];
        assert_eq!(fixedfloat(&theirs, &market()), None);
        let shift = payout_match(SwapService::SideShift, &TETHER_IN, &theirs, &market());
        assert!(shift.is_some());
    }

    #[test]
    fn nothing_is_named_where_two_payouts_fit_or_the_size_is_common() {
        let one = out(SwapCoin::UsdtTron, 4_299.87, 95.0);
        assert!(fixedfloat(&[one], &market()).is_some());
        // Two that fit alike: neither.
        let twin = out(SwapCoin::UsdtTron, 4_299.87, 130.0);
        assert_eq!(fixedfloat(&[one, twin], &market()), None);
        // The same size paid out all day long: it says little that one came now.
        let mut common = vec![out(SwapCoin::UsdtTron, 4_309.0, 300.0)];
        let every_minute = |n: u32| out(SwapCoin::UsdtTron, 4_309.0, -300.0 - f64::from(n) * 60.0);
        common.extend((0..300).map(every_minute));
        assert_eq!(fixedfloat(&common, &market()), None);
        assert!(
            fixedfloat(&common[..1], &market()).is_none(),
            "off the rate"
        );
    }

    #[test]
    fn a_payout_in_the_same_coin_too_early_or_too_late_is_never_named() {
        let fits = 4_299.87;
        for (coin, after) in [
            (SwapCoin::UsdtEthereum, 95.0),
            (SwapCoin::UsdtTron, -61.0),
            (SwapCoin::UsdtTron, PAYOUT_MATCH_AFTER),
        ] {
            assert_eq!(fixedfloat(&[out(coin, fits, after)], &market()), None);
        }
        // In bitcoin a block may take long: an hour, not twenty minutes.
        let bitcoin = |after| [out(SwapCoin::Bitcoin, 4_321.77 * 0.9945 / 50_000.0, after)];
        assert!(
            chances(
                SwapService::FixedFloat,
                &TETHER_IN,
                &bitcoin(1_500.0),
                &market()
            )[0] > 0.5
        );
        let late = bitcoin(PAYOUT_MATCH_AFTER_BITCOIN);
        assert_eq!(
            chances(SwapService::FixedFloat, &TETHER_IN, &late, &market()),
            [0.0]
        );
    }

    #[test]
    fn what_could_not_be_read_speaks_for_no_payout() {
        let payouts = [out(SwapCoin::UsdtTron, 4_299.87, 95.0)];
        let all = fixedfloat(&payouts, &market()).unwrap().1;
        let mut less = market();
        less.price[SwapCoin::Bitcoin as usize] = None;
        less.price[SwapCoin::Trx as usize] = None;
        let some = fixedfloat(&payouts, &less).unwrap().1;
        assert!(some < all, "{some} {all}");
        // Its own chain not read: there is nothing to name.
        less.price[SwapCoin::UsdtTron as usize] = None;
        assert_eq!(fixedfloat(&payouts, &less), None);
        assert_eq!(fixedfloat(&[], &market()), None);
    }

    #[test]
    fn hours_still_to_come_make_no_payout_likelier() {
        // One of the same size an hour before, in half the time: it says more.
        let payouts = [
            out(SwapCoin::UsdtTron, 4_299.87, 95.0),
            out(SwapCoin::UsdtTron, 4_290.0, -3_000.0),
        ];
        let chance = |until: f64| {
            let known = Market { until, ..market() };
            chances(SwapService::FixedFloat, &TETHER_IN, &payouts, &known)[0]
        };
        assert!(chance(PAYOUT_MATCH_AFTER_BITCOIN) < chance(PAYOUT_MATCH_AROUND));
        let s = SwapService::FixedFloat;
        let its = fit(s, &TETHER_IN, &payouts, 0, &market()).unwrap();
        assert!((its.part - 0.995).abs() < 1e-5, "{}", its.part);
        assert_eq!(its.alike, 1);
        let mut unread = market();
        unread.price[SwapCoin::UsdtTron as usize] = None;
        assert_eq!(fit(s, &TETHER_IN, &payouts, 0, &unread), None);
        // No such payout: no fit, and no panic.
        assert_eq!(fit(s, &TETHER_IN, &payouts, 2, &market()), None);
        assert_eq!(fit(s, &TETHER_IN, &[], 0, &market()), None);
    }

    #[test]
    fn small_deposits_and_unknown_worth_name_nothing() {
        let payouts = [out(SwapCoin::UsdtTron, 99.0 * 0.995 - 0.29, 95.0)];
        for dollars in [99.0, 0.0, f64::NAN] {
            let paid = PaidIn {
                coin: SwapCoin::Ether,
                dollars,
            };
            let s = SwapService::FixedFloat;
            assert_eq!(payout_match(s, &paid, &payouts, &market()), None);
            assert!(coins_to_count(s, &paid, &payouts, &market()).is_empty());
        }
    }

    #[test]
    fn only_coins_that_decide_something_are_counted_further_around() {
        let s = SwapService::FixedFloat;
        let tron = out(SwapCoin::UsdtTron, 4_299.87, 95.0);
        let trx = out(SwapCoin::Trx, 4_321.77 * 0.97 / 0.27, 300.0);
        let count = |p: &[Payout]| coins_to_count(s, &TETHER_IN, p, &market());
        assert_eq!(count(&[tron]), [SwapCoin::UsdtTron]);
        assert_eq!(count(&[tron, trx]), [SwapCoin::UsdtTron, SwapCoin::Trx]);
        // Nothing near the size, or two that fit alike: no count can change that.
        assert!(count(&[out(SwapCoin::UsdtTron, 3_000.0, 95.0)]).is_empty());
        assert!(count(&[tron, out(SwapCoin::UsdtTron, 4_299.87, 100.0)]).is_empty());
        assert!(count(&[]).is_empty());
    }

    #[test]
    fn wallets_and_coins_are_known_by_address() {
        for (entity, service) in [
            ("FixedFloat", Some(SwapService::FixedFloat)),
            ("fixed float: hot wallet", Some(SwapService::FixedFloat)),
            ("sideshift.ai", Some(SwapService::SideShift)),
            ("Sideshift", Some(SwapService::SideShift)),
            ("Shift", None),
            ("", None),
        ] {
            assert_eq!(SwapService::named(entity), service, "{entity}");
        }
        for c in SwapCoin::ALL {
            let token = c.contract().map(|a| Address::parse(c.chain(), a).unwrap());
            assert_eq!(SwapCoin::of(c.chain(), token.as_ref()), Some(c));
            assert_eq!(c.is_dollar(), token.is_some());
        }
        let weth = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";
        let weth = Address::parse(Chain::Ethereum, weth).unwrap();
        assert_eq!(SwapCoin::of(Chain::Ethereum, Some(&weth)), None);
        assert_eq!(SwapCoin::of(Chain::Base, None), None);
    }

    #[test]
    fn compared_requires_another_priced_coin_and_uses_open_time_bounds() {
        let service = SwapService::FixedFloat;
        let same_coin = out(TETHER_IN.coin, 10.0, 0.0);
        assert!(compared(service, &TETHER_IN, &same_coin, &market()).is_none());

        let mut no_bitcoin_price = market();
        no_bitcoin_price.price[SwapCoin::Bitcoin as usize] = None;
        assert!(
            compared(
                service,
                &TETHER_IN,
                &out(SwapCoin::Bitcoin, 1.0, 0.0),
                &no_bitcoin_price
            )
            .is_none()
        );

        for coin in [SwapCoin::Bitcoin, SwapCoin::UsdtTron] {
            let start = -PAYOUT_MATCH_BEFORE;
            let end = coin.looked_for();
            for (after, in_time) in [
                (start - 0.001, false),
                (start, true),
                (start + 0.001, true),
                (end - 0.001, true),
                (end, false),
                (end + 0.001, false),
            ] {
                let result =
                    compared(service, &TETHER_IN, &out(coin, 1.0, after), &market()).unwrap();
                assert_eq!(result.in_time, in_time, "{coin:?} at {after} seconds");
            }
        }

        let payout = out(SwapCoin::UsdtTron, 10.0, 95.0);
        let result = compared(service, &TETHER_IN, &payout, &market()).unwrap();
        // FixedFloat keeps 0.29 USDT: (10 + 0.29) * $1 / $4,321.77.
        assert_near(result.part, (10.0 + 0.29) / TETHER_IN.dollars);
        assert!(result.dollars);
    }

    #[test]
    fn scores_match_the_hand_calculation_and_count_only_other_nearby_payouts() {
        let service = SwapService::FixedFloat;
        let candidate = out(
            SwapCoin::UsdtTron,
            TETHER_IN.dollars * 0.995 - service.network_fee(SwapCoin::UsdtTron),
            95.0,
        );
        let (baseline_scores, none) = scores(service, &TETHER_IN, &[candidate], &market());

        // By hand: (0.6 * 8,551 / (8,551 + 1,579 + 2,780 + 8,158 + 4,225))
        // * ((0.97 * 0.85 / (0.00018 * 2.5066) + 0.6) * 0.28)
        // / (0.3 / 699 / (2 * 0.004)) = 1,935.296194743277; none = 0.4.
        let likely = SEEN * 8_551.0 / (8_551.0 + 1_579.0 + 2_780.0 + 8_158.0 + 4_225.0);
        let fit = (1.0 - EVEN) * 0.85 / (0.00018 * ROOT_TWO_PI) + EVEN / (EVEN_TO - EVEN_FROM);
        let by_chance = COUNT_AT_LEAST / 699.0 / (2.0 * ABOUT_DOLLARS);
        assert_near(baseline_scores[0], likely * fit * 0.28 / by_chance);
        assert_near(none, NOT_SEEN);

        let score = |payouts: &[Payout]| scores(service, &TETHER_IN, payouts, &market()).0[0];
        let alone = score(&[candidate]);
        assert!(
            score(&[
                candidate,
                out(SwapCoin::UsdtTron, candidate.amount, -3_000.0)
            ]) < alone
        );
        assert_near(
            score(&[candidate, out(SwapCoin::UsdtTron, candidate.amount, 130.0)]),
            alone,
        );
        assert_near(
            score(&[candidate, out(SwapCoin::UsdtTron, 1_000.0, -3_000.0)]),
            alone,
        );
        assert_near(
            score(&[
                candidate,
                out(
                    SwapCoin::UsdtTron,
                    candidate.amount,
                    -PAYOUT_MATCH_AROUND - 1.0,
                ),
            ]),
            alone,
        );

        for part in [LEAST_PART, MOST_PART] {
            let payout = out(
                SwapCoin::UsdtTron,
                TETHER_IN.dollars * part - service.network_fee(SwapCoin::UsdtTron),
                95.0,
            );
            assert_near(scores(service, &TETHER_IN, &[payout], &market()).0[0], 0.0);
        }

        let (empty, no_unknown_coins) = scores(service, &TETHER_IN, &[], &market());
        assert!(empty.is_empty());
        assert_near(no_unknown_coins, NOT_SEEN);
        let mut one_unknown_coin = market();
        one_unknown_coin.price[SwapCoin::Bitcoin as usize] = None;
        let (_, one_unknown) = scores(service, &TETHER_IN, &[], &one_unknown_coin);
        let all_other_coins = 8_551.0 + 1_579.0 + 2_780.0 + 8_158.0 + 4_225.0;
        assert_near(one_unknown, NOT_SEEN + SEEN * 8_158.0 / all_other_coins);

        // The largest u128 amount in six-decimal USDT remains finite and cannot fit the rate.
        let largest = out(SwapCoin::UsdtTron, u128::MAX as f64 / 1_000_000.0, 95.0);
        assert_near(scores(service, &TETHER_IN, &[largest], &market()).0[0], 0.0);

        // A missing time represented as NaN is not in the payout window.
        let no_time = out(SwapCoin::UsdtTron, candidate.amount, f64::NAN);
        assert_near(scores(service, &TETHER_IN, &[no_time], &market()).0[0], 0.0);
    }

    #[test]
    fn fit_counts_only_other_nearby_payouts_of_the_same_coin_and_size() {
        let service = SwapService::FixedFloat;
        let candidate = out(
            SwapCoin::UsdtTron,
            TETHER_IN.dollars * 0.995 - service.network_fee(SwapCoin::UsdtTron),
            95.0,
        );
        let similar_same_coin = out(SwapCoin::UsdtTron, candidate.amount, -3_000.0);
        let similar_other_coin = out(
            SwapCoin::Trx,
            TETHER_IN.dollars * 0.995 / 0.27 - 0.27,
            -3_000.0,
        );
        let different_size = out(SwapCoin::UsdtTron, 1_000.0, -3_000.0);
        let too_far = out(
            SwapCoin::UsdtTron,
            candidate.amount,
            PAYOUT_MATCH_AROUND + 1.0,
        );
        let payouts = [
            candidate,
            similar_same_coin,
            similar_other_coin,
            different_size,
            too_far,
        ];
        let result = fit(service, &TETHER_IN, &payouts, 0, &market()).unwrap();
        assert_near(result.part, 0.995);
        assert_eq!(result.alike, 1);
        assert!(fit(service, &TETHER_IN, &[], 0, &market()).is_none());
        assert!(fit(service, &TETHER_IN, &payouts, payouts.len(), &market()).is_none());
    }

    #[test]
    fn the_minimum_deposit_is_included_for_matching_and_counting() {
        let service = SwapService::FixedFloat;
        let payout = out(
            SwapCoin::UsdtTron,
            PAYOUT_MATCH_MIN_DOLLARS * 0.995 - service.network_fee(SwapCoin::UsdtTron),
            95.0,
        );
        let below = PaidIn {
            coin: TETHER_IN.coin,
            dollars: PAYOUT_MATCH_MIN_DOLLARS - 0.01,
        };
        assert!(payout_match(service, &below, &[payout], &market()).is_none());
        assert!(coins_to_count(service, &below, &[payout], &market()).is_empty());

        let minimum = PaidIn {
            coin: TETHER_IN.coin,
            dollars: PAYOUT_MATCH_MIN_DOLLARS,
        };
        let (index, chance) = payout_match(service, &minimum, &[payout], &market()).unwrap();
        assert_eq!(index, 0);
        assert!(chance >= PAYOUT_MATCH_CHANCE);
        assert_eq!(
            coins_to_count(service, &minimum, &[payout], &market()),
            [SwapCoin::UsdtTron]
        );
    }

    #[test]
    fn a_swap_is_between_dollars_only_where_both_coins_are() {
        let ether_in = PaidIn {
            coin: SwapCoin::Ether,
            dollars: 1_000.0,
        };
        let payout = out(SwapCoin::UsdtTron, 995.0, 95.0);
        let of = |paid: &PaidIn| compared(SwapService::FixedFloat, paid, &payout, &market());
        assert!(!of(&ether_in).unwrap().dollars);
        assert!(of(&TETHER_IN).unwrap().dollars);
    }
}
