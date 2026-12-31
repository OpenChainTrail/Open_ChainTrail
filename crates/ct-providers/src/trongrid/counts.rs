//! How much an address did, counted from TronGrid's lists (ADR-0179), and those lists kept for a
//! moment: what a trace or a page asks of the address next is mostly in them.
//!
//! TronGrid has no counters. What the rules ask is whether an address is a busy one
//! (`ct_heuristics::account::service_from_account`: 1,000 movements), so the newest rows of its two
//! lists are read until that is settled: exact below, "at least" from there on.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ct_core::Address;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Dir, List, ListQuery, TronGrid, V1Account, V1Accounts};
use crate::error::Result;

/// Movements counted at most: from here on an address is a busy one.
pub(super) const COUNTED: usize = 1_000;
/// Pages read at most to count them: a list can be nearly all approvals, which count for nothing.
const PAGES: usize = 20;
/// How long an address's lists are used for what is asked next of it.
const KEPT_FOR: Duration = Duration::from_secs(5 * 60);
/// Most list rows kept, of all addresses together.
const ROWS_KEPT: usize = 10_000;

/// The newest rows of one of an address's lists, newest first, as far as they were read.
#[derive(Debug, Default)]
pub(super) struct Newest {
    pub(super) rows: Vec<Value>,
    /// Where the list goes on; `None` when it was read to its end.
    next: Option<String>,
}

impl Newest {
    /// The whole list, oldest first. `None` where it goes on, or holds a row that does not read.
    pub(super) fn whole<R: DeserializeOwned>(&self) -> Option<Vec<R>> {
        if self.goes_on() {
            return None;
        }
        let rows = self.rows.iter().rev().cloned();
        rows.map(serde_json::from_value)
            .collect::<Result<_, _>>()
            .ok()
    }

    /// Whether more rows follow those read.
    pub(super) fn goes_on(&self) -> bool {
        self.next.is_some()
    }
}

/// What TronGrid said of an address a moment ago.
#[derive(Debug)]
pub(super) struct Lately {
    at: Instant,
    /// The block its lists are complete to ([`TronGrid::with_listed_heights`]).
    pub(super) listed: Option<u64>,
    /// `None`: not activated. It may have received tokens all the same.
    pub(super) account: Option<V1Account>,
    pub(super) tokens: Newest,
    pub(super) txs: Newest,
    /// What the rows read hold.
    tally: Tally,
}

impl Lately {
    fn rows(&self) -> usize {
        self.tokens.rows.len() + self.txs.rows.len()
    }

    /// Its token transfers, and whether that is only how many there are at least.
    pub(super) fn transfers(&self) -> (u64, bool) {
        counted(self.tally.transfers, self.tokens.goes_on())
    }

    /// Its transactions, likewise. One in which it only received a token is in the token list
    /// alone, so they are those of both lists.
    pub(super) fn transactions(&self) -> (u64, bool) {
        let more = self.tokens.goes_on() || self.txs.goes_on();
        counted(self.tally.ids.len(), more)
    }
}

/// A count of `n` rows of lists that go on or do not: exact below [`COUNTED`] where they do not.
fn counted(n: usize, goes_on: bool) -> (u64, bool) {
    (n.min(COUNTED) as u64, goes_on || n >= COUNTED)
}

/// What was counted of an address so far.
#[derive(Debug, Default)]
struct Tally {
    transfers: usize,
    /// The transactions of both lists.
    ids: HashSet<String>,
    /// How many rows of each list are in it.
    tokens_read: usize,
    txs_read: usize,
}

impl Tally {
    /// Counts the rows read since it last did.
    fn count(&mut self, address: &Address, tokens: &Newest, txs: &Newest) {
        for id in tokens.rows[self.tokens_read..]
            .iter()
            .filter_map(transfer_of)
        {
            self.transfers += 1;
            self.ids.insert(id);
        }
        let new = txs.rows[self.txs_read..].iter();
        self.ids
            .extend(new.filter_map(|r| transaction_of(r, address)));
        (self.tokens_read, self.txs_read) = (tokens.rows.len(), txs.rows.len());
    }

    fn busy(&self) -> bool {
        self.transfers.max(self.ids.len()) >= COUNTED
    }
}

/// The transaction a row of the token list is of, when it is a transfer (not an approval).
fn transfer_of(row: &Value) -> Option<String> {
    let id = row["transaction_id"].as_str()?;
    (row["type"].as_str() == Some("Transfer")).then(|| id.to_ascii_lowercase())
}

/// The transaction of a row of the transaction list, unless it is energy or bandwidth another
/// account lent to the address or took back.
fn transaction_of(row: &Value, address: &Address) -> Option<String> {
    let contract = &row["raw_data"]["contract"][0];
    let lent = matches!(
        contract["type"].as_str(),
        Some("DelegateResourceContract" | "UnDelegateResourceContract")
    );
    let owner = contract["parameter"]["value"]["owner_address"].as_str();
    let own = || owner.and_then(|o| Address::tron_from_hex(o).ok()).as_ref() == Some(address);
    let id = row["txID"].as_str()?;
    (!lent || own()).then(|| id.to_ascii_lowercase())
}

/// The addresses asked about lately, the latest last.
#[derive(Debug, Default)]
pub(super) struct Kept(VecDeque<(Address, Arc<Lately>)>);

impl Kept {
    pub(super) fn get(&self, address: &Address) -> Option<Arc<Lately>> {
        let (_, lately) = self.0.iter().find(|(a, _)| a == address)?;
        (lately.at.elapsed() < KEPT_FOR).then(|| lately.clone())
    }

    fn keep(&mut self, address: &Address, lately: Arc<Lately>) {
        self.0.retain(|(a, _)| a != address);
        self.0.push_back((address.clone(), lately));
        let mut rows: usize = self.0.iter().map(|(_, l)| l.rows()).sum();
        while rows > ROWS_KEPT && self.0.len() > 1 {
            rows -= self.0.pop_front().map_or(0, |(_, l)| l.rows());
        }
    }
}

impl TronGrid {
    /// Reads on in one of the address's lists, newest first.
    async fn read_on(&self, address: &Address, list: List, so_far: &mut Newest) -> Result<()> {
        let q = ListQuery {
            address,
            list,
            token: None,
            dir: Dir::Desc,
            only: None,
        };
        let from = so_far.next.take();
        let (rows, next, full) = self
            .list_page::<Value>(&q, (None, None), self.limit, from.as_deref())
            .await?;
        so_far.rows.extend(rows);
        // A short page is the end, fingerprint or not.
        so_far.next = next.filter(|_| full);
        Ok(())
    }

    /// What the address is and how much it did: its account, and the newest rows of its two lists
    /// until they end or it is a busy one.
    pub(super) async fn lately(&self, address: &Address) -> Result<Arc<Lately>> {
        // Said before the lists are read, so that it never claims more than they hold.
        let listed = self.listed_before().await;
        let accounts: V1Accounts = self.get(&format!("/v1/accounts/{address}")).await?;
        let account = accounts.data.into_iter().next();
        let (mut tokens, mut txs) = (Newest::default(), Newest::default());
        let mut tally = Tally::default();
        // Without an account too: a token paid to a new address does not activate it.
        self.read_on(address, List::Trc20, &mut tokens).await?;
        self.read_on(address, List::Txs, &mut txs).await?;
        tally.count(address, &tokens, &txs);
        // On in the lighter list while it lasts, then in the other. Where the pages run out, the
        // list goes on: the count is "at least", and no history.
        for _ in 2..PAGES {
            if tally.busy() || !(tokens.goes_on() || txs.goes_on()) {
                break;
            }
            if tokens.goes_on() {
                self.read_on(address, List::Trc20, &mut tokens).await?;
            } else {
                self.read_on(address, List::Txs, &mut txs).await?;
            }
            tally.count(address, &tokens, &txs);
        }
        let lately = Arc::new(Lately {
            at: Instant::now(),
            listed,
            account,
            tokens,
            txs,
            tally,
        });
        self.kept().keep(address, lately.clone());
        Ok(lately)
    }

    /// The address's account as TronGrid gives it (`None`: not activated).
    pub(super) async fn v1_account(&self, address: &Address) -> Result<Option<V1Account>> {
        if let Some(l) = self.kept().get(address) {
            return Ok(l.account.clone());
        }
        let accounts: V1Accounts = self.get(&format!("/v1/accounts/{address}")).await?;
        Ok(accounts.data.into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use ct_core::Chain;
    use serde_json::json;

    use super::*;
    use crate::account::{AccountProvider, listing_margin};
    use crate::http::Transport;

    const ME: &str = "TWhM1wFtEbqMNXiffbhDFEmzuS7r4tGj2h";
    const OTHER_HEX: &str = "419fa0838b46cfad3ca38e08795b6eff10794b3016";
    const USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
    const ANTE: &str = "TCN77KWWyUyi2A4Cu7vrh5dnmRyvUuME1E";
    /// The newest block's slot (block 89,000,000 or so), and the solidified block it answers.
    const NOW: u64 = 1_797_600_000;
    const SOLID: u64 = 88_975_000;

    /// A wallet as TronGrid lists it: both lists newest first, and what was asked.
    struct Wallet {
        used: bool,
        tokens: Vec<Value>,
        txs: Vec<Value>,
        asked: Mutex<Vec<String>>,
    }

    fn id(n: usize) -> String {
        format!("{n:064x}")
    }

    /// Its payment `n` of a token, `n` minutes ago, in transaction `n`.
    fn token(n: usize, contract: &str, kind: &str) -> Value {
        json!({"transaction_id": id(n), "block_timestamp": (NOW - 60 * n as u64) * 1000, "type": kind,
            "token_info": {"symbol": "T", "address": contract, "decimals": 6, "name": "T"},
            "from": ME, "to": USDT, "value": "1000000"})
    }

    /// Transaction `n`, `n` minutes ago.
    fn tx(n: usize, kind: &str, owner: &str) -> Value {
        json!({"txID": id(n), "blockNumber": SOLID - 20 * n as u64, "block_timestamp": (NOW - 60 * n as u64) * 1000,
            "ret": [{"contractRet": "SUCCESS", "fee": 0}],
            "raw_data": {"contract": [{"type": kind, "parameter": {"value":
                {"owner_address": owner, "to_address": OTHER_HEX, "amount": 5}}}]}})
    }

    impl Wallet {
        fn of(tokens: Vec<Value>, txs: Vec<Value>) -> Arc<Self> {
            Arc::new(Wallet {
                used: true,
                tokens,
                txs,
                asked: Mutex::default(),
            })
        }

        /// `payments` of USDT, and transactions of its own beside them.
        fn with(payments: usize, own: usize) -> Arc<Self> {
            let tokens = (1..=payments).map(|n| token(n, USDT, "Transfer"));
            let txs = (1..=own).map(|n| tx(payments + n, "TransferContract", &mine()));
            Self::of(tokens.collect(), txs.collect())
        }

        fn lists_asked(&self) -> usize {
            let asked = self.asked.lock().unwrap();
            asked.iter().filter(|u| u.contains("/transactions")).count()
        }
    }

    #[async_trait]
    impl Transport for Wallet {
        async fn get_text(&self, _: &str, url: &str) -> Result<String> {
            self.asked.lock().unwrap().push(url.to_string());
            if url.contains("/walletsolidity/") {
                let header = json!({"block_header": {"raw_data": {"number": SOLID}}});
                return Ok(header.to_string());
            }
            let Some((_, list)) = url.split_once("/transactions") else {
                let account = json!({"balance": 7, "create_time": 1_600_000_000_000_u64});
                let data: Vec<Value> = self.used.then_some(account).into_iter().collect();
                return Ok(json!({"data": data, "success": true}).to_string());
            };
            let value = |name: &str| {
                let (_, rest) = list.split_once(&format!("{name}="))?;
                Some(rest.split('&').next().unwrap_or(rest).to_string())
            };
            let number = |name: &str| value(name).map(|v| v.parse::<u64>().unwrap());
            let mut rows = match list.starts_with("/trc20") {
                true => self.tokens.clone(),
                false => self.txs.clone(),
            };
            if let Some(c) = value("contract_address") {
                rows.retain(|r| r["token_info"]["address"] == c.as_str());
            }
            if let Some(from) = number("min_timestamp") {
                rows.retain(|r| r["block_timestamp"].as_u64() >= Some(from));
            }
            if value("order_by").unwrap().ends_with("asc") {
                rows.reverse();
            }
            let (from, limit) = (
                number("fingerprint").unwrap_or(0) as usize,
                number("limit").unwrap() as usize,
            );
            let page: Vec<Value> = rows.iter().skip(from).take(limit).cloned().collect();
            let mut meta = json!({"page_size": page.len()});
            if from + limit < rows.len() {
                meta["fingerprint"] = (from + limit).to_string().into();
            }
            Ok(json!({"data": page, "success": true, "meta": meta}).to_string())
        }
    }

    fn reader(wallet: &Arc<Wallet>) -> TronGrid {
        TronGrid::with_transport("t", "https://t", wallet.clone()).with_listed_heights()
    }

    fn me() -> Address {
        Address::parse(Chain::Tron, ME).unwrap()
    }

    fn mine() -> String {
        me().account_hex().unwrap()
    }

    /// Transactions and token transfers, each with whether it is only "at least".
    async fn counts(wallet: &Arc<Wallet>) -> ((u64, bool), (u64, bool)) {
        let s = reader(wallet).account(&me()).await.unwrap();
        (
            (s.tx_count, s.tx_count_at_least),
            (s.token_transfer_count, s.token_transfer_count_at_least),
        )
    }

    #[tokio::test]
    async fn an_address_is_counted_exactly_below_a_thousand_and_at_least_from_there() {
        for (payments, own, transactions, transfers) in [
            (0, 1, (1, false), (0, false)),
            (250, 130, (380, false), (250, false)),
            (600, 399, (999, false), (600, false)),
            // A thousand of either, or of both together, is a busy one.
            (600, 400, (1_000, true), (600, false)),
            (1_000, 0, (1_000, true), (1_000, true)),
            // Settled by the first page of each and three more.
            (5_000, 5_000, (1_000, true), (800, true)),
            (10, 5_000, (1_000, true), (10, false)),
            (5_000, 10, (1_000, true), (1_000, true)),
        ] {
            let w = Wallet::with(payments, own);
            assert_eq!(
                counts(&w).await,
                (transactions, transfers),
                "{payments} payments, {own} transactions"
            );
            assert!(w.lists_asked() <= 7, "{} lists", w.lists_asked());
        }
    }

    /// A new address that only received a token has no account yet, and its payment is seen.
    #[tokio::test]
    async fn an_address_without_an_account_shows_the_tokens_it_received() {
        for received in [0, 1] {
            let mut w = Wallet::with(received, 0);
            Arc::get_mut(&mut w).unwrap().used = false;
            let n = received as u64;
            assert_eq!(counts(&w).await, ((n, false), (n, false)));
            let t = reader(&w);
            t.account(&me()).await.unwrap();
            let usdt = Address::parse(Chain::Tron, USDT).unwrap();
            let page = t.history(&me(), Some(&usdt), None).await.unwrap();
            assert_eq!((page.transfers.len(), page.next), (received, None));
        }
    }

    /// A list of approvals is not read without end, nor taken for a whole history.
    #[tokio::test]
    async fn a_list_that_counts_for_nothing_is_read_so_far() {
        let approvals = (1..=6_000).map(|n| token(n, USDT, "Approval"));
        let w = Wallet::of(approvals.collect(), Vec::new());
        assert_eq!(counts(&w).await, ((0, true), (0, true)));
        assert_eq!(w.lists_asked(), PAGES);
    }

    #[tokio::test]
    async fn a_transaction_in_both_lists_counts_once_and_others_loans_do_not() {
        let tokens = vec![
            token(1, USDT, "Transfer"),
            // Two payments of one transaction; an approval moves nothing.
            token(2, USDT, "Transfer"),
            token(2, ANTE, "Transfer"),
            token(3, USDT, "Approval"),
        ];
        let txs = vec![
            tx(1, "TriggerSmartContract", &mine()),
            tx(4, "TransferContract", &mine()),
            // Energy lent to it and taken back by another; what it lends itself is its own doing.
            tx(5, "DelegateResourceContract", OTHER_HEX),
            tx(6, "UnDelegateResourceContract", OTHER_HEX),
            tx(7, "DelegateResourceContract", &mine()),
        ];
        let w = Wallet::of(tokens, txs);
        assert_eq!(counts(&w).await, ((4, false), (3, false)));
    }

    /// What was read to count an address answers what a trace asks of it next.
    #[tokio::test]
    async fn the_lists_an_address_was_counted_from_are_its_history() {
        let mut tokens: Vec<Value> = (1..=450).map(|n| token(n, USDT, "Transfer")).collect();
        tokens.extend((451..=460).map(|n| token(n, ANTE, "Transfer")));
        let txs = (461..=700).map(|n| tx(n, "TransferContract", &mine()));
        let w = Wallet::of(tokens, txs.collect());
        let t = reader(&w);
        t.account(&me()).await.unwrap();
        let usdt = Address::parse(Chain::Tron, USDT).unwrap();
        for (token, rows) in [(Some(&usdt), 450), (None, 240)] {
            // The same pages as an address nobody counted gives, without asking for more.
            let fresh = reader(&w);
            let (mut read, mut cursor) = (0, None::<String>);
            loop {
                let before = w.asked.lock().unwrap().len();
                let page = t.history(&me(), token, cursor.as_deref()).await.unwrap();
                assert_eq!(w.asked.lock().unwrap().len(), before);
                let told = Some(SOLID - listing_margin(Chain::Tron));
                assert_eq!(page.complete_to, told);
                let paged = fresh.history(&me(), token, cursor.as_deref()).await;
                let paged = paged.unwrap();
                assert_eq!(
                    (&page.transfers, &page.next),
                    (&paged.transfers, &paged.next)
                );
                read += page.transfers.len();
                cursor = page.next;
                if cursor.is_none() {
                    break;
                }
            }
            assert_eq!(read, rows);
        }
    }

    /// A list that goes on past what was counted is read from its start, not taken for the whole.
    #[tokio::test]
    async fn a_list_that_goes_on_is_not_taken_for_the_whole_history() {
        let w = Wallet::with(1_500, 0);
        let t = reader(&w);
        t.account(&me()).await.unwrap();
        let usdt = Address::parse(Chain::Tron, USDT).unwrap();
        let page = t.history(&me(), Some(&usdt), None).await.unwrap();
        assert!(page.next.is_some());
        // The oldest payment there is, not the oldest of the thousand counted.
        assert_eq!(page.transfers[0].tx_hash, id(1_500));
    }

    #[test]
    fn only_the_latest_addresses_are_kept() {
        let mut kept = Kept::default();
        let address =
            |n: u8| Address::tron_from_hex(&format!("41{:0>40}", hex::encode([n]))).unwrap();
        let lately = |rows: usize| {
            Arc::new(Lately {
                at: Instant::now(),
                listed: None,
                account: None,
                tokens: Newest {
                    rows: vec![Value::Null; rows],
                    next: None,
                },
                txs: Newest::default(),
                tally: Tally::default(),
            })
        };
        for n in 1..=5 {
            kept.keep(&address(n), lately(ROWS_KEPT / 4));
        }
        assert!(kept.get(&address(1)).is_none());
        assert!((2..=5).all(|n| kept.get(&address(n)).is_some()));
        // One address alone may be larger than all that is kept.
        kept.keep(&address(9), lately(ROWS_KEPT + 1));
        assert!(kept.get(&address(9)).is_some() && kept.get(&address(5)).is_none());
    }
}
