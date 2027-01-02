//! A running trace says when it waits for a source. A free source that has had enough requests
//! refuses for half a minute; the trace's own progress stays at what it did last ("the last
//! lookups for the result"), which reads as if nothing were left to do.

use std::future::Future;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use ct_providers::RequestLog;
use ct_trace::{Progress, Waiting};

/// How often a trace that reports nothing new is looked at.
const TELL_EVERY: Duration = Duration::from_secs(1);

/// The oldest request under way is as old as this: the trace waits for its source.
pub(crate) const WAITS_AFTER: Duration = Duration::from_secs(10);

struct Told<'p> {
    progress: &'p mut (dyn FnMut(Progress) + Send),
    latest: Option<Progress>,
    /// The page was last told of a wait.
    waited: bool,
}

/// Passes a trace's progress on, and tells the last one again, with the source waited for, while
/// the trace waits.
pub(crate) struct Waits<'p> {
    log: RequestLog,
    told: Mutex<Told<'p>>,
}

impl<'p> Waits<'p> {
    pub(crate) fn new(log: &RequestLog, progress: &'p mut (dyn FnMut(Progress) + Send)) -> Self {
        Waits {
            log: log.clone(),
            told: Mutex::new(Told {
                progress,
                latest: None,
                waited: false,
            }),
        }
    }

    /// The trace reports `p`.
    pub(crate) fn report(&self, p: Progress) {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.waited = false;
        told.latest = Some(p.clone());
        (told.progress)(p);
    }

    /// Nothing new was reported for a while: says what the trace waits for, or that it no longer
    /// waits.
    fn tell(&self, oldest: Option<(String, Duration)>) {
        let waiting = oldest
            .filter(|(_, asked)| *asked >= WAITS_AFTER)
            .map(|(source, asked)| Waiting {
                source,
                seconds: asked.as_secs(),
            });
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.is_none() && !told.waited {
            return;
        }
        let Some(latest) = told.latest.clone() else {
            return;
        };
        told.waited = waiting.is_some();
        (told.progress)(Progress { waiting, ..latest });
    }

    /// Runs the trace to its end, looking at its requests each second it reports nothing.
    pub(crate) async fn during<F: Future>(&self, run: F) -> F::Output {
        let mut run = std::pin::pin!(run);
        loop {
            match tokio::time::timeout(TELL_EVERY, &mut run).await {
                Ok(out) => return out,
                Err(_) => self.tell(self.log.waiting()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_trace::Reading;

    #[test]
    fn a_wait_is_said_with_its_source_and_taken_back_when_it_ends() {
        let mut said = Vec::new();
        let mut progress = |p: Progress| said.push(p);
        let waits = Waits::new(&RequestLog::new(), &mut progress);
        let asked = |s| Some(("TronGrid".to_string(), Duration::from_secs(s)));
        // Nothing reported yet: nothing to say it beside.
        waits.tell(asked(30));
        waits.report(Progress {
            txs_examined: 3,
            pending: 0,
            leads: 2,
            checking: None,
            reading: Some(Reading::Finishing),
            seconds_left: None,
            percent: None,
            waiting: None,
            to_read: None,
            wallets: None,
        });
        // A slow answer is no wait yet, and says nothing.
        waits.tell(asked(9));
        waits.tell(asked(10));
        waits.tell(asked(11));
        waits.tell(None);
        waits.tell(None);
        drop(waits);
        let waited: Vec<_> = said
            .iter()
            .map(|p| p.waiting.as_ref().map(|w| (w.source.as_str(), w.seconds)))
            .collect();
        assert_eq!(
            waited,
            [None, Some(("TronGrid", 10)), Some(("TronGrid", 11)), None]
        );
        // What was read stays beside it.
        assert!(said.iter().all(|p| p.leads == 2 && p.reading.is_some()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_trace_runs_to_its_end_under_it() {
        let mut progress = |_: Progress| {};
        let waits = Waits::new(&RequestLog::new(), &mut progress);
        let run = async {
            tokio::time::sleep(Duration::from_secs(40)).await;
            7
        };
        assert_eq!(waits.during(run).await, 7);
    }
}
