//! Account-chain (Ethereum, Tron) heuristics (`docs/TRACING.md` §4).

pub mod connect;

use ct_core::{AccountSummary, Address, CodeFamily, Confidence, EntityCategory};

use crate::btc::ServiceHint;

/// Activity (transactions or token transfers, whichever is larger) for a Medium "likely
/// service" hint. Same thresholds as Bitcoin's busy wallets.
pub const ACCOUNT_SERVICE_MEDIUM: u64 = 1_000;
/// Activity for a High hint.
pub const ACCOUNT_SERVICE_HIGH: u64 = 10_000;

/// A busy address is a likely service (exchange hot wallet, payment processor, …).
pub fn service_from_account(s: &AccountSummary) -> Option<ServiceHint> {
    let activity = s.tx_count.max(s.token_transfer_count);
    let confidence = if activity >= ACCOUNT_SERVICE_HIGH {
        Confidence::High
    } else if activity >= ACCOUNT_SERVICE_MEDIUM {
        Confidence::Medium
    } else {
        return None;
    };
    Some(ServiceHint {
        category: EntityCategory::UnknownService,
        confidence,
        evidence: vec![
            format!(
                "address has {} transactions and {} token transfers (busy wallet)",
                count(s.tx_count, s.tx_count_at_least),
                count(s.token_transfer_count, s.token_transfer_count_at_least)
            ),
            "counted over the address's whole history to date, not only up to this transfer".into(),
        ],
    })
}

/// A count as the source gave it: "at least N" when the source counted only that far.
fn count(n: u64, at_least: bool) -> String {
    if at_least {
        format!("at least {n}")
    } else {
        n.to_string()
    }
}

/// Verified contract names of smart-contract wallets: contracts that hold their owners' funds
/// the way a plain address does (a Safe multisig: `GnosisSafeProxy` for Safe 1.0 to 1.3,
/// `SafeProxy` for 1.4, as Etherscan named them). Funds in one are not pooled with other
/// people's; payments out of it are its owners', so a trace follows them as through any wallet
/// (TRACING.md §4). Kept for traces recorded before ADR-0024; newer ones match by code.
pub const CONTRACT_WALLET_NAMES: &[&str] = &["GnosisSafeProxy", "SafeProxy"];

/// Keccak-256 hashes of the code of Safe multisig proxies (ADR-0024): every proxy an official
/// Safe proxy factory creates has the same code. Checked on mainnet 2026-12-08 on four proxies
/// of each factory (v1.0.0 `0x12302f…613c`, v1.1.1 `0x76e2cf…1f9b`, v1.3.0 `0xa6b71e…6ab2`,
/// v1.4.1 `0x4e1dcf…ec67`).
pub const SAFE_PROXY_CODE_HASHES: &[&str] = &[
    // v1.0.0
    "0xf8fffcb9b9c73fbc4ffb6dc52f0001fa998951e0d4177894b1b899f7732b6eaf",
    // v1.1.1
    "0xaea7d4252f6245f301e540cfbee27d3a88de543af8e49c5c62405d5499fab7e5",
    // v1.3.0
    "0xb89c1b3bdf2cf8827818646bce9a8f6e372885f8c55e5c07acbd307cb133b000",
    // v1.4.1
    "0xd7d408ebcd99b2b70be43e20253d6d92a8ea8fab29bd3be7f55b10032331fb4c",
];

/// Whether a contract is a smart-contract wallet: its code is a Safe proxy's, or (traces
/// recorded before ADR-0024) its verified name is one. The wallet is followed, never stopped
/// at, so a false match costs a longer trace, not a wrong endpoint.
pub fn contract_wallet(s: &AccountSummary) -> bool {
    s.is_contract
        && (s
            .code_hash
            .as_deref()
            .is_some_and(|h| SAFE_PROXY_CODE_HASHES.contains(&h.to_ascii_lowercase().as_str()))
            || s.contract_name_source.is_none()
                && s.contract_name
                    .as_deref()
                    .is_some_and(|n| CONTRACT_WALLET_NAMES.contains(&n.trim())))
}

/// A contract's code is listed as one service's deposit contracts (TRACING.md §4.1a, ADR-0127)
/// when at least this many contracts that hold it were seen paying.
pub const DEPOSIT_CODE_MIN_PAYING: u64 = 5;
/// Of those, at least this share paid wallets of that one service.
pub const DEPOSIT_CODE_SAME_SERVICE_PERCENT: u64 = 95;
/// Seen paying for Medium. Below it the name is Low: said as a possibility, never an end's.
pub const DEPOSIT_CODE_MEDIUM_PAYING: u64 = 20;

/// How sure it is that one more contract with a listed code is the same service's (ADR-0127).
/// Never High: the count is of the contracts seen paying, not of all that hold the code.
pub fn deposit_code_confidence(family: &CodeFamily) -> Confidence {
    if family.paying >= DEPOSIT_CODE_MEDIUM_PAYING {
        Confidence::Medium
    } else {
        Confidence::Low
    }
}

/// One movement of an address's history of one asset, as the deposit check sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Move<'a> {
    In {
        from: &'a Address,
        amount: u128,
    },
    Out {
        to: &'a Address,
        amount: u128,
    },
    /// A fee the address paid, after the last movement of its transaction. Only the reserve
    /// test looks at it.
    Fee {
        amount: u128,
    },
}

/// A forwarded balance may leave this much behind (per mille of the payment) and still
/// count as "everything": deposit sweeps of the native coin keep a little for fees.
pub const SWEEP_LEFTOVER_PER_MILLE: u128 = 10;
/// Ether an exchange's own sweeps leave at a deposit address for later fees is a whole number
/// of ten-thousandths, to the last wei (ADR-0173): the balance before the payment, less the
/// payment, is a multiple of this. In wei.
pub const SWEEP_RESERVE_STEP: u128 = 100_000_000_000_000;
/// The most such a reserve may be, in wei (0.05 ether).
pub const SWEEP_RESERVE_MOST: u128 = 500 * SWEEP_RESERVE_STEP;
/// Sweeps and distinct senders for a High deposit-address reading.
pub const DEPOSIT_HIGH_SWEEPS: usize = 3;
pub const DEPOSIT_HIGH_SENDERS: usize = 2;

/// An exchange-style deposit address (TRACING.md §4.1): it receives from others and every
/// payment it makes forwards (nearly) its whole balance to one wallet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositPattern {
    /// Where every sweep went (the service's collecting wallet).
    pub destination: Address,
    pub sweeps: usize,
    pub senders: usize,
    pub confidence: Confidence,
    pub evidence: Vec<String>,
}

/// When a deposit address sweeps to several wallets of one labelled service (TRACING.md §4.5
/// rule 15 step 1b, ADR-0053: an exchange collecting into several hot wallets, or moving to a
/// new one), at most this many may carry no label of their own (the wallet the exchange moved
/// to, or from, before any list named it).
pub const DEPOSIT_MAX_UNLABELLED_COLLECTORS: usize = 1;

/// The most a sweep of `amount` may leave behind: `SWEEP_LEFTOVER_PER_MILLE` of it, rounded
/// down, exact for every `u128` (the product alone could pass `u128::MAX`).
fn sweep_leftover_most(amount: u128) -> u128 {
    amount / 1_000 * SWEEP_LEFTOVER_PER_MILLE + amount % 1_000 * SWEEP_LEFTOVER_PER_MILLE / 1_000
}

/// What the sweep test found on a history in which every payment is a sweep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sweeps {
    pub sweeps: usize,
    /// Distinct senders that are none of the collecting wallets.
    pub outside: usize,
    /// What the payments that are sweeps only by the reserve test left behind, in order.
    pub reserves: Vec<u128>,
}

impl Sweeps {
    /// The evidence sentence for the reserves, where there are any.
    pub fn reserve_evidence(&self) -> Option<String> {
        let mut amounts: Vec<String> = Vec::new();
        for r in &self.reserves {
            let n = r / SWEEP_RESERVE_STEP;
            let a = format!("0.{n:04}").trim_end_matches('0').to_string() + " ETH";
            if !amounts.contains(&a) {
                amounts.push(a);
            }
        }
        (!amounts.is_empty()).then(|| {
            format!(
                "{} of these payments left an exact round amount there for later fees ({}), as an exchange's automatic sweeps do",
                self.reserves.len(),
                amounts.join(", ")
            )
        })
    }
}

/// The sweep test (TRACING.md §4.5 rule 15 step 3) on an address's history of one asset
/// (oldest first): every payment goes to one of `collectors` and leaves at most
/// `SWEEP_LEFTOVER_PER_MILLE` of itself behind. With `reserve` (ether, collectors that are
/// labelled) a payment may instead leave an exact round reserve, when at least one payment of
/// a sum that is not round itself did (ADR-0173). `None` when a payment is not a sweep (or goes
/// elsewhere, or is more than the history shows was there, or the balance would pass
/// `u128::MAX`).
pub fn sweep_test(history: &[Move<'_>], collectors: &[&Address], reserve: bool) -> Option<Sweeps> {
    let mut balance: u128 = 0;
    // The balance less the fees paid, while the history adds up to one.
    let mut net: Option<u128> = reserve.then_some(0);
    let mut found = Sweeps::default();
    // A payment of a sum that is not round left a round one: nobody types that.
    let mut exact = false;
    let mut senders: Vec<&Address> = Vec::new();
    for m in history {
        match m {
            Move::In { from, amount } => {
                // Checked: a history whose amounts add up past u128::MAX (spam tokens near
                // 2^128) cannot be judged, so it shows no pattern.
                balance = balance.checked_add(*amount)?;
                net = net.map(|n| n + amount);
                if !senders.contains(from) {
                    senders.push(from);
                }
            }
            Move::Fee { amount } => net = net.and_then(|n| n.checked_sub(*amount)),
            Move::Out { to, amount } => {
                if !collectors.contains(to) {
                    return None;
                }
                // More paid out than the history shows coming in: part of it is not there to
                // read, so nothing says what the payment left behind.
                let left = balance.checked_sub(*amount)?;
                net = net.and_then(|n| n.checked_sub(*amount));
                let kept = net.filter(|n| {
                    *n > 0 && *n <= SWEEP_RESERVE_MOST && n.is_multiple_of(SWEEP_RESERVE_STEP)
                });
                exact |= kept.is_some() && !amount.is_multiple_of(SWEEP_RESERVE_STEP);
                if left > sweep_leftover_most(*amount) {
                    found.reserves.push(kept?);
                }
                balance = left;
                found.sweeps += 1;
            }
        }
    }
    if !found.reserves.is_empty() && !exact {
        return None;
    }
    // Funds came from someone other than the collecting wallets.
    found.outside = senders.iter().filter(|s| !collectors.contains(s)).count();
    Some(found)
}

/// Checks the deposit-address pattern on an address's history of one asset (oldest first).
/// `destination_is_service` says whether the common destination is a busy or labelled
/// service wallet; without that the pattern is only an owner emptying their wallet. `reserve`
/// as in [`sweep_test`].
pub fn deposit_pattern(
    history: &[Move<'_>],
    reserve: bool,
    destination_is_service: impl Fn(&Address) -> bool,
) -> Option<DepositPattern> {
    let mut destination: Option<&Address> = None;
    for m in history {
        if let Move::Out { to, .. } = m {
            match destination {
                None => destination = Some(to),
                Some(d) if d == *to => {}
                Some(_) => return None,
            }
        }
    }
    let destination = destination?;
    let found = sweep_test(history, &[destination], reserve)?;
    let (sweeps, outside) = (found.sweeps, found.outside);
    if sweeps == 0 || outside == 0 || !destination_is_service(destination) {
        return None;
    }
    let high = sweeps >= DEPOSIT_HIGH_SWEEPS && outside >= DEPOSIT_HIGH_SENDERS;
    let confidence = if high && found.reserves.is_empty() {
        Confidence::High
    } else {
        Confidence::Medium
    };
    let mut evidence = vec![
        format!(
            "every payment from this address ({sweeps}) forwarded its whole balance to {destination}"
        ),
        format!("it received from {outside} other address(es)"),
        format!("{destination} is a busy or labelled service wallet"),
    ];
    evidence.extend(found.reserve_evidence());
    Some(DepositPattern {
        destination: destination.clone(),
        sweeps,
        senders: outside,
        confidence,
        evidence,
    })
}

#[cfg(test)]
mod tests {

    #[test]
    fn safe_multisigs_are_wallets() {
        let mut s = AccountSummary {
            address: Address::parse(
                ct_core::Chain::Ethereum,
                "0x1db92e2eebc8e0c075a02bea49a2935bcd2dfcf4",
            )
            .unwrap(),
            is_contract: true,
            contract_name: Some("GnosisSafeProxy".into()),
            contract_name_source: None,
            code_hash: None,
            tx_count: 10,
            token_transfer_count: 0,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        };
        assert!(contract_wallet(&s));
        s.contract_name = Some("SafeProxy".into());
        assert!(contract_wallet(&s));
        s.contract_name = Some("UniswapV2Pair".into());
        assert!(!contract_wallet(&s));
        s.contract_name = None;
        assert!(!contract_wallet(&s));
        s.contract_name = Some("SafeProxy".into());
        s.is_contract = false;
        assert!(!contract_wallet(&s));
        // Since ADR-0024: by code (this address is a Safe 1.1.1 proxy, which its source
        // names `Proxy`).
        s.is_contract = true;
        s.contract_name = Some("Proxy".into());
        s.contract_name_source = Some("sourcify.dev".into());
        assert!(!contract_wallet(&s));
        s.code_hash =
            Some("0xaea7d4252f6245f301e540cfbee27d3a88de543af8e49c5c62405d5499fab7e5".into());
        assert!(contract_wallet(&s));
        // A Sourcify name alone is not enough.
        s.code_hash = None;
        s.contract_name = Some("SafeProxy".into());
        assert!(!contract_wallet(&s));
    }

    use super::*;
    use ct_core::Chain;

    fn a(n: u8) -> Address {
        Address::parse(
            Chain::Ethereum,
            &format!("0x{}", format!("{n:02x}").repeat(20)),
        )
        .unwrap()
    }

    fn summary(tx: u64, tokens: u64) -> AccountSummary {
        AccountSummary {
            address: a(1),
            is_contract: false,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count: tx,
            token_transfer_count: tokens,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 0,
            first_seen: None,
            last_seen: None,
        }
    }

    #[test]
    fn busy_accounts_are_services() {
        assert!(service_from_account(&summary(10, 999)).is_none());
        assert_eq!(
            service_from_account(&summary(10, 1_000))
                .unwrap()
                .confidence,
            Confidence::Medium
        );
        assert_eq!(
            service_from_account(&summary(25_000, 0))
                .unwrap()
                .confidence,
            Confidence::High
        );
    }

    #[test]
    fn lower_bound_counts_say_at_least() {
        let mut s = summary(10_000, 300);
        s.tx_count_at_least = true;
        let hint = service_from_account(&s).unwrap();
        assert_eq!(
            hint.evidence[0],
            "address has at least 10000 transactions and 300 token transfers (busy wallet)"
        );
        s.tx_count_at_least = false;
        s.token_transfer_count_at_least = true;
        let hint = service_from_account(&s).unwrap();
        assert_eq!(
            hint.evidence[0],
            "address has 10000 transactions and at least 300 token transfers (busy wallet)"
        );
    }

    #[test]
    fn deposit_addresses_forward_everything_to_one_service() {
        let (user, user2, hot, other) = (a(1), a(2), a(3), a(4));
        let busy = |d: &Address| *d == hot;
        // One deposit, one full sweep: Medium.
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 500,
            },
        ];
        let p = deposit_pattern(&h, false, busy).unwrap();
        assert_eq!(
            (p.sweeps, p.senders, p.confidence),
            (1, 1, Confidence::Medium)
        );
        // Three sweeps from two senders: High.
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 500,
            },
            Move::In {
                from: &user2,
                amount: 70,
            },
            Move::Out {
                to: &hot,
                amount: 70,
            },
            Move::In {
                from: &user,
                amount: 30,
            },
            Move::Out {
                to: &hot,
                amount: 30,
            },
        ];
        assert_eq!(
            deposit_pattern(&h, false, busy).unwrap().confidence,
            Confidence::High
        );
        // Keeps a part: not a sweep.
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 400,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_none());
        // Pays two places: an ordinary wallet.
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 250,
            },
            Move::Out {
                to: &other,
                amount: 250,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_none());
        // Forwards everything, but to a quiet wallet: an owner moving funds.
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &other,
                amount: 500,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_none());
        // A little left for fees still counts as everything (1%).
        let h = [
            Move::In {
                from: &user,
                amount: 1_000,
            },
            Move::Out {
                to: &hot,
                amount: 995,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_some());
    }

    #[test]
    fn the_edges_of_the_deposit_pattern() {
        let (user, hot) = (a(1), a(3));
        let busy = |d: &Address| *d == hot;
        let forwards = |received: u128, sent: u128| {
            let h = [
                Move::In {
                    from: &user,
                    amount: received,
                },
                Move::Out {
                    to: &hot,
                    amount: sent,
                },
            ];
            deposit_pattern(&h, false, busy).is_some()
        };
        // What stays behind may be up to `SWEEP_LEFTOVER_PER_MILLE` of what was sent on:
        // exactly that much is still a sweep, one unit more is not.
        assert_eq!(SWEEP_LEFTOVER_PER_MILLE, 10);
        assert!(forwards(1_010, 1_000));
        assert!(!forwards(1_011, 1_000));
        // Funded only by the wallet it pays: nobody deposited, no pattern.
        let h = [
            Move::In {
                from: &hot,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 500,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_none());
        let found = sweep_test(&h, &[&hot], false).unwrap();
        assert_eq!((found.sweeps, found.outside), (1, 0));
        // Received and never sent on: no pattern.
        let h = [Move::In {
            from: &user,
            amount: 500,
        }];
        assert!(deposit_pattern(&h, false, busy).is_none());
        let found = sweep_test(&h, &[&hot], false).unwrap();
        assert_eq!((found.sweeps, found.outside), (0, 1));
        // High needs both: three sweeps of one sender's deposits stay Medium, and so do two
        // sweeps from two senders.
        let (user2, mut h) = (a(2), Vec::new());
        for amount in [500, 70, 30] {
            h.push(Move::In {
                from: &user,
                amount,
            });
            h.push(Move::Out { to: &hot, amount });
        }
        let p = deposit_pattern(&h, false, busy).unwrap();
        assert_eq!(
            (p.sweeps, p.senders, p.confidence),
            (3, 1, Confidence::Medium)
        );
        let h = [
            Move::In {
                from: &user,
                amount: 500,
            },
            Move::Out {
                to: &hot,
                amount: 500,
            },
            Move::In {
                from: &user2,
                amount: 70,
            },
            Move::Out {
                to: &hot,
                amount: 70,
            },
        ];
        let p = deposit_pattern(&h, false, busy).unwrap();
        assert_eq!(
            (p.sweeps, p.senders, p.confidence),
            (2, 2, Confidence::Medium)
        );
    }

    fn paid_in_then_out(amount_in: u128, amount_out: u128) -> Option<(usize, usize)> {
        let (user, hot) = (a(1), a(3));
        let h = [
            Move::In {
                from: &user,
                amount: amount_in,
            },
            Move::Out {
                to: &hot,
                amount: amount_out,
            },
        ];
        sweep_test(&h, &[&hot], false).map(|s| (s.sweeps, s.outside))
    }

    #[test]
    fn a_payment_of_more_than_came_in_is_no_sweep() {
        assert_eq!(paid_in_then_out(10, 100), None);
        assert_eq!(paid_in_then_out(99, 100), None);
        assert_eq!(paid_in_then_out(100, 100), Some((1, 1)));
    }

    #[test]
    fn the_most_a_sweep_may_leave_is_exact_at_any_size() {
        // 1% of the payment and not a unit more, small amounts rounded down.
        assert_eq!(paid_in_then_out(1_010, 1_000), Some((1, 1)));
        assert_eq!(paid_in_then_out(1_011, 1_000), None);
        assert_eq!(paid_in_then_out(100, 99), None);
        assert_eq!(paid_in_then_out(202, 199), None);
        assert_eq!(paid_in_then_out(200, 199), Some((1, 1)));
        // Amounts whose thousandfold passes u128::MAX.
        let max = u128::MAX;
        assert_eq!(paid_in_then_out(max / 4 * 3, max / 2), None);
        let paid = max / 2;
        assert_eq!(paid_in_then_out(paid + paid / 100, paid), Some((1, 1)));
        assert_eq!(paid_in_then_out(paid + paid / 100 + 1, paid), None);
    }

    /// One sender's payments in (positive), payments out (negative) and their fees, in wei.
    fn reserve_test(moves: &[(i128, u128)], reserve: bool) -> Option<Sweeps> {
        let (user, hot) = (a(1), a(3));
        let mut h = Vec::new();
        for &(sum, fee) in moves {
            let amount = sum.unsigned_abs();
            h.push(if sum > 0 {
                Move::In {
                    from: &user,
                    amount,
                }
            } else {
                Move::Out { to: &hot, amount }
            });
            h.push(Move::Fee { amount: fee });
        }
        sweep_test(&h, &[&hot], reserve)
    }

    #[test]
    fn a_sweep_may_leave_an_exact_round_reserve() {
        const MILLI: i128 = 10 * SWEEP_RESERVE_STEP as i128;
        // 0.0542… in, all but 0.002 out, 0.00004 of it gone in the fee; then a second deposit.
        let (first, fee) = (54_222_084_953_828_976, 35_327_853_855);
        let second = 70_000_000_000_000_001;
        let one = [(first, 0), (-(first - 2 * MILLI), fee)];
        let two = [one[0], one[1], (second, 0), (-(second - fee as i128), fee)];
        let found = reserve_test(&two, true).unwrap();
        assert_eq!((found.sweeps, found.outside), (2, 1));
        assert_eq!(found.reserves, [20 * SWEEP_RESERVE_STEP; 2]);
        assert_eq!(
            found.reserve_evidence().unwrap(),
            "2 of these payments left an exact round amount there for later fees (0.002 ETH), as an exchange's automatic sweeps do"
        );
        // Only where it is asked for.
        assert_eq!(reserve_test(&one, false), None);
        // A wei more or less is no reserve, nor is one above the most.
        for left in [2 * MILLI - 1, 2 * MILLI + 1, 51 * MILLI] {
            assert_eq!(reserve_test(&[(first, 0), (left - first, fee)], true), None);
        }
        assert!(reserve_test(&[(first, 0), (50 * MILLI - first, fee)], true).is_some());
        // Round sums in and out leave a round sum too, and anyone may type them.
        let typed = [(60 * MILLI, 0), (-50 * MILLI, fee)];
        assert_eq!(reserve_test(&typed, true), None);
        // Unless another payment shows that the sweeps are automatic.
        let both = [
            one[0],
            one[1],
            (60 * MILLI + fee as i128, 0),
            (-50 * MILLI, fee),
        ];
        assert_eq!(
            reserve_test(&both, true).unwrap().reserves,
            [20 * SWEEP_RESERVE_STEP, 120 * SWEEP_RESERVE_STEP]
        );
        // Fees above what is left: the history lacks something, so no reserve is read.
        let short = [
            (first, 0),
            (-(first - 2 * MILLI), 30 * SWEEP_RESERVE_STEP),
            (second, 0),
            (-(second - 2 * MILLI), 0),
        ];
        assert_eq!(reserve_test(&short, true), None);
    }

    #[test]
    fn deposit_amounts_past_u128_show_no_pattern() {
        // Spam-token amounts that add up past u128::MAX: no panic, no pattern.
        let (user, hot) = (a(1), a(3));
        let busy = |d: &Address| *d == hot;
        let h = [
            Move::In {
                from: &user,
                amount: u128::MAX - 1,
            },
            Move::In {
                from: &user,
                amount: 2,
            },
            Move::Out {
                to: &hot,
                amount: u128::MAX,
            },
        ];
        assert!(deposit_pattern(&h, false, busy).is_none());
    }
}
