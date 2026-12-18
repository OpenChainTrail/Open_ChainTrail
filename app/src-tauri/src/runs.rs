//! Running traces by the id the page gave them, with the flag that stops each, and the file name
//! a save dialog suggests. Plain std types, so they are tested without a window.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// How long a Stop that arrived before its trace started is kept for it.
pub const EARLY_STOP_KEEP: Duration = Duration::from_secs(60);
/// The most traces (running, or stopped before they started) kept at once.
pub const MAX_RUNS: usize = 1_000;
/// The longest trace id a Stop is remembered for.
pub const MAX_ID_CHARS: usize = 64;

/// Running traces by the id the page gave them, with the flag that stops each. A Stop that
/// arrives before its trace starts is kept briefly (`EARLY_STOP_KEEP`), marked `early`.
#[derive(Default)]
pub struct TraceRuns(Mutex<HashMap<String, Run>>);

struct Run {
    stop: Arc<AtomicBool>,
    early: bool,
    since: Instant,
}

impl TraceRuns {
    fn runs(&self) -> MutexGuard<'_, HashMap<String, Run>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A trace starts under `id` (none: it cannot be stopped by id). A Stop that arrived before
    /// it is honoured: its flag is already set. The registration removes the entry when the
    /// trace's command ends.
    pub fn start(&self, id: Option<String>) -> Registration<'_> {
        let stop = match &id {
            Some(id) => {
                let mut r = self.runs();
                match r.get_mut(id) {
                    Some(run) if run.early => {
                        run.early = false;
                        run.stop.clone()
                    }
                    _ => {
                        let stop = Arc::new(AtomicBool::new(false));
                        r.insert(
                            id.clone(),
                            Run {
                                stop: stop.clone(),
                                early: false,
                                since: Instant::now(),
                            },
                        );
                        stop
                    }
                }
            }
            None => Arc::new(AtomicBool::new(false)),
        };
        Registration {
            runs: self,
            id,
            stop,
        }
    }

    /// Stop the trace `id`: it ends early with what it found. One not started yet is stopped
    /// when it starts, if that is within `EARLY_STOP_KEEP`.
    pub fn stop(&self, id: String) {
        self.stop_at(id, Instant::now());
    }

    fn stop_at(&self, id: String, now: Instant) {
        let mut r = self.runs();
        r.retain(|_, run| !run.early || now.saturating_duration_since(run.since) < EARLY_STOP_KEEP);
        match r.get(&id) {
            Some(run) => run.stop.store(true, Ordering::Relaxed),
            // Not started yet: remember the Stop for when it does.
            None if id.len() <= MAX_ID_CHARS && r.len() < MAX_RUNS => {
                r.insert(
                    id,
                    Run {
                        stop: Arc::new(AtomicBool::new(true)),
                        early: true,
                        since: now,
                    },
                );
            }
            None => {}
        }
    }
}

/// Removes a trace from the registry when its command ends, only if the entry is its own.
pub struct Registration<'a> {
    runs: &'a TraceRuns,
    id: Option<String>,
    stop: Arc<AtomicBool>,
}

impl Registration<'_> {
    /// The flag that stops this trace.
    pub fn stop_flag(&self) -> Arc<AtomicBool> {
        self.stop.clone()
    }
}

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        if let Some(id) = &self.id {
            let mut r = self.runs.runs();
            if r.get(id).is_some_and(|x| Arc::ptr_eq(&x.stop, &self.stop)) {
                r.remove(id);
            }
        }
    }
}

/// The file name a save dialog suggests: only the last part of `name` (the dialog decides the
/// folder), or `fallback` when it has none.
pub fn suggested_name(name: &str, fallback: &str) -> String {
    std::path::Path::new(name)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(fallback)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped(r: &Registration<'_>) -> bool {
        r.stop_flag().load(Ordering::Relaxed)
    }

    #[test]
    fn a_stop_reaches_the_running_trace_and_the_entry_goes_with_it() {
        let runs = TraceRuns::default();
        let r = runs.start(Some("t1".into()));
        assert!(!stopped(&r));
        runs.stop("t1".into());
        assert!(stopped(&r));
        drop(r);
        assert!(runs.runs().is_empty());
    }

    #[test]
    fn a_registration_removes_only_its_own_entry() {
        let runs = TraceRuns::default();
        let first = runs.start(Some("t1".into()));
        // The page started a new trace under the same id: the newer entry stays.
        let second = runs.start(Some("t1".into()));
        drop(first);
        assert_eq!(runs.runs().len(), 1);
        runs.stop("t1".into());
        assert!(stopped(&second));
        drop(second);
        assert!(runs.runs().is_empty());
        // Without an id nothing is kept.
        let anon = runs.start(None);
        assert!(runs.runs().is_empty());
        drop(anon);
    }

    #[test]
    fn an_early_stop_is_honoured_and_expires() {
        let runs = TraceRuns::default();
        runs.stop("t1".into());
        let r = runs.start(Some("t1".into()));
        assert!(stopped(&r), "a Stop sent before the trace started");
        drop(r);
        assert!(runs.runs().is_empty());

        let now = Instant::now();
        runs.stop_at("t2".into(), now);
        // Kept while young, dropped once a later Stop finds it older than EARLY_STOP_KEEP.
        runs.stop_at("other".into(), now + EARLY_STOP_KEEP / 2);
        assert!(runs.runs().contains_key("t2"));
        runs.stop_at(
            "other".into(),
            now + EARLY_STOP_KEEP + Duration::from_secs(1),
        );
        assert!(!runs.runs().contains_key("t2"));
        let late = runs.start(Some("t2".into()));
        assert!(!stopped(&late));
    }

    #[test]
    fn early_stops_are_bounded() {
        let runs = TraceRuns::default();
        runs.stop("x".repeat(MAX_ID_CHARS + 1));
        assert!(runs.runs().is_empty());
        runs.stop("x".repeat(MAX_ID_CHARS));
        assert_eq!(runs.runs().len(), 1);
        for i in 0..MAX_RUNS + 10 {
            runs.stop(format!("t{i}"));
        }
        assert_eq!(runs.runs().len(), MAX_RUNS);
    }

    #[test]
    fn a_suggested_name_drops_every_folder() {
        assert_eq!(suggested_name("report.pdf", "x"), "report.pdf");
        assert_eq!(suggested_name("../../etc/passwd", "x"), "passwd");
        assert_eq!(suggested_name("/abs/path/case.json", "x"), "case.json");
        assert_eq!(suggested_name("", "chaintrail-export"), "chaintrail-export");
        assert_eq!(
            suggested_name("..", "chaintrail-export"),
            "chaintrail-export"
        );
        assert_eq!(suggested_name("dir/", "x"), "dir");
    }
}
