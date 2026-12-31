//! How much of the free keys our own tests and measuring tools may use in one run.
//!
//! The three keyed sources give a free allowance (Alchemy by the month, the others by the day)
//! that every tool, the accuracy gate and the reviews share. The readers keep to a pace, which
//! says nothing about the sum: on 2026-12-27 one tool had read for ten hours, well inside its
//! pace, and used more than a quarter of Alchemy's month before anybody saw it.
//!
//! A tool calls [`watch`] first. From then on every request this program sends to a keyed source is
//! counted by what the source charges for it, and the one that would go past the run's most is
//! not sent: the program says so and ends ([`STOPPED`]). It ends there, rather than failing that
//! one request, so that no tool can save a case as read when its last answers were refused.
//! What it finished before is kept, and the tools go on from it when they run again.
//!
//! **The app never calls [`watch`]:** without it nothing is counted and nothing is stopped.

use std::io::Write;
use std::sync::{Mutex, OnceLock, PoisonError};

/// What the program ends with when a run's most is reached.
pub const STOPPED: i32 = 3;

/// A source with a free allowance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Alchemy,
    Infura,
    TronGrid,
}

use Source::{Alchemy, Infura, TronGrid};

/// How many there are.
const SOURCES: usize = Source::ALL.len();
/// What Alchemy charges for one call to its Tron node (its table of prices, read 2026-12-31).
const TRON_NODE_CALL: u64 = 20;

impl Source {
    pub const ALL: [Source; 3] = [Alchemy, Infura, TronGrid];

    fn name(self) -> &'static str {
        match self {
            Alchemy => "Alchemy",
            Infura => "Infura",
            TronGrid => "TronGrid",
        }
    }

    /// What it counts in.
    fn unit(self) -> &'static str {
        match self {
            Alchemy => "compute units",
            Infura => "credits",
            TronGrid => "requests",
        }
    }

    /// The free allowance and what it is for (docs/DATA_SOURCES.md).
    fn free(self) -> (u64, &'static str) {
        match self {
            Alchemy => (30_000_000, "month"),
            Infura | TronGrid => (3_000_000, "day"),
        }
    }

    /// The most one run uses unless its variable says otherwise: a thirtieth of the month at
    /// Alchemy; at Infura room for the accuracy gate (about 1.2 million, ADR-0035, Consequences).
    pub fn usual_most(self) -> u64 {
        match self {
            Alchemy => 1_000_000,
            Infura => 2_500_000,
            TronGrid => 1_000_000,
        }
    }

    /// The environment variable that sets another most for one run.
    pub fn variable(self) -> &'static str {
        match self {
            Alchemy => "CT_MOST_ALCHEMY",
            Infura => "CT_MOST_INFURA",
            TronGrid => "CT_MOST_TRONGRID",
        }
    }

    /// The most units a second our clients ask for, where the source is paced by units.
    fn pace(self) -> Option<u64> {
        (self == Alchemy).then_some(crate::alchemy::CU_PER_SECOND as u64)
    }

    /// The source a request to `host` goes to, if it is one of these.
    fn of(host: &str) -> Option<Source> {
        match host {
            crate::TRONGRID_HOST => Some(TronGrid),
            h if h.ends_with(".g.alchemy.com") => Some(Alchemy),
            h if h.ends_with(".infura.io") => Some(Infura),
            _ => None,
        }
    }

    /// What one call of `method` costs. Infura's as its table states them (read 2026-10-26).
    fn cost(self, method: &str) -> u64 {
        match (self, method) {
            (Alchemy, m) => u64::from(crate::alchemy::cost(m)),
            (Infura, "eth_getLogs") => 255,
            (Infura, "eth_getBlockReceipts") => 1_000,
            (Infura, _) => 80,
            (TronGrid, _) => 1,
        }
    }
}

/// The source `url` goes to and what the request costs there: a batch costs its calls.
fn price(url: &str, body: Option<&str>) -> Option<(Source, u64)> {
    let url = reqwest::Url::parse(url).ok()?;
    let host = url.host_str()?;
    let source = Source::of(host)?;
    if source == TronGrid {
        return Some((source, 1));
    }
    if host == crate::ALCHEMY_TRON_HOST {
        return Some((source, TRON_NODE_CALL));
    }
    let body: serde_json::Value = serde_json::from_str(body.unwrap_or_default()).ok()?;
    let one = |call: &serde_json::Value| source.cost(call["method"].as_str().unwrap_or_default());
    let units = match &body {
        serde_json::Value::Array(calls) => calls.iter().map(one).sum(),
        call => one(call),
    };
    Some((source, units))
}

/// Units used, and the most that may be, by [`Source::ALL`]'s order.
#[derive(Default)]
struct Meter {
    used: Mutex<[u64; SOURCES]>,
    most: [u64; SOURCES],
}

impl Meter {
    fn used(&self, s: Source) -> u64 {
        self.used.lock().unwrap_or_else(PoisonError::into_inner)[s as usize]
    }

    fn most(&self, s: Source) -> u64 {
        self.most[s as usize]
    }

    /// Counts `units`, unless they would go past the most: then nothing is counted.
    fn take(&self, s: Source, units: u64) -> bool {
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let sum = used[s as usize].saturating_add(units);
        let fits = sum <= self.most(s);
        if fits {
            used[s as usize] = sum;
        }
        fits
    }
}

static METER: OnceLock<Meter> = OnceLock::new();

/// Counts a request about to be sent; ends the program where it would go past the run's most.
/// Does nothing unless [`watch`] was called. The shared client calls it; only a tool with
/// a web client of its own calls it itself, before each try.
pub fn spend(url: &str, body: Option<&str>) {
    let Some(meter) = METER.get() else { return };
    let Some((source, units)) = price(url, body) else {
        return;
    };
    if meter.take(source, units) {
        return;
    }
    say(&format!(
        "stopped: the next request would pass this run's most, {} {} at {}. What was finished \
         is kept. To let a run use more, ask first, then set {}.",
        grouped(meter.most(source)),
        source.unit(),
        source.name(),
        source.variable()
    ));
    for line in counts(meter, [0; SOURCES]) {
        say(&line);
    }
    std::process::exit(STOPPED);
}

/// One line on the terminal, also from a test whose output is held back.
fn say(line: &str) {
    let _ = writeln!(std::io::stderr(), "allowance: {line}");
}

/// `1234567` as `1,234,567`.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// `n` of `source`'s units, with its share of the free allowance.
fn amount(source: Source, n: u64) -> String {
    let (free, span) = source.free();
    let share = n as f64 * 100.0 / free as f64;
    let share = match n {
        0 => "0".to_string(),
        _ if share < 0.1 => "under 0.1".to_string(),
        _ => format!("{share:.1}"),
    };
    format!(
        "{} {} ({share}% of the free {span})",
        grouped(n),
        source.unit()
    )
}

/// What was used since `before`, a line for each source that was asked.
fn counts(meter: &Meter, before: [u64; SOURCES]) -> Vec<String> {
    let used = |s: Source| meter.used(s) - before[s as usize];
    let lines: Vec<String> = Source::ALL
        .into_iter()
        .filter(|s| used(*s) > 0)
        .map(|s| format!("used at {}: {}", s.name(), amount(s, used(s))))
        .collect();
    match lines.is_empty() {
        true => vec!["used: nothing at the sources with a key".into()],
        false => lines,
    }
}

/// What is said before a run: what it is expected to use, and where it stops.
fn plan(meter: &Meter, expected: &[(Source, u64)]) -> Vec<String> {
    let line = |s: Source| {
        let most = meter.most(s);
        let stop = format!("stops at {}", amount(s, most));
        let text = match expected.iter().find(|(e, _)| *e == s) {
            Some((_, n)) if *n > most => {
                format!("about {} expected, MORE than it may: {stop}", amount(s, *n))
            }
            Some((_, 0)) => format!("nothing expected; {stop}"),
            Some((_, n)) => format!("about {} expected; {stop}", amount(s, *n)),
            None => match s.pace() {
                Some(pace) => format!(
                    "{stop}, which one reader at its pace reaches in {} minutes",
                    most / pace / 60
                ),
                None => stop,
            },
        };
        format!("{}: {text}", s.name())
    };
    Source::ALL.into_iter().map(line).collect()
}

/// What all of a run will have used, from what its first `done` cases took.
fn projection(meter: &Meter, before: [u64; SOURCES], done: u64, all: u64) -> Vec<String> {
    let line = |s: Source| {
        let left = meter.used(s).checked_sub(before[s as usize])?;
        let rest = left.checked_div(done)? * all.saturating_sub(done);
        let whole = meter.used(s) + rest;
        let over = match whole > meter.most(s) {
            true => ", MORE than it may use: it will stop on the way",
            false => "",
        };
        (left > 0).then(|| format!("{}: about {} for all{over}", s.name(), amount(s, whole)))
    };
    Source::ALL.into_iter().filter_map(line).collect()
}

/// The most of one run from its variable's text; `Err` where it is no number, so that a slip in
/// typing never lifts the limit.
fn most_from(s: Source, text: Option<&str>) -> Result<u64, String> {
    let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(s.usual_most());
    };
    text.replace([',', '_'], "")
        .parse()
        .map_err(|_| format!("{} must be a whole number, not {text:?}", s.variable()))
}

/// A run being counted; says what it used when it is dropped (`std::process::exit` drops
/// nothing: call [`Watch::finish`] before it).
pub struct Watch {
    meter: &'static Meter,
    before: [u64; SOURCES],
    done: u64,
}

/// Starts counting what this program asks of the keyed sources, and says before the first
/// request what the run `what` is expected to use (`expected`, for the sources somebody has
/// worked it out for) and where it stops. A program that calls it again goes on counting
/// against the same most.
pub fn watch(what: &str, expected: &[(Source, u64)]) -> Watch {
    let meter = METER.get_or_init(|| {
        let most = Source::ALL.map(|s| {
            most_from(s, std::env::var(s.variable()).ok().as_deref()).unwrap_or_else(|e| {
                say(&e);
                std::process::exit(2);
            })
        });
        Meter {
            most,
            ..Default::default()
        }
    });
    say(what);
    for line in plan(meter, expected) {
        say(&line);
    }
    Watch {
        meter,
        before: Source::ALL.map(|s| meter.used(s)),
        done: 0,
    }
}

impl Watch {
    /// Call after each case; `all`: how many this run has. After the first few, and now and then
    /// later, it says what the whole run will use at that rate.
    pub fn case_done(&mut self, all: usize) {
        self.done += 1;
        if self.done < all as u64 && matches!(self.done, 3 | 10 | 30 | 100 | 300 | 1_000) {
            for line in projection(self.meter, self.before, self.done, all as u64) {
                say(&format!("after {} of {all} cases, {line}", self.done));
            }
        }
    }

    /// Says what the run used.
    pub fn finish(self) {}
}

impl Drop for Watch {
    fn drop(&mut self) {
        for line in counts(self.meter, self.before) {
            say(&line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HttpClient, HttpConfig};

    const ALCHEMY_AT: &str = "https://eth-mainnet.g.alchemy.com/v2";

    fn meter(most: u64) -> Meter {
        Meter {
            most: [most; SOURCES],
            ..Default::default()
        }
    }

    #[test]
    fn a_request_costs_what_its_source_charges() {
        let receipt = r#"{"method":"eth_getTransactionReceipt"}"#;
        let logs = r#"{"method":"eth_getLogs"}"#;
        let batch = format!("[{receipt},{receipt},{logs}]");
        let infura = "https://mainnet.infura.io/v3/key";
        for (url, body, cost) in [
            (ALCHEMY_AT, Some(receipt), Some((Alchemy, 20))),
            (ALCHEMY_AT, Some(batch.as_str()), Some((Alchemy, 100))),
            (
                "https://arb-mainnet.g.alchemy.com/v2",
                Some(r#"{"method":"alchemy_getAssetTransfers"}"#),
                Some((Alchemy, 120)),
            ),
            (infura, Some(receipt), Some((Infura, 80))),
            (infura, Some(logs), Some((Infura, 255))),
            (
                "https://api.trongrid.io/v1/accounts/T",
                None,
                Some((TronGrid, 1)),
            ),
            (
                "https://tron-mainnet.g.alchemy.com/v2/key/wallet/gettransactionbyid?value=0",
                None,
                Some((Alchemy, 20)),
            ),
            (
                "https://tron-mainnet.g.alchemy.com/v2/key/wallet/triggerconstantcontract",
                Some("{}"),
                Some((Alchemy, 20)),
            ),
            ("https://api.zan.top/tron-mainnet/wallet/x", None, None),
            ("https://mempool.space/api/tx/1", None, None),
            ("https://infura.io.example.org/", Some(receipt), None),
        ] {
            assert_eq!(price(url, body), cost, "{url} {body:?}");
        }
    }

    #[test]
    fn nothing_is_counted_past_the_most() {
        let m = meter(50);
        assert!(m.take(Alchemy, 20) && m.take(Alchemy, 20));
        assert!(!m.take(Alchemy, 20), "60 of 50");
        assert_eq!(m.used(Alchemy), 40, "a refused request is not counted");
        assert!(m.take(Alchemy, 10), "exactly the most is allowed");
        assert!(
            m.take(Infura, 50),
            "each source has its own (and is not {})",
            m.used(Alchemy)
        );
    }

    #[test]
    fn a_run_says_what_it_expects_and_what_it_used() {
        let m = meter(1_000_000);
        let before = plan(&m, &[(Alchemy, 9_000_000), (Infura, 60_000)]);
        assert_eq!(
            before[0],
            "Alchemy: about 9,000,000 compute units (30.0% of the free month) expected, MORE than it may: \
             stops at 1,000,000 compute units (3.3% of the free month)"
        );
        assert_eq!(
            before[1],
            "Infura: about 60,000 credits (2.0% of the free day) expected; stops at 1,000,000 credits \
             (33.3% of the free day)"
        );
        assert!(plan(&m, &[])[0].ends_with("reaches in 66 minutes"));
        assert_eq!(
            counts(&m, [0; SOURCES]),
            ["used: nothing at the sources with a key"]
        );
        assert!(m.take(Alchemy, 510_000) && m.take(TronGrid, 5));
        assert_eq!(
            counts(&m, [0; SOURCES]),
            [
                "used at Alchemy: 510,000 compute units (1.7% of the free month)",
                "used at TronGrid: 5 requests (under 0.1% of the free day)"
            ]
        );
        // 3 of 59 cases took 510,000: the names test of 2026-12-27.
        let said = projection(&m, [0; SOURCES], 3, 59);
        assert!(
            said[0].contains("about 10,030,000") && said[0].contains("MORE"),
            "{said:?}"
        );
        assert!(
            said[1].starts_with("TronGrid") && !said[1].contains("MORE"),
            "{said:?}"
        );
    }

    #[test]
    fn a_slip_in_typing_never_lifts_the_limit() {
        assert_eq!(most_from(Alchemy, None), Ok(1_000_000));
        assert_eq!(most_from(Alchemy, Some(" ")), Ok(1_000_000));
        assert_eq!(most_from(Alchemy, Some("12,000_000")), Ok(12_000_000));
        for bad in ["12M", "-1", "all"] {
            assert!(most_from(Alchemy, Some(bad)).is_err(), "{bad}");
        }
    }

    /// The child of the test below: a run whose most is 30 units, through the shared client. A
    /// proxy where nothing listens keeps every request on this machine.
    #[tokio::test]
    #[ignore = "started by the_program_ends_before_the_request_that_is_too_much"]
    async fn child_that_asks_too_much() {
        let Ok(watched) = std::env::var("CT_ALLOWANCE_CHILD") else {
            return;
        };
        let _w = (watched == "watched").then(|| watch("a child", &[]));
        let http = HttpClient::new(HttpConfig {
            proxy: Some("http://127.0.0.1:1".into()),
            max_retries: 0,
            ..Default::default()
        })
        .unwrap();
        for n in 1..=2 {
            let body = r#"{"method":"eth_getTransactionReceipt"}"#;
            let answer = crate::http::Transport::post_json_text(&http, "t", ALCHEMY_AT, body).await;
            assert!(answer.is_err(), "nothing answers");
            println!("tried {n}");
        }
    }

    fn child(watched: &str) -> (Option<i32>, String) {
        let name = "allowance::tests::child_that_asks_too_much";
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--ignored", "--nocapture"])
            .env("CT_ALLOWANCE_CHILD", watched)
            .env("CT_MOST_ALCHEMY", "30")
            .output()
            .unwrap();
        let text = [out.stdout, out.stderr].concat();
        (
            out.status.code(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    #[test]
    fn the_program_ends_before_the_request_that_is_too_much() {
        let (code, said) = child("watched");
        assert_eq!(code, Some(STOPPED), "{said}");
        assert!(
            said.contains("tried 1") && !said.contains("tried 2"),
            "{said}"
        );
        assert!(said.contains("most, 30 compute units at Alchemy"), "{said}");
        assert!(said.contains("used at Alchemy: 20 compute units"), "{said}");
        // Without `watch`, as in the app, the variable alone counts and stops nothing.
        let (code, said) = child("not watched");
        assert_eq!(code, Some(0), "{said}");
        assert!(
            said.contains("tried 2") && !said.contains("allowance: "),
            "{said}"
        );
    }
}
