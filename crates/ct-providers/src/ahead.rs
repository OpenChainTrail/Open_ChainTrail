//! Reading ahead: the answers a Bitcoin trace will ask for next, asked for while it waits.
//!
//! The trace engine takes one coin at a time and asks one thing at a time, so on a wide trace
//! most of its time was spent waiting for one answer before the next question was sent.
//! [`ReadAhead`] sits between the engine and the data source. The engine says which coins are
//! next ([`BitcoinProvider::ahead`]); their answers are fetched while the engine waits for the
//! one it asked for, each through the same client, so each host still gets its requests at its
//! own pace and never faster (`HttpConfig::min_interval`).
//!
//! It changes when an answer is fetched, never what the trace does with it: the engine asks for
//! everything as before, in the same order, and a recorder above this layer records only what
//! the engine asked for. An answer is kept for as long as the trace runs: the change card and the
//! walk itself often need the same one, and the source is asked for it once. A failure is
//! dropped too: the engine's own question is then sent as if nothing had been read ahead.

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;

use async_trait::async_trait;
use ct_core::{Address, AddressSummary, OutputSpend, UtxoTx};
use futures_util::stream::{FuturesUnordered, StreamExt};
use tokio::sync::Mutex;

use crate::bitcoin::{AddressStart, BitcoinProvider, Held, TxsBetween};
use crate::error::{ProviderError, Result};
use crate::esplora::PAGE;

/// Questions under way at once. With the client's quarter of a second between two requests to
/// a host, this many keep a host at that pace while its answers take up to three seconds.
/// mempool.space has spells in which it holds answers back for 5 to 30 seconds: with 4 under way
/// those few filled every place and a trace ran no faster than without reading ahead
/// (ADR-0113). More would only wait in line, before the engine's own next question.
pub const UNDER_WAY_MAX: usize = 12;

/// What a trace expects to ask for soon, the most likely first.
#[derive(Debug, Clone)]
pub enum Expected {
    /// A coin to follow: how busy its address is, then where the coin went.
    Coin {
        txid: String,
        vout: u32,
        /// The address to check, if the trace will check one here.
        check: Option<Address>,
        /// Whether the transaction that spent the coin will be read as well.
        follow: bool,
        /// What the trace reads next at an address with this activity.
        then: fn(&AddressSummary) -> Then,
    },
    /// A transaction.
    Tx(String),
    /// An address's activity.
    Address(Address),
}

/// What a trace reads after an address's activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Nothing: the coin ends at this address.
    Nothing,
    /// The address's newest page of history, then where the coin went.
    NewestPage,
    /// Where the coin went.
    Spender,
}

/// One question to the data source.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Question {
    /// An address's first page: enough to know a little-used address whole.
    Start(Address),
    Summary(Address),
    Newest(Address),
    Tx(String),
    Outspends(String),
}

#[derive(Clone)]
enum Answer {
    Start(AddressStart),
    Summary(AddressSummary),
    Newest(Vec<UtxoTx>),
    Tx(UtxoTx),
    Outspends(Vec<OutputSpend>),
}

type Asked<'a> = Pin<Box<dyn Future<Output = (Question, Result<Answer>)> + Send + 'a>>;

#[derive(Default)]
struct Pool<'a> {
    under_way: FuturesUnordered<Asked<'a>>,
    /// What `under_way` holds.
    asked: HashSet<Question>,
    /// Every answer read, ahead or when asked for: what two parts of a trace need (the change
    /// card and the walk) is asked of the source once.
    ready: HashMap<Question, Answer>,
    /// What was read ahead or asked for once: never read ahead again.
    seen: HashSet<Question>,
    /// What the addresses and transactions read so far say about the coins expected.
    checked: HashMap<Address, Then>,
    spent_by: HashMap<String, Vec<Option<String>>>,
    /// Coins whose spending transaction is on an address's page read here (ADR-0119).
    shown: HashMap<String, HashMap<u32, OutputSpend>>,
    expected: VecDeque<Expected>,
}

/// A [`BitcoinProvider`] that fetches what its caller expects to need next.
pub struct ReadAhead<'a> {
    inner: &'a dyn BitcoinProvider,
    pool: Mutex<Pool<'a>>,
    expected: std::sync::Mutex<Option<Vec<Expected>>>,
}

impl<'a> ReadAhead<'a> {
    pub fn new(inner: &'a dyn BitcoinProvider) -> Self {
        ReadAhead {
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
                Question::Start(a) => inner.address_start(a).await.map(Answer::Start),
                Question::Summary(a) => inner.address_summary(a).await.map(Answer::Summary),
                Question::Newest(a) => inner.address_txs(a, None).await.map(Answer::Newest),
                Question::Tx(t) => inner.tx(t).await.map(Answer::Tx),
                Question::Outspends(t) => inner.outspends(t).await.map(Answer::Outspends),
            };
            (q, answer)
        }));
    }

    /// Sends what is expected next, up to [`UNDER_WAY_MAX`] questions under way.
    fn fill(&self, pool: &mut Pool<'a>) {
        let newest = self
            .expected
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(e) = newest {
            pool.expected = e.into();
        }
        while pool.under_way.len() < UNDER_WAY_MAX {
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
        let mut own = false;
        loop {
            if let Some(a) = pool.ready.get(&q).cloned() {
                self.fill(&mut pool);
                return Ok(a);
            }
            if let Some(first) = pool.first_question(&q) {
                own |= first == q;
                self.send(&mut pool, first);
            }
            self.fill(&mut pool);
            let Some((done, answer)) = pool.under_way.next().await else {
                continue; // never: `q`, or what is asked before it, is under way
            };
            pool.asked.remove(&done);
            match answer {
                Ok(a) => pool.keep(done, a),
                Err(ProviderError::Cancelled) => return Err(ProviderError::Cancelled),
                Err(e) if done == q && own => return Err(e),
                // Read ahead and refused: asked again when the engine asks for it.
                Err(_) => {}
            }
        }
    }
}

impl Pool<'_> {
    /// What to send now for `q`: itself, for an address's activity or newest page its first page
    /// before it, which mostly answers both,
    /// or nothing while either is under way.
    fn first_question(&self, q: &Question) -> Option<Question> {
        if self.asked.contains(q) {
            return None;
        }
        if let Question::Summary(a) | Question::Newest(a) = q {
            let start = Question::Start(a.clone());
            if self.asked.contains(&start) {
                return None;
            }
            if !self.seen.contains(&start) {
                return Some(start);
            }
        }
        Some(q.clone())
    }

    /// Keeps an answer until the engine asks for it, and what it says about the coins expected.
    fn keep(&mut self, q: Question, a: Answer) {
        match (&q, &a) {
            (Question::Outspends(t), Answer::Outspends(s)) => {
                let by = s
                    .iter()
                    .map(|s| s.spending_txid.clone().filter(|_| s.spent))
                    .collect();
                self.spent_by.insert(t.clone(), by);
            }
            (Question::Summary(address), Answer::Summary(s)) => {
                let then = self.expected.iter().find_map(|e| match e {
                    Expected::Coin {
                        check: Some(c),
                        then,
                        ..
                    } if c == address => Some(then(s)),
                    _ => None,
                });
                if let Some(then) = then {
                    self.checked.insert(address.clone(), then);
                }
            }
            _ => {}
        }
        match (q, a) {
            (Question::Start(address), Answer::Start(start)) => {
                self.take_page(&start.txs, &address);
                // Its confirmed transactions are the newest page too, where they are the whole
                // history or, just read and too many for that, fill one. What a cache kept of a
                // page comes with the address's activity, and may be older or have gaps.
                let mut newest = start.txs;
                newest.retain(|t| t.block.is_some());
                let holds = match &start.summary {
                    Some(s) => s.tx_count == newest.len() as u64,
                    None => newest.len() >= PAGE,
                };
                let page = Question::Newest(address.clone());
                if holds && self.seen.insert(page.clone()) {
                    newest.truncate(PAGE);
                    self.ready.insert(page, Answer::Newest(newest));
                }
                if let Some(s) = start.summary {
                    let summary = Question::Summary(address);
                    self.seen.insert(summary.clone());
                    self.keep(summary, Answer::Summary(s));
                }
            }
            (Question::Newest(address), Answer::Newest(page)) => {
                self.take_page(&page, &address);
                self.ready
                    .insert(Question::Newest(address), Answer::Newest(page));
            }
            (q, a) => {
                self.ready.insert(q, a);
            }
        }
    }

    /// Keeps the transactions of a page of `address`, whole as they are there.
    fn take_page(&mut self, page: &[UtxoTx], address: &Address) {
        for t in page {
            self.show_spends(t, address);
            let tx = Question::Tx(t.txid.clone());
            // Not one the engine has, nor one under way.
            if self.seen.insert(tx.clone()) {
                self.ready.insert(tx, Answer::Tx(t.clone()));
            }
        }
    }

    /// Keeps what `t`, on `address`'s page, says about the coins of that address it spends.
    fn show_spends(&mut self, t: &UtxoTx, address: &Address) {
        let ours = t
            .inputs
            .iter()
            .filter(|i| i.address.as_ref() == Some(address));
        for i in ours {
            if let Some(from) = &i.prev_txid
                && let Some(s) = OutputSpend::shown_by(t, from, i.prev_vout)
            {
                let of = self.shown.entry(from.clone()).or_default();
                of.insert(i.prev_vout, s);
            }
        }
    }

    /// The next question no one has asked yet, of the coins expected in their order.
    fn next_question(&self) -> Option<Question> {
        let new = |q: Question| {
            (!self.seen.contains(&q))
                .then(|| self.first_question(&q))
                .flatten()
        };
        self.expected.iter().find_map(|e| match e {
            Expected::Tx(t) => new(Question::Tx(t.clone())),
            Expected::Address(a) => new(Question::Summary(a.clone())),
            Expected::Coin {
                txid,
                vout,
                check,
                follow,
                ..
            } => {
                let then = match check {
                    Some(a) => match self.checked.get(a) {
                        Some(Then::Nothing) => return None,
                        Some(t) => Some(*t),
                        None => {
                            if let Some(q) = new(Question::Summary(a.clone())) {
                                return Some(q);
                            }
                            None
                        }
                    },
                    None => Some(Then::Spender),
                };
                let shown = self.shown.get(txid).and_then(|of| of.get(vout));
                // The address's page may show where the coin went: waited for before asking.
                let page_under_way = check
                    .as_ref()
                    .is_some_and(|a| self.asked.contains(&Question::Start(a.clone())));
                if shown.is_none()
                    && !page_under_way
                    && let Some(q) = new(Question::Outspends(txid.clone()))
                {
                    return Some(q);
                }
                // The rest once the address is known not to end the coin.
                let then = then?;
                if let (Then::NewestPage, Some(a)) = (then, check)
                    && let Some(q) = new(Question::Newest(a.clone()))
                {
                    return Some(q);
                }
                let spender = match shown {
                    Some(s) => s.spending_txid.clone()?,
                    None => self.spent_by.get(txid)?.get(*vout as usize)?.clone()?,
                };
                follow.then(|| new(Question::Tx(spender))).flatten()
            }
        })
    }
}

/// The answer of the kind asked for (each question has one kind of answer).
macro_rules! answer {
    ($self:ident, $q:expr, $kind:ident) => {
        match $self.ask($q).await? {
            Answer::$kind(a) => Ok(a),
            _ => unreachable!("a question has one kind of answer"),
        }
    };
}

#[async_trait]
impl BitcoinProvider for ReadAhead<'_> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    fn sources(&self) -> Vec<String> {
        self.inner.sources()
    }

    fn ahead(&self, expected: Vec<Expected>) {
        *self
            .expected
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(expected);
    }

    async fn tip_height(&self) -> Result<u64> {
        self.inner.tip_height().await
    }

    async fn address_summary(&self, address: &Address) -> Result<AddressSummary> {
        answer!(self, Question::Summary(address.clone()), Summary)
    }

    async fn address_txs(
        &self,
        address: &Address,
        after_txid: Option<&str>,
    ) -> Result<Vec<UtxoTx>> {
        match after_txid {
            Some(_) => self.inner.address_txs(address, after_txid).await,
            None => answer!(self, Question::Newest(address.clone()), Newest),
        }
    }

    async fn address_txs_between(
        &self,
        address: &Address,
        from: u64,
        to: u64,
    ) -> Result<TxsBetween> {
        self.inner.address_txs_between(address, from, to).await
    }

    async fn tx(&self, txid: &str) -> Result<UtxoTx> {
        answer!(self, Question::Tx(txid.to_string()), Tx)
    }

    async fn outspends(&self, txid: &str) -> Result<Vec<OutputSpend>> {
        answer!(self, Question::Outspends(txid.to_string()), Outspends)
    }

    async fn known_spend(&self, txid: &str, vout: u32) -> Option<OutputSpend> {
        let pool = self.pool.lock().await;
        pool.shown.get(txid)?.get(&vout).cloned()
    }

    async fn held(&self, what: Held<'_>) -> bool {
        let q = match what {
            Held::Activity(a) => Question::Summary(a.clone()),
            Held::Uses(a) => Question::Newest(a.clone()),
            Held::Tx(t) => Question::Tx(t.to_string()),
            Held::Outspends(t) => Question::Outspends(t.to_string()),
        };
        self.pool.lock().await.ready.contains_key(&q)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use ct_core::{BlockRef, Chain, ScriptType, TxInput, TxOutput};
    use tokio::time::Instant;

    use super::*;

    fn address(n: u8) -> Address {
        Address::bitcoin_p2pkh([n; 20])
    }

    /// Coin `n` sits at address `n` and is spent by transaction `n + 1`; every answer takes a
    /// second. Address 9 is busy; the page of any other holds its whole history.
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

    fn tx_of(n: u8) -> UtxoTx {
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: format!("{n}"),
            block: Some(BlockRef {
                height: n.into(),
                hash: String::new(),
                time: 0,
            }),
            version: 2,
            locktime: 0,
            inputs: vec![TxInput {
                prev_txid: Some(format!("{}", n.saturating_sub(1))),
                prev_vout: 0,
                address: Some(address(n.saturating_sub(1))),
                value: 1,
                script_type: None,
                is_coinbase: false,
                sequence: 0,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            }],
            outputs: vec![TxOutput {
                index: 0,
                address: Some(address(n)),
                value: 1,
                script_type: ScriptType::P2pkh,
                script_pubkey: String::new(),
            }],
            fee: 0,
            vsize: 100,
        }
    }

    fn summary(a: &Address, tx_count: u64) -> AddressSummary {
        AddressSummary {
            address: a.clone(),
            tx_count,
            received_outputs: 1,
            received: 1,
            spent_outputs: 1,
            spent: 1,
            unconfirmed_tx_count: 0,
            unconfirmed_delta: 0,
        }
    }

    #[async_trait]
    impl BitcoinProvider for Slow {
        fn name(&self) -> &str {
            "slow"
        }
        async fn tip_height(&self) -> Result<u64> {
            Ok(1)
        }
        async fn address_summary(&self, a: &Address) -> Result<AddressSummary> {
            self.wait(format!("summary {a}")).await?;
            Ok(summary(a, 5_000))
        }
        async fn address_start(&self, a: &Address) -> Result<AddressStart> {
            self.wait(format!("start {a}")).await?;
            let n = (0..=9).find(|n| address(*n) == *a).unwrap();
            Ok(AddressStart {
                summary: (n != 9).then(|| summary(a, 2)),
                txs: if n == 9 {
                    Vec::new()
                } else {
                    vec![tx_of(n + 1)]
                },
            })
        }
        async fn address_txs(&self, _: &Address, _: Option<&str>) -> Result<Vec<UtxoTx>> {
            Ok(Vec::new())
        }
        async fn tx(&self, t: &str) -> Result<UtxoTx> {
            self.wait(format!("tx {t}")).await?;
            Ok(tx_of(t.parse().unwrap()))
        }
        async fn outspends(&self, t: &str) -> Result<Vec<OutputSpend>> {
            self.wait(format!("outspends {t}")).await?;
            let n: u8 = t.parse().unwrap();
            Ok(vec![OutputSpend {
                spent: true,
                spending_txid: Some(format!("{}", n + 1)),
                spending_vin: Some(0),
                block: None,
            }])
        }
    }

    fn coin(n: u8) -> Expected {
        Expected::Coin {
            txid: format!("{n}"),
            vout: 0,
            check: Some(address(n)),
            follow: true,
            then: |s| {
                if s.tx_count > 1_000 {
                    Then::Nothing
                } else {
                    Then::Spender
                }
            },
        }
    }

    /// An address's first page answers for its newest one too, but not one kept earlier.
    #[test]
    fn a_first_page_is_the_newest_page_as_well() {
        let confirmed = (0..30).map(|n| tx_of(100 + n));
        let waiting = UtxoTx {
            block: None,
            ..tx_of(99)
        };
        let txs: Vec<UtxoTx> = std::iter::once(waiting).chain(confirmed).collect();
        let newest = |summary| {
            let mut pool = Pool::default();
            let start = AddressStart {
                summary,
                txs: txs.clone(),
            };
            pool.keep(Question::Start(address(9)), Answer::Start(start));
            match pool.ready.remove(&Question::Newest(address(9))) {
                Some(Answer::Newest(page)) => Some(page),
                _ => None,
            }
        };
        assert_eq!(newest(None).unwrap(), txs[1..=PAGE]);
        assert!(newest(Some(summary(&address(9), 5_000))).is_none());
    }

    /// What the engine asks for one coin, in its order.
    async fn follow(p: &dyn BitcoinProvider, n: u8) -> UtxoTx {
        p.address_activity(&address(n)).await.unwrap();
        let spend = match p.known_spend(&format!("{n}"), 0).await {
            Some(s) => s,
            None => p.outspends(&format!("{n}")).await.unwrap().remove(0),
        };
        p.tx(spend.spending_txid.as_deref().unwrap()).await.unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn coins_expected_are_fetched_while_the_first_is_followed() {
        let slow = Slow::default();
        let p = ReadAhead::new(&slow);
        let began = Instant::now();
        p.ahead(vec![coin(1), coin(4)]);
        assert_eq!(follow(&p, 1).await, tx_of(2));
        assert_eq!(follow(&p, 4).await, tx_of(5));
        // Six questions one after another took six seconds; both coins' first pages are asked
        // at once, and hold the transactions that spent them: nothing else is asked (ADR-0119).
        assert_eq!(began.elapsed(), Duration::from_secs(1));
        assert_eq!(slow.asked().len(), 2, "{:?}", slow.asked());
        // What a page does not show is not made up.
        assert!(p.known_spend("1", 1).await.is_none());
        assert!(p.known_spend("7", 0).await.is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_more_is_read_of_a_coin_that_ends_at_its_address() {
        let slow = Slow::default();
        let p = ReadAhead::new(&slow);
        p.ahead(vec![coin(1), coin(9)]);
        follow(&p, 1).await;
        // The page did not hold the busy address's whole history: its summary is read.
        assert_eq!(
            p.address_summary(&address(9)).await.unwrap().tx_count,
            5_000
        );
        p.tx("7").await.unwrap();
        assert!(
            !slow.asked().contains(&"tx 10".to_string()),
            "{:?}",
            slow.asked()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_read_ahead_is_asked_again_and_only_the_engines_own_is_its_answer() {
        let slow = Slow {
            fail_first: std::sync::Mutex::new(2),
            ..Default::default()
        };
        let p = ReadAhead::new(&slow);
        p.ahead(vec![coin(1), coin(4)]);
        // Everything read ahead fails once; asked again, the engine gets each answer.
        assert_eq!(follow(&p, 1).await, tx_of(2));
        assert_eq!(follow(&p, 4).await, tx_of(5));
        // Its own question's failure is its answer.
        let slow = Slow {
            fail_first: std::sync::Mutex::new(1),
            ..Default::default()
        };
        let p = ReadAhead::new(&slow);
        assert!(p.tx("3").await.is_err());
        assert_eq!(slow.asked(), ["tx 3"]);
        assert_eq!(p.tx("3").await.unwrap(), tx_of(3));
    }

    #[tokio::test(start_paused = true)]
    async fn few_questions_are_under_way_at_once() {
        let slow = Slow::default();
        let p = ReadAhead::new(&slow);
        p.ahead((1..=8).map(coin).collect());
        p.tx("1").await.unwrap();
        assert!(
            slow.asked().len() <= UNDER_WAY_MAX + 3,
            "{:?}",
            slow.asked()
        );
    }
}
