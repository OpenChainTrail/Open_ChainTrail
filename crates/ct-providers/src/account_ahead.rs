//! Reading ahead for an account trace: the answers it will ask for next, asked for while it
//! waits ([`crate::ahead`] does the same for Bitcoin, ADR-0113).
//!
//! The trace engine asks one thing at a time. On Tron what an address is comes from one source
//! and its history and transactions from another, each with a pace of its own, so most of a long
//! trace was spent with one of them idle. [`AccountReadAhead`] sits between the engine and the
//! data source: the engine says what is next ([`AccountProvider::ahead`]), and it is fetched
//! while the engine's own question is answered, through the same client and so at the same pace.
//!
//! It changes when an answer is fetched, never what the trace does with it: the engine asks for
//! everything as before, in the same order, and a recorder above this layer records only what
//! the engine asked for. What was read ahead and failed is dropped: the engine's own question is
//! then sent as if nothing had been.

use crate::alchemy::elsewhere::Arrived;
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::ops::RangeInclusive;
use std::pin::Pin;

use async_trait::async_trait;
use ct_core::{AccountSummary, AccountTx, Address, Chain, HistoryPage};
use futures_util::future::{Either, select};
use futures_util::stream::{FuturesUnordered, StreamExt};
use tokio::sync::Mutex;

use crate::account::{AccountProvider, Moment, Paid, TransfersPast};
use crate::between::{Payments, PaymentsAsked};
use crate::error::{ProviderError, Result};
use crate::prices::Prices;

/// Questions under way at once, the engine's own among them. Each waits its turn at its source,
/// so more would only stand in line before the engine's next question.
pub const ACCOUNT_UNDER_WAY_MAX: usize = 5;

/// What an account trace expects to ask for soon, the most likely first.
#[derive(Debug, Clone)]
pub enum AccountExpected {
    /// A transaction.
    Tx(String),
    /// What an address is.
    Address(Address),
    /// The first page of an address's history of an asset.
    History(Address, Option<Address>),
    /// What an address is and then, where `then` says the trace goes on there (given the most
    /// movements it reads), the first page of its history.
    Follow {
        address: Address,
        token: Option<Address>,
        then: fn(&AccountSummary, u32) -> bool,
        most: u32,
    },
}

/// One question to the data source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Question {
    Address(Address),
    Tx(String),
    History(Address, Option<Address>, Option<String>),
}

#[derive(Clone)]
enum Answer {
    Address(Box<(AccountSummary, String)>),
    Tx(Box<(AccountTx, String)>),
    History(HistoryPage, String),
}

type Asked<'a> = Pin<Box<dyn Future<Output = (Question, Result<Answer>)> + Send + 'a>>;

#[derive(Default)]
struct Pool<'a> {
    under_way: FuturesUnordered<Asked<'a>>,
    /// What `under_way` holds.
    asked: HashSet<Question>,
    /// Read ahead and not asked for yet.
    ready: HashMap<Question, Answer>,
    /// Asked for once, ahead or not: never read ahead again.
    seen: HashSet<Question>,
    /// What the addresses read so far are.
    known: HashMap<Address, AccountSummary>,
    expected: VecDeque<AccountExpected>,
}

/// An [`AccountProvider`] that fetches what its caller expects to need next.
pub struct AccountReadAhead<'a> {
    inner: &'a dyn AccountProvider,
    pool: Mutex<Pool<'a>>,
    expected: std::sync::Mutex<Option<Vec<AccountExpected>>>,
}

impl<'a> AccountReadAhead<'a> {
    pub fn new(inner: &'a dyn AccountProvider) -> Self {
        AccountReadAhead {
            inner,
            pool: Mutex::new(Pool::default()),
            expected: std::sync::Mutex::new(None),
        }
    }

    fn send(&self, pool: &mut Pool<'a>, q: Question) {
        let inner = self.inner;
        pool.seen.insert(q.clone());
        pool.asked.insert(q.clone());
        pool.under_way.push(Box::pin(async move {
            let answer = match &q {
                Question::Address(a) => {
                    let s = inner.account_sourced(a).await;
                    s.map(|s| Answer::Address(Box::new(s)))
                }
                Question::Tx(t) => {
                    let t = inner.tx_sourced(t).await;
                    t.map(|t| Answer::Tx(Box::new(t)))
                }
                Question::History(a, token, cursor) => inner
                    .history_sourced(a, token.as_ref(), cursor.as_deref())
                    .await
                    .map(|(p, by)| Answer::History(p, by)),
            };
            (q, answer)
        }));
    }

    /// Sends what is expected next, up to [`ACCOUNT_UNDER_WAY_MAX`] questions under way.
    fn fill(&self, pool: &mut Pool<'a>) {
        let newest = self
            .expected
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(e) = newest {
            pool.expected = e.into();
        }
        while pool.under_way.len() < ACCOUNT_UNDER_WAY_MAX {
            let Some(q) = pool.next_question() else {
                return;
            };
            self.send(pool, q);
        }
    }

    /// The answer to `q`: read ahead, under way, or asked for now. What is expected next is
    /// fetched meanwhile.
    async fn ask(&self, q: Question) -> Result<Answer> {
        let mut pool = self.pool.lock().await;
        // Whether `q` was sent because the engine asked: only then is its failure the answer.
        let mut own = false;
        loop {
            if let Some(a) = pool.ready.remove(&q) {
                self.fill(&mut pool);
                return Ok(a);
            }
            if !pool.asked.contains(&q) {
                own = true;
                self.send(&mut pool, q.clone());
            }
            self.fill(&mut pool);
            let Some((done, answer)) = pool.under_way.next().await else {
                continue; // never: `q` is under way
            };
            match pool.take(done.clone(), answer) {
                Some(ProviderError::Cancelled) => return Err(ProviderError::Cancelled),
                Some(e) if done == q && own => return Err(e),
                // Read ahead and refused: asked again when the engine asks for it.
                _ => {}
            }
        }
    }

    /// Another request of the engine's, with what is expected next fetched meanwhile.
    async fn meanwhile<T>(&self, call: Pin<Box<dyn Future<Output = T> + Send + '_>>) -> T {
        let mut pool = self.pool.lock().await;
        let mut call = call;
        loop {
            self.fill(&mut pool);
            if pool.under_way.is_empty() {
                return call.await;
            }
            match select(call, pool.under_way.next()).await {
                Either::Left((answer, _)) => return answer,
                Either::Right((done, waiting)) => {
                    if let Some((done, answer)) = done {
                        pool.take(done, answer);
                    }
                    call = waiting;
                }
            }
        }
    }
}

impl Pool<'_> {
    /// Keeps an answer until the engine asks for it; a failure is given back.
    fn take(&mut self, q: Question, answer: Result<Answer>) -> Option<ProviderError> {
        self.asked.remove(&q);
        let answer = match answer {
            Ok(a) => a,
            Err(e) => return Some(e),
        };
        if let (Question::Address(a), Answer::Address(s)) = (&q, &answer) {
            self.known.insert(a.clone(), s.0.clone());
        }
        self.ready.insert(q, answer);
        None
    }

    /// The next question no one has asked yet, of what is expected in its order.
    fn next_question(&self) -> Option<Question> {
        let new = |q: Question| (!self.seen.contains(&q)).then_some(q);
        self.expected.iter().find_map(|e| match e {
            AccountExpected::Tx(t) => new(Question::Tx(t.clone())),
            AccountExpected::Address(a) => new(Question::Address(a.clone())),
            AccountExpected::History(a, token) => {
                new(Question::History(a.clone(), token.clone(), None))
            }
            AccountExpected::Follow {
                address,
                token,
                then,
                most,
            } => match self.known.get(address) {
                None => new(Question::Address(address.clone())),
                Some(s) if then(s, *most) => {
                    new(Question::History(address.clone(), token.clone(), None))
                }
                Some(_) => None,
            },
        })
    }
}

#[async_trait]
impl AccountProvider for AccountReadAhead<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn chain(&self) -> Chain {
        self.inner.chain()
    }

    fn history_source(&self) -> String {
        self.inner.history_source()
    }

    fn account_source(&self) -> String {
        self.inner.account_source()
    }

    fn stopped(&self) -> bool {
        self.inner.stopped()
    }

    fn ahead(&self, expected: Vec<AccountExpected>) {
        *self
            .expected
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expected);
    }

    async fn tip_height(&self) -> Result<u64> {
        self.inner.tip_height().await
    }

    async fn account(&self, address: &Address) -> Result<AccountSummary> {
        Ok(self.account_sourced(address).await?.0)
    }

    async fn account_sourced(&self, address: &Address) -> Result<(AccountSummary, String)> {
        match self.ask(Question::Address(address.clone())).await? {
            Answer::Address(a) => Ok(*a),
            _ => unreachable!("a question has one kind of answer"),
        }
    }

    async fn history(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        Ok(self.history_sourced(address, token, cursor).await?.0)
    }

    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        let q = Question::History(
            address.clone(),
            token.cloned(),
            cursor.map(ToString::to_string),
        );
        match self.ask(q).await? {
            Answer::History(p, by) => Ok((p, by)),
            _ => unreachable!("a question has one kind of answer"),
        }
    }

    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        Ok(self.tx_sourced(hash).await?.0)
    }

    async fn tx_sourced(&self, hash: &str) -> Result<(AccountTx, String)> {
        match self.ask(Question::Tx(hash.to_string())).await? {
            Answer::Tx(t) => Ok(*t),
            _ => unreachable!("a question has one kind of answer"),
        }
    }

    async fn transfers_past(
        &self,
        address: &Address,
        token: &Address,
        n: u32,
        before: Option<Moment>,
    ) -> Result<Option<TransfersPast>> {
        self.meanwhile(self.inner.transfers_past(address, token, n, before))
            .await
    }

    async fn newest_paid(
        &self,
        address: &Address,
        out: bool,
        tokens: &[Address],
        rows: usize,
        inside: bool,
    ) -> Result<Vec<Paid>> {
        self.meanwhile(self.inner.newest_paid(address, out, tokens, rows, inside))
            .await
    }

    async fn ether_jump(
        &self,
        address: &Address,
        at: u64,
        wanted: &RangeInclusive<u128>,
    ) -> Result<Option<Arrived>> {
        self.meanwhile(self.inner.ether_jump(address, at, wanted))
            .await
    }

    async fn contracts_called(&self, address: &Address, rows: usize) -> Result<Vec<Address>> {
        self.meanwhile(self.inner.contracts_called(address, rows))
            .await
    }

    async fn own_signature(&self, address: &Address) -> Result<Option<String>> {
        self.meanwhile(self.inner.own_signature(address)).await
    }

    async fn contract_code(&self, address: &Address) -> Result<Option<String>> {
        self.meanwhile(self.inner.contract_code(address)).await
    }

    async fn balance_at(&self, address: &Address, block: u64) -> Result<u128> {
        self.meanwhile(self.inner.balance_at(address, block)).await
    }

    async fn recent(&self, address: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        self.inner.recent(address, cursor).await
    }

    async fn fee_page(&self, address: &Address) -> Result<ct_core::FeePage> {
        self.inner.fee_page(address).await
    }

    async fn bridgers_orders(&self, hash: &str) -> Result<Vec<ct_core::BridgersOrder>> {
        self.inner.bridgers_orders(hash).await
    }

    async fn relay_orders(&self, hash: &str) -> Result<Vec<ct_core::RelayOrder>> {
        self.inner.relay_orders(hash).await
    }

    async fn relay_payouts(&self, asked: &ct_core::RelayAsked) -> Result<Vec<String>> {
        self.inner.relay_payouts(asked).await
    }

    async fn payments_between(&self, asked: &PaymentsAsked) -> Result<Payments> {
        self.inner.payments_between(asked).await
    }

    async fn prices_at(&self, time: u64) -> Result<Prices> {
        self.inner.prices_at(time).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::*;

    fn address(n: u8) -> Address {
        Address::tron_from_hex(&format!("41{}", format!("{n:02x}").repeat(20))).unwrap()
    }

    /// Every answer takes a second; address 9 is busy.
    #[derive(Default)]
    struct Slow {
        asked: std::sync::Mutex<Vec<String>>,
        fail_first: std::sync::Mutex<u32>,
    }

    impl Slow {
        async fn wait(&self, what: String) -> Result<()> {
            self.asked.lock().unwrap().push(what);
            tokio::time::sleep(Duration::from_secs(1)).await;
            let mut left = self.fail_first.lock().unwrap();
            if *left == 0 {
                return Ok(());
            }
            *left -= 1;
            Err(ProviderError::NotFound("not now".into()))
        }
        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl AccountProvider for Slow {
        fn name(&self) -> &str {
            "slow"
        }
        fn chain(&self) -> Chain {
            Chain::Tron
        }
        async fn tip_height(&self) -> Result<u64> {
            Ok(1)
        }
        async fn account(&self, a: &Address) -> Result<AccountSummary> {
            self.wait(format!("address {a}")).await?;
            Ok(AccountSummary {
                address: a.clone(),
                is_contract: false,
                contract_name: None,
                contract_name_source: None,
                code_hash: None,
                tx_count: if *a == address(9) { 50_000 } else { 2 },
                token_transfer_count: 0,
                tx_count_at_least: false,
                token_transfer_count_at_least: false,
                balance: 0,
                first_seen: None,
                last_seen: None,
            })
        }
        async fn history(
            &self,
            a: &Address,
            _: Option<&Address>,
            cursor: Option<&str>,
        ) -> Result<HistoryPage> {
            self.wait(format!("history {a} {cursor:?}")).await?;
            Ok(HistoryPage::default())
        }
        async fn tx(&self, t: &str) -> Result<AccountTx> {
            self.wait(format!("tx {t}")).await?;
            Err(ProviderError::NotFound(t.into()))
        }
        async fn transfers_past(
            &self,
            _: &Address,
            _: &Address,
            _: u32,
            _: Option<Moment>,
        ) -> Result<Option<TransfersPast>> {
            self.wait("past".into()).await?;
            Ok(None)
        }
        async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
            Ok(HistoryPage::default())
        }
    }

    fn follow(n: u8) -> AccountExpected {
        AccountExpected::Follow {
            address: address(n),
            token: None,
            then: |s, most| s.tx_count <= u64::from(most),
            most: 100,
        }
    }

    async fn read(p: &dyn AccountProvider, n: u8) {
        p.account(&address(n)).await.unwrap();
        p.history(&address(n), None, None).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn what_comes_next_is_fetched_while_the_first_is_read() {
        let slow = Slow::default();
        let p = AccountReadAhead::new(&slow);
        let began = Instant::now();
        p.ahead(vec![follow(1), follow(2), follow(3)]);
        for n in 1..=3 {
            read(&p, n).await;
        }
        // Six questions one after another took six seconds.
        assert_eq!(began.elapsed(), Duration::from_secs(2));
        assert_eq!(slow.asked().len(), 6, "{:?}", slow.asked());
    }

    #[tokio::test(start_paused = true)]
    async fn no_history_is_read_ahead_where_the_trace_ends() {
        let slow = Slow::default();
        let p = AccountReadAhead::new(&slow);
        p.ahead(vec![follow(1), follow(9)]);
        read(&p, 1).await;
        assert_eq!(p.account(&address(9)).await.unwrap().tx_count, 50_000);
        p.transfers_past(&address(1), &address(2), 5, None)
            .await
            .unwrap();
        let asked = slow.asked();
        assert!(
            !asked
                .iter()
                .any(|a| a.starts_with(&format!("history {}", address(9)))),
            "{asked:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn another_request_does_not_hold_up_what_is_read_ahead() {
        let slow = Slow::default();
        let p = AccountReadAhead::new(&slow);
        let began = Instant::now();
        p.ahead(vec![follow(1)]);
        for _ in 0..2 {
            p.transfers_past(&address(1), &address(2), 5, None)
                .await
                .unwrap();
        }
        read(&p, 1).await;
        assert_eq!(began.elapsed(), Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_read_ahead_is_asked_again_and_only_the_engines_own_is_its_answer() {
        let slow = Slow {
            fail_first: std::sync::Mutex::new(2),
            ..Default::default()
        };
        let p = AccountReadAhead::new(&slow);
        p.ahead(vec![AccountExpected::Address(address(2))]);
        // The engine's own question fails, and so does the one read ahead with it.
        assert!(p.account(&address(1)).await.is_err());
        read(&p, 2).await;
        let twice = format!("address {}", address(2));
        assert_eq!(slow.asked().iter().filter(|a| **a == twice).count(), 2);
    }
}
