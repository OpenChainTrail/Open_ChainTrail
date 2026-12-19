//! The answers a trace's data sources sent, as received, for the evidence bundle (ADR-0072).
//!
//! While a trace runs, its request log keeps the answers' bodies ([`ct_providers::RequestLog::
//! keeping_answers`]). When it ends, only the answers that name a transaction of its report are
//! held, in memory, for the newest traces of this run ([`ANSWERS_KEEP`]); never in a case file,
//! never on disk. The bundle asks for the ones naming the main route's transactions, only when
//! its user ticks "Include the answers as received". Each one's SHA-256 is the hash the request
//! list already holds, so a reader can match every file to the request that brought it.
//!
//! An answer never holds a key: the HTTP client keeps none that holds a key the request was sent
//! with, nor the answer to a token request; and before handing answers out, any that holds a key
//! saved in Settings is dropped as well (both counted, never listed).

use std::collections::BTreeSet;

use ct_providers::KeptAnswers;

/// Traces of this run whose answers are held (the oldest are dropped first).
pub const ANSWERS_KEEP: usize = 4;
/// The most held for one trace, all its answers together.
pub const TRACE_ANSWERS_MAX_BYTES: usize = 16 << 20;

/// One answer held: its bytes and the report's transactions it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldAnswer {
    pub sha256: String,
    pub host: String,
    pub body: Vec<u8>,
    /// Transaction ids of the report the answer names (lowercase hex, no `0x`), sorted.
    pub names: Vec<String>,
}

/// The answers held for one trace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldAnswers {
    pub answers: Vec<HeldAnswer>,
    /// Answers read but not held: too large, past a limit in all.
    pub not_kept: u64,
    /// Answers not held because they held a key or answered a token request.
    pub withheld: u64,
}

/// Every run of exactly 64 hex digits in `bytes` (a transaction id's length), lowercase: a
/// longer run is not one (an Ethereum log's data), nor a shorter one (an address).
pub fn hex_names(bytes: &[u8]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut start = None;
    for i in 0..=bytes.len() {
        let hex = bytes.get(i).is_some_and(u8::is_ascii_hexdigit);
        match (hex, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s == 64 {
                    out.insert(String::from_utf8_lossy(&bytes[s..i]).to_ascii_lowercase());
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// The transaction ids a report names: every 64-digit hex run of its serialised form.
pub fn report_names(report: &impl serde::Serialize) -> BTreeSet<String> {
    serde_json::to_vec(report)
        .map(|b| hex_names(&b))
        .unwrap_or_default()
}

/// Of what the log kept, the answers naming a transaction of the report, within
/// [`TRACE_ANSWERS_MAX_BYTES`].
pub fn hold(kept: KeptAnswers, names: &BTreeSet<String>) -> HeldAnswers {
    let mut held = HeldAnswers {
        answers: Vec::new(),
        not_kept: kept.not_kept,
        withheld: kept.withheld,
    };
    let mut bytes = 0usize;
    for a in kept.answers {
        let named: Vec<String> = hex_names(&a.body).intersection(names).cloned().collect();
        if named.is_empty() {
            continue;
        }
        if bytes.saturating_add(a.body.len()) > TRACE_ANSWERS_MAX_BYTES {
            held.not_kept += 1;
            continue;
        }
        bytes += a.body.len();
        held.answers.push(HeldAnswer {
            sha256: a.sha256,
            host: a.host,
            body: a.body,
            names: named,
        });
    }
    held
}

/// A transaction id as answers name it: lowercase hex without `0x`.
pub fn tx_name(id: &str) -> String {
    let id = id.trim();
    id.strip_prefix("0x")
        .or_else(|| id.strip_prefix("0X"))
        .unwrap_or(id)
        .to_ascii_lowercase()
}

/// Whether `body` holds any of the (non-empty) `keys`.
pub fn holds_key(body: &[u8], keys: &[&str]) -> bool {
    keys.iter()
        .map(|k| k.trim().as_bytes())
        .filter(|k| !k.is_empty())
        .any(|k| body.windows(k.len()).any(|w| w == k))
}

/// Standard base64 with padding (RFC 4648 section 4).
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(char::from(ABC[((n >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_providers::KeptAnswer;

    #[test]
    fn base64_is_rfc_4648() {
        for (plain, coded) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain.as_bytes()), coded, "{plain}");
        }
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
    }

    #[test]
    fn names_are_runs_of_exactly_64_hex_digits() {
        let tx = "a".repeat(64);
        let upper = "B".repeat(64);
        let long = "c".repeat(128);
        let addr = "d".repeat(40);
        let text = format!(
            r#"{{"hash":"0x{tx}","t":"{upper}","data":"0x{long}","to":"0x{addr}","x":"{}"}}"#,
            "e".repeat(63)
        );
        let names = hex_names(text.as_bytes());
        assert_eq!(
            names.into_iter().collect::<Vec<_>>(),
            [tx.clone(), "b".repeat(64)]
        );
        // At the very end of the bytes too.
        assert!(hex_names(tx.as_bytes()).contains(&tx));
        assert_eq!(tx_name(&format!("0x{}", tx.to_uppercase())), tx);
    }

    #[test]
    fn only_answers_naming_the_report_are_held() {
        let on = "1".repeat(64);
        let off = "2".repeat(64);
        let answer = |body: String| KeptAnswer {
            sha256: ct_providers::sha256_hex(body.as_bytes()),
            host: "h.example".into(),
            body: body.into_bytes(),
        };
        let mut kept = KeptAnswers::default();
        for body in [
            format!(r#"{{"txid":"{on}"}}"#),
            format!(r#"{{"txid":"{off}"}}"#),
            r#"{"height":1}"#.to_string(),
        ] {
            assert!(kept.keep(answer(body)));
        }
        (kept.not_kept, kept.withheld) = (1, 2);
        let names: BTreeSet<String> = [on.clone()].into();
        let held = hold(kept, &names);
        assert_eq!(held.answers.len(), 1);
        assert_eq!(held.answers[0].names, [on]);
        assert_eq!((held.not_kept, held.withheld), (1, 2));
    }

    #[test]
    fn a_key_anywhere_in_an_answer_is_found() {
        assert!(holds_key(b"abc-KEY-def", &["KEY"]));
        assert!(!holds_key(b"abc", &["", "  ", "zzz"]));
    }
}
