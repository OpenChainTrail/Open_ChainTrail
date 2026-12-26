//! Whose deposit address an account on Tron possibly is, by who pays its fees
//! (`docs/TRACING.md` §4.13, ADR-0150).
//!
//! A new account on Tron holds no TRX, so it cannot pay for a transaction. A company that gives
//! its customers deposit addresses lends them energy from a wallet of its own. Where that wallet
//! was seen serving one company's addresses and nobody else's, an address it lent to is possibly
//! that company's too, even before the money on it is moved on.
//!
//! The rule is quiet wherever something speaks against it: lenders of two companies, a payment
//! into another company's wallet, or more payees than a deposit address has. Silence is no
//! finding: the wallet that lent may only be missing from the list.

use ct_core::Confidence;

use crate::pays_into::without_wallet_number;

/// The heuristic's id in claims.
pub const FEE_PAYER_HEURISTIC: &str = "service.fee_payer";
/// A listed lender counts for a loan this many days before its first and after its last
/// sighting: wallets are replaced, and the list does not say by whom.
pub const FEE_LENDER_GRACE_DAYS: u64 = 180;
/// An address that paid more addresses than this on the page read is a paying wallet, not a
/// deposit address.
pub const FEE_PAYER_MAX_PAYEES: usize = 10;
/// High only where the lender was seen serving one company in at least this many periods.
pub const FEE_LENDER_HIGH_PERIODS: u32 = 2;

const DAY: u64 = 86_400;

/// A loan by a wallet the list holds, with what the list and the wallet's own label say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedLoan<'a> {
    pub time: u64,
    /// First and last day the lender was seen serving one company only (Unix seconds).
    pub first: u64,
    pub last: u64,
    pub periods: u32,
    /// The company the lender's label names, and how sure that label is.
    pub company: &'a str,
    pub label: Confidence,
}

/// An address the account paid, and every company its labels name (none: no label).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payee<'a> {
    pub address: &'a str,
    pub companies: Vec<&'a str>,
}

/// What [`fee_payer`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeePayer {
    pub company: String,
    pub confidence: Confidence,
    /// The loans it rests on, as indexes into those given.
    pub loans: Vec<usize>,
}

/// The company whose deposit address an account possibly is, from the loans to it by listed
/// wallets and the addresses it paid USDT. `None` where nothing or two things are said. The name
/// is never surer than the lender's own label.
pub fn fee_payer(loans: &[ListedLoan<'_>], paid: &[Payee<'_>]) -> Option<FeePayer> {
    let grace = FEE_LENDER_GRACE_DAYS * DAY;
    let counted: Vec<usize> = (0..loans.len())
        .filter(|i| {
            let l = &loans[*i];
            l.time.saturating_add(grace) >= l.first && l.time <= l.last.saturating_add(grace)
        })
        .collect();
    let company = without_wallet_number(loans[*counted.first()?].company);
    let is_it = |name: &str| without_wallet_number(name) == company;
    if company.is_empty() || !counted.iter().all(|i| is_it(loans[*i].company)) {
        return None;
    }
    let elsewhere = |p: &Payee<'_>| !p.companies.iter().all(|c| is_it(c));
    if paid.iter().any(elsewhere) {
        return None;
    }
    let mut payees: Vec<&str> = paid.iter().map(|p| p.address).collect();
    payees.sort_unstable();
    payees.dedup();
    if payees.len() > FEE_PAYER_MAX_PAYEES {
        return None;
    }
    let confidence = counted
        .iter()
        .map(|i| {
            let l = &loans[*i];
            let seen = if l.periods >= FEE_LENDER_HIGH_PERIODS {
                Confidence::High
            } else {
                Confidence::Medium
            };
            seen.min(l.label)
        })
        .max()?;
    Some(FeePayer {
        company: company.to_string(),
        confidence,
        loans: counted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: u64 = 1_750_000_000;
    const LAST: u64 = 1_790_000_000;

    fn loan(company: &'static str, time: u64) -> ListedLoan<'static> {
        ListedLoan {
            time,
            first: FIRST,
            last: LAST,
            periods: 5,
            company,
            label: Confidence::High,
        }
    }

    fn paid(address: &'static str, companies: &[&'static str]) -> Payee<'static> {
        Payee {
            address,
            companies: companies.to_vec(),
        }
    }

    #[test]
    fn a_loan_names_the_company_before_anything_is_paid_on() {
        let f = fee_payer(&[loan("HTX", LAST)], &[]).unwrap();
        assert_eq!(
            (f.company.as_str(), f.confidence),
            ("HTX", Confidence::High)
        );
        assert_eq!(f.loans, vec![0]);
        assert_eq!(fee_payer(&[], &[]), None);
    }

    #[test]
    fn the_level_is_the_lower_of_the_periods_and_the_label() {
        let once = ListedLoan {
            periods: FEE_LENDER_HIGH_PERIODS - 1,
            ..loan("HTX", LAST)
        };
        assert_eq!(
            fee_payer(&[once], &[]).unwrap().confidence,
            Confidence::Medium
        );
        let unsure = ListedLoan {
            label: Confidence::Medium,
            ..loan("HTX", LAST)
        };
        assert_eq!(
            fee_payer(&[unsure], &[]).unwrap().confidence,
            Confidence::Medium
        );
        // Two lenders of the company: the surer one decides.
        assert_eq!(
            fee_payer(&[once, loan("HTX 2", LAST)], &[])
                .unwrap()
                .confidence,
            Confidence::High
        );
    }

    #[test]
    fn a_loan_far_from_the_sightings_says_nothing() {
        let grace = FEE_LENDER_GRACE_DAYS * 86_400;
        for (time, said) in [
            (FIRST - grace, true),
            (FIRST - grace - 1, false),
            (LAST + grace, true),
            (LAST + grace + 1, false),
        ] {
            assert_eq!(fee_payer(&[loan("HTX", time)], &[]).is_some(), said);
        }
        // One out of date beside one that counts: only the second is named, whoever the first is.
        let f = fee_payer(&[loan("OKX", 0), loan("HTX", LAST)], &[]).unwrap();
        assert_eq!((f.company.as_str(), f.loans), ("HTX", vec![1]));
    }

    #[test]
    fn what_speaks_against_it_silences_it() {
        let l = [loan("HTX", LAST)];
        assert_eq!(fee_payer(&[l[0], loan("OKX", LAST)], &[]), None);
        assert!(fee_payer(&l, &[paid("a", &["HTX"]), paid("b", &[])]).is_some());
        assert_eq!(fee_payer(&l, &[paid("a", &["OKX"])]), None);
        assert_eq!(fee_payer(&l, &[paid("a", &["HTX", "OKX"])]), None);
        const TEN: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
        let mut many: Vec<Payee<'_>> = TEN.iter().map(|a| paid(a, &[])).collect();
        many.push(paid("0", &[]));
        assert!(fee_payer(&l, &many).is_some(), "one address paid twice");
        many.push(paid("10", &[]));
        assert_eq!(fee_payer(&l, &many), None);
    }
}
