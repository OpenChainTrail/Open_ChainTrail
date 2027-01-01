//! The payments of an address between two times on Ethereum and the rollups: one list for ether
//! and tokens together, between the blocks of the two times. Those are found by the blocks'
//! own times, because none of these chains keeps an even pace.

use std::collections::{BTreeMap, HashMap};

use ct_core::{Address, Amount, Asset};
use serde_json::json;

use super::{Alchemy, Cat, PAGE_ROWS, Row};
use crate::between::{Payment, Payments, PaymentsAsked, Side};
use crate::error::Result;
use crate::window::{Dir, Reach};

/// Lists of [`PAGE_ROWS`] payments read at most for one question.
const PAGES: usize = 10;
/// [`Clock::within`] here.
pub(super) const WITHIN: u64 = 120;
/// More blocks than any of the chains makes in a second.
const SECOND_BLOCKS: u64 = 8;
/// Blocks asked at most to find one: it takes four or five.
const BLOCKS_ASKED: usize = 60;

/// The blocks whose times are known, to find others by.
pub(super) struct Clock<'a> {
    pub(super) chain: &'a Alchemy,
    /// Time by block.
    pub(super) known: BTreeMap<u64, u64>,
    /// How far before a time the block found for it may be, in seconds.
    pub(super) within: u64,
}

/// Block times one reader keeps at most.
const TIMES_KEPT: usize = 10_000;

impl<'a> Clock<'a> {
    /// A clock that knows the blocks asked for before.
    pub(super) fn of(chain: &'a Alchemy, within: u64) -> Self {
        let known = chain
            .times
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        Clock {
            chain,
            known,
            within,
        }
    }

    pub(super) async fn ask(&mut self, block: u64) -> Result<u64> {
        let time = self.chain.block_time(block).await?;
        self.known.insert(block, time);
        let mut kept = self.chain.times.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() >= TIMES_KEPT {
            kept.clear();
        }
        kept.insert(block, time);
        Ok(time)
    }

    /// A block at or before `time`, at most `within` seconds before it where the chain has
    /// one; the newest known when none known is after `time`.
    pub(super) async fn before(&mut self, time: u64) -> Result<u64> {
        let aim = time.saturating_sub(self.within / 2);
        let far = |known: &BTreeMap<u64, u64>| known.values().map(|t| t.abs_diff(time)).min();
        let mut even_pace = true;
        for _ in 0..BLOCKS_ASKED {
            let after = self.known.iter().find(|(_, t)| **t > time);
            let Some((hi, hi_time)) = after.map(|(b, t)| (*b, *t)) else {
                return Ok(self.known.keys().next_back().copied().unwrap_or(0));
            };
            let earlier = self.known.range(..hi).next_back().map(|(b, t)| (*b, *t));
            let Some((lo, lo_time)) = earlier else {
                if hi == 0 {
                    return Ok(0);
                }
                self.ask(1.min(hi - 1)).await?;
                continue;
            };
            if hi - lo <= 1 || lo_time.saturating_add(self.within) >= time {
                return Ok(lo);
            }
            // Where an even pace between the two puts it, or the middle after a step that did
            // not come much nearer.
            let step = if even_pace {
                let part = u128::from(aim.saturating_sub(lo_time));
                let whole = u128::from(hi_time.saturating_sub(lo_time).max(1));
                u64::try_from(u128::from(hi - lo) * part / whole).unwrap_or(0)
            } else {
                (hi - lo) / 2
            };
            let was = far(&self.known);
            self.ask((lo + step).clamp(lo + 1, hi - 1)).await?;
            even_pace = !even_pace || far(&self.known) <= was.map(|d| d / 2);
        }
        Err(self.chain.bad(format!("no block found for time {time}")))
    }
}

impl Alchemy {
    pub(super) async fn read_payments(&self, asked: &PaymentsAsked) -> Result<Payments> {
        asked.check(self.net.chain)?;
        let tip = self.tip().await?;
        let mut clock = Clock::of(self, WITHIN);
        clock.ask(tip).await?;
        let mut start = clock.before(asked.from).await?;
        // Blocks of one second share its time: those before this one are of `from` too.
        if clock.known.get(&start) == Some(&asked.from) {
            clock.ask(start.saturating_sub(SECOND_BLOCKS)).await?;
            start = clock.before(asked.from.saturating_sub(1)).await?;
        }
        // Found at most [`WITHIN`] before this, so after the last second, or the newest block.
        let end = clock.before(asked.to.saturating_add(WITHIN + 1)).await?;
        let filter = self.filter_of(asked);
        let mut rows: Vec<Row> = Vec::new();
        let mut next = Some(start);
        for _ in 0..PAGES {
            let Some(from) = next else { break };
            let (more, reach) = self
                .list(&filter, Dir::Asc, Some(from), Some(end), tip, PAGE_ROWS)
                .await?;
            rows.extend(more);
            next = match reach {
                Reach::Through(Some(b)) if b < end => Some(b + 1),
                _ => None,
            };
        }
        let rows = self
            .settle(rows, &asked.address, &mut HashMap::new())
            .await?;
        // The creation of a contract (no recipient) pays nobody.
        let rows = rows.into_iter().filter(|r| {
            let to = r.to.as_ref();
            to.is_some_and(|to| asked.holds(&r.from, to, r.token.as_ref(), r.time))
        });
        let (tokens, coins): (Vec<Row>, Vec<Row>) = rows.partition(|r| r.cat == Cat::Erc20);
        let mut payments: Vec<Payment> = self
            .token_transfers(&tokens.iter().collect::<Vec<_>>(), &HashMap::new())
            .await?
            .into_iter()
            .map(|t| Payment::of(t, true))
            .collect();
        let coin = Asset::native(self.net.chain);
        payments.extend(coins.into_iter().filter_map(|r| {
            Some(Payment {
                tx_hash: r.hash,
                block_height: Some(r.block),
                time: r.time,
                from: r.from,
                to: r.to?,
                asset: coin.clone(),
                amount: Amount::new(r.raw.filter(|raw| *raw > 0)?, coin.decimals),
            })
        }));
        payments.sort_by_key(|p| p.block_height);
        Ok(Payments {
            payments,
            complete: next.is_none(),
        })
    }

    /// The Transfers API query for what is asked. Its contracts filter only the tokens: ether in
    /// the same list is not touched by it.
    fn filter_of(&self, asked: &PaymentsAsked) -> serde_json::Value {
        let tokens: Vec<&str> = asked.coins.iter().flatten().map(Address::as_str).collect();
        let mut wanted = Vec::new();
        if asked.coins.contains(&None) {
            wanted.extend(["external", "internal"]);
        }
        if !tokens.is_empty() {
            wanted.push("erc20");
        }
        let mut filter = json!({"category": self.categories(&wanted), "excludeZeroValue": true});
        if !tokens.is_empty() {
            filter["contractAddresses"] = json!(tokens);
        }
        let (me, other) = match asked.side {
            Side::In => ("toAddress", "fromAddress"),
            Side::Out => ("fromAddress", "toAddress"),
        };
        filter[me] = json!(asked.address.as_str());
        if let Some(o) = &asked.other {
            filter[other] = json!(o.as_str());
        }
        filter
    }
}
