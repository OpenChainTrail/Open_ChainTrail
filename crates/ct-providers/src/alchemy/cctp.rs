//! Where USDC burned by Circle's CCTP was minted (ADR-0117), read from the other chain's own
//! records: the mints of its USDC to the recipient the burn names, from the burn's time on,
//! whose message says what the burn's record says (`bridges::cctp::Mint::is_of`).
//!
//! Version 1 numbers its messages on the chain the burn is on: the mint naming the number is the
//! burn's. Version 2 numbers them off the chain, so a mint is a burn's only when no other burn
//! says the same: the depositor's burns of the amount are read on the burn's chain from a day
//! before it to the mint, and one that says the same leaves the arrival not known.

use std::collections::{BTreeSet, HashMap};

use ct_core::{Address, ArrivalOutcome, BridgeArrival, BridgeDeposit, CctpMint, cctp_chain};
use serde_json::{Value, json};

use super::{Alchemy, PAGE_ROWS, Row, take};
use crate::Result;
use crate::bridges::cctp;
use crate::evm::hex_u64;
use crate::window::{Dir, Reach};

const ZERO: &str = "0x0000000000000000000000000000000000000000";
/// How far before the burn's time the other chain's mints are read: clocks of two chains may
/// differ a little, a mint before its burn is not possible.
const CLOCKS: u64 = 600;
/// How far before a burn (version 2) others that say the same are looked for.
const SAME_BEFORE: u64 = 86_400;
/// Pages of a list read at most (1,000 rows each).
const PAGES: usize = 10;
/// Receipts read at most for one burn.
const RECEIPTS: usize = 40;
const RECEIPTS_AT_ONCE: usize = 10;

/// What the other chain shows for a burn, before the burn's own chain is asked whether another
/// burn says the same.
pub enum Minted {
    /// The mint, and whether it is known to be this burn's (version 1's number).
    Found {
        arrival: BridgeArrival,
        sure: bool,
    },
    Not {
        reason: String,
    },
}

impl Minted {
    fn not(reason: impl Into<String>) -> Result<Self> {
        Ok(Minted::Not {
            reason: reason.into(),
        })
    }
}

impl Alchemy {
    pub(super) async fn block_time(&self, block: u64) -> Result<u64> {
        let b = self
            .call(
                "eth_getBlockByNumber",
                json!([format!("0x{block:x}"), false]),
            )
            .await?;
        hex_u64(&b["timestamp"])
            .ok_or_else(|| self.bad(format!("block {block}: time {}", b["timestamp"])))
    }

    /// A block at or before `time`, less than an hour before it where the chain has one:
    /// found by the blocks' own times.
    async fn block_before(&self, time: u64, tip: u64) -> Result<u64> {
        let (mut lo, mut hi) = (1u64, tip);
        let (mut lo_time, mut hi_time) = (self.block_time(lo).await?, self.block_time(hi).await?);
        if hi_time <= time {
            return Ok(hi);
        }
        let mut halve = false;
        while hi - lo > 1 && lo_time < time.saturating_sub(3_600) {
            // Where an even pace would put it, aimed half an hour early; every other step the
            // middle, so that an uneven pace cannot hold the search up.
            let mid = if halve {
                lo + (hi - lo) / 2
            } else {
                let aim = u128::from(time.saturating_sub(1_800).max(lo_time) - lo_time);
                let span = u128::from((hi_time - lo_time).max(1));
                lo + u64::try_from(u128::from(hi - lo) * aim / span).unwrap_or(0)
            }
            .clamp(lo + 1, hi - 1);
            halve = !halve;
            let t = self.block_time(mid).await?;
            if t <= time {
                (lo, lo_time) = (mid, t);
            } else {
                (hi, hi_time) = (mid, t);
            }
        }
        Ok(lo)
    }

    /// One page of the transfers `q` names in blocks `next` to `end`: those of its
    /// amounts, the block the next page starts at, if any, and the time of the page's last row.
    async fn moves(
        &self,
        q: &Moves<'_>,
        next: u64,
        end: u64,
    ) -> Result<(Vec<Row>, Option<u64>, u64)> {
        let filter = json!({"category": ["erc20"], "contractAddresses": [q.token],
                            "excludeZeroValue": true, "fromAddress": q.from, "toAddress": q.to});
        let (mut rows, reach) = self
            .list(&filter, Dir::Asc, Some(next), Some(end), end, PAGE_ROWS)
            .await?;
        let last = rows.last().map_or(0, |r| r.time);
        rows.retain(|r| r.raw.is_some_and(|a| a >= q.amounts.0 && a <= q.amounts.1));
        let next = match reach {
            Reach::Through(Some(b)) if b < end => Some(b + 1),
            _ => None,
        };
        Ok((rows, next, last))
    }

    /// The logs of the transactions `rows` are in, by hash.
    async fn logs_of(&self, rows: &[Row]) -> Result<HashMap<String, Vec<Value>>> {
        let hashes: BTreeSet<String> = rows.iter().map(|r| r.hash.clone()).collect();
        let receipts = self.receipts(&hashes).await?;
        Ok(receipts
            .into_iter()
            .map(|(h, mut r)| match take(&mut r, "logs") {
                Value::Array(l) => (h, l),
                _ => (h, Vec::new()),
            })
            .collect())
    }

    /// The first mint of `query` in blocks `start` to `tip` whose message is the burn `d`'s;
    /// `Err(whole)` when none is, and whether every mint there was read.
    async fn first_mint(
        &self,
        d: &BridgeDeposit,
        query: &Moves<'_>,
        (start, tip): (u64, u64),
        since: u64,
    ) -> Result<std::result::Result<(Row, cctp::Mint), bool>> {
        let mut next = Some(start);
        let mut left = RECEIPTS;
        for _ in 0..PAGES {
            let Some(from) = next else {
                return Ok(Err(true));
            };
            let (mut rows, then, _) = self.moves(query, from, tip).await?;
            next = then;
            rows.retain(|r| r.time >= since);
            for some in rows.chunks(RECEIPTS_AT_ONCE) {
                if some.len() > left {
                    return Ok(Err(false));
                }
                left -= some.len();
                let logs = self.logs_of(some).await?;
                for r in some {
                    let mints = cctp::mints(self.net.chain, &logs[&r.hash]);
                    if let Some(m) = mints.into_iter().find(|m| m.is_of(d)) {
                        return Ok(Ok((r.clone(), m)));
                    }
                }
            }
        }
        Ok(Err(next.is_none()))
    }

    /// The mint this reader's chain shows for the burn `d` (ADR-0117).
    pub async fn cctp_mint(&self, d: &BridgeDeposit) -> Result<Minted> {
        let chain = self.net.chain;
        let (Some(m), Some(to)) = (&d.cctp, &d.to_chain) else {
            return Err(self.bad("not a CCTP burn"));
        };
        if cctp_chain(to.id) != Some(chain) {
            return Err(self.bad(format!(
                "the burn is for Circle's domain {}, not {}",
                to.id,
                chain.display_name()
            )));
        }
        let from = cctp_chain(u64::from(m.from_domain));
        let burned = d.token.as_ref().map(|t| t.as_str().to_ascii_lowercase());
        let usdc = cctp::usdc(chain).ok_or_else(|| self.bad("no USDC known here"))?;
        if burned.is_none() || burned.as_deref() != from.and_then(cctp::usdc) {
            return Minted::not("the token burned is not Circle's USDC: not looked up");
        }
        let Ok(recipient) = Address::parse(chain, &d.recipient) else {
            return Minted::not("the recipient the burn names is not an address of that chain");
        };
        let tip = self.tip().await?;
        let start = self
            .block_before(m.time.saturating_sub(CLOCKS), tip)
            .await?;
        let query = Moves {
            token: usdc,
            from: ZERO,
            to: &d.recipient,
            amounts: (d.amount.saturating_sub(m.max_fee).max(1), d.amount),
        };
        let since = m.time.saturating_sub(CLOCKS);
        let (row, mint) = match self.first_mint(d, &query, (start, tip), since).await? {
            Ok(found) => found,
            Err(true) => {
                return Minted::not(format!(
                    "{} shows no mint for this burn yet: Circle's transfers arrive after seconds to about 20 minutes, some later; read again later",
                    chain.display_name()
                ));
            }
            Err(false) => {
                return Minted::not(format!(
                    "the recipient received more USDC mints on {} since the burn than this app reads: not found among those read",
                    chain.display_name()
                ));
            }
        };
        let Some(asset) = self
            .asset_of(&Address::parse(chain, usdc).map_err(|e| self.bad(e.to_string()))?)
            .await?
        else {
            return Err(self.unavailable("USDC's decimals could not be read".to_string()));
        };
        Ok(Minted::Found {
            arrival: BridgeArrival {
                chain,
                tx_hash: row.hash.clone(),
                block_height: row.block,
                time: row.time,
                recipient,
                asset,
                amount: mint.amount,
                event_index: Some(mint.index),
                withdrawal: None,
                cctp: Some(Box::new(CctpMint {
                    from_domain: mint.from_domain,
                    nonce: mint.nonce.clone(),
                    fee: mint.fee,
                })),
            },
            sure: m.nonce.is_some(),
        })
    }

    /// Whether another burn on this reader's chain (the one `d` was burned on) says what `d`
    /// says, from a day before it to `until`; `None` when the depositor's burns are more than
    /// this app reads.
    pub async fn cctp_burn_repeated(&self, d: &BridgeDeposit, until: u64) -> Result<Option<bool>> {
        let chain = self.net.chain;
        let (Some(m), Some(depositor)) = (&d.cctp, &d.depositor) else {
            return Err(self.bad("not a CCTP burn"));
        };
        let known = cctp::contracts(chain, m.version).zip(cctp::usdc(chain));
        let (c, usdc) = known.ok_or_else(|| self.bad("CCTP is not read here"))?;
        let tip = self.tip().await?;
        let start = self
            .block_before(m.time.saturating_sub(SAME_BEFORE), tip)
            .await?;
        let query = Moves {
            token: usdc,
            from: depositor.as_str(),
            to: c.minter,
            amounts: (d.amount, d.amount),
        };
        let mut next = Some(start);
        let mut left = RECEIPTS;
        let mut same = 0usize;
        // A transaction with many burns has a row for each: its receipt is read once.
        let mut read = BTreeSet::new();
        for _ in 0..PAGES {
            let Some(from) = next else {
                break;
            };
            let (mut rows, then, last) = self.moves(&query, from, tip).await?;
            next = then.filter(|_| last <= until);
            rows.retain(|r| r.time <= until && read.insert(r.hash.clone()));
            for some in rows.chunks(RECEIPTS_AT_ONCE) {
                if some.len() > left {
                    return Ok(None);
                }
                left -= some.len();
                same += self
                    .logs_of(some)
                    .await?
                    .values()
                    .flat_map(|l| cctp::burns(chain, l, m.time))
                    .filter(|b| says_the_same(b, d))
                    .count();
                if same > 1 {
                    return Ok(Some(true));
                }
            }
        }
        // The burn itself must be among those read: the list is the depositor's.
        Ok((next.is_none() && same == 1).then_some(false))
    }
}

/// Whether two burns' messages would say the same, whatever finality each asked for.
fn says_the_same(a: &BridgeDeposit, b: &BridgeDeposit) -> bool {
    let key = |d: &BridgeDeposit| {
        let mut k = d.clone();
        k.index = 0;
        if let Some(m) = &mut k.cctp {
            (m.min_finality, m.time) = (0, 0);
        }
        k
    };
    key(a) == key(b)
}

/// The transfers a list is read for.
struct Moves<'a> {
    token: &'a str,
    from: &'a str,
    to: &'a str,
    amounts: (u128, u128),
}

/// The arrival of the burn `d` from what both its chains show: `there` reads the chain it goes
/// to, `here` the one it was burned on.
pub async fn cctp_arrival(
    d: &BridgeDeposit,
    here: Option<&Alchemy>,
    there: &Alchemy,
) -> Result<ArrivalOutcome> {
    let (arrival, sure) = match there.cctp_mint(d).await? {
        Minted::Found { arrival, sure } => (arrival, sure),
        Minted::Not { reason } => return Ok(ArrivalOutcome::Unknown { reason }),
    };
    if sure {
        return Ok(ArrivalOutcome::Arrived(arrival));
    }
    let repeated = match here {
        Some(h) => h.cctp_burn_repeated(d, arrival.time).await?,
        None => None,
    };
    Ok(match repeated {
        Some(false) => ArrivalOutcome::Arrived(arrival),
        Some(true) => ArrivalOutcome::Unknown {
            reason: "the same sender burned the same amount for the same recipient more than once around then, and Circle's records do not say which mint is which burn's".into(),
        },
        None => ArrivalOutcome::Unknown {
            reason: "a mint that says what this burn says was found, but the sender's other burns could not all be read to rule out that it is another's".into(),
        },
    })
}
