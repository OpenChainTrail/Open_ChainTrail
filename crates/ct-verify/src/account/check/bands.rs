//! How active an address is, by the bands the engine's verdicts turn on.

use crate::account::facts::{Activity, FactSource};

use super::plan::{COUNT_ROWS, COUNT_STEP};

/// The busy-wallet limits as TRACING.md §4 states them, written here again: the checker's own
/// numbers, so a wrong one in the engine is found and not agreed with. A test holds the two
/// and the document together.
const BUSY_MEDIUM: u64 = 1_000;

/// The code of the Safe multisig's proxies (v1.0.0, v1.1.1, v1.3.0, v1.4.1) and, for a trace recorded
/// before codes were kept, their verified names, as TRACING.md §4 says: the checker's own copy.
const SAFE_CODES: [&str; 4] = [
    "0xf8fffcb9b9c73fbc4ffb6dc52f0001fa998951e0d4177894b1b899f7732b6eaf",
    "0xaea7d4252f6245f301e540cfbee27d3a88de543af8e49c5c62405d5499fab7e5",
    "0xb89c1b3bdf2cf8827818646bce9a8f6e372885f8c55e5c07acbd307cb133b000",
    "0xd7d408ebcd99b2b70be43e20253d6d92a8ea8fab29bd3be7f55b10032331fb4c",
];
const SAFE_NAMES: [&str; 2] = ["GnosisSafeProxy", "SafeProxy"];

/// Whether a contract holds one owner's funds as a plain address does (a Safe multisig).
fn owners_wallet(a: &ct_core::AccountSummary) -> bool {
    let by_code = a
        .code_hash
        .as_deref()
        .is_some_and(|h| SAFE_CODES.iter().any(|c| c.eq_ignore_ascii_case(h)));
    let by_name = a.contract_name_source.is_none()
        && a.contract_name
            .as_deref()
            .is_some_and(|n| SAFE_NAMES.contains(&n.trim()));
    a.is_contract && (by_code || by_name)
}

pub(super) const BUSY_HIGH: u64 = 10_000;

/// The busy-wallet band of a count: 0 below Medium, 1 Medium, 2 High
/// (`ct_heuristics::account::service_from_account`).
pub(super) fn band(activity: u64) -> u8 {
    if activity >= BUSY_HIGH {
        2
    } else if activity >= BUSY_MEDIUM {
        1
    } else {
        0
    }
}

fn band_name(b: u8) -> &'static str {
    match b {
        0 => "under 1,000 movements (not a busy wallet)",
        1 => "1,000 to 9,999 movements (busy wallet, Medium)",
        _ => "10,000 movements or more (busy wallet, High)",
    }
}

pub(super) struct Bands {
    /// At least one source could count.
    pub(super) counted: bool,
    /// No inference rests on the counts (a contract that is not a wallet).
    pub(super) moot: bool,
    /// Why the band is not confirmed (empty: confirmed by every counting source).
    pub(super) problems: Vec<String>,
    /// What a lower bound confirmed only in part (no inference rests on the rest).
    pub(super) notes: Vec<String>,
}

/// The band a source puts an address in, up to block `tip` (counted no further than Medium where
/// the trace says no more than "at least": `to_medium`). Each count is asked for a step of
/// [`COUNT_STEP`] at a time (a counting source goes on from where it stopped), and `tick` told
/// the work each step took, so a busy address's long count shows its progress (ADR-0093).
async fn source_band(
    s: &dyn FactSource,
    address: &str,
    tip: u64,
    to_medium: bool,
    tick: &mut (dyn FnMut(u64) + Send),
) -> ct_providers::Result<u8> {
    let tx_m = counted_at_least(s, address, Activity::Transactions, BUSY_MEDIUM, tip, tick).await?;
    let tok_m =
        counted_at_least(s, address, Activity::TokenTransfers, BUSY_MEDIUM, tip, tick).await?;
    if !tx_m && !tok_m {
        return Ok(0);
    }
    if to_medium {
        return Ok(1);
    }
    let tx_h =
        tx_m && counted_at_least(s, address, Activity::Transactions, BUSY_HIGH, tip, tick).await?;
    let tok_h = tok_m
        && counted_at_least(s, address, Activity::TokenTransfers, BUSY_HIGH, tip, tick).await?;
    Ok(if tx_h || tok_h { 2 } else { 1 })
}

/// Whether `address` had at least `n` movements of `kind` by block `tip`, asked for a step of
/// [`COUNT_STEP`] at a time: the same answer as asking for `n` at once.
async fn counted_at_least(
    s: &dyn FactSource,
    address: &str,
    kind: Activity,
    n: u64,
    tip: u64,
    tick: &mut (dyn FnMut(u64) + Send),
) -> ct_providers::Result<bool> {
    let mut k = COUNT_STEP.min(n);
    loop {
        if !s.activity_at_least(address, kind, k, tip).await? {
            return Ok(false);
        }
        if k >= n {
            return Ok(true);
        }
        tick(COUNT_STEP / COUNT_ROWS);
        k = (k + COUNT_STEP).min(n);
    }
}

pub(super) async fn activity_bands(
    address: &str,
    a: &ct_core::AccountSummary,
    sources: &[&dyn FactSource],
    tip: u64,
    tick: &mut (dyn FnMut(u64) + Send),
) -> Bands {
    let recorded = band(a.tx_count.max(a.token_transfer_count));
    let recorded_text = || {
        format!(
            "recorded {}{} transactions and {}{} token transfers ({})",
            if a.tx_count_at_least { "at least " } else { "" },
            a.tx_count,
            if a.token_transfer_count_at_least {
                "at least "
            } else {
                ""
            },
            a.token_transfer_count,
            band_name(recorded),
        )
    };
    let mut out = Bands {
        counted: false,
        moot: false,
        problems: Vec::new(),
        notes: Vec::new(),
    };
    let to_medium = recorded == 1 && (a.tx_count_at_least || a.token_transfer_count_at_least);
    for s in sources {
        match source_band(*s, address, tip, to_medium, tick).await {
            Ok(b) if b == recorded => out.counted = true,
            Ok(b) => {
                out.counted = true;
                out.problems.push(format!(
                    "activity: {}; {} counts {} up to block {tip}",
                    recorded_text(),
                    s.name(),
                    band_name(b)
                ));
            }
            Err(ct_providers::ProviderError::Unsupported(_)) => {}
            Err(e) => {
                out.counted = true;
                out.problems
                    .push(format!("activity could not be counted: {e}"));
            }
        }
    }
    if out.counted {
        return out;
    }
    // No source counts: the transactions it had sent (its nonce) are a lower bound of its
    // activity (ADR-0024). A contract's nonce counts the contracts it created instead.
    if a.is_contract {
        // A contract that is not a contract wallet ends the trace whatever its activity
        // (TRACING.md §4, "Endpoints"): no inference rests on its counts. Whether it is one
        // rests on its code hash, read again below (`code_checks`): a contract recorded
        // without one (before ADR-0024, or on Tron) is a wallet or not by a name nothing
        // checks, so its counts stay needed.
        out.moot = a.code_hash.is_some() && !owners_wallet(a);
        if recorded == 0 {
            return out;
        }
        if out.moot {
            out.notes.push(format!(
                "activity: {}; not checked (no source counts a contract's activity), and \
                 nothing rests on it: a contract that is not a wallet ends the trace whatever \
                 its activity",
                recorded_text()
            ));
            return out;
        }
        // Only where a nonce could have been the lower bound (else the trace's gap on
        // activity counts as a whole says it already).
        for s in sources {
            if !matches!(
                s.nonce_at(address, tip).await,
                Err(ct_providers::ProviderError::Unsupported(_))
            ) {
                out.problems.push(format!(
                    "activity: {}; not checked: no source counts a contract's activity (its nonce counts only the contracts it created)",
                    recorded_text()
                ));
                break;
            }
        }
        return out;
    }
    for s in sources {
        let sent = match s.nonce_at(address, tip).await {
            Ok(n) => n,
            Err(ct_providers::ProviderError::Unsupported(_)) => continue,
            Err(e) => {
                out.problems
                    .push(format!("activity could not be counted: {e}"));
                return out;
            }
        };
        out.counted = true;
        let lower = band(sent);
        let by = format!("{} counts {sent} sent by block {tip}", s.name());
        if lower > recorded {
            out.problems
                .push(format!("activity: {}; {by}", recorded_text()));
        } else if lower < recorded {
            out.problems.push(format!(
                "activity: {}; {by}, and nothing counts the transactions and token transfers it received",
                recorded_text()
            ));
        } else if recorded < 2 {
            // The band's lower end is confirmed by what it sent; that it stayed below the
            // next band is not (received ones are not counted). No inference rests on the
            // part not confirmed: it could only have missed a stronger one.
            // Two counts of different things, not a change:
            // "Changed since" for a count that never changed.
            out.notes.push(format!(
                "activity: counted differently, nothing changed: {}, sent and received; \
                 {} counts only what it sent, {sent} by block {tip}, which agrees with that band; \
                 no source counts what it received",
                recorded_text(),
                s.name()
            ));
        }
        return out;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::ledger::{A, Ledger, summary};
    use super::*;

    /// The checker's limits are its own numbers (never the engine's constants): equal to the
    /// engine's and to what TRACING.md prints, and each band starts exactly at its limit.
    #[test]
    fn the_busy_wallet_bands_start_exactly_at_their_limits() {
        use ct_heuristics::account::{ACCOUNT_SERVICE_HIGH, ACCOUNT_SERVICE_MEDIUM};
        assert_eq!(
            (BUSY_MEDIUM, BUSY_HIGH),
            (ACCOUNT_SERVICE_MEDIUM, ACCOUNT_SERVICE_HIGH)
        );
        assert_eq!([band(0), band(999), band(1_000), band(1_001)], [0, 0, 1, 1]);
        assert_eq!([band(9_999), band(10_000), band(10_001)], [1, 2, 2]);
        assert!(band_name(1).starts_with("1,000 to 9,999") && band_name(2).starts_with("10,000"));
    }

    /// Either count alone makes a wallet busy, at each limit; the checker's band is compared
    /// with the one recorded, and each side of a limit is another band.
    #[tokio::test]
    async fn either_count_alone_decides_the_band() {
        let check = |recorded: (u64, u64), counted: (u64, u64)| async move {
            let ledger = Ledger {
                counts: Some(counted),
                ..Default::default()
            };
            let a = summary(recorded.0, recorded.1);
            let b = activity_bands(A, &a, &[&ledger], 20, &mut |_| {}).await;
            assert!(b.counted && !b.moot && b.notes.is_empty());
            b.problems
        };
        let bands = [
            [(0, 0), (999, 999), (999, 0)],
            [(1_000, 0), (0, 1_000), (9_999, 9_999)],
            [(10_000, 0), (0, 10_000), (10_000, 10_000)],
        ];
        for (i, recorded) in bands.iter().enumerate() {
            for (j, counted) in bands.iter().enumerate() {
                for (r, c) in recorded
                    .iter()
                    .flat_map(|r| counted.iter().map(move |c| (*r, *c)))
                {
                    let problems = check(r, c).await;
                    if i == j {
                        assert!(problems.is_empty(), "{r:?} {c:?}: {problems:?}");
                    } else {
                        assert_eq!(problems.len(), 1, "{r:?} {c:?}");
                        assert!(problems[0].contains(band_name(j as u8)), "{problems:?}");
                    }
                }
            }
        }
    }

    /// A contract's counts are nobody's to check: said as moot where it is a plain contract, and as not
    /// checked where it is a multisig wallet, which a trace follows by them. The list of such wallets
    /// is the checker's own and names what the engine's does.
    #[tokio::test]
    async fn a_multisig_wallets_unchecked_activity_matters() {
        use ct_heuristics::account::{
            CONTRACT_WALLET_NAMES, SAFE_PROXY_CODE_HASHES, contract_wallet,
        };
        assert_eq!(SAFE_CODES, SAFE_PROXY_CODE_HASHES);
        assert_eq!(SAFE_NAMES, CONTRACT_WALLET_NAMES);
        let contract = |code: &str| ct_core::AccountSummary {
            is_contract: true,
            code_hash: Some(code.into()),
            ..summary(1_500, 0)
        };
        let ledger = Ledger::default().nonce(0, 1);
        for code in SAFE_CODES {
            let a = contract(code);
            assert!(owners_wallet(&a) && contract_wallet(&a));
            let b = activity_bands(A, &a, &[&ledger], 20, &mut |_| {}).await;
            assert!(!b.moot && b.notes.is_empty(), "{:?}", b.notes);
            assert!(b.problems[0].contains("not checked"), "{:?}", b.problems);
        }
        let a = contract("0x00");
        assert!(!owners_wallet(&a) && !contract_wallet(&a));
        let b = activity_bands(A, &a, &[&ledger], 20, &mut |_| {}).await;
        assert!(b.moot && b.problems.is_empty(), "{:?}", b.problems);
        assert!(b.notes[0].contains("nothing rests on it"));
        // By its name only where the trace says no source of it (before ADR-0024).
        let named = ct_core::AccountSummary {
            is_contract: true,
            contract_name: Some("GnosisSafeProxy".into()),
            ..summary(0, 0)
        };
        assert!(owners_wallet(&named) && contract_wallet(&named));
    }

    /// Where no source counts, what the address sent is a lower bound: above the band recorded
    /// it contradicts it; below it, the rest is not counted by anybody; in it, it confirms the
    /// band's lower end only, and nothing more is to be said of the highest.
    #[tokio::test]
    async fn a_nonce_bounds_the_band_from_below() {
        let received = "nothing counts the transactions and token transfers it received";
        for (recorded, sent, problem, note) in [
            (0, 1_000, true, false),
            (0, 999, false, true),
            (1_000, 999, true, false),
            (1_000, 1_000, false, true),
            (1_000, 10_000, true, false),
            (10_000, 9_999, true, false),
            (10_000, 10_000, false, false),
        ] {
            let ledger = Ledger::default().nonce(0, sent);
            let b = activity_bands(A, &summary(recorded, 0), &[&ledger], 20, &mut |_| {}).await;
            assert!(b.counted);
            assert_eq!(
                (b.problems.len(), b.notes.len()),
                (usize::from(problem), usize::from(note)),
                "{recorded} {sent}: {:?} {:?}",
                b.problems,
                b.notes
            );
            if problem {
                assert_eq!(b.problems[0].contains(received), sent < recorded);
            }
        }
    }
}
