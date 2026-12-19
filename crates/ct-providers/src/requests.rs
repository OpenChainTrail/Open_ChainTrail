//! A log of the requests one piece of work sent (ADR-0060): when, to which host, and the
//! SHA-256 of what came back. A trace or a facts check runs inside [`with_request_log`]; the
//! shared HTTP client then notes every request it sends for that work, and nothing else's.
//!
//! The log never holds a URL, a request body or a header: an address in a path would be
//! harmless in an export, but a key can sit in a path too (Infura). Host, time, size and the
//! answer's hash are what makes the record checkable without that risk.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Entries kept for one piece of work; later requests are counted, not listed.
pub const REQUEST_LOG_MAX: usize = 50_000;

/// One request the HTTP client sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestRecord {
    /// When the answer (or the failure) came, Unix milliseconds by this computer's clock.
    pub at_ms: u64,
    pub host: String,
    /// "GET" or "POST".
    pub method: String,
    /// The HTTP status; 0 when no answer came (a network error or a time-out).
    pub status: u16,
    /// Bytes of the answer's body as read (after transfer decompression); 0 when it was not
    /// read whole (an error status, a failed read).
    pub bytes: u64,
    /// SHA-256 of those bytes, lowercase hex; `None` when the body was not read whole.
    pub sha256: Option<String>,
}

#[derive(Debug, Default)]
struct Inner {
    records: Vec<RequestRecord>,
    /// Requests sent after [`REQUEST_LOG_MAX`] entries were kept.
    dropped: u64,
}

/// The requests of one piece of work, in the order their answers came. Cheap to clone;
/// clones share the list.
#[derive(Debug, Clone, Default)]
pub struct RequestLog(Arc<Mutex<Inner>>);

/// What a [`RequestLog`] holds, as it is kept and exported.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestList {
    pub requests: Vec<RequestRecord>,
    /// Requests sent after the list was full: not listed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub not_listed: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl RequestLog {
    pub fn new() -> Self {
        Self::default()
    }

    fn push(&self, record: RequestRecord) {
        let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if inner.records.len() < REQUEST_LOG_MAX {
            inner.records.push(record);
        } else {
            inner.dropped += 1;
        }
    }

    /// The list so far.
    pub fn list(&self) -> RequestList {
        let inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        RequestList {
            requests: inner.records.clone(),
            not_listed: inner.dropped,
        }
    }
}

tokio::task_local! {
    static CURRENT: RequestLog;
}

/// Runs `work` with `log` noting every request the shared HTTP client sends for it. Requests
/// of other work running at the same time are not noted (the log belongs to this future's
/// task; work it hands to another task is not noted either).
pub async fn with_request_log<F: Future>(log: &RequestLog, work: F) -> F::Output {
    CURRENT.scope(log.clone(), work).await
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// SHA-256 of `bytes`, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Notes a request in the current work's log, if it has one. `body`: the answer's bytes when
/// they were read whole.
pub(crate) fn note(host: &str, post: bool, status: u16, body: Option<&[u8]>) {
    let _ = CURRENT.try_with(|log| {
        log.push(RequestRecord {
            at_ms: now_ms(),
            host: host.to_string(),
            method: if post { "POST" } else { "GET" }.to_string(),
            status,
            bytes: body.map_or(0, |b| b.len() as u64),
            sha256: body.map(sha256_hex),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_work_inside_is_noted() {
        // Outside any log: nothing happens.
        note("a.example", false, 200, Some(b"x"));
        let (one, two) = (RequestLog::new(), RequestLog::new());
        let first = with_request_log(&one, async {
            note("a.example", false, 200, Some(b"abc"));
            tokio::task::yield_now().await;
            note("a.example", true, 429, None);
        });
        let second = with_request_log(&two, async {
            note("b.example", false, 0, None);
        });
        tokio::join!(first, second);
        let list = one.list();
        assert_eq!(list.requests.len(), 2);
        assert_eq!(list.not_listed, 0);
        let r = &list.requests[0];
        assert_eq!(
            (r.host.as_str(), r.method.as_str(), r.status, r.bytes),
            ("a.example", "GET", 200, 3)
        );
        // SHA-256("abc"), the standard test vector.
        assert_eq!(
            r.sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(
            (
                list.requests[1].method.as_str(),
                list.requests[1].status,
                &list.requests[1].sha256
            ),
            ("POST", 429, &None)
        );
        assert_eq!(two.list().requests[0].host, "b.example");
        // Written without the count when nothing was left out, and read back the same.
        let json = serde_json::to_string(&list).unwrap();
        assert!(!json.contains("not_listed"));
        assert_eq!(serde_json::from_str::<RequestList>(&json).unwrap(), list);
    }
}
