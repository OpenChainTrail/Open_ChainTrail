//! How long "Verify facts" takes, as it is said (ADR-0093, addendum of 2026-12-21): a band before
//! it starts, from the work its recording needs; the time left while it runs, from the work left
//! at its recent pace; and what it waits for when nothing moves.

use std::time::{Duration, Instant};

use ct_core::Chain;
use ct_providers::RequestLog;
use ct_trace::{Progress, Waiting};

use crate::views::CheckBand;

/// Seconds a unit of work (about one request) takes on a chain, from a quick to a slow run.
/// Bitcoin: 8,421 requests in 35 minutes, the two hosts asked one after the other, each at most
/// every 250 ms. Tron with TronGrid's and Alchemy's keys (`keyed`), on 2026-12-31: 452 units, nearly
/// all transactions, took 97 s (0.2 a unit), checks of 9 to 63 units 0.3 to 0.8 a unit. Tron
/// without them waits for the open node, which takes over a second to answer and refuses one in
/// seven: 2 a unit where a transaction takes one question, over 3.3 where it takes two.
/// Ethereum and the rollups: Infura's free plan, about two requests a second, several
/// transactions at once.
fn seconds_a_unit(chain: Chain, keyed: bool) -> (f64, f64) {
    match chain {
        Chain::Bitcoin => (0.2, 0.5),
        Chain::Tron if keyed => (0.2, 0.9),
        Chain::Tron => (1.5, 4.0),
        Chain::Ethereum | Chain::Arbitrum | Chain::Optimism | Chain::Base => (0.3, 0.9),
    }
}

/// Both hosts of a Bitcoin check serve its first units side by side, about this many (ADR-0122),
/// in half the time: 487 units took 52 s, 102 before.
const SHARED_UNITS: u64 = 1_000;

/// How long `work` units take on `chain`, from a quick to a slow run. `keyed`: the optional
/// keys that raise a chain's limits are set (Tron's two, of which one is Alchemy's; nothing on the other chains).
pub(crate) fn band(chain: Chain, keyed: bool, work: u64) -> CheckBand {
    let (low, high) = seconds_a_unit(chain, keyed);
    let shared = match chain {
        Chain::Bitcoin => work.min(SHARED_UNITS),
        _ => 0,
    };
    CheckBand {
        low: ((work as f64 - shared as f64 / 2.0) * low).round() as u64,
        high: (work as f64 * high).ceil() as u64,
    }
}

/// A check that may take longer than this (seconds) has the check of the payment alone beside it.
pub(crate) const AT_ONCE: u64 = 90;

/// A check that may take this long says what the chain's free keys would make of it.
const WORTH_KEYS: u64 = 120;

/// How long the same `work` takes with the free keys that raise the chain's limits, where they
/// are not set (`keyed` false), the check as it is (`all`) may be a long one and the keys would
/// more than halve it. Tron alone has such keys.
pub(crate) fn with_keys(chain: Chain, keyed: bool, work: u64, all: CheckBand) -> Option<CheckBand> {
    if keyed || all.high < WORTH_KEYS {
        return None;
    }
    let with = band(chain, true, work);
    (with.high.saturating_mul(2) <= all.high).then_some(with)
}

/// The time the pace looks back, about: what a unit took longer ago than this counts half, and
/// half again for each such stretch before.
const HALF_LIFE: f64 = 60.0;
/// The units the chain's usual pace counts for as a check starts.
const USUAL_UNITS: f64 = 20.0;
/// A wait longer than this for work that usually takes less is a source not answering, not the
/// pace of the work: no more of it is counted...
const STALL: f64 = 15.0;
/// ...unless the work done in it usually takes long: then up to this many times as long.
const SLOWER_AT_ONCE: f64 = 3.0;

/// The pace of a check: seconds a unit, the last minute or so counting most.
pub(crate) struct Pace {
    /// Time and units the pace is taken from, older ones counting less.
    spent: f64,
    units: f64,
    /// When the work last moved, since the check's start, and how far it was.
    at: Duration,
    done: u64,
    left: u64,
}

impl Pace {
    pub(crate) fn new(chain: Chain, keyed: bool) -> Self {
        let (low, high) = seconds_a_unit(chain, keyed);
        Pace {
            spent: USUAL_UNITS * (low + high) / 2.0,
            units: USUAL_UNITS,
            at: Duration::ZERO,
            done: 0,
            left: 0,
        }
    }

    /// The seconds left with `done` of `total` units done, `elapsed` after the start. While
    /// nothing moves it stays what it was: how long a source takes to answer again is not
    /// something the pace knows.
    pub(crate) fn left(&mut self, elapsed: Duration, done: u64, total: u64) -> u64 {
        if done > self.done {
            let units = (done - self.done) as f64;
            let usual = units * self.spent / self.units;
            let took = elapsed
                .saturating_sub(self.at)
                .as_secs_f64()
                .min(STALL.max(SLOWER_AT_ONCE * usual));
            let keep = 0.5_f64.powf(took / HALF_LIFE);
            self.spent = self.spent * keep + took;
            self.units = self.units * keep + units;
            (self.at, self.done) = (elapsed, done);
        }
        self.left = (total.saturating_sub(done) as f64 * self.spent / self.units).round() as u64;
        self.left
    }
}

// Nothing moved for this long, and the oldest request under way is as old: the check waits.
use crate::waits::WAITS_AFTER;

/// Tells a running check's progress with its time left, also between two reports of the check.
pub(crate) struct Clock<'p> {
    progress: &'p mut (dyn FnMut(Progress) + Send),
    started: Instant,
    pace: Pace,
    log: RequestLog,
    latest: Option<ct_verify::Progress>,
    /// When the work last moved.
    moved: Instant,
    percent: u8,
}

impl<'p> Clock<'p> {
    pub(crate) fn start(
        chain: Chain,
        keyed: bool,
        log: RequestLog,
        progress: &'p mut (dyn FnMut(Progress) + Send),
    ) -> Self {
        let now = Instant::now();
        Clock {
            progress,
            started: now,
            pace: Pace::new(chain, keyed),
            log,
            latest: None,
            moved: now,
            percent: 0,
        }
    }

    /// The check reports `p`.
    pub(crate) fn report(&mut self, p: ct_verify::Progress) {
        if self.latest.is_none_or(|l| l.work_done < p.work_done) {
            self.moved = Instant::now();
        }
        self.latest = Some(p);
        self.tell();
    }

    /// Tells the latest report as it stands now.
    pub(crate) fn tell(&mut self) {
        let Some(p) = self.latest else { return };
        let waiting = waiting(self.moved.elapsed(), self.log.waiting());
        // Not 100 before the result is there, and never back when more work is found.
        let percent = (p.work_done * 100 / p.work_total.max(1)).min(99) as u8;
        self.percent = self.percent.max(percent);
        (self.progress)(Progress {
            txs_examined: p.done as u32,
            pending: p.total.saturating_sub(p.done),
            leads: 0,
            checking: Some(p.step),
            reading: None,
            seconds_left: Some(
                self.pace
                    .left(self.started.elapsed(), p.work_done, p.work_total),
            ),
            percent: Some(self.percent),
            waiting,
            to_read: None,
            wallets: None,
        });
    }
}

/// What a check waits for: the oldest request under way, once it and the work have stood still
/// for [`WAITS_AFTER`].
fn waiting(still: Duration, oldest: Option<(String, Duration)>) -> Option<Waiting> {
    let (source, asked) = oldest?;
    (still >= WAITS_AFTER && asked >= WAITS_AFTER).then_some(Waiting {
        source,
        seconds: asked.as_secs(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_band_follows_the_work() {
        // The check an outside reader timed: 8,421 requests, 35 minutes.
        let b = band(Chain::Bitcoin, true, 8_421);
        assert!((b.low..=b.high).contains(&(35 * 60)), "{b:?}");
        let b = band(Chain::Bitcoin, true, 487);
        assert!(b.low <= 52 && b.high >= 102, "{b:?}");
        // Tron with both keys: a busy wallet's 416 transactions.
        let b = band(Chain::Tron, true, 452);
        assert!(b.low <= 97 && b.high >= 97, "{b:?}");
        assert_eq!(
            band(Chain::Ethereum, true, 0),
            CheckBand { low: 0, high: 0 }
        );
        // Without the keys the open node is waited for.
        for (units, took) in [(45, 92), (63, 197)] {
            let b = band(Chain::Tron, false, units);
            assert!(b.low <= took && took <= b.high, "{b:?}");
            assert!(band(Chain::Tron, true, units).high < took);
        }
    }

    #[test]
    fn a_long_tron_check_without_keys_says_its_time_with_them() {
        // The first-time user's payment of 2026-12-22: 584 units, twenty minutes without keys.
        let all = band(Chain::Tron, false, 584);
        let with = with_keys(Chain::Tron, false, 584, all).unwrap();
        assert_eq!(with, band(Chain::Tron, true, 584));
        assert!(with.high * 2 <= all.high);
        // Not with the keys set, not for a short check, not on a chain without such keys.
        assert_eq!(
            with_keys(Chain::Tron, true, 584, band(Chain::Tron, true, 584)),
            None
        );
        assert_eq!(
            with_keys(Chain::Tron, false, 20, band(Chain::Tron, false, 20)),
            None
        );
        let btc = band(Chain::Bitcoin, false, 8_421);
        assert_eq!(with_keys(Chain::Bitcoin, false, 8_421, btc), None);
    }

    #[test]
    fn the_time_left_is_the_work_left_at_the_recent_pace() {
        let mut p = Pace::new(Chain::Bitcoin, true);
        // Said from the start, at the chain's usual pace.
        assert_eq!(p.left(Duration::ZERO, 0, 1_000), 350);
        // One unit a second for five minutes: the pace is that.
        for s in 1..=300 {
            p.left(SECOND * s, u64::from(s), 1_000);
        }
        let left = p.left(SECOND * 300, 300, 1_000);
        assert!((665..=700).contains(&left), "{left}");
        // Ten units a second for the next minutes: it follows.
        for s in 1..=60 {
            p.left(SECOND * (300 + s), 300 + 10 * u64::from(s), 10_000);
        }
        let left = p.left(SECOND * 360, 900, 10_000);
        assert!(left < 2_300, "{left}");
        assert_eq!(p.left(SECOND * 361, 10_000, 10_000), 0);
    }

    /// The outside reader's Bitcoin check: 60 light facts in ten minutes, then address histories
    /// of thousands of requests, during which it said "about 30 seconds left" for 18 minutes.
    #[test]
    fn it_never_says_under_a_minute_while_most_of_the_work_is_left() {
        let (light, total) = (2_300u64, 8_421u64);
        let mut p = Pace::new(Chain::Bitcoin, true);
        for done in 0..=total {
            let at = Duration::from_millis(250) * done as u32;
            let left = p.left(at, done, total);
            if done * 2 < total {
                assert!(left > 15 * 60, "{done}: {left}");
            }
            if done == light {
                // Honest where it was wrong: about 25 minutes, not 30 seconds.
                assert!((24 * 60..=28 * 60).contains(&left), "{left}");
            }
        }
    }

    #[test]
    fn a_source_that_stalls_does_not_multiply_the_time_left() {
        let mut p = Pace::new(Chain::Tron, true);
        let mut at = Duration::ZERO;
        for done in 1..=200 {
            at += Duration::from_millis(500);
            p.left(at, done, 800);
        }
        let before = p.left(at, 200, 800);
        assert!((270..=360).contains(&before), "{before}");
        // Nothing moves for five minutes: what it said stands.
        for _ in 0..300 {
            at += SECOND;
            assert_eq!(p.left(at, 200, 800), before);
        }
        // The source answers at last: one unit took five minutes, the rest will not.
        let after = p.left(at, 201, 800);
        assert!(
            after >= before && after < before * 3 / 2,
            "{before} {after}"
        );
        // Work found meanwhile is said.
        assert!(p.left(at, 201, 1_600) > after * 2);
    }

    #[test]
    fn work_that_is_slow_throughout_is_said_so() {
        // Each unit 30 seconds, far over the usual pace: the pace gets there.
        let mut p = Pace::new(Chain::Tron, true);
        let mut left = 0;
        for done in 1..=40 {
            left = p.left(SECOND * 30 * done, u64::from(done), 100);
            // Never the few seconds the usual pace would give.
            assert!(done < 4 || left > 300, "{done}: {left}");
        }
        assert!((1_700..=1_800).contains(&left), "{left}");
    }

    #[test]
    fn a_wait_is_said_only_when_nothing_moves_and_a_source_was_asked() {
        let asked = |s| Some(("ZAN".to_string(), SECOND * s));
        assert_eq!(waiting(SECOND * 60, None), None);
        assert_eq!(waiting(SECOND * 60, asked(2)), None);
        assert_eq!(waiting(SECOND * 2, asked(60)), None);
        assert_eq!(
            waiting(SECOND * 62, asked(61)),
            Some(Waiting {
                source: "ZAN".into(),
                seconds: 61
            })
        );
    }

    #[test]
    fn the_share_done_never_goes_back_and_is_full_only_with_the_result() {
        let mut said = Vec::new();
        let mut take = |p: Progress| said.push(p.percent.unwrap());
        let mut c = Clock::start(Chain::Tron, true, RequestLog::new(), &mut take);
        for (work_done, work_total) in [(0, 10), (5, 10), (6, 100), (100, 100)] {
            c.report(ct_verify::Progress {
                done: 0,
                total: 1,
                step: ct_trace::CheckStep::Transactions,
                work_done,
                work_total,
            });
        }
        assert_eq!(said, [0, 50, 50, 99]);
    }
}
