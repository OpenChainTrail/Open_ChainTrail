//! A busy wallet whose payments out go to wallets one exchange lists as its own
//! (`docs/TRACING.md` §4.7, ADR-0100).
//!
//! A deposit address an exchange gives a customer forwards what it receives to the exchange's
//! collecting wallets; so does one of the exchange's own wallets that only moves funds among
//! them. Where the exchange publishes its wallets, that is visible in the address's first
//! payments. Whose account the address is cannot be read from the ledger, and a person who
//! forwards everything to their own account at the exchange looks alike, so the reading is
//! never more than Low and is said beside a trace, never in place of its end. What every
//! reading has in common is where the money went next, and whose records say for whom.
//!
//! Payments *received* are left out on purpose: a customer's withdrawals come from the
//! exchange's wallets too (ADR-0100 has the wallets a rule that counted them named wrongly).

use ct_core::{Confidence, EntityCategory};

/// The heuristic's id in claims.
pub const PAYS_INTO_HEURISTIC: &str = "service.pays_into";
/// The reading is never stronger than this: the payments are facts, whose address it is is not.
pub const PAYS_INTO_CONFIDENCE: Confidence = Confidence::Low;
/// Fewest payments to the exchange's listed wallets: one or two payments are what anyone who
/// once used the exchange has made.
pub const PAYS_INTO_MIN_PAYMENTS: usize = 3;
/// What was paid to anyone else is at most the amount paid out divided by this, rounded
/// down: nine tenths or more went to the exchange's listed wallets.
pub const PAYS_INTO_ELSEWHERE_DIVISOR: u128 = 10;
/// A label's role with these words names a customer's deposit address at the exchange, not a
/// wallet of the exchange: paying into one is what the exchange's customers do.
pub const DEPOSIT_ROLE_WORDS: &str = "deposit address";

/// One label of an address a payment went to, as far as this rule reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalletLabel<'a> {
    pub entity: &'a str,
    pub category: EntityCategory,
    pub confidence: Confidence,
    /// What the source calls the address ("reserve wallet").
    pub role: Option<&'a str>,
}

/// A label's entity without the wallet number some sources put after the name ("Binance 14" is
/// a wallet of Binance): white space around it left out, then every closing group of white
/// space and digits. A number that is part of a word stays ("Bit2C"), and so does a name that
/// is only a number.
pub fn without_wallet_number(entity: &str) -> &str {
    let mut name = entity.trim();
    loop {
        let digits = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let rest = digits.trim_end();
        if digits.len() == name.len() || rest.len() == digits.len() || rest.is_empty() {
            return name;
        }
        name = rest;
    }
}

/// The exchange that lists an address as its own wallet, by its labels: every label of
/// category exchange at Medium or above is looked at; they must all name one entity (by
/// [`without_wallet_number`], not empty), and none may call the address a deposit address.
/// Labels of other categories and Low labels say nothing here.
pub fn listed_wallet_of<'a>(labels: &[WalletLabel<'a>]) -> Option<&'a str> {
    let mut entity: Option<&'a str> = None;
    for l in labels {
        if l.category != EntityCategory::Exchange || l.confidence < Confidence::Medium {
            continue;
        }
        if l.role
            .is_some_and(|r| r.to_ascii_lowercase().contains(DEPOSIT_ROLE_WORDS))
        {
            return None;
        }
        let name = without_wallet_number(l.entity);
        match entity {
            None if !name.is_empty() => entity = Some(name),
            Some(e) if e == name => {}
            _ => return None,
        }
    }
    entity
}

/// One payment out of the wallet looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaymentOut<'a> {
    pub amount: u128,
    /// The address paid, as text (to count distinct wallets).
    pub to: &'a str,
    /// [`listed_wallet_of`] the address paid.
    pub listed: Option<&'a str>,
}

/// What [`pays_into`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaysInto {
    pub entity: String,
    /// Payments out that were looked at, and how many of them went to the entity's wallets.
    pub payments: usize,
    pub payments_to: usize,
    /// Distinct listed wallets paid.
    pub wallets: usize,
    /// Amount paid out in all, and to the entity's wallets (base units).
    pub amount: u128,
    pub amount_to: u128,
}

/// Whether the payments out of one wallet go to one exchange's listed wallets: at least
/// [`PAYS_INTO_MIN_PAYMENTS`] of them, and everything paid elsewhere together at most the
/// amount paid out divided by [`PAYS_INTO_ELSEWHERE_DIVISOR`] (rounded down). Payments of 0
/// are left out. `None` otherwise, and when the amounts do not fit a `u128`.
pub fn pays_into(payments: &[PaymentOut<'_>]) -> Option<PaysInto> {
    let paid: Vec<&PaymentOut<'_>> = payments.iter().filter(|p| p.amount > 0).collect();
    let mut total: u128 = 0;
    for p in &paid {
        total = total.checked_add(p.amount)?;
    }
    // At most one entity can hold nine tenths: the first that does is the only one.
    let mut seen: Vec<&str> = Vec::new();
    for p in &paid {
        let Some(entity) = p.listed else { continue };
        if seen.contains(&entity) {
            continue;
        }
        seen.push(entity);
        let to: Vec<&&PaymentOut<'_>> = paid.iter().filter(|q| q.listed == Some(entity)).collect();
        let amounts = to.iter().map(|q| q.amount);
        let amount_to = amounts.fold(0, u128::saturating_add);
        if to.len() < PAYS_INTO_MIN_PAYMENTS
            || total - amount_to > total / PAYS_INTO_ELSEWHERE_DIVISOR
        {
            continue;
        }
        let mut wallets: Vec<&str> = to.iter().map(|q| q.to).collect();
        wallets.sort_unstable();
        wallets.dedup();
        return Some(PaysInto {
            entity: entity.to_string(),
            payments: paid.len(),
            payments_to: to.len(),
            wallets: wallets.len(),
            amount: total,
            amount_to,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(entity: &'static str, role: Option<&'static str>) -> WalletLabel<'static> {
        WalletLabel {
            entity,
            category: EntityCategory::Exchange,
            confidence: Confidence::High,
            role,
        }
    }

    fn out(amount: u128, to: &'static str, listed: Option<&'static str>) -> PaymentOut<'static> {
        PaymentOut { amount, to, listed }
    }

    #[test]
    fn a_wallet_an_exchange_lists_is_its_own_and_a_deposit_address_is_not() {
        assert_eq!(
            listed_wallet_of(&[label("Binance", Some("reserve wallet"))]),
            Some("Binance")
        );
        assert_eq!(
            listed_wallet_of(&[label(" Binance ", None)]),
            Some("Binance")
        );
        assert_eq!(
            listed_wallet_of(&[label(
                "Binance",
                Some("Deposit address of a Binance customer account")
            )]),
            None
        );
        // One label calling it a deposit address is enough, whatever the others say.
        assert_eq!(
            listed_wallet_of(&[
                label("OKX", Some("listed wallet")),
                label("OKX", Some("a customer deposit address, as a rule")),
            ]),
            None
        );
        assert_eq!(listed_wallet_of(&[]), None);
        assert_eq!(listed_wallet_of(&[label("  ", None)]), None);
    }

    #[test]
    fn a_wallet_number_after_the_name_is_not_part_of_the_name() {
        assert_eq!(without_wallet_number(" Binance 14 "), "Binance");
        assert_eq!(without_wallet_number("FTX US 2"), "FTX US");
        assert_eq!(without_wallet_number("Kraken 4 2"), "Kraken");
        assert_eq!(without_wallet_number("Binance\t7"), "Binance");
        // A number inside a word, or the whole name, stays.
        assert_eq!(without_wallet_number("Bit2C"), "Bit2C");
        assert_eq!(without_wallet_number("BTC38"), "BTC38");
        assert_eq!(without_wallet_number("Exchange 2b"), "Exchange 2b");
        assert_eq!(without_wallet_number("365"), "365");
        assert_eq!(without_wallet_number(" 365 "), "365");
        assert_eq!(without_wallet_number(""), "");
        // One source's numbered name and another's plain one are one exchange.
        assert_eq!(
            listed_wallet_of(&[
                label("Binance", Some("reserve wallet")),
                label("Binance 14", None)
            ]),
            Some("Binance")
        );
        assert_eq!(
            listed_wallet_of(&[label("Binance 15", None), label("Binance 16", None)]),
            Some("Binance")
        );
        // Another exchange stays another, whatever its number.
        assert_eq!(
            listed_wallet_of(&[label("Binance 14", None), label("Binance US 14", None)]),
            None
        );
        assert_eq!(
            listed_wallet_of(&[label("Binance 14", None), label("OKX 14", None)]),
            None
        );
    }

    #[test]
    fn two_exchanges_low_labels_and_other_categories_name_nothing() {
        assert_eq!(
            listed_wallet_of(&[label("Binance", None), label("OKX", None)]),
            None
        );
        let low = WalletLabel {
            confidence: Confidence::Low,
            ..label("Kuna", None)
        };
        assert_eq!(listed_wallet_of(&[low]), None);
        // A Low label beside a High one says nothing, for or against.
        assert_eq!(
            listed_wallet_of(&[low, label("Binance", None)]),
            Some("Binance")
        );
        let medium = WalletLabel {
            confidence: Confidence::Medium,
            ..label("Kraken", None)
        };
        assert_eq!(listed_wallet_of(&[medium]), Some("Kraken"));
        for category in [
            EntityCategory::Sanctioned,
            EntityCategory::Bridge,
            EntityCategory::SwapService,
            EntityCategory::UnknownService,
        ] {
            let other = WalletLabel {
                category,
                ..label("Somebody", None)
            };
            assert_eq!(listed_wallet_of(&[other]), None, "{category:?}");
            assert_eq!(
                listed_wallet_of(&[other, label("Binance", None)]),
                Some("Binance")
            );
        }
    }

    #[test]
    fn three_payments_all_to_one_exchange_are_named_and_two_are_not() {
        let b = Some("Binance");
        let found = pays_into(&[out(5, "w1", b), out(7, "w2", b), out(1, "w1", b)]).unwrap();
        assert_eq!(found.entity, "Binance");
        assert_eq!(
            (found.payments, found.payments_to, found.wallets),
            (3, 3, 2)
        );
        assert_eq!((found.amount, found.amount_to), (13, 13));
        assert_eq!(pays_into(&[out(5, "w1", b), out(7, "w2", b)]), None);
        // A payment of nothing is no payment.
        assert_eq!(
            pays_into(&[out(5, "w1", b), out(7, "w2", b), out(0, "w1", b)]),
            None
        );
        assert_eq!(pays_into(&[]), None);
    }

    #[test]
    fn a_tenth_paid_elsewhere_is_allowed_and_more_is_not() {
        let b = Some("Binance");
        // 100 out, 10 elsewhere: 100 / 10 = 10, allowed.
        let at = [
            out(30, "w", b),
            out(30, "w", b),
            out(30, "w", b),
            out(10, "x", None),
        ];
        let found = pays_into(&at).unwrap();
        assert_eq!(
            (found.amount, found.amount_to, found.payments),
            (100, 90, 4)
        );
        // 101 out, 11 elsewhere: 101 / 10 = 10, one too many.
        let over = [
            out(30, "w", b),
            out(30, "w", b),
            out(30, "w", b),
            out(11, "x", None),
        ];
        assert_eq!(pays_into(&over), None);
        // Rounded down: 9 out, nothing may go elsewhere.
        let small = [
            out(3, "w", b),
            out(3, "w", b),
            out(2, "w", b),
            out(1, "x", None),
        ];
        assert_eq!(pays_into(&small), None);
    }

    #[test]
    fn what_goes_to_another_exchange_counts_as_elsewhere() {
        let (b, o) = (Some("Binance"), Some("OKX"));
        let split = [
            out(50, "w", b),
            out(1, "w", b),
            out(1, "w", b),
            out(40, "v", o),
            out(1, "v", o),
            out(1, "v", o),
        ];
        assert_eq!(pays_into(&split), None);
        // The entity met second is found when it holds nine tenths.
        let second = [
            out(1, "w", b),
            out(40, "v", o),
            out(30, "v", o),
            out(29, "u", o),
        ];
        let found = pays_into(&second).unwrap();
        assert_eq!(found.entity, "OKX");
        assert_eq!((found.payments_to, found.wallets), (3, 2));
    }

    #[test]
    fn amounts_past_a_u128_name_nothing() {
        let b = Some("Binance");
        assert_eq!(
            pays_into(&[out(u128::MAX, "w", b), out(1, "w", b), out(1, "w", b)]),
            None
        );
        let found =
            pays_into(&[out(u128::MAX - 2, "w", b), out(1, "w", b), out(1, "w", b)]).unwrap();
        assert_eq!(found.amount, u128::MAX);
    }
}
