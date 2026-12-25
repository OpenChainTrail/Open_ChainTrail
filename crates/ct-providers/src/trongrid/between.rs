//! The payments of an address between two times on Tron: the TRC-20 list once per token, and the
//! transaction list for TRX. Both take the times themselves. A token payment's block is not on
//! its list and is not looked up: a wallet of a service makes hundreds an hour.

use ct_core::{Address, Chain};
use serde::de::DeserializeOwned;

use super::{Keyed, List, ListQuery, Trc20Row, TronGrid, TxRow};
use crate::between::{Payment, Payments, PaymentsAsked, Side};
use crate::error::Result;
use crate::window::{Dir, Reach};

/// Lists of [`super::LIST_LIMIT`] rows read at most for one coin.
const PAGES: usize = 25;

impl TronGrid {
    pub(super) async fn read_payments(&self, asked: &PaymentsAsked) -> Result<Payments> {
        asked.check(Chain::Tron)?;
        let mut out = Payments {
            payments: Vec::new(),
            complete: true,
        };
        for coin in &asked.coins {
            let (transfers, complete) = match coin {
                Some(token) => {
                    let q = query(asked, List::Trc20, Some(token), Some(asked.side));
                    let (rows, complete) = self.rows_between::<Trc20Row>(&q, asked).await?;
                    // The list says no block: none is said below either.
                    let none = rows.iter().map(|r| (r.block_timestamp, 0)).collect();
                    (self.build_trc20(&asked.address, &rows, &none)?, complete)
                }
                None => {
                    // What an address sent itself is a list of its own. What reached it also
                    // comes out of contracts' calls, which only the whole list shows.
                    let only = Some(asked.side).filter(|s| *s == Side::Out);
                    let q = query(asked, List::Txs, None, only);
                    let (rows, complete) = self.rows_between::<TxRow>(&q, asked).await?;
                    let page = self.build_native(&asked.address, &rows, false).await?;
                    (page.transfers, complete)
                }
            };
            out.complete &= complete;
            let transfers = transfers
                .into_iter()
                .filter(|t| asked.holds(&t.from, &t.to, t.asset.contract.as_ref(), t.time));
            out.payments
                .extend(transfers.map(|t| Payment::of(t, coin.is_none())));
        }
        out.payments.sort_by_key(|p| p.time);
        Ok(out)
    }

    /// Every row of a list in the time asked for, whole blocks at a time, and whether that was
    /// all of them.
    async fn rows_between<R: DeserializeOwned + Keyed>(
        &self,
        q: &ListQuery<'_>,
        asked: &PaymentsAsked,
    ) -> Result<(Vec<R>, bool)> {
        let mut out = Vec::new();
        let mut from = asked.from;
        for _ in 0..PAGES {
            let (rows, reach) = self.window::<R>(q, Some(from), self.limit).await?;
            let through = match reach {
                Reach::End => None,
                Reach::Through(Some(t)) => Some(t),
                Reach::Through(None) => return Err(self.bad("a list with nothing complete")),
            };
            let last = through.unwrap_or(u64::MAX).min(asked.to);
            out.extend(rows.into_iter().filter(|r| r.key() <= last));
            match through {
                Some(t) if t < asked.to => from = t + 1,
                _ => return Ok((out, true)),
            }
        }
        Ok((out, false))
    }
}

fn query<'a>(
    asked: &'a PaymentsAsked,
    list: List,
    token: Option<&'a Address>,
    only: Option<Side>,
) -> ListQuery<'a> {
    ListQuery {
        address: &asked.address,
        list,
        token,
        dir: Dir::Asc,
        only,
    }
}
