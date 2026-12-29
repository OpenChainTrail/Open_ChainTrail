//! A log of the requests one piece of work sent (ADR-0060): when, to which host, and the
//! SHA-256 of what came back. A trace or a facts check runs inside [`with_request_log`]; the
//! shared HTTP client then notes every request it sends for that work, and nothing else's.
//!
//! The log never holds a URL, a request body or a header: an address in a path would be
//! harmless in an export, but a key can sit in a path too (Infura). Host, time, size and the
//! answer's hash are what makes the record checkable without that risk.
//!
//! A log made with [`RequestLog::keeping_answers`] also keeps the answers' bodies as received
//! (ADR-0072), so that an evidence bundle can hold the answers a trace's main route rests on,
//! each a file whose SHA-256 is the hash already listed. Bounded ([`ANSWER_MAX_BYTES`],
//! [`ANSWERS_MAX_BYTES`]), each answer kept once, and never an answer that holds a key the
//! request was sent with, nor the answer to a token request.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::{ProviderError, Result};

/// Entries kept for one piece of work; later requests are counted, not listed.
pub const REQUEST_LOG_MAX: usize = 50_000;
/// The largest answer kept as received (a busy wallet's history page is under 2 MB); a larger
/// one is listed with its hash, not kept.
pub const ANSWER_MAX_BYTES: usize = 4 << 20;
/// The most kept for one piece of work, all its answers together (each kept once).
pub const ANSWERS_MAX_BYTES: usize = 64 << 20;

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
    /// The answers as received, when the log keeps them.
    answers: Option<KeptAnswers>,
    /// Requests under way now, oldest first: the source's name and when it was asked.
    under_way: Vec<(u64, String, Instant)>,
    /// The number the next request under way gets.
    next: u64,
}

/// One answer as received: the bytes whose SHA-256 the request list holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAnswer {
    /// SHA-256 of `body`, lowercase hex (as [`RequestRecord::sha256`]).
    pub sha256: String,
    /// The host that sent it first.
    pub host: String,
    pub body: Vec<u8>,
}

/// The answers a [`RequestLog`] kept, in the order they came, each once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeptAnswers {
    pub answers: Vec<KeptAnswer>,
    /// Answers read whole but not kept: larger than [`ANSWER_MAX_BYTES`], or past
    /// [`ANSWERS_MAX_BYTES`] in all.
    pub not_kept: u64,
    /// Answers not kept because they held a key sent with the request, or answered a token
    /// request.
    pub withheld: u64,
    bytes: usize,
}

impl KeptAnswers {
    /// Bytes kept, all answers together.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Adds an answer (once per hash) within the limits; `false` when it was not kept.
    pub fn keep(&mut self, answer: KeptAnswer) -> bool {
        if self.answers.iter().any(|a| a.sha256 == answer.sha256) {
            return true;
        }
        let n = answer.body.len();
        if n > ANSWER_MAX_BYTES || self.bytes.saturating_add(n) > ANSWERS_MAX_BYTES {
            self.not_kept += 1;
            return false;
        }
        self.bytes += n;
        self.answers.push(answer);
        true
    }
}

/// What an answer may be kept as received with: `None` never (a token request's answer holds
/// a token); otherwise the keys sent with the request, which it must not contain.
pub(crate) type Secrets<'a> = Option<&'a [&'a str]>;

/// Whether `body` holds any of the (non-empty) `secrets`.
fn holds_any(body: &[u8], secrets: &[&str]) -> bool {
    secrets
        .iter()
        .map(|s| s.trim().as_bytes())
        .filter(|s| !s.is_empty())
        .any(|s| body.windows(s.len()).any(|w| w == s))
}

/// The requests of one piece of work, in the order their answers came. Cheap to clone;
/// clones share the list. It also carries the word to stop ([`RequestLog::stop`]).
#[derive(Debug, Clone, Default)]
pub struct RequestLog(Arc<Mutex<Inner>>, watch::Sender<bool>);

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

    /// A log that also keeps the answers as received (ADR-0072), within the limits.
    pub fn keeping_answers() -> Self {
        let log = Self::default();
        log.0.lock().unwrap_or_else(|e| e.into_inner()).answers = Some(KeptAnswers::default());
        log
    }

    fn push(&self, record: RequestRecord, body: Option<&[u8]>, secrets: Secrets<'_>) {
        let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let (Some(kept), Some(body), Some(hash)) =
            (inner.answers.as_mut(), body, record.sha256.as_ref())
        {
            match secrets {
                Some(secrets) if !holds_any(body, secrets) => {
                    kept.keep(KeptAnswer {
                        sha256: hash.clone(),
                        host: record.host.clone(),
                        body: body.to_vec(),
                    });
                }
                _ => kept.withheld += 1,
            }
        }
        if inner.records.len() < REQUEST_LOG_MAX {
            inner.records.push(record);
        } else {
            inner.dropped += 1;
        }
    }

    /// The source asked longest ago that has not answered yet, and how long ago that was (its
    /// retries and pauses included): what the work waits for. `None`: no request is under way.
    pub fn waiting(&self) -> Option<(String, Duration)> {
        let inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        inner
            .under_way
            .first()
            .map(|(_, name, since)| (name.clone(), since.elapsed()))
    }

    /// Stops the work's requests: the shared HTTP client starts no other for it, and one under
    /// way, its waits between tries included, ends at once as [`ProviderError::Cancelled`].
    pub fn stop(&self) {
        self.1.send_replace(true);
    }

    /// The answers kept so far, taken out of the log (`None`: the log does not keep them).
    pub fn take_answers(&self) -> Option<KeptAnswers> {
        let mut inner = self.0.lock().unwrap_or_else(|e| e.into_inner());
        inner.answers.as_mut().map(std::mem::take)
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

/// Runs `request` unless the current work is told to stop first ([`RequestLog::stop`]).
pub(crate) async fn unless_stopped<T>(request: impl Future<Output = Result<T>>) -> Result<T> {
    let Ok(mut told) = CURRENT.try_with(|log| log.1.subscribe()) else {
        return request.await;
    };
    let stopped = async {
        // An error: the log is gone, and nobody is left to stop the work.
        if told.wait_for(|stop| *stop).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    tokio::select! {
        biased;
        () = stopped => Err(ProviderError::Cancelled),
        r = request => r,
    }
}

/// A request sent and not answered yet: noted as unanswered when it is dropped before
/// [`OnTheWire::answered`], so a request given up when the work was stopped is listed too.
pub(crate) struct OnTheWire<'a> {
    host: &'a str,
    post: bool,
    /// The answer's status once its head arrived, else 0.
    status: u16,
    answered: bool,
}

impl<'a> OnTheWire<'a> {
    pub fn new(host: &'a str, post: bool) -> Self {
        OnTheWire {
            host,
            post,
            status: 0,
            answered: false,
        }
    }

    /// The head of the answer arrived, its body did not yet.
    pub fn status(&mut self, status: u16) {
        self.status = status;
    }

    pub fn answered(mut self) {
        self.answered = true;
    }
}

impl Drop for OnTheWire<'_> {
    fn drop(&mut self) {
        if !self.answered {
            note(self.host, self.post, self.status, None);
        }
    }
}

/// A request under way in a log, until it is dropped (answered, failed or given up).
pub(crate) struct UnderWay(Option<(RequestLog, u64)>);

impl Drop for UnderWay {
    fn drop(&mut self) {
        if let Some((log, id)) = self.0.take() {
            let mut inner = log.0.lock().unwrap_or_else(|e| e.into_inner());
            inner.under_way.retain(|(i, ..)| *i != id);
        }
    }
}

/// Notes in the current work's log, if it has one, that `source_name` is being asked.
pub(crate) fn asking(source_name: &str) -> UnderWay {
    UnderWay(
        CURRENT
            .try_with(|log| {
                let mut inner = log.0.lock().unwrap_or_else(|e| e.into_inner());
                let id = inner.next;
                inner.next += 1;
                inner
                    .under_way
                    .push((id, source_name.to_string(), Instant::now()));
                (log.clone(), id)
            })
            .ok(),
    )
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
/// they were read whole; kept as received where the log keeps answers and `secrets` allows.
pub(crate) fn note(host: &str, post: bool, status: u16, body: Option<&[u8]>) {
    note_answer(host, post, status, body, None);
}

/// [`note`], with what the answer may be kept with ([`Secrets`]).
pub(crate) fn note_answer(
    host: &str,
    post: bool,
    status: u16,
    body: Option<&[u8]>,
    secrets: Secrets<'_>,
) {
    let _ = CURRENT.try_with(|log| {
        log.push(
            RequestRecord {
                at_ms: now_ms(),
                host: host.to_string(),
                method: if post { "POST" } else { "GET" }.to_string(),
                status,
                bytes: body.map_or(0, |b| b.len() as u64),
                sha256: body.map(sha256_hex),
            },
            body,
            secrets,
        );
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
        // A plain log keeps no answer.
        assert_eq!(one.take_answers(), None);
    }

    #[tokio::test]
    async fn the_oldest_request_under_way_is_what_the_work_waits_for() {
        let log = RequestLog::new();
        assert_eq!(log.waiting(), None);
        with_request_log(&log, async {
            let first = asking("Tronscan");
            let second = asking("TronGrid");
            assert_eq!(log.waiting().unwrap().0, "Tronscan");
            drop(first);
            assert_eq!(log.waiting().unwrap().0, "TronGrid");
            drop(second);
            assert_eq!(log.waiting(), None);
        })
        .await;
        // Outside any log nothing is noted.
        let _none = asking("Tronscan");
        assert_eq!(log.waiting(), None);
    }

    #[tokio::test]
    async fn answers_are_kept_once_within_the_limits_and_never_with_a_key() {
        let log = RequestLog::keeping_answers();
        with_request_log(&log, async {
            note_answer("a.example", false, 200, Some(b"{\"tx\":1}"), Some(&[]));
            // The same answer again: listed twice, kept once.
            note_answer("b.example", false, 200, Some(b"{\"tx\":1}"), Some(&[]));
            // An answer holding the key the request was sent with is listed, never kept.
            note_answer(
                "c.example",
                true,
                200,
                Some(b"{\"echo\":\"k3y-abc\"}"),
                Some(&["k3y-abc"]),
            );
            // A token request's answer is never kept.
            note_answer(
                "d.example",
                true,
                200,
                Some(b"{\"access_token\":\"t\"}"),
                None,
            );
            // An empty key is no key.
            note_answer("e.example", false, 200, Some(b"plain"), Some(&["", " "]));
            // Not read whole: nothing to keep.
            note_answer("f.example", false, 500, None, Some(&[]));
            // Larger than one answer may be.
            let big = vec![b'x'; ANSWER_MAX_BYTES + 1];
            note_answer("g.example", false, 200, Some(&big), Some(&[]));
        })
        .await;
        assert_eq!(log.list().requests.len(), 7);
        let kept = log.take_answers().unwrap();
        assert_eq!(
            kept.answers
                .iter()
                .map(|a| (a.host.as_str(), a.body.as_slice()))
                .collect::<Vec<_>>(),
            [
                ("a.example", b"{\"tx\":1}".as_slice()),
                ("e.example", b"plain".as_slice())
            ]
        );
        assert_eq!(kept.answers[0].sha256, sha256_hex(b"{\"tx\":1}"));
        assert_eq!(
            Some(&kept.answers[0].sha256),
            log.list().requests[0].sha256.as_ref()
        );
        assert_eq!((kept.withheld, kept.not_kept), (2, 1));
        assert_eq!(kept.bytes(), 8 + 5);
        // Taken out: the log holds none afterwards, and keeps the next.
        assert_eq!(log.take_answers().unwrap(), KeptAnswers::default());
    }

    #[test]
    fn the_total_is_bounded() {
        let mut kept = KeptAnswers::default();
        let part = ANSWER_MAX_BYTES;
        let answer = |i: u8| KeptAnswer {
            sha256: format!("{i}"),
            host: "h".into(),
            body: vec![i; part],
        };
        let fits = ANSWERS_MAX_BYTES / part;
        for i in 0..fits as u8 {
            assert!(kept.keep(answer(i)));
        }
        assert!(!kept.keep(answer(200)));
        assert_eq!((kept.answers.len(), kept.not_kept), (fits, 1));
        assert_eq!(kept.bytes(), fits * part);
    }
}
