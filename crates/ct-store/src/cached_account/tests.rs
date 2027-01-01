use std::collections::HashMap;
use std::sync::atomic::AtomicUsize;

use ct_core::{Amount, Asset, BlockRef, FeePayment, Transfer, TransferKind};
use ct_providers::{Payment, ProviderError, Side};

use super::*;

const ADDR: &str = "0xd8da6bf26964af9d7eed9e03e53415d37aa96045";
const OTHER: &str = "0x0000000000000000000000000000000000000001";
const LONG: Duration = Duration::from_secs(3600);
const TIP: u64 = 1_000_000;

/// Serves hand-built data and counts calls per method.
#[derive(Default)]
struct Fake {
    txs: HashMap<String, AccountTx>,
    /// Keyed by (token or "", cursor or "").
    pages: HashMap<(String, String), HistoryPage>,
    recent: HashMap<String, HistoryPage>,
    summary: Option<AccountSummary>,
    tip_fails: bool,
    /// The tip's answer takes a while: whoever asked must be polled again to get it.
    tip_waits: bool,
    calls: Calls,
    /// Where histories start now ("" = its name).
    starts: std::sync::Mutex<String>,
    /// Another source answers histories in its place.
    stood_in: bool,
}

#[derive(Default)]
struct Calls {
    tip: AtomicUsize,
    account: AtomicUsize,
    history: AtomicUsize,
    tx: AtomicUsize,
    recent: AtomicUsize,
    balance: AtomicUsize,
    between: AtomicUsize,
}

fn count(c: &AtomicUsize) -> usize {
    c.load(Ordering::SeqCst)
}

fn bump(c: &AtomicUsize) {
    c.fetch_add(1, Ordering::SeqCst);
}

fn not_found() -> ProviderError {
    ProviderError::NotFound("x".into())
}

#[async_trait]
impl AccountProvider for Fake {
    fn name(&self) -> &str {
        "fake"
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    fn history_source(&self) -> String {
        let s = self.starts.lock().unwrap().clone();
        if s.is_empty() { "fake".into() } else { s }
    }
    async fn tip_height(&self) -> Result<u64> {
        bump(&self.calls.tip);
        if self.tip_waits {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        if self.tip_fails {
            Err(ProviderError::Unavailable {
                source_name: "fake".into(),
                detail: "down".into(),
            })
        } else {
            Ok(TIP)
        }
    }
    async fn account(&self, _: &Address) -> Result<AccountSummary> {
        bump(&self.calls.account);
        self.summary.clone().ok_or_else(not_found)
    }
    async fn history(
        &self,
        _: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<HistoryPage> {
        bump(&self.calls.history);
        let key = (
            token.map(|t| t.as_str().to_string()).unwrap_or_default(),
            cursor.unwrap_or("").to_string(),
        );
        self.pages.get(&key).cloned().ok_or_else(not_found)
    }
    async fn history_sourced(
        &self,
        address: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> Result<(HistoryPage, String)> {
        let page = self.history(address, token, cursor).await?;
        let another = self.stood_in.then(|| "another".to_string());
        Ok((page, another.unwrap_or_else(|| self.history_source())))
    }
    async fn tx(&self, hash: &str) -> Result<AccountTx> {
        bump(&self.calls.tx);
        self.txs.get(hash).cloned().ok_or_else(not_found)
    }
    async fn balance_at(&self, _: &Address, block: u64) -> Result<u128> {
        bump(&self.calls.balance);
        Ok(u128::from(block) * 10)
    }
    async fn payments_between(&self, _: &PaymentsAsked) -> Result<Payments> {
        bump(&self.calls.between);
        let payments = vec![Payment::of(transfer(1, 7), true)];
        let complete = true;
        Ok(Payments { payments, complete })
    }
    async fn recent(&self, _: &Address, cursor: Option<&str>) -> Result<HistoryPage> {
        bump(&self.calls.recent);
        self.recent
            .get(cursor.unwrap_or(""))
            .cloned()
            .ok_or_else(not_found)
    }
}

fn addr(a: &str) -> Address {
    Address::parse(Chain::Ethereum, a).unwrap()
}

fn hash(n: u8) -> String {
    format!("0x{:064x}", 0xab00 + u32::from(n))
}

fn transfer(n: u8, height: u64) -> Transfer {
    let eth = Asset::native(Chain::Ethereum);
    Transfer {
        tx_hash: hash(n),
        index: 0,
        block_height: height,
        tx_index: 3,
        time: 1_700_000_000,
        from: addr(OTHER),
        to: addr(ADDR),
        amount: Amount::new(5, eth.decimals),
        asset: eth,
        kind: TransferKind::Native,
    }
}

fn page(heights: &[u64], next: Option<&str>) -> HistoryPage {
    HistoryPage {
        unaddressed: Vec::new(),
        transfers: heights
            .iter()
            .enumerate()
            .map(|(i, h)| transfer(i as u8, *h))
            .collect(),
        fees: vec![],
        next: next.map(str::to_string),
        unlisted: Vec::new(),
        complete_to: None,
    }
}

fn tx(n: u8, height: Option<u64>) -> AccountTx {
    AccountTx {
        chain: Chain::Ethereum,
        hash: hash(n),
        block: height.map(|height| BlockRef {
            height,
            hash: "0x".to_string() + &"00".repeat(32),
            time: 1_700_000_000,
        }),
        tx_index: 3,
        from: addr(OTHER),
        to: Some(addr(ADDR)),
        success: true,
        fee: 21_000,
        method: None,
        transfers: vec![transfer(n, height.unwrap_or(0))],
        bridge_deposits: None,
        internal_unlisted: false,
    }
}

fn cached(fake: Fake, ttl: Duration) -> CachedAccount<Fake> {
    CachedAccount::new(
        fake,
        Store::open_in_memory().unwrap(),
        CachePolicy {
            volatile_ttl: ttl,
            activity_ttl: ttl,
        },
    )
}

fn stats(hits: u64, misses: u64) -> CacheStats {
    CacheStats { hits, misses }
}

const DEEP: u64 = TIP - ETHEREUM_SAFE_DEPTH;
const SHALLOW: u64 = TIP - ETHEREUM_SAFE_DEPTH + 1;

#[tokio::test]
async fn deep_transactions_are_kept_forever() {
    let mut fake = Fake::default();
    fake.txs.insert(hash(1), tx(1, Some(DEEP)));
    let c = cached(fake, Duration::ZERO);
    assert_eq!(c.tx(&hash(1)).await.unwrap(), tx(1, Some(DEEP)));
    // Another spelling of the same hash hits the same key, even with TTL 0.
    let upper = hash(1).to_uppercase().replace("0X", "0x");
    assert_eq!(c.tx(&upper).await.unwrap(), tx(1, Some(DEEP)));
    assert_eq!(count(&c.inner.calls.tx), 1);
    assert_eq!(c.stats(), stats(1, 1));
    assert_eq!(c.name(), "fake");
    assert_eq!(c.chain(), Chain::Ethereum);
}

#[tokio::test]
async fn balances_at_deep_blocks_are_kept_and_near_the_tip_read_again() {
    let c = cached(Fake::default(), LONG);
    let a = addr(ADDR);
    for _ in 0..2 {
        assert_eq!(c.balance_at(&a, DEEP).await.unwrap(), u128::from(DEEP) * 10);
        assert_eq!(
            c.balance_at(&a, SHALLOW).await.unwrap(),
            u128::from(SHALLOW) * 10
        );
    }
    // Deep: read once; near the tip: every time.
    assert_eq!(count(&c.inner.calls.balance), 3);
}

#[tokio::test]
async fn recent_and_unconfirmed_transactions_are_fetched_again() {
    let mut fake = Fake::default();
    fake.txs.insert(hash(1), tx(1, Some(SHALLOW)));
    fake.txs.insert(hash(2), tx(2, None));
    let c = cached(fake, LONG);
    for _ in 0..2 {
        c.tx(&hash(1)).await.unwrap();
        c.tx(&hash(2)).await.unwrap();
    }
    assert_eq!(count(&c.inner.calls.tx), 4);
    // The tip was fetched once and reused.
    assert_eq!(count(&c.inner.calls.tip), 1);
}

#[tokio::test]
async fn nothing_is_final_without_a_tip() {
    let mut fake = Fake {
        tip_fails: true,
        ..Fake::default()
    };
    fake.txs.insert(hash(1), tx(1, Some(DEEP - 1000)));
    let c = cached(fake, LONG);
    c.tx(&hash(1)).await.unwrap();
    c.tx(&hash(1)).await.unwrap();
    assert_eq!(count(&c.inner.calls.tx), 2);
}

#[tokio::test]
async fn final_history_pages_survive_the_ttl() {
    let mut fake = Fake::default();
    fake.pages.insert(
        (String::new(), String::new()),
        page(&[10, DEEP], Some("c:1")),
    );
    fake.pages.insert(
        (String::new(), "c:1".into()),
        page(&[DEEP + 1], Some("c:2")),
    );
    fake.pages
        .insert((String::new(), "c:2".into()), page(&[TIP], None));
    let c = cached(fake, Duration::ZERO);
    let a = addr(ADDR);
    for _ in 0..2 {
        c.history(&a, None, None).await.unwrap();
        c.history(&a, None, Some("c:1")).await.unwrap();
        c.history(&a, None, Some("c:2")).await.unwrap();
    }
    // First page: final (newest movement deep, another page follows). Second: its newest
    // movement is within the safe depth. Last: never final.
    assert_eq!(count(&c.inner.calls.history), 5);
}

#[tokio::test]
async fn a_last_page_served_later_still_says_how_far_it_was_read() {
    // The reader said its last page was complete to block TIP - 5 when it read it (ADR-0088):
    // served from the cache minutes later, it says the same, never a later height.
    let mut fake = Fake::default();
    let mut last = page(&[TIP - 7], None);
    last.complete_to = Some(TIP - 5);
    fake.pages.insert((String::new(), String::new()), last);
    let c = cached(fake, LONG);
    let a = addr(ADDR);
    let first = c.history(&a, None, None).await.unwrap();
    let again = c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 1);
    assert_eq!(first.complete_to, Some(TIP - 5));
    assert_eq!(again.complete_to, Some(TIP - 5));
}

#[tokio::test]
async fn first_pages_are_kept_apart_by_the_source_that_starts_histories() {
    let mut fake = Fake::default();
    fake.pages.insert(
        (String::new(), String::new()),
        page(&[10, DEEP], Some("c:1")),
    );
    let c = cached(fake, LONG);
    let a = addr(ADDR);
    c.history(&a, None, None).await.unwrap();
    c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 1);
    // A key is saved: histories now start at another source, whose pages are not cached.
    *c.inner.starts.lock().unwrap() = "eth-mainnet.g.alchemy.com".into();
    c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 2);
    // Removed again: the first source's page is still kept.
    *c.inner.starts.lock().unwrap() = String::new();
    c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 2);
}

/// What a source that stood in answered is served once: kept as the first one's, it would be
/// served as that one's own, and checked against the wrong sources (ADR-0189).
#[tokio::test]
async fn another_sources_page_is_not_kept() {
    let mut fake = Fake::default();
    fake.pages.insert(
        (String::new(), String::new()),
        page(&[10, DEEP], Some("c:1")),
    );
    fake.stood_in = true;
    let c = cached(fake, LONG);
    for _ in 0..2 {
        c.history(&addr(ADDR), None, None).await.unwrap();
    }
    assert_eq!(count(&c.inner.calls.history), 2);
}

#[tokio::test]
async fn volatile_pages_are_served_within_the_ttl() {
    let mut fake = Fake::default();
    fake.pages
        .insert((String::new(), String::new()), page(&[TIP], None));
    let token = addr(OTHER);
    fake.pages
        .insert((token.as_str().into(), String::new()), page(&[5], None));
    let c = cached(fake, LONG);
    let a = addr(ADDR);
    let native = c.history(&a, None, None).await.unwrap();
    assert_eq!(c.history(&a, None, None).await.unwrap(), native);
    // Each asset has its own pages.
    let t = c.history(&a, Some(&token), None).await.unwrap();
    assert_ne!(t, native);
    assert_eq!(c.history(&a, Some(&token), None).await.unwrap(), t);
    assert_eq!(count(&c.inner.calls.history), 2);
    assert_eq!(c.stats(), stats(2, 2));
}

#[tokio::test]
async fn an_empty_page_is_never_final() {
    let mut fake = Fake::default();
    fake.pages
        .insert((String::new(), String::new()), page(&[], Some("c:1")));
    let c = cached(fake, Duration::ZERO);
    let a = addr(ADDR);
    c.history(&a, None, None).await.unwrap();
    c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 2);
}

#[tokio::test]
async fn fees_count_as_movements_for_finality() {
    let mut fake = Fake::default();
    let mut p = page(&[DEEP - 5], Some("c:1"));
    p.fees.push(FeePayment {
        tx_hash: hash(9),
        block_height: SHALLOW,
        tx_index: 0,
        time: 1,
        payer: addr(ADDR),
        amount: 1,
    });
    fake.pages.insert((String::new(), String::new()), p);
    let c = cached(fake, Duration::ZERO);
    let a = addr(ADDR);
    c.history(&a, None, None).await.unwrap();
    c.history(&a, None, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.history), 2);
}

#[tokio::test]
async fn account_and_recent_expire() {
    let summary = AccountSummary {
        address: addr(ADDR),
        is_contract: false,
        contract_name: None,
        contract_name_source: None,
        code_hash: None,
        tx_count: 3,
        token_transfer_count: 1,
        tx_count_at_least: false,
        token_transfer_count_at_least: false,
        balance: 7,
        first_seen: None,
        last_seen: None,
    };
    let mut fake = Fake {
        summary: Some(summary.clone()),
        ..Fake::default()
    };
    fake.recent
        .insert(String::new(), page(&[DEEP], Some("r:1")));
    let c = cached(fake, Duration::ZERO);
    let a = addr(ADDR);
    for _ in 0..2 {
        assert_eq!(c.account(&a).await.unwrap(), summary);
        c.recent(&a, None).await.unwrap();
    }
    assert_eq!(count(&c.inner.calls.account), 2);
    assert_eq!(count(&c.inner.calls.recent), 2);

    let mut fake = Fake {
        summary: Some(summary.clone()),
        ..Fake::default()
    };
    fake.recent
        .insert(String::new(), page(&[DEEP], Some("r:1")));
    let c = cached(fake, LONG);
    for _ in 0..2 {
        c.account(&a).await.unwrap();
        c.recent(&a, None).await.unwrap();
    }
    assert_eq!(count(&c.inner.calls.account), 1);
    assert_eq!(count(&c.inner.calls.recent), 1);
}

#[tokio::test]
async fn errors_are_not_cached() {
    let c = cached(Fake::default(), LONG);
    let a = addr(ADDR);
    assert!(c.history(&a, None, None).await.is_err());
    assert!(c.history(&a, None, None).await.is_err());
    assert!(c.tx(&hash(1)).await.is_err());
    assert!(c.tx(&hash(1)).await.is_err());
    assert_eq!(count(&c.inner.calls.history), 2);
    assert_eq!(count(&c.inner.calls.tx), 2);
    // Malformed hashes are refused before any lookup.
    assert!(matches!(
        c.tx("0x12").await,
        Err(ProviderError::InvalidInput(_))
    ));
    assert_eq!(count(&c.inner.calls.tx), 2);
}

#[tokio::test]
async fn tip_height_is_never_cached() {
    let c = cached(Fake::default(), LONG);
    assert_eq!(c.tip_height().await.unwrap(), TIP);
    assert_eq!(c.tip_height().await.unwrap(), TIP);
    assert_eq!(count(&c.inner.calls.tip), 2);
    assert_eq!(c.stats(), CacheStats::default());
}

/// Answers that arrive together ask for the chain's height once between them.
#[tokio::test]
async fn several_answers_take_one_tip_request() {
    let mut fake = Fake::default();
    for n in 1..=4 {
        fake.txs.insert(hash(n), tx(n, Some(DEEP)));
    }
    let c = cached(fake, LONG);
    let ids = [hash(1), hash(2), hash(3), hash(4)];
    let (a, b, d, e) = tokio::join!(c.tx(&ids[0]), c.tx(&ids[1]), c.tx(&ids[2]), c.tx(&ids[3]));
    assert!(a.is_ok() && b.is_ok() && d.is_ok() && e.is_ok());
    assert_eq!(count(&c.inner.calls.tx), 4);
    assert_eq!(count(&c.inner.calls.tip), 1);
}

/// A lookup read ahead that nobody waits for any more (its future is kept, not polled) holds up no other.
#[tokio::test]
async fn a_lookup_left_waiting_for_the_tip_holds_up_no_other() {
    let mut fake = Fake {
        tip_waits: true,
        ..Fake::default()
    };
    for n in 1..=3 {
        fake.txs.insert(hash(n), tx(n, Some(DEEP)));
    }
    let c = cached(fake, LONG);
    let (one, two) = (hash(1), hash(2));
    let mut left = [Box::pin(c.tx(&one)), Box::pin(c.tx(&two))];
    // Until both have their transaction and wait for the tip, then never again.
    std::future::poll_fn(|cx| {
        for f in &mut left {
            assert!(f.as_mut().poll(cx).is_pending());
        }
        match count(&c.inner.calls.tip) {
            0 => std::task::Poll::Pending,
            _ => std::task::Poll::Ready(()),
        }
    })
    .await;
    let third = hash(3);
    let answer = tokio::time::timeout(Duration::from_secs(5), c.tx(&third)).await;
    assert_eq!(answer.expect("answered").unwrap(), tx(3, Some(DEEP)));
    assert_eq!(count(&c.inner.calls.tip), 1);
    drop(left);
}

#[tokio::test]
async fn corrupt_rows_are_misses() {
    let mut fake = Fake::default();
    fake.txs.insert(hash(1), tx(1, Some(DEEP)));
    let c = cached(fake, LONG);
    c.tx(&hash(1)).await.unwrap();
    c.store
        .execute_for_test("UPDATE acct_tx SET json = '{not json'");
    assert_eq!(c.tx(&hash(1)).await.unwrap(), tx(1, Some(DEEP)));
    assert_eq!(count(&c.inner.calls.tx), 2);
}

#[test]
fn safe_depths() {
    assert_eq!(safe_depth(Chain::Ethereum), 64);
    assert_eq!(safe_depth(Chain::Tron), 20);
    assert_eq!(safe_depth(Chain::Bitcoin), 6);
}

/// Transactions and address facts belong to the source that read them: once another source
/// answers the chain (Ethereum moved from Blockscout to Alchemy), they are read again.
#[tokio::test]
async fn cached_facts_are_kept_apart_by_source() {
    let mut fake = Fake {
        summary: Some(AccountSummary {
            address: addr(ADDR),
            is_contract: false,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count: 3,
            token_transfer_count: 1,
            tx_count_at_least: false,
            token_transfer_count_at_least: false,
            balance: 7,
            first_seen: None,
            last_seen: None,
        }),
        ..Fake::default()
    };
    fake.txs.insert(hash(1), tx(1, Some(DEEP)));
    fake.recent
        .insert(String::new(), page(&[DEEP], Some("r:1")));
    *fake.starts.lock().unwrap() = "eth.blockscout.com".into();
    let c = cached(fake, LONG);
    let a = addr(ADDR);
    for _ in 0..2 {
        c.tx(&hash(1)).await.unwrap();
        c.account(&a).await.unwrap();
        c.recent(&a, None).await.unwrap();
    }
    assert_eq!(count(&c.inner.calls.tx), 1);
    *c.inner.starts.lock().unwrap() = "eth-mainnet.g.alchemy.com".into();
    c.tx(&hash(1)).await.unwrap();
    c.account(&a).await.unwrap();
    c.recent(&a, None).await.unwrap();
    assert_eq!(count(&c.inner.calls.tx), 2);
    assert_eq!(count(&c.inner.calls.account), 2);
    assert_eq!(count(&c.inner.calls.recent), 2);
}

/// One of two sources of a chain: answers every transaction with its own `fee`, or fails.
struct Source {
    name: &'static str,
    fee: u128,
    down: bool,
}

#[async_trait]
impl AccountProvider for Source {
    fn name(&self) -> &str {
        self.name
    }
    fn chain(&self) -> Chain {
        Chain::Ethereum
    }
    async fn tip_height(&self) -> Result<u64> {
        Ok(TIP)
    }
    async fn account(&self, a: &Address) -> Result<AccountSummary> {
        if self.down {
            return Err(ProviderError::RateLimited(self.name.into()));
        }
        Ok(AccountSummary {
            address: a.clone(),
            is_contract: false,
            contract_name: None,
            contract_name_source: None,
            code_hash: None,
            tx_count: u64::try_from(self.fee).unwrap(),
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
        _: &Address,
        _: Option<&Address>,
        _: Option<&str>,
    ) -> Result<HistoryPage> {
        Err(not_found())
    }
    async fn tx(&self, _: &str) -> Result<AccountTx> {
        if self.down {
            return Err(ProviderError::RateLimited(self.name.into()));
        }
        let mut t = tx(1, Some(TIP - 1_000));
        t.fee = self.fee;
        Ok(t)
    }
    async fn recent(&self, _: &Address, _: Option<&str>) -> Result<HistoryPage> {
        Err(not_found())
    }
}

#[tokio::test]
async fn a_fallback_s_transaction_is_not_kept_under_the_first_source() {
    let both = |first_down: bool| {
        let source = |name, fee, down: bool| -> Box<dyn AccountProvider> {
            Box::new(Source { name, fee, down })
        };
        CachedAccount::new(
            ct_providers::FallbackAccount::new(vec![
                source("first", 1, first_down),
                source("second", 2, false),
            ]),
            Store::open_in_memory().unwrap(),
            CachePolicy::default(),
        )
    };
    let kept = |c: &CachedAccount<ct_providers::FallbackAccount>| {
        c.store
            .get_acct_tx("ethereum@first", &hash(1))
            .unwrap()
            .map(|r| r.value.fee)
    };
    // The first source does not answer: the second's answer is served and named, not saved
    // (it would be served as the first's from then on).
    let c = both(true);
    let (t, by) = c.tx_sourced(&hash(1)).await.unwrap();
    assert_eq!((t.fee, by.as_str()), (2, "second"));
    assert_eq!(kept(&c), None);
    assert_eq!(c.tx(&hash(1)).await.unwrap().fee, 2);
    assert_eq!(kept(&c), None);
    // The first source's own answer is kept, as before.
    let c = both(false);
    let (t, by) = c.tx_sourced(&hash(1)).await.unwrap();
    assert_eq!((t.fee, by.as_str()), (1, "first"));
    assert_eq!(kept(&c), Some(1));
}

/// An address's facts a fallback answered are named as its and never kept, so a cached summary
/// is always the first source's ("Verify facts" excludes the source that answered).
#[tokio::test]
async fn a_fallback_s_address_facts_are_named_and_not_kept() {
    let both = |first_down: bool| {
        let source = |name, fee, down: bool| -> Box<dyn AccountProvider> {
            Box::new(Source { name, fee, down })
        };
        CachedAccount::new(
            ct_providers::FallbackAccount::new(vec![
                source("first", 1, first_down),
                source("second", 2, false),
            ]),
            Store::open_in_memory().unwrap(),
            CachePolicy::default(),
        )
    };
    let kept = |c: &CachedAccount<ct_providers::FallbackAccount>| {
        c.store
            .get_acct_summary("ethereum@first", ADDR)
            .unwrap()
            .map(|r| r.value.tx_count)
    };
    let c = both(true);
    let (s, by) = c.account_sourced(&addr(ADDR)).await.unwrap();
    assert_eq!((s.tx_count, by.as_str()), (2, "second"));
    assert_eq!(kept(&c), None);
    let c = both(false);
    let (s, by) = c.account_sourced(&addr(ADDR)).await.unwrap();
    assert_eq!((s.tx_count, by.as_str()), (1, "first"));
    assert_eq!(kept(&c), Some(1));
    // Served from the cache: named as the source asked first, whose answer it is.
    let (_, by) = c.account_sourced(&addr(ADDR)).await.unwrap();
    assert_eq!(by, "first");
    assert_eq!(c.account_source(), "first");
}

#[tokio::test]
async fn payments_between_two_times_are_asked_every_time() {
    let c = cached(Fake::default(), LONG);
    let asked = PaymentsAsked {
        address: addr(ADDR),
        side: Side::In,
        other: None,
        coins: vec![None],
        from: 1,
        to: 2,
    };
    for _ in 0..2 {
        let list = c.payments_between(&asked).await.unwrap();
        assert_eq!(
            (list.payments[0].block_height, list.complete),
            (Some(7), true)
        );
    }
    assert_eq!(count(&c.inner.calls.between), 2);
}
