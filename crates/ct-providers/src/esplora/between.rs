//! An address's transactions between two times, without reading its history back from today: a
//! block just after the time is found by the blocks' own times, a transaction of the address in
//! it, and the history is paged back from there.

use ct_core::{Address, UtxoTx};
use serde::Deserialize;

use super::Esplora;
use super::raw_block::{paying, script_of};
use crate::bitcoin::{BitcoinProvider, TxsBetween, require_bitcoin};
use crate::error::Result;

/// Pages of 25 transactions read at most for one question.
const PAGES: usize = 40;
/// Block times are what their miners say, and one may be earlier than the block before it: this
/// many seconds more are read on either side.
const APART: u64 = 900;
/// From this many seconds before the newest block on, the history is read from its start: no
/// more pages than finding a block takes.
const NEWEST: u64 = 3_600;
/// Lists of blocks asked at most to find one: it takes two or three.
const LISTS: usize = 12;
/// Blocks looked through at most for a transaction of the address.
const BLOCKS: usize = 4;
/// Blocks a list is asked to start above the one looked for.
const ROOM: u64 = 5;
/// Seconds a block takes on average.
const BLOCK: u64 = 600;

/// One of the ten blocks of a list, newest first.
#[derive(Deserialize)]
struct Block {
    id: String,
    height: u64,
    timestamp: u64,
}

impl Esplora {
    pub(super) async fn read_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        require_bitcoin(address)?;
        let newest = self.blocks(None).await?;
        let mut after = None;
        if to.saturating_add(NEWEST) < newest[0].timestamp {
            after = Some(self.tx_after(address, to + APART, newest).await?);
        }
        let mut out = TxsBetween::default();
        for _ in 0..PAGES {
            let page = self.address_txs(address, after.as_deref()).await?;
            let last = page.last().and_then(|t| Some((t, t.block.as_ref()?.time)));
            out.complete = last.is_none_or(|(_, time)| time.saturating_add(APART) < from);
            after = last.map(|(t, _)| t.txid.clone());
            let asked = |t: &UtxoTx| {
                t.block
                    .as_ref()
                    .is_some_and(|b| (from..=to).contains(&b.time))
            };
            out.txs.extend(page.into_iter().filter(asked));
            if out.complete {
                break;
            }
        }
        Ok(out)
    }

    /// Ten blocks down from `height`, or the newest ones.
    async fn blocks(&self, height: Option<u64>) -> Result<Vec<Block>> {
        let path = height.map_or("/blocks".into(), |h| format!("/blocks/{h}"));
        let list: Vec<Block> = self.get(&path).await?;
        if list.is_empty() || !list.is_sorted_by(|a, b| b.height.checked_add(1) == Some(a.height)) {
            return Err(self.bad("a list of blocks that do not follow each other"));
        }
        Ok(list)
    }

    /// A transaction that pays `address` in the first block after `time`, or in one of the next.
    async fn tx_after(&self, address: &Address, time: u64, newest: Vec<Block>) -> Result<String> {
        let tip = newest[0].height;
        let script = script_of(address).ok_or_else(|| self.bad("an address without a script"))?;
        let mut list = newest;
        for _ in 0..LISTS {
            let (top, low) = (&list[0], &list[list.len() - 1]);
            let height = if top.timestamp <= time {
                top.height
                    .saturating_add((time - top.timestamp) / BLOCK + ROOM)
            } else if low.timestamp > time && low.height > 0 {
                (low.height - 1).saturating_sub((low.timestamp - time) / BLOCK) + ROOM
            } else {
                let up = list.iter().rev().skip_while(|b| b.timestamp <= time);
                return self.tx_in(up.take(BLOCKS), &script).await;
            };
            list = self.blocks(Some(height.min(tip))).await?;
        }
        Err(self.bad(format!("no block found for time {time}")))
    }

    async fn tx_in(
        &self,
        blocks: impl Iterator<Item = &Block> + Send,
        script: &[u8],
    ) -> Result<String> {
        for b in blocks {
            let url = format!("{}/block/{}/raw", self.base, b.id);
            let raw = self.transport.get_bytes(&self.name, &url).await?;
            let ids = paying(&raw, script)
                .ok_or_else(|| self.bad(format!("block {} is not whole", b.height)))?;
            if let Some(id) = ids.into_iter().next() {
                return Ok(id);
            }
        }
        Err(self.bad("no transaction of the address found to read back from"))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ct_core::Chain;

    use super::*;
    use crate::error::ProviderError;
    use crate::fixtures::Fixtures;

    /// The wallet FixedFloat pays its customers' bitcoin from, about fifty times an hour.
    const SWAPPER: &str = "bc1qns9f7yfx3ry9lj6yz7c9er0vwa0ye2eklpzqfw";
    /// 2026-12-23 18:40:00 UTC.
    const EVENING: u64 = 1_798_051_200;

    fn wallet() -> Address {
        Address::parse(Chain::Bitcoin, SWAPPER).unwrap()
    }

    fn saved() -> (Esplora, Arc<Fixtures>) {
        let f = Arc::new(Fixtures::new("esplora", "between"));
        let e = Esplora::with_transport("mempool.space", "https://mempool.space/api", f.clone());
        (e, f)
    }

    /// Answers of 2026-12-23, the raw block cut to five of its transactions and the
    /// second list put together from two.
    #[tokio::test]
    async fn a_wallets_hour_is_read_from_the_block_after_it() {
        let (e, f) = saved();
        let to = EVENING + 3_600;
        let list = e.address_txs_between(&wallet(), EVENING, to).await.unwrap();
        assert!(list.complete);
        let time = |t: &UtxoTx| t.block.as_ref().unwrap().time;
        assert!(list.txs.iter().all(|t| (EVENING..=to).contains(&time(t))));
        assert_eq!(list.txs.len(), 54);
        assert!(list.txs.is_sorted_by_key(|t| std::cmp::Reverse(time(t))));
        let mut ids: Vec<_> = list.txs.iter().map(|t| &t.txid).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 54, "each once");
        // Two lists of blocks, one block and four pages: not today's history back to then.
        let asked = ["/blocks", "/raw", "/txs/chain/"].map(|p| f.requested(p));
        assert_eq!(asked, [2, 1, 4]);
        // The first page starts at the first transaction of the block that pays the wallet.
        let first = "/txs/chain/bb8461c596b49f83fa449d1496abcc5345f2b7c9f021386b64a10e9538ff0bbb";
        assert_eq!(f.requested(first), 1);
    }

    #[test]
    fn a_block_says_which_of_its_transactions_pay_an_address() {
        let (_, f) = saved();
        let block = std::fs::read(f.path("between-block-cut.bin")).unwrap();
        let paid = paying(&block, &script_of(&wallet()).unwrap()).unwrap();
        assert_eq!(
            paid,
            [
                "bb8461c596b49f83fa449d1496abcc5345f2b7c9f021386b64a10e9538ff0bbb",
                "8890b9ad13418b8a9166d1a7974a81ca1ef09ac34c008887f054cf6b43e38888",
            ]
        );
        let nobody = script_of(&Address::bitcoin_p2pkh([7; 20])).unwrap();
        assert!(paying(&block, &nobody).unwrap().is_empty());
        // Cut short or with something after it, it is no block.
        for end in 0..block.len() {
            assert_eq!(paying(&block[..end], &nobody), None, "{end}");
        }
        assert_eq!(paying(&[&block[..], &[0]].concat(), &nobody), None);
        // A count that promises more than there is.
        let mut bad = block[..80].to_vec();
        bad.extend([0xff; 9]);
        assert_eq!(paying(&bad, &nobody), None);
    }

    #[test]
    fn every_kind_of_address_has_its_script() {
        for (a, script) in [
            (
                "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH",
                "76a914751e76e8199196d454941c45d1b3a323f1433bd688ac",
            ),
            (
                "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
                "a914b472a266d0bd89c13706a4132ccfb16f7c3b9fcb87",
            ),
            (SWAPPER, "00149c0a9f112688c85fcb4417b05c8dec775e4cab36"),
            (
                "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr",
                "5120a60869f0dbcf1dc659c9cecbaf8050135ea9e8cdc487053f1dc6880949dc684c",
            ),
        ] {
            let address = Address::parse(Chain::Bitcoin, a).unwrap();
            assert_eq!(
                script_of(&address).map(hex::encode).as_deref(),
                Some(script)
            );
        }
        let other = Address::parse(Chain::Tron, "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ").unwrap();
        assert_eq!(script_of(&other), None);
    }

    #[tokio::test]
    async fn an_address_of_another_chain_is_refused() {
        let (e, f) = saved();
        let other = Address::parse(Chain::Tron, "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ").unwrap();
        let r = e.address_txs_between(&other, 1, 2).await;
        assert!(matches!(r, Err(ProviderError::InvalidInput(_))));
        assert_eq!(f.requested("http"), 0);
    }
}
