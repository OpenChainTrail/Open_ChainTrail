//! "Timestamp the fingerprint" (ADR-0072): the evidence bundle's fingerprint anchored outside
//! this computer by the public OpenTimestamps calendars.
//!
//! Sent only when the user ticks the choice and saves the bundle, never on its own. What goes
//! out is one SHA-256 digest of 32 bytes per calendar: the UI hashes the fingerprint with 16
//! random bytes first, as the OpenTimestamps client does, so the calendars never see the
//! fingerprint itself, and nothing else about the trace. The calendars answer with a timestamp
//! of that digest, which the UI checks and writes into a standard `.ots` file; a calendar's
//! answer is pending until its next Bitcoin transaction, which `ots upgrade` then fetches from
//! the calendar named in the file, outside ChainTrail.

use crate::answers::base64;
use crate::error::{Result, ServiceError};
use crate::views::{CalendarAnswerView, TimestampRequest, TimestampView};

/// The calendars asked, as the OpenTimestamps client's defaults: run by different people, so
/// one answer stands if the other calendar is down or gone.
pub const CALENDARS: &[&str] = &[
    "https://a.pool.opentimestamps.org",
    "https://b.pool.opentimestamps.org",
];
/// What the calendars answer with.
const ACCEPT: &str = "application/vnd.opentimestamps.v1";
/// A calendar's answer is a few hundred bytes; anything past this is not one.
const ANSWER_MAX: usize = 64 << 10;

/// The digest asked for, as bytes: exactly 64 hex digits.
pub fn digest_bytes(text: &str) -> Result<Vec<u8>> {
    let t = text.trim();
    if t.len() != 64 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ServiceError::invalid(
            "a timestamp is asked for a SHA-256 digest: 64 hex digits",
        ));
    }
    Ok((0..32)
        .map(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect())
}

/// One request to each calendar, at the same time; each answers or says why not.
pub async fn stamp(req: TimestampRequest) -> Result<TimestampView> {
    let digest = digest_bytes(&req.digest)?;
    let http = ct_providers::HttpClient::new(ct_providers::HttpConfig {
        timeout: std::time::Duration::from_secs(20),
        ..Default::default()
    })?;
    // Both at once, each on its own task: one calendar's wait does not hold up the other.
    let asks: Vec<_> = CALENDARS
        .iter()
        .map(|calendar| {
            let http = http.clone();
            let digest = digest.clone();
            tokio::spawn(async move { ask(&http, calendar, digest).await })
        })
        .collect();
    let mut calendars = Vec::new();
    for (calendar, ask) in CALENDARS.iter().zip(asks) {
        calendars.push(ask.await.unwrap_or_else(|e| CalendarAnswerView {
            calendar: calendar.to_string(),
            answer: None,
            error: Some(format!("the request did not finish: {e}")),
            at: crate::now_secs(),
        }));
    }
    Ok(TimestampView { calendars })
}

/// One calendar's answer to the digest, or why there is none.
async fn ask(
    http: &ct_providers::HttpClient,
    calendar: &str,
    digest: Vec<u8>,
) -> CalendarAnswerView {
    let url = format!("{calendar}/digest");
    let answer = http
        .post_bytes("OpenTimestamps calendar", &url, digest, ACCEPT, ANSWER_MAX)
        .await;
    let (answer, error) = match answer {
        Ok(bytes) if !bytes.is_empty() => (Some(base64(&bytes)), None),
        Ok(_) => (None, Some("the calendar sent an empty answer".to_string())),
        Err(e) => (None, Some(e.to_string())),
    };
    CalendarAnswerView {
        calendar: calendar.to_string(),
        answer,
        error,
        at: crate::now_secs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_sha256_digest_is_sent() {
        let d = "01271ea11d223f8109447b333c6072fb6969c000a65f76902ea0bbd757d211f6";
        let b = digest_bytes(d).unwrap();
        assert_eq!(b.len(), 32);
        assert_eq!((b[0], b[31]), (0x01, 0xf6));
        assert_eq!(digest_bytes(&d.to_uppercase()).unwrap(), b);
        for bad in [
            "",
            &d[..63],
            &format!("{d}00"),
            &format!("0x{}", &d[2..]),
            &d.replace('1', "g"),
        ] {
            assert!(digest_bytes(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_calendars_are_https() {
        assert!(
            CALENDARS
                .iter()
                .all(|c| c.starts_with("https://") && !c.ends_with('/'))
        );
    }

    /// Nothing is sent for a digest that is not one.
    #[tokio::test]
    async fn a_wrong_digest_sends_nothing() {
        assert!(
            stamp(TimestampRequest {
                digest: "abc".into()
            })
            .await
            .is_err()
        );
    }
}
