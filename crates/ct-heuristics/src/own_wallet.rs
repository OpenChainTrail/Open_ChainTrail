//! Whose own wallet an account without a name likely is, by what its payers also paid and by whom
//! it pays itself (TRACING.md §4.17, ADR-0197). The address page asks it of an account that is no
//! customer's deposit address (§4.16).

use std::collections::{BTreeMap, BTreeSet};

use crate::whose::Coin;

pub const OWN_WALLET_HEURISTIC: &str = "service.whose_own_wallet";

/// Newest payments read, each way.
pub const OWN_PAYMENTS_READ: usize = 1_000;
/// Fewer payers are not asked: a person's wallet has a few.
pub const OWN_PAYERS_LEAST: usize = 10;
/// Payers whose own payments are read, spread over the list, and how many of each.
pub const OWN_PAYERS_ASKED: usize = 16;
pub const OWN_PAYER_PAYMENTS: usize = 100;
/// A payer is counted from a payment of this many dollars, or [`OWN_LEAST_WEI`]: dust is sent to anybody.
pub const OWN_LEAST_DOLLARS: u128 = 10;
pub const OWN_LEAST_WEI: u128 = 3_000_000_000_000_000;
/// A customer's deposit address pays this many addresses at most.
pub const OWN_PAYER_PAYS_MOST: usize = 3;
/// Payers of that kind that also paid one company's own wallets, at least.
pub const OWN_PAYERS_AGREE: usize = 2;
/// Of all that point to a company, by payers or by worth, at least this share names the one.
pub const OWN_ONE_COMPANY_PERCENT: u128 = 90;
/// Money one way only, into two wallets of an exchange, counts from this many recipients: fewer may be
/// a customer's.
pub const OWN_RECIPIENTS_LEAST: usize = 20;
/// Of the worth it paid out, at least this share went to the one exchange's own wallets.
pub const OWN_TO_EXCHANGE_PERCENT: u128 = 5;
/// And at least this much, in dollars.
pub const OWN_TO_EXCHANGE_DOLLARS: u128 = 1_000;
/// Ether beside dollar tokens: only to weigh one against the other.
pub const OWN_ETHER_DOLLARS: u128 = 3_000;

const DOLLAR: u128 = 1_000_000;

/// An amount in millionths of a dollar, ether at [`OWN_ETHER_DOLLARS`].
pub fn rough_worth(coin: Coin, raw: u128) -> u128 {
    match coin {
        Coin::Native => raw / 1_000_000 * OWN_ETHER_DOLLARS / 1_000_000,
        Coin::Dollar(_) => raw,
    }
}

/// Whether a payment makes its sender a payer.
pub fn counts_as_payer(coin: Coin, raw: u128) -> bool {
    match coin {
        Coin::Native => raw >= OWN_LEAST_WEI,
        Coin::Dollar(_) => raw >= OWN_LEAST_DOLLARS * DOLLAR,
    }
}

/// Which of `payers` are asked, newest first: spread over the list. None where there are too few.
pub fn payers_to_ask<T: Clone>(payers: &[T]) -> Vec<T> {
    if payers.len() < OWN_PAYERS_LEAST {
        return Vec::new();
    }
    let step = (payers.len() / OWN_PAYERS_ASKED).max(1);
    payers
        .iter()
        .step_by(step)
        .take(OWN_PAYERS_ASKED)
        .cloned()
        .collect()
}

/// One payer without a name, and what its newest payments show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payer<'a> {
    /// Addresses it paid.
    pub paid: usize,
    /// Companies whose own wallets are among them, without the address asked about.
    pub companies: BTreeSet<&'a str>,
}

/// One payment between the address and somebody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flow<'a> {
    pub other: &'a str,
    /// [`rough_worth`].
    pub worth: u128,
    /// The company whose own wallet the other side is.
    pub company: Option<&'a str>,
}

/// The one with at least [`OWN_ONE_COMPANY_PERCENT`] of what all have together, and at least `least`.
fn one<'a>(of: &BTreeMap<&'a str, u128>, least: u128) -> Option<&'a str> {
    let all = of.values().try_fold(0u128, |a, v| a.checked_add(*v))?;
    let (name, most) = of.iter().max_by_key(|(_, v)| **v)?;
    let enough = most.checked_mul(100)? >= all.checked_mul(OWN_ONE_COMPANY_PERCENT)?;
    (*most >= least && enough).then_some(*name)
}

/// By its payers: customers' deposit addresses are emptied into one wallet of their company, later
/// into another.
fn by_payers<'a>(payers: &[Payer<'a>]) -> Option<&'a str> {
    let mut votes: BTreeMap<&str, u128> = BTreeMap::new();
    for p in payers.iter().filter(|p| p.paid <= OWN_PAYER_PAYS_MOST) {
        for c in &p.companies {
            *votes.entry(c).or_default() += 1;
        }
    }
    one(&votes, OWN_PAYERS_AGREE as u128)
}

/// The one company whose own wallets got what left for any company's, or sent what came from any, with
/// the worth of it.
fn company_of<'a>(flows: &[Flow<'a>]) -> Option<(&'a str, u128)> {
    let mut worth: BTreeMap<&str, u128> = BTreeMap::new();
    for f in flows {
        if let Some(c) = f.company {
            let sum = worth.entry(c).or_default();
            *sum = sum.checked_add(f.worth)?;
        }
    }
    let company = one(&worth, OWN_TO_EXCHANGE_DOLLARS * DOLLAR)?;
    Some((company, worth[company]))
}

/// By its own payments: a company moves money between its wallets. Money that only goes to an exchange
/// may be a partner's, so the exchange must pay it too, or, where it pays many, two of its wallets be paid.
fn by_payments<'a>(out: &[Flow<'a>], come: &[Flow<'a>]) -> Option<&'a str> {
    let (company, worth) = company_of(out)?;
    let all = out.iter().try_fold(0u128, |a, f| a.checked_add(f.worth))?;
    if worth.checked_mul(100)? < all.checked_mul(OWN_TO_EXCHANGE_PERCENT)? {
        return None;
    }
    if company_of(come).is_some_and(|(c, _)| c == company) {
        return Some(company);
    }
    let to: BTreeSet<&str> = out.iter().map(|f| f.other).collect();
    let its = |f: &&Flow<'_>| f.company == Some(company);
    let wallets: BTreeSet<&str> = out.iter().filter(its).map(|f| f.other).collect();
    (to.len() >= OWN_RECIPIENTS_LEAST && wallets.len() >= 2).then_some(company)
}

/// What [`whose_own`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Own<'a> {
    pub company: &'a str,
    /// It may be a customer's deposit address that only the company itself paid into: its payers do not
    /// say otherwise, and it pays one address.
    pub or_deposit: bool,
}

/// The company whose own wallet the address likely is. `payers`: none where there are too few.
/// `is_exchange`: its own payments name only an exchange; the customers of a payment firm or a
/// gambling site pay both ways too. Signs that disagree say nothing.
pub fn whose_own<'a>(
    payers: &[Payer<'a>],
    out: &[Flow<'a>],
    come: &[Flow<'a>],
    is_exchange: impl Fn(&str) -> bool,
) -> Option<Own<'a>> {
    let a = by_payers(payers);
    let b = by_payments(out, come).filter(|c| is_exchange(c));
    if a.is_some() && b.is_some() && a != b {
        return None;
    }
    Some(Own {
        company: a.or(b)?,
        or_deposit: a.is_none() && out.iter().all(|f| f.other == out[0].other),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payer(paid: usize, companies: &[&'static str]) -> Payer<'static> {
        Payer {
            paid,
            companies: companies.iter().copied().collect(),
        }
    }
    fn flow(other: &'static str, dollars: u128, company: Option<&'static str>) -> Flow<'static> {
        Flow {
            other,
            worth: dollars * DOLLAR,
            company,
        }
    }
    const NOBODY: [&str; 20] = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
        "s", "t",
    ];
    const K: Option<&str> = Some("Kraken");
    /// Pays twenty customers, and `dollars` to Kraken.
    fn pays(dollars: u128) -> Vec<Flow<'static>> {
        let mut v: Vec<_> = NOBODY.iter().map(|n| flow(n, 1_000, None)).collect();
        v.push(flow("k1", dollars, K));
        v
    }
    fn said(
        p: &[Payer<'static>],
        o: &[Flow<'static>],
        i: &[Flow<'static>],
    ) -> Option<&'static str> {
        whose_own(p, o, i, |c| c != "Casino").map(|o| o.company)
    }

    #[test]
    fn payers_that_also_paid_one_company_name_it() {
        let two = [payer(2, &["Kraken"]), payer(3, &["Kraken"]), payer(1, &[])];
        assert_eq!(said(&two, &[], &[]), K);
        assert_eq!(said(&two[..1], &[], &[]), None);
        // A payer of many is a person, or a service.
        assert_eq!(
            said(&[two[0].clone(), payer(4, &["Kraken"])], &[], &[]),
            None
        );
        // Another company beside it: two of three are not enough.
        let mut mixed = two.to_vec();
        mixed.push(payer(2, &["Binance"]));
        assert_eq!(said(&mixed, &[], &[]), None);
    }

    #[test]
    fn money_both_ways_or_to_two_of_its_wallets_names_an_exchange() {
        let back = [flow("k2", 5_000, K)];
        assert_eq!(said(&[], &pays(2_000), &back), K);
        // Only one way, into one wallet: a partner does that too.
        assert_eq!(said(&[], &pays(2_000), &[]), None);
        let mut two = pays(2_000);
        two.push(flow("k2", 10, K));
        assert_eq!(said(&[], &two, &[]), K);
        // Too little of all it pays, too little at all, or too few recipients.
        assert_eq!(said(&[], &pays(1_001), &back), None);
        assert_eq!(said(&[], &pays(900), &back), None);
        assert_eq!(said(&[], &two[3..], &[]), None);
        // Both ways it needs no other recipient; but then it may be a deposit address.
        let alone = [flow("k1", 2_000, K)];
        let own = whose_own(&[], &alone, &back, |_| true).unwrap();
        assert_eq!((own.company, own.or_deposit), ("Kraken", true));
        assert!(
            !whose_own(&[], &pays(2_000), &back, |_| true)
                .unwrap()
                .or_deposit
        );
        // A gambling site's customers pay both ways as well.
        let casino = |v: Vec<Flow<'static>>| -> Vec<Flow<'static>> {
            v.into_iter()
                .map(|f| Flow {
                    company: f.company.map(|_| "Casino"),
                    ..f
                })
                .collect()
        };
        assert_eq!(
            said(&[], &casino(pays(2_000)), &casino(back.to_vec())),
            None
        );
        // The two signs disagree.
        let binance = [payer(2, &["Binance"]), payer(2, &["Binance"])];
        assert_eq!(said(&binance, &pays(2_000), &back), None);
    }

    #[test]
    fn who_is_asked_is_spread_over_the_payers() {
        let list: Vec<usize> = (0..100).collect();
        let asked = payers_to_ask(&list);
        assert_eq!((asked.len(), asked[1]), (OWN_PAYERS_ASKED, 6));
        assert!(payers_to_ask(&list[..OWN_PAYERS_LEAST - 1]).is_empty());
        assert_eq!(rough_worth(Coin::Native, OWN_LEAST_WEI), 9 * DOLLAR);
        assert!(counts_as_payer(Coin::Native, OWN_LEAST_WEI));
        assert!(!counts_as_payer(
            Coin::Dollar(0),
            OWN_LEAST_DOLLARS * DOLLAR - 1
        ));
    }
}
