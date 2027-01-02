//! Sending a running trace's progress to its page as events (the desktop shell; `chaintrail
//! serve` keeps the latest for the page to ask for instead).
//!
//! A trace tells its progress as each request starts ([`ct_trace::Reading`]). Sending every
//! one would flood the page when answers come from the cache (thousands a second); sending
//! one only when the last was long enough ago holds back the one told just before a slow
//! request, so the page would show what was read before it for as long as that request runs
//! (before: a Tron trace looked frozen). [`ProgressPump`] sends the latest from a thread of
//! its own, at most every [`PROGRESS_EVERY`], also while the trace waits.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::views::TraceProgress;

/// The page is sent the latest progress at most this often.
pub const PROGRESS_EVERY: Duration = Duration::from_millis(100);

struct Slot {
    latest: Option<TraceProgress>,
    done: bool,
}

type Shared = Arc<(Mutex<Slot>, Condvar)>;

/// Sends the latest progress of one running trace: the first at once, then at most every
/// `every` (what was put in between is replaced by what came after). Stops when dropped;
/// progress put and not sent by then is dropped too (the trace's result follows it).
pub struct ProgressPump {
    shared: Shared,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ProgressPump {
    pub fn start(every: Duration, mut send: impl FnMut(TraceProgress) + Send + 'static) -> Self {
        let shared: Shared = Arc::new((
            Mutex::new(Slot {
                latest: None,
                done: false,
            }),
            Condvar::new(),
        ));
        let own = shared.clone();
        let thread = std::thread::spawn(move || {
            let (lock, ready) = &*own;
            loop {
                let p = {
                    let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
                    while slot.latest.is_none() && !slot.done {
                        slot = ready.wait(slot).unwrap_or_else(PoisonError::into_inner);
                    }
                    if slot.done {
                        return;
                    }
                    slot.latest.take()
                };
                if let Some(p) = p {
                    send(p);
                }
                // The pause before the next, cut short by the end.
                let until = Instant::now() + every;
                let mut slot = lock.lock().unwrap_or_else(PoisonError::into_inner);
                loop {
                    if slot.done {
                        return;
                    }
                    let now = Instant::now();
                    if now >= until {
                        break;
                    }
                    slot = ready
                        .wait_timeout(slot, until - now)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            }
        });
        ProgressPump {
            shared,
            thread: Some(thread),
        }
    }

    /// The trace's latest progress: sent when the pause after the last one has passed.
    pub fn put(&self, p: TraceProgress) {
        let (lock, ready) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).latest = Some(p);
        ready.notify_all();
    }
}

impl Drop for ProgressPump {
    fn drop(&mut self) {
        let (lock, ready) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).done = true;
        ready.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_trace::{Progress, Reading};
    use std::sync::mpsc;

    fn page(n: u32) -> TraceProgress {
        TraceProgress::new(
            Some("t1".into()),
            &Progress {
                txs_examined: 1,
                pending: 0,
                leads: 0,
                checking: None,
                reading: Some(Reading::History {
                    address: "TXYZ".into(),
                    asset: "USDT".into(),
                    page: n,
                    movements: 0,
                    most: 2_000,
                }),
                seconds_left: None,
                percent: None,
                waiting: None,
                to_read: None,
                wallets: None,
            },
        )
    }

    fn page_of(p: &TraceProgress) -> u32 {
        match &p.reading {
            Some(Reading::History { page, .. }) => *page,
            other => panic!("{other:?}"),
        }
    }

    /// The first progress goes at once; many in a burst are sent as the latest only.
    #[test]
    fn sends_the_first_at_once_and_a_burst_as_its_latest() {
        let (tx, rx) = mpsc::channel();
        let pump = ProgressPump::start(Duration::from_millis(200), move |p| {
            let _ = tx.send(p);
        });
        pump.put(page(1));
        let first = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("sent at once");
        assert_eq!(page_of(&first), 1);
        // Inside the pause: none is sent until it ends, then only the latest.
        for n in 2..=50 {
            pump.put(page(n));
        }
        let next = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("sent after the pause");
        assert_eq!(page_of(&next), 50);
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
        drop(pump);
    }

    /// What is put just before a slow request is sent while that request runs: the page never
    /// goes on showing the reading before it.
    #[test]
    fn the_last_progress_is_sent_while_the_trace_waits() {
        let (tx, rx) = mpsc::channel();
        let pump = ProgressPump::start(Duration::from_millis(50), move |p| {
            let _ = tx.send(p);
        });
        pump.put(page(1));
        pump.put(page(2));
        // Nothing more is put (the trace waits on page 2's answer): page 2 still arrives.
        let mut last = 0;
        let until = Instant::now() + Duration::from_secs(5);
        while last != 2 && Instant::now() < until {
            if let Ok(p) = rx.recv_timeout(Duration::from_millis(100)) {
                last = page_of(&p);
            }
        }
        assert_eq!(last, 2);
        drop(pump);
    }

    /// As the desktop shell uses it: a trace's callback borrows the pump, which lives across
    /// the trace's awaits, so the command's future must still be `Send`.
    #[test]
    fn fits_the_desktop_shell() {
        fn send<T: Send>(_: T) {}
        async fn trace(progress: &mut (dyn FnMut(Progress) + Send)) {
            std::future::ready(()).await;
            progress(Progress {
                txs_examined: 0,
                pending: 0,
                leads: 0,
                checking: None,
                reading: None,
                seconds_left: None,
                percent: None,
                waiting: None,
                to_read: None,
                wallets: None,
            });
        }
        let id = Some("t1".to_string());
        send(async move {
            let events = ProgressPump::start(PROGRESS_EVERY, |_: TraceProgress| {});
            trace(&mut |p: Progress| events.put(TraceProgress::new(id.clone(), &p))).await;
        });
    }

    /// Dropped, it stops at once, even inside a long pause.
    #[test]
    fn stops_when_dropped() {
        let (tx, rx) = mpsc::channel();
        let pump = ProgressPump::start(Duration::from_secs(60), move |p| {
            let _ = tx.send(p);
        });
        pump.put(page(1));
        rx.recv_timeout(Duration::from_secs(5)).expect("sent");
        let start = Instant::now();
        drop(pump);
        assert!(start.elapsed() < Duration::from_secs(5));
        // The thread has ended: the sender went with it.
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }
}
