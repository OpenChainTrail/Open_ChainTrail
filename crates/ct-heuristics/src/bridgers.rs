//! Which payment on the other chain belongs to a payment into, or out of, Bridgers (ADR-0147, TRACING.md
//! §4.12).
//!
//! The payment's own note names the coin and the address on the other chain, never the transaction. Forward,
//! the service's wallet there pays that address what the bitcoin was worth less its cut; backward, that
//! address had paid in exactly the amount the note states. Measured: tests 35 and 36 of the linking study.

/// Forward: a payment out is looked for from this long before the time of the payment's block …
pub const BRIDGERS_BEFORE: u64 = 3_600;
/// … to this long after it, seconds.
pub const BRIDGERS_AFTER: u64 = 3 * 3_600;
/// It is worth less than the bitcoin paid in by at most this many thousandths (what the service keeps) …
pub const BRIDGERS_LESS_PER_MILLE: u32 = 100;
/// … and more by at most this many (what the price moved).
pub const BRIDGERS_MORE_PER_MILLE: u32 = 25;
/// Backward: the payment in is looked for from this long before the time of the payout's block …
pub const BRIDGERS_BACK_BEFORE: u64 = 6 * 3_600;
/// … to this long after it, seconds.
pub const BRIDGERS_BACK_AFTER: u64 = 600;
/// Backward: the payment in is the amount in the note, to one part in this many.
pub const BRIDGERS_BACK_PART: u128 = 10_000;

/// An order on Tron (ADR-0177): its payment out comes at most this long after it, seconds.
pub const BRIDGERS_ORDER_AFTER: u64 = 3 * 3_600;
/// It is under the least amount the order states by at most this many thousandths …
pub const BRIDGERS_ORDER_UNDER_PER_MILLE: u32 = 100;
/// … and over it by at most this many.
pub const BRIDGERS_ORDER_OVER_PER_MILLE: u32 = 30;

/// What a search among the payments of the time looked at came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgersFound {
    /// The one that fits, by its place in the list.
    One(usize),
    None,
    Several,
}

fn only(mut fitting: impl Iterator<Item = usize>) -> BridgersFound {
    match (fitting.next(), fitting.next()) {
        (Some(i), None) => BridgersFound::One(i),
        (None, _) => BridgersFound::None,
        _ => BridgersFound::Several,
    }
}

/// Forward: which of the wallet's payments to the stated address (worth in dollars, unix time) was made for
/// `paid` dollars of bitcoin in a block of time `at`. While the time looked at is not over (`now`), a payment
/// from before the block is not taken: it may be an earlier swap's, and this one's still to come.
pub fn bridgers_payout(paid: f64, at: u64, now: u64, payments: &[(f64, u64)]) -> BridgersFound {
    let last = at.saturating_add(BRIDGERS_AFTER);
    let least = paid * (1.0 - f64::from(BRIDGERS_LESS_PER_MILLE) / 1_000.0);
    let most = paid * (1.0 + f64::from(BRIDGERS_MORE_PER_MILLE) / 1_000.0);
    let fitting = payments.iter().enumerate().filter(|(_, (worth, time))| {
        (least..=most).contains(worth) && (at.saturating_sub(BRIDGERS_BEFORE)..=last).contains(time)
    });
    let found = only(fitting.map(|(i, _)| i));
    match found {
        BridgersFound::One(i) if now <= last && payments[i].1 < at => BridgersFound::None,
        _ => found,
    }
}

/// Which of the service's payments (base units, unix time) of the coin an order asks for, to the address it
/// names, was made for an order of `least` base units in a block of time `at`.
pub fn bridgers_order_payout(least: u128, at: u64, payments: &[(u128, u64)]) -> BridgersFound {
    let time = at..=at.saturating_add(BRIDGERS_ORDER_AFTER);
    let part = |per_mille: u32| least.saturating_mul(per_mille.into()) / 1_000;
    let sum =
        part(1_000 - BRIDGERS_ORDER_UNDER_PER_MILLE)..=part(1_000 + BRIDGERS_ORDER_OVER_PER_MILLE);
    let fitting = payments
        .iter()
        .enumerate()
        .filter(|(_, (paid, t))| *paid > 0 && sum.contains(paid) && time.contains(t));
    only(fitting.map(|(i, _)| i))
}

/// Backward: which of the stated address's payments (amount, unix time) was the one of `stated` base units
/// that a payout in a block of time `at` was made for.
pub fn bridgers_paid_in(stated: u128, at: u64, payments: &[(u128, u64)]) -> BridgersFound {
    let time = at.saturating_sub(BRIDGERS_BACK_BEFORE)..=at.saturating_add(BRIDGERS_BACK_AFTER);
    let fitting = payments.iter().enumerate().filter(|(_, (amount, t))| {
        time.contains(t) && amount.abs_diff(stated) < (stated / BRIDGERS_BACK_PART).max(1)
    });
    only(fitting.map(|(i, _)| i))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: u64 = 1_797_000_000;
    const LATER: u64 = AT + 86_400;

    #[test]
    fn the_one_payment_worth_the_bitcoin_less_the_cut() {
        let list = [
            (500.0, AT + 60),
            (984.0, AT + 100),
            (984.0, AT + BRIDGERS_AFTER + 1),
        ];
        assert_eq!(
            bridgers_payout(1_000.0, AT, LATER, &list),
            BridgersFound::One(1)
        );
        assert_eq!(
            bridgers_payout(1_000.0, AT, LATER, &list[..1]),
            BridgersFound::None
        );
        let twice = [(984.0, AT + 100), (990.0, AT + 4_000)];
        assert_eq!(
            bridgers_payout(1_000.0, AT, LATER, &twice),
            BridgersFound::Several
        );
    }

    #[test]
    fn the_edges_of_worth_and_time() {
        let one = |worth: f64, time: u64| bridgers_payout(1_000.0, AT, LATER, &[(worth, time)]);
        for (worth, time) in [
            (900.0, AT),
            (1_025.0, AT),
            (980.0, AT - BRIDGERS_BEFORE),
            (980.0, AT + BRIDGERS_AFTER),
        ] {
            assert_eq!(one(worth, time), BridgersFound::One(0), "{worth} {time}");
        }
        for (worth, time) in [
            (899.9, AT),
            (1_025.1, AT),
            (980.0, AT - BRIDGERS_BEFORE - 1),
            (980.0, AT + BRIDGERS_AFTER + 1),
        ] {
            assert_eq!(one(worth, time), BridgersFound::None, "{worth} {time}");
        }
    }

    #[test]
    fn an_earlier_payment_waits_until_the_time_is_over() {
        let earlier = [(980.0, AT - 300)];
        let over = AT + BRIDGERS_AFTER;
        assert_eq!(
            bridgers_payout(1_000.0, AT, over, &earlier),
            BridgersFound::None
        );
        assert_eq!(
            bridgers_payout(1_000.0, AT, over + 1, &earlier),
            BridgersFound::One(0)
        );
        let after = [(980.0, AT)];
        assert_eq!(
            bridgers_payout(1_000.0, AT, AT + 60, &after),
            BridgersFound::One(0)
        );
    }

    #[test]
    fn an_orders_payout_is_near_the_least_it_states() {
        let one = |paid: u128, t: u64| bridgers_order_payout(1_000_000, AT, &[(paid, t)]);
        for (paid, t) in [
            (900_000, AT),
            (1_030_000, AT),
            (1_000_000, AT + BRIDGERS_ORDER_AFTER),
        ] {
            assert_eq!(one(paid, t), BridgersFound::One(0), "{paid} {t}");
        }
        for (paid, t) in [
            (899_999, AT),
            (1_030_001, AT),
            (1_000_000, AT - 1),
            (1_000_000, AT + BRIDGERS_ORDER_AFTER + 1),
        ] {
            assert_eq!(one(paid, t), BridgersFound::None, "{paid} {t}");
        }
        let two = [(1_000_000, AT + 90), (995_000, AT + 900)];
        assert_eq!(
            bridgers_order_payout(1_000_000, AT, &two),
            BridgersFound::Several
        );
        assert_eq!(
            bridgers_order_payout(0, AT, &[(0, AT)]),
            BridgersFound::None
        );
    }

    #[test]
    fn the_payment_in_is_the_stated_amount() {
        let stated = 100_000_000;
        let at = |amount: u128, time: u64| bridgers_paid_in(stated, AT, &[(amount, time)]);
        for (amount, time) in [
            (stated, AT - BRIDGERS_BACK_BEFORE),
            (stated, AT + BRIDGERS_BACK_AFTER),
            (stated + 9_999, AT),
            (stated - 9_999, AT),
        ] {
            assert_eq!(at(amount, time), BridgersFound::One(0), "{amount} {time}");
        }
        for (amount, time) in [
            (stated, AT - BRIDGERS_BACK_BEFORE - 1),
            (stated, AT + BRIDGERS_BACK_AFTER + 1),
            (stated + 10_000, AT),
            (stated - 10_000, AT),
        ] {
            assert_eq!(at(amount, time), BridgersFound::None, "{amount} {time}");
        }
        let two = [(stated, AT - 60), (stated, AT - 90)];
        assert_eq!(bridgers_paid_in(stated, AT, &two), BridgersFound::Several);
        assert_eq!(bridgers_paid_in(5, AT, &[(5, AT)]), BridgersFound::One(0));
    }
}
