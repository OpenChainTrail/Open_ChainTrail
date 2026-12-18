//! Pure text helpers of the court-accounts corpus builder (`examples/error_rates/court_accounts.rs`):
//! reading a printed amount, a date and the addresses a court document prints, and refusing a
//! failed `pdftotext` run. Kept here so the offline test (`tests/error_rates.rs`) runs their unit
//! tests; the builder includes this file. The tests pin what the helpers do today: the corpus is
//! fixed (ADR-0035 B), so a change here is a change of its rules.

use std::collections::BTreeSet;

/// The printed amount at its printed precision: `raw` (base units of `decimals`) rounded to
/// that many decimals equals it.
pub fn amount_matches(raw: u128, decimals: u8, printed: &str) -> bool {
    let (int, frac) = printed.split_once('.').unwrap_or((printed, ""));
    let places = frac.len() as u32;
    if places > decimals as u32 {
        return false;
    }
    let Ok(want) = format!("{int}{frac}").parse::<u128>() else {
        return false;
    };
    let unit = 10u128.pow(decimals as u32 - places);
    // Round half up to `places` decimals.
    (raw + unit / 2) / unit == want
}

/// Unix seconds of a UTC date's start (`YYYY-MM-DD`).
pub fn day_start(date: &str) -> u64 {
    let n: Vec<i64> = date
        .split('-')
        .map(|x| x.parse().expect("a date"))
        .collect();
    let (y, m, d) = (n[0], n[1], n[2]);
    // Days from 1970-01-01 (Howard Hinnant's days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days * 86_400) as u64
}

/// The standard output of a `pdftotext` run, or an error when it did not succeed: a failed
/// conversion prints nothing, which would read as a document holding no addresses.
// Its test builds an exit status by hand, which only Unix allows; the examples use it everywhere.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn pdftotext_stdout(out: std::process::Output) -> Result<Vec<u8>, String> {
    if !out.status.success() {
        return Err(format!(
            "pdftotext failed ({}): {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// Every `0x` + 40 hex digits in a text, lower case.
pub fn regex_addresses(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let b = text.as_bytes();
    let mut i = 0;
    while i + 42 <= b.len() {
        if (b[i] == b'0') && (b[i + 1] == b'x' || b[i + 1] == b'X') {
            let hex = &b[i + 2..i + 42];
            let after = b.get(i + 42).copied().unwrap_or(b' ');
            let before = if i == 0 { b' ' } else { b[i - 1] };
            if hex.iter().all(|c| c.is_ascii_hexdigit())
                && !after.is_ascii_hexdigit()
                && !before.is_ascii_alphanumeric()
            {
                out.insert(String::from_utf8_lossy(&b[i..i + 42]).to_lowercase());
                i += 42;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const E18: u128 = 1_000_000_000_000_000_000;

    #[test]
    fn an_amount_matches_at_its_printed_precision_rounding_half_up() {
        assert!(amount_matches(5 * E18, 18, "5"));
        assert!(amount_matches(5 * E18 - E18 / 2, 18, "5"));
        assert!(!amount_matches(5 * E18 - E18 / 2 - 1, 18, "5"));
        assert!(amount_matches(
            137_793_984_999 * E18 / 1_000_000,
            18,
            "137793.98"
        ));
        assert!(!amount_matches(137_793_985 * E18 / 1_000, 18, "137793.98"));
        assert!(amount_matches(144_363_890_000, 6, "144363.89"));
        assert!(amount_matches(1_785, 2, "17.85"));
    }

    #[test]
    fn an_amount_is_refused_past_its_decimals_or_with_separators() {
        assert!(!amount_matches(1_234, 2, "1.234"));
        // Thousands separators are not read: the documented amounts are written without them.
        assert!(!amount_matches(1_000 * E18, 18, "1,000"));
        assert!(!amount_matches(0, 18, ""));
    }

    #[test]
    fn a_day_starts_at_its_utc_midnight() {
        assert_eq!(day_start("1970-01-01"), 0);
        assert_eq!(day_start("2019-07-01"), 1_561_939_200);
        assert_eq!(day_start("2020-02-29"), 1_582_934_400);
        assert_eq!(day_start("2020-03-01"), 1_583_020_800);
        assert_eq!(day_start("2019-12-31") + 86_400, day_start("2020-01-01"));
    }

    #[test]
    fn printed_addresses_are_read_whole_and_lower_cased() {
        let a = "0x00000000219ab540356cBB839Cbe05303d7705Fa";
        let text = format!(
            "{a}\nsent to 0X1111111111111111111111111111111111111111. then\n\
             (0x2222222222222222222222222222222222222222)"
        );
        let got = regex_addresses(&text);
        let want: BTreeSet<String> = [
            a.to_lowercase(),
            "0x1111111111111111111111111111111111111111".into(),
            "0x2222222222222222222222222222222222222222".into(),
        ]
        .into();
        assert_eq!(got, want);
    }

    #[test]
    fn longer_hex_or_a_word_before_is_not_an_address() {
        // A 41st hex digit: a longer number, not an address.
        assert!(regex_addresses("0x33333333333333333333333333333333333333333").is_empty());
        // Glued to a word before it.
        assert!(regex_addresses("ab0x4444444444444444444444444444444444444444").is_empty());
        // Too short.
        assert!(regex_addresses("0x555555555555555555555555555555555555555").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_pdftotext_run_is_an_error() {
        use std::os::unix::process::ExitStatusExt;
        let out = |code: i32| std::process::Output {
            status: std::process::ExitStatus::from_raw(code << 8),
            stdout: b"text".to_vec(),
            stderr: b"Syntax Error: broken".to_vec(),
        };
        assert_eq!(pdftotext_stdout(out(0)).unwrap(), b"text");
        let e = pdftotext_stdout(out(1)).unwrap_err();
        assert!(e.contains("broken"), "{e}");
    }
}
