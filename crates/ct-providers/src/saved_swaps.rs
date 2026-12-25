//! SideShift's public list of finished swaps, as this project's scheduled job saved it
//! (ADR-0128, ADR-0143): plain files on the branch `data/sideshift-swaps`, a table per day and
//! one of the stretches without a hole. No key.
//!
//! The day of a payment is all that is asked for; which of its rows matters is looked up here.
//! The file's words reach the screen, so each is checked: a row in another form is left out.

use std::sync::Arc;

use ct_core::time::{format_utc, parse_day};
use ct_core::{ListedCoin, ListedSwap, SavedSwapList};

use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, Transport};

pub const SAVED_SWAPS_HOST: &str = "raw.githubusercontent.com";
const FILES: &str =
    "https://raw.githubusercontent.com/OpenChainTrail/Open_ChainTrail/data/sideshift-swaps";
const SOURCE: &str = "SideShift's saved list";
const SWAPS: &str =
    "createdAt,depositCoin,depositNetwork,depositAmount,settleCoin,settleNetwork,settleAmount";
const STRETCHES: &str = "from,to,readings";
/// The first day saved, 2026-12-24.
const SAVED_SINCE: u64 = 1_798_070_400;
/// Days read at most for one question.
const MAX_DAYS: u64 = 3;

pub struct SavedSwaps {
    transport: Arc<dyn Transport>,
    since: u64,
}

/// "2026-12-25T00:02:38.193Z" as unix seconds.
fn time(text: &str) -> Option<u64> {
    let (day, clock) = text.strip_suffix('Z')?.split_once('T')?;
    let (clock, part) = clock.split_once('.').unwrap_or((clock, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let mut parts = clock.split(':');
    let mut next = |below: u64| -> Option<u64> {
        let p = parts.next().filter(|p| p.len() == 2 && digits(p))?;
        p.parse().ok().filter(|n| *n < below)
    };
    let (h, m, s) = (next(24)?, next(60)?, next(60)?);
    (parts.next().is_none() && digits(part)).then_some(())?;
    Some(parse_day(day)? + h * 3_600 + m * 60 + s)
}

fn coin(coin: &str, network: &str, amount: &str) -> Option<ListedCoin> {
    let name = |s: &str| {
        (1..=32).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" ._+-$".contains(&b))
    };
    let number = amount.len() <= 60
        && amount.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && amount.starts_with(|c: char| c.is_ascii_digit())
        && amount.ends_with(|c: char| c.is_ascii_digit())
        && amount.matches('.').count() <= 1;
    (name(coin) && name(network) && number).then(|| ListedCoin {
        coin: coin.into(),
        network: network.into(),
        amount: amount.into(),
    })
}

fn swap(line: &str) -> Option<ListedSwap> {
    let fields: Vec<&str> = line.split(',').collect();
    let [created, a, b, c, d, e, f] = fields[..] else {
        return None;
    };
    Some(ListedSwap {
        created: time(created)?,
        paid_in: coin(a, b, c)?,
        paid_out: coin(d, e, f)?,
    })
}

fn stretch(line: &str) -> Option<(u64, u64)> {
    let mut fields = line.split(',');
    let (from, to) = (time(fields.next()?)?, time(fields.next()?)?);
    (from <= to).then_some((from, to))
}

/// The lines of a table under its heading.
fn table<'a>(text: &'a str, heading: &str) -> Result<impl Iterator<Item = &'a str>> {
    let mut lines = text.lines();
    if lines.next() != Some(heading) {
        return Err(ProviderError::BadResponse {
            source_name: SOURCE.into(),
            detail: "a table with another heading".into(),
        });
    }
    Ok(lines)
}

impl SavedSwaps {
    pub fn new(http: HttpClient) -> Self {
        Self::with_transport(Arc::new(http))
    }

    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        SavedSwaps {
            transport,
            since: SAVED_SINCE,
        }
    }

    /// The same with another first day, for tests on earlier payments.
    pub fn since(mut self, since: u64) -> Self {
        self.since = since;
        self
    }

    /// The swaps ordered on the days from `from` to `to` (unix seconds), and the stretches the
    /// list is held for without a hole. Nothing is asked for a time before the first day saved.
    pub async fn between(&self, from: u64, to: u64) -> Result<SavedSwapList> {
        let mut list = SavedSwapList::default();
        let (from, day) = (from.max(self.since), 86_400);
        if to < from {
            return Ok(list);
        }
        let (first, last) = (from / day, to / day);
        if last - first >= MAX_DAYS {
            return Err(ProviderError::InvalidInput(
                "too many days of swaps asked for".into(),
            ));
        }
        // The stretches first: a day's table read after them holds at least what they cover.
        let url = format!("{FILES}/periods.csv");
        let text = self.transport.get_text(SOURCE, &url).await?;
        list.whole = table(&text, STRETCHES)?.filter_map(stretch).collect();
        for d in first..=last {
            let date = format_utc(d * day);
            let date = &date[..10];
            let url = format!("{FILES}/{}/{date}.csv", &date[..4]);
            match self.transport.get_text(SOURCE, &url).await {
                Ok(text) => list.swaps.extend(
                    table(&text, SWAPS)?
                        .filter_map(swap)
                        .filter(|s| s.created >= from),
                ),
                // No swap of that day saved yet.
                Err(ProviderError::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::Fixtures;

    /// The first day saved, and the stretches as they stood on 2026-12-25.
    #[tokio::test]
    async fn a_day_of_the_list_is_read_with_its_stretches() {
        let saved = SavedSwaps::with_transport(Arc::new(Fixtures::new("saved_swaps", "day")));
        let noon = SAVED_SINCE + 43_200;
        let list = saved.between(noon - 3_600, noon).await.unwrap();
        assert!(list.swaps.len() > 100, "{}", list.swaps.len());
        assert!(list.swaps.iter().all(|s| s.created >= noon - 3_600));
        assert!(list.whole.iter().all(|(a, b)| a <= b));
        assert!(!list.whole.is_empty());
        // Before the first day nothing is asked: the set would fail loudly.
        assert_eq!(
            saved.between(0, SAVED_SINCE - 1).await.unwrap(),
            SavedSwapList::default()
        );
        assert!(saved.between(noon, noon + 5 * 86_400).await.is_err());
    }

    #[test]
    fn a_row_in_another_form_is_left_out() {
        let row = "2026-12-25T00:02:38.193Z,BTC,bitcoin,0.0015,LTC,litecoin,1.69664468";
        let s = swap(row).unwrap();
        assert_eq!(s.created, SAVED_SINCE + 86_400 + 158);
        assert_eq!(s.paid_in.amount, "0.0015");
        assert_eq!(s.paid_out.network, "litecoin");
        for bad in [
            "",
            "2026-12-25T00:02:38.193Z,BTC,bitcoin,0.0015,LTC,litecoin",
            "2026-12-25T00:02:38.193Z,BTC,bitcoin,0.0015,LTC,litecoin,1.6,x",
            "2026-12-25T24:02:38.193Z,BTC,bitcoin,0.0015,LTC,litecoin,1.6",
            "2026-12-25 00:02:38,BTC,bitcoin,0.0015,LTC,litecoin,1.6",
            "2026-12-25T00:02:38Z,B<b>,bitcoin,0.0015,LTC,litecoin,1.6",
            "2026-12-25T00:02:38Z,BTC,bit\u{202e}coin,0.0015,LTC,litecoin,1.6",
            "2026-12-25T00:02:38Z,BTC,bitcoin,-1,LTC,litecoin,1.6",
            "2026-12-25T00:02:38Z,BTC,bitcoin,1.2.3,LTC,litecoin,1.6",
            "2026-12-25T00:02:38Z,BTC,bitcoin,1,LTC,litecoin,",
        ] {
            assert_eq!(swap(bad), None, "{bad}");
        }
        assert!(table("from,until\n", STRETCHES).is_err());
        assert!(table("", SWAPS).is_err());
        assert_eq!(stretch("2026-12-25T00:00:02Z,2026-12-25T00:00:01Z,3"), None);
    }
}
