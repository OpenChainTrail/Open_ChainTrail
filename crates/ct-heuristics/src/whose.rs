//! Whose customer's deposit address an account likely is, by its own newest payments (TRACING.md
//! §4.16, ADR-0190): all that came in went on to wallets of one service. The address page asks it
//! of an account no label names. It reads less than the trace's deposit check (§4.1), which
//! replays whole histories, and is never surer than "likely".

use crate::own_wallet::{counts_as_payer, rough_worth};
use ct_core::Confidence;

use crate::account::SWEEP_RESERVE_MOST;

pub const WHOSE_HEURISTIC: &str = "service.whose_deposit_address";

/// Newest payments read each way, of ether and the official dollar tokens: a token anyone made can't
/// fill the list. Where one way holds more, both are looked at from where the shorter one begins.
pub const WHOSE_PAYMENTS_READ: usize = 1_000;
/// On Tron, of USDT alone: a page of the source's.
pub const WHOSE_PAYMENTS_READ_TRON: usize = 200;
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
/// From this many payments to the service on, a coin that came and never left is allowed too: a
/// deposit of a coin the service does not take stays where it is.
pub const WHOSE_PAYMENTS_DESPITE_STUCK: usize = 3;
/// Of payments of other tokens, which have no known worth, at least this many must have gone to the one service's
/// wallets, with [`WHOSE_TO_SERVICE_PERCENT`] of all.
pub const WHOSE_TOKEN_PAYMENTS: usize = 2;
/// Or this many, where no other named service is paid: wallets of a service have no name often enough.
pub const WHOSE_TOKEN_PAYMENTS_MANY: usize = 10;
/// At least this share of them all, then.
pub const WHOSE_TOKEN_MANY_PERCENT: usize = 40;
/// Contracts the address called that are looked at as tokens, at most.
pub const WHOSE_TOKENS_ASKED: usize = 50;

/// Wallets of the service a customer's deposit address pays, at most. One that pays more may be the service's own as well
/// (of 886 named deposit addresses 6 paid more, of 31 own wallets 10): it is said to be an address of the service.
pub const WHOSE_WALLETS_PAID_MOST: usize = 7;
/// From this share of what came in on, in dollars and from the service's own wallets, the same is said: customers fill a
/// deposit address, the service fills its own wallets (923 named deposit addresses: 20 reach it; 58 own wallets: 26).
pub const WHOSE_FROM_SERVICE_PERCENT: u128 = 10;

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
    /// A label of Medium or more says so.
    pub sure: bool,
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
    /// Only Low labels name the wallets it paid: other payments of the address may say more.
    pub by_low_names: bool,
}

/// The service whose customer's deposit address the movements show. `None`: unknown.
pub fn whose<'a>(moves: &[Movement<'a>]) -> Option<Whose<'a>> {
    let outs = || moves.iter().filter(|m| m.out && m.amount > 0);
    let surely = outs().filter(|m| m.sure).find_map(|m| m.service);
    let service = surely.or_else(|| outs().find_map(|m| m.service))?;
    let on = || outs().filter(|m| m.service == Some(service));
    let payments = on().count();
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
            let stuck = surely.is_some() && payments >= WHOSE_PAYMENTS_DESPITE_STUCK;
            if came > coin.may_stay() && !stuck {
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
    let enough = payments >= WHOSE_LIKELY_PAYMENTS || on().any(|m| m.only_deposits_pay_it);
    let confidence = if surely.is_some() && enough {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    Some(Whose {
        service,
        payments,
        confidence,
        by_low_names: surely.is_none(),
    })
}

/// Whether the service itself sent this address a good part of what came in: then it may be the service's own.
pub fn filled_by_the_service(moves: &[Movement<'_>], service: &str) -> bool {
    let (mut all, mut own) = (0u128, 0u128);
    for m in moves {
        // Small sums aside: a service sends its customers' deposit addresses ether for fees.
        if m.out || !counts_as_payer(m.coin, m.amount) {
            continue;
        }
        let worth = rough_worth(m.coin, m.amount);
        all = all.saturating_add(worth);
        if m.service == Some(service) {
            own = own.saturating_add(worth);
        }
    }
    own > 0 && own.saturating_mul(100) >= all.saturating_mul(WHOSE_FROM_SERVICE_PERCENT)
}

/// The same from payments of other tokens the address moved itself, newest 1,000, by number: the service
/// a label of Medium or more names at each payment's other side. `moves` are its payments of coins whose worth is
/// known: of those, no more than may stay may have gone elsewhere.
pub fn whose_by_tokens<'a>(paid: &[Option<&'a str>], moves: &[Movement<'a>]) -> Option<Whose<'a>> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for name in paid.iter().flatten() {
        match counts.iter_mut().find(|c| c.0 == *name) {
            Some(c) => c.1 += 1,
            None => counts.push((name, 1)),
        }
    }
    let &(service, n) = counts.iter().max_by_key(|c| c.1)?;
    let nearly_all = n >= WHOSE_TOKEN_PAYMENTS
        && n as u128 * 100 >= paid.len() as u128 * WHOSE_TO_SERVICE_PERCENT;
    let many = counts.len() == 1
        && n >= WHOSE_TOKEN_PAYMENTS_MANY
        && n * 100 >= paid.len() * WHOSE_TOKEN_MANY_PERCENT;
    if !(nearly_all || many) {
        return None;
    }
    let elsewhere = |m: &&Movement<'_>| m.out && m.service != Some(service);
    for m in moves.iter().filter(elsewhere) {
        let coin = moves.iter().filter(elsewhere).filter(|x| x.coin == m.coin);
        let sum = coin.fold(0u128, |a, x| a.saturating_add(x.amount));
        if sum > m.coin.may_stay() {
            return None;
        }
    }
    Some(Whose {
        service,
        payments: n,
        confidence: Confidence::Medium,
        by_low_names: false,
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
            sure: false,
            only_deposits_pay_it: false,
        }
    }
    fn went(coin: Coin, amount: u128, service: Option<&'static str>) -> Movement<'static> {
        Movement {
            coin,
            out: true,
            amount,
            service,
            sure: service.is_some(),
            only_deposits_pay_it: false,
        }
    }
    const K: Option<&str> = Some("Kraken");

    #[test]
    fn what_the_service_fills_itself_may_be_its_own() {
        let by = |who, amount| Movement {
            service: who,
            ..came(USDT, amount * DOLLAR)
        };
        let filled = |own| filled_by_the_service(&[by(None, 900), by(K, own)], "Kraken");
        assert!(filled(100));
        assert!(!filled(99));
        // Ether for fees, and another service's payment, say nothing.
        let fees = Movement {
            service: K,
            ..came(Coin::Native, 1_000_000_000_000_000)
        };
        assert!(!filled_by_the_service(
            &[fees, by(Some("OKX"), 900)],
            "Kraken"
        ));
    }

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
    fn a_coin_never_passed_on_is_allowed_after_enough_payments() {
        let stuck = |coin, sum| {
            let mut m = twice();
            m.insert(0, came(coin, sum));
            m
        };
        for (coin, most) in [
            (Coin::Native, SWEEP_RESERVE_MOST),
            (Coin::Dollar(1), WHOSE_LEFT_DOLLARS * DOLLAR),
        ] {
            assert!(whose(&stuck(coin, most)).is_some());
            assert_eq!(whose(&stuck(coin, most + 1)), None);
        }
        let mut m = stuck(Coin::Dollar(1), 9_000 * DOLLAR);
        m.push(went(USDT, DOLLAR, K));
        assert_eq!(whose(&m).unwrap().payments, WHOSE_PAYMENTS_DESPITE_STUCK);
        // Not by wallets only a Low label names.
        m.iter_mut().for_each(|x| x.sure = false);
        assert_eq!(whose(&m), None);
    }

    #[test]
    fn wallets_named_low_make_it_possible_only() {
        let mut m = twice();
        m.iter_mut().for_each(|x| x.sure = false);
        let w = whose(&m).unwrap();
        assert_eq!((w.confidence, w.by_low_names), (Confidence::Low, true));
        // A surely named one is asked first, and then the other's is elsewhere.
        m.push(went(USDT, 70 * DOLLAR, Some("Binance")));
        m.last_mut().unwrap().sure = true;
        assert_eq!(whose(&m), None);
    }

    #[test]
    fn other_tokens_are_counted_by_payment() {
        let by = |k: usize, b: usize, nameless: usize| {
            let mut paid = vec![K; k];
            paid.extend(vec![Some("Binance"); b]);
            paid.extend(vec![None; nameless]);
            whose_by_tokens(&paid, &[]).map(|w| w.payments)
        };
        assert_eq!(by(2, 0, 0), Some(WHOSE_TOKEN_PAYMENTS));
        for none in [
            (1, 0, 0),
            (2, 0, 1),
            (0, 0, 5),
            (10, 1, 0),
            (9, 0, 1),
            (10, 0, 16),
        ] {
            assert_eq!(by(none.0, none.1, none.2), None, "{none:?}");
        }
        assert_eq!(by(99, 1, 0), Some(99));
        assert_eq!(by(10, 0, 15), Some(WHOSE_TOKEN_PAYMENTS_MANY));
        // Dollars that went elsewhere speak against it, a little does not.
        let w = |sum| whose_by_tokens(&[K, K], &[went(USDT, sum, None), went(USDT, 1, None)]);
        assert!(w(WHOSE_LEFT_DOLLARS * DOLLAR - 1).is_some());
        assert!(w(WHOSE_LEFT_DOLLARS * DOLLAR).is_none());
        assert!(whose_by_tokens(&[K, K], &[went(USDT, 9_000 * DOLLAR, K)]).is_some());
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
