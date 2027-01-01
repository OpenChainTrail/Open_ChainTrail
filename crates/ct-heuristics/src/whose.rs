//! Whose customer's deposit address an account likely is, by its own newest payments (TRACING.md
//! §4.16, ADR-0190): all that came in went on to wallets of one service. The address page asks it
//! of an account no label names. It reads less than the trace's deposit check (§4.1), which
//! replays whole histories, and is never surer than "likely".

use ct_core::Confidence;

use crate::account::SWEEP_RESERVE_MOST;

pub const WHOSE_HEURISTIC: &str = "service.whose_deposit_address";

/// Pages of the address's newest movements read at most.
pub const WHOSE_PAGES: usize = 3;
/// Payments on, over all coins, for "likely" (Medium). Fewer give a possibility (Low): a person can
/// empty a wallet into an exchange once. One is enough into a wallet people do not pay themselves.
pub const WHOSE_LIKELY_PAYMENTS: usize = 2;
/// Of each coin paid out, at least this share went to the one service's wallets.
pub const WHOSE_TO_SERVICE_PERCENT: u128 = 99;
/// Of what came in of a coin before its last payment on, at least this share was paid on.
pub const WHOSE_PASSED_ON_PERCENT: u128 = 90;
/// An official dollar token that came in before the last payment and was never paid on may be this
/// much at most, in whole dollars: a deposit too small to be gathered. Of ether,
/// [`SWEEP_RESERVE_MOST`]: what was sent for fees.
pub const WHOSE_LEFT_DOLLARS: u128 = 100;

/// Keccak-256 of the codes of contracts that can only hand on what they get to the one wallet they
/// were made for: an address of this kind is a deposit address whoever made it, so one payment on
/// is enough. A custody firm makes them for many services; the wallet they pay names the service.
pub const WHOSE_FORWARDERS: [&str; 4] = [
    "0xd37d7cb1b00b1a35c54303484441c301235a1b48e7da36cf2df888ee40df1d1f",
    "0xc3155d0082ab3efe91a75f7d99b0163c09ca274501ebb62b48bddd7af0e844bd",
    "0x962a66675f646eb0d90823adae4583f0d49f7a8227c06de9be73007cc381b588",
    "0x071704d8bc423923c9051cd9d9e2c085ba695e3af0c343f9efb02360b67fbe69",
];

/// A coin whose worth is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coin {
    /// The chain's own coin, 18 decimals.
    Native,
    /// An official dollar token, by its place in the list of them, 6 decimals.
    Dollar(usize),
}

impl Coin {
    fn may_stay(self) -> u128 {
        match self {
            Coin::Native => SWEEP_RESERVE_MOST,
            Coin::Dollar(_) => WHOSE_LEFT_DOLLARS * 1_000_000,
        }
    }
}

/// One movement of the address, oldest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Movement<'a> {
    pub coin: Coin,
    pub out: bool,
    pub amount: u128,
    /// The service whose own wallet the other side is, where labels say one.
    pub service: Option<&'a str>,
    /// The other side is a wallet only customers' deposit addresses pay (counted, ADR-0190).
    pub only_deposits_pay_it: bool,
}

/// What [`whose`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whose<'a> {
    pub service: &'a str,
    /// Payments on that were looked at.
    pub payments: usize,
    pub confidence: Confidence,
}

/// The service whose customer's deposit address the movements show. `None`: unknown.
pub fn whose<'a>(moves: &[Movement<'a>]) -> Option<Whose<'a>> {
    let outs = || moves.iter().filter(|m| m.out && m.amount > 0);
    let service = outs().find_map(|m| m.service)?;
    // Money came from somebody else than the service.
    moves
        .iter()
        .find(|m| !m.out && m.amount > 0 && m.service != Some(service))?;
    let last_out = moves.iter().rposition(|m| m.out && m.amount > 0)?;
    let mut coins: Vec<Coin> = Vec::new();
    for m in moves {
        if !coins.contains(&m.coin) {
            coins.push(m.coin);
        }
    }
    for coin in coins {
        let (mut came, mut to_service, mut elsewhere) = (0u128, 0u128, 0u128);
        let last = moves
            .iter()
            .rposition(|m| m.out && m.amount > 0 && m.coin == coin);
        for m in &moves[..=last.unwrap_or(last_out)] {
            if m.coin != coin {
                continue;
            }
            let sum = match (m.out, m.service == Some(service)) {
                // Ether the service itself sends is for fees, no deposit.
                (false, true) if coin == Coin::Native => continue,
                (false, _) => &mut came,
                (true, true) => &mut to_service,
                (true, false) => &mut elsewhere,
            };
            *sum = sum.checked_add(m.amount)?;
        }
        if last.is_none() {
            if came > coin.may_stay() {
                return None;
            }
            continue;
        }
        let paid = to_service.checked_add(elsewhere)?;
        let all_to_service =
            to_service.checked_mul(100)? >= paid.checked_mul(WHOSE_TO_SERVICE_PERCENT)?;
        let passed_on = paid.checked_mul(100)? >= came.checked_mul(WHOSE_PASSED_ON_PERCENT)?;
        // Ether beside a dollar token is what its fees are paid with: some of it stays.
        let for_fees = coin == Coin::Native && came.saturating_sub(paid) <= coin.may_stay();
        if !all_to_service || !(passed_on || for_fees) {
            return None;
        }
    }
    let on = || outs().filter(|m| m.service == Some(service));
    let payments = on().count();
    let confidence = if payments >= WHOSE_LIKELY_PAYMENTS || on().any(|m| m.only_deposits_pay_it) {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    Some(Whose {
        service,
        payments,
        confidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const USDT: Coin = Coin::Dollar(0);
    const DOLLAR: u128 = 1_000_000;

    fn came(coin: Coin, amount: u128) -> Movement<'static> {
        Movement {
            coin,
            out: false,
            amount,
            service: None,
            only_deposits_pay_it: false,
        }
    }
    fn went(coin: Coin, amount: u128, service: Option<&'static str>) -> Movement<'static> {
        Movement {
            coin,
            out: true,
            amount,
            service,
            only_deposits_pay_it: false,
        }
    }
    const K: Option<&str> = Some("Kraken");

    fn twice() -> Vec<Movement<'static>> {
        vec![
            came(USDT, 500 * DOLLAR),
            went(USDT, 500 * DOLLAR, K),
            came(USDT, 70 * DOLLAR),
            went(USDT, 70 * DOLLAR, K),
        ]
    }

    #[test]
    fn all_passed_on_to_one_service_is_likely_and_once_is_possibly() {
        let w = whose(&twice()).unwrap();
        assert_eq!(
            (w.service, w.payments, w.confidence),
            ("Kraken", WHOSE_LIKELY_PAYMENTS, Confidence::Medium)
        );
        assert_eq!(whose(&twice()[..2]).unwrap().confidence, Confidence::Low);
        // Into a wallet only deposit addresses pay, once is enough.
        let mut once = twice()[..2].to_vec();
        once[1].only_deposits_pay_it = true;
        assert_eq!(whose(&once).unwrap().confidence, Confidence::Medium);
        // A deposit not gathered yet changes nothing.
        let mut waiting = twice();
        waiting.push(came(USDT, 9_000 * DOLLAR));
        assert!(whose(&waiting).is_some());
    }

    #[test]
    fn a_payment_elsewhere_or_money_kept_is_unknown() {
        for more in [
            vec![went(USDT, 50 * DOLLAR, None)],
            vec![went(USDT, 50 * DOLLAR, Some("Binance"))],
            vec![went(Coin::Native, SWEEP_RESERVE_MOST, None)],
            // Kept: much more came in before the last payment than was paid on.
            vec![came(USDT, 400 * DOLLAR), went(USDT, 5 * DOLLAR, K)],
            vec![
                came(Coin::Dollar(1), (WHOSE_LEFT_DOLLARS + 1) * DOLLAR),
                went(USDT, 5 * DOLLAR, K),
            ],
            vec![
                came(Coin::Native, SWEEP_RESERVE_MOST + 1),
                went(USDT, 5 * DOLLAR, K),
            ],
        ] {
            let mut m = twice();
            m.extend(more);
            assert_eq!(whose(&m), None, "{m:?}");
        }
    }

    #[test]
    fn shares_are_exact() {
        // One per cent elsewhere, and a tenth kept, are still one service's; a hair more is not.
        let case = |to, other, came_in| {
            whose(&[
                came(USDT, came_in),
                went(USDT, other, None),
                went(USDT, to, K),
            ])
            .is_some()
        };
        assert!(case(9_900, 100, 11_111));
        assert!(!case(9_899, 101, 11_111));
        assert!(!case(9_900, 100, 11_112));
    }

    #[test]
    fn what_stays_small_or_pays_fees_is_allowed() {
        let mut m = vec![
            came(Coin::Native, SWEEP_RESERVE_MOST),
            came(Coin::Dollar(1), WHOSE_LEFT_DOLLARS * DOLLAR),
        ];
        m.extend(twice());
        assert!(whose(&m).is_some());
        m.push(went(Coin::Native, 1, K));
        assert!(whose(&m).is_some());
    }

    #[test]
    fn money_only_from_the_service_or_to_nobody_named_is_unknown() {
        let from_service = Movement {
            service: K,
            ..came(USDT, 5)
        };
        assert_eq!(whose(&[from_service, went(USDT, 5, K)]), None);
        assert_eq!(whose(&[came(USDT, 5), went(USDT, 5, None)]), None);
        assert_eq!(whose(&[came(USDT, 5)]), None);
        assert_eq!(
            whose(&[came(USDT, u128::MAX), went(USDT, u128::MAX, K)]),
            None
        );
    }
}
