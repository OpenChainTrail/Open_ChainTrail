use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use ct_core::{Address, HistoryPage, TransferKind};

use super::*;
use crate::account::{AccountProvider, FallbackAccount};
use crate::alchemy::{ALCHEMY_HOST, ALCHEMY_URL};
use crate::fixtures::Fixtures;

const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
/// A wallet first used after January 2024, with ether and tokens, one of them made to look like USDC.
const YOUNG: &str = "0x6a0e6639dfe6a34227572f8e841bd878359600fe";
/// A wallet a contract paid in the block Blockscout never read.
const IN_UNREAD_BLOCK: &str = "0x292dea87c43b48d11cba5bb29fb167db20f76bb1";
/// A wallet in use since 2023, and after January 2024.
const OLD: &str = "0x6462149ea1322246a0a0d92cadcea01b36fb30f9";

fn eth(a: &str) -> Address {
    Address::parse(Chain::Ethereum, a).unwrap()
}

fn saved(set: &str) -> Alchemy {
    reader(Arc::new(Fixtures::new("blockscout", set)), || true)
}

/// Alchemy's answers to the same questions.
fn alchemy(set: &str) -> Alchemy {
    let key = std::env::var("CT_ALCHEMY_KEY").unwrap_or_else(|_| "TESTKEY".into());
    Alchemy::with_transport(
        ALCHEMY_HOST,
        ALCHEMY_URL,
        Arc::new(move || Some(key.clone())),
        Arc::new(Fixtures::new("alchemy", set)),
    )
    .unpaced()
}

/// What a page says, without how far it read or where it goes on.
fn said(p: HistoryPage) -> HistoryPage {
    assert!(p.next.is_none(), "{:?}", p.next);
    HistoryPage {
        complete_to: None,
        ..p
    }
}

#[tokio::test]
async fn a_wallet_used_since_2024_reads_the_same_as_from_alchemy() {
    let (b, a) = (saved("young"), alchemy("blockscout_young"));
    let wallet = eth(YOUNG);
    for token in [None, Some(eth(USDT)), Some(eth(evm::WETH))] {
        let (x, y) = (
            said(b.history(&wallet, token.as_ref(), None).await.unwrap()),
            said(a.history(&wallet, token.as_ref(), None).await.unwrap()),
        );
        assert_eq!(x, y);
        assert_eq!(x.transfers.is_empty(), token == Some(eth(evm::WETH)));
    }
    assert_eq!(
        b.account(&wallet).await.unwrap(),
        a.account(&wallet).await.unwrap()
    );
    let recent = said(b.recent(&wallet, None).await.unwrap());
    assert_eq!(recent, said(a.recent(&wallet, None).await.unwrap()));
    for t in &recent.transfers[..2] {
        assert_eq!(
            b.tx(&t.tx_hash).await.unwrap(),
            a.tx(&t.tx_hash).await.unwrap()
        );
    }
    assert_eq!(b.history_source(), BLOCKSCOUT_HOST);
}

#[tokio::test]
async fn the_block_blockscout_never_read_is_filled_in() {
    let b = saved("unread_block");
    let page = said(b.history(&eth(IN_UNREAD_BLOCK), None, None).await.unwrap());
    let there: Vec<_> = page
        .transfers
        .iter()
        .filter(|t| t.block_height == UNREAD_BLOCK && t.kind == TransferKind::Internal)
        .collect();
    assert_eq!(there.len(), 1);
    assert_eq!(there[0].time, UNREAD_TIME);
    let a = alchemy("blockscout_unread_block");
    let same = said(a.history(&eth(IN_UNREAD_BLOCK), None, None).await.unwrap());
    assert_eq!(page, same);
}

#[test]
fn the_list_of_that_block_is_whole() {
    let all = unread_block(None);
    assert_eq!(all.len(), 51);
    let places: BTreeSet<_> = all.iter().map(|p| (&p.hash, &p.place)).collect();
    assert_eq!(places.len(), 51);
    assert!(all.iter().all(|p| !p.is_zero() && p.to.is_some()));
    assert_eq!(iso(UNREAD_TIME), "2025-09-19T14:02:35Z");
}

#[tokio::test]
async fn a_wallet_used_before_2024_is_refused_and_says_why() {
    let b = saved("old");
    for token in [None, Some(eth(USDT))] {
        let e = b
            .history(&eth(OLD), token.as_ref(), None)
            .await
            .unwrap_err();
        assert!(matches!(e, ProviderError::BeforeBackup(_)), "{e}");
        assert_eq!(e.to_string(), ONLY_SINCE_2024);
    }
}

type Say = Box<dyn Fn(&str, &Value) -> Value + Send + Sync>;

/// A service made up for a test: `lists` answers by action and url, `node` by method and parameters.
struct Scripted {
    lists: Box<dyn Fn(&str) -> Value + Send + Sync>,
    node: Say,
    asked: AtomicUsize,
}

#[async_trait]
impl Transport for Scripted {
    async fn get_text(&self, _: &str, url: &str) -> Result<String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok((self.lists)(url).to_string())
    }
    async fn post_json_text(&self, _: &str, _: &str, body: &str) -> Result<String> {
        let calls: Vec<Value> = serde_json::from_str(body).unwrap();
        assert!(calls.len() <= BATCH);
        let one = |c: &Value| json!({"id": c["id"], "result": (self.node)(c["method"].as_str().unwrap(), &c["params"])});
        Ok(Value::Array(calls.iter().map(one).collect()).to_string())
    }
}

const ME: &str = "0x1111111111111111111111111111111111111111";
const OTHER: &str = "0x2222222222222222222222222222222222222222";

fn hash(n: u64) -> String {
    format!("0x{n:064x}")
}

fn call(block: u64, n: u64, kind: &str) -> Value {
    json!({"blockNumber": block.to_string(), "timeStamp": "1710000000", "transactionHash": hash(n),
           "index": "3", "callType": kind, "type": "call", "isError": "0", "value": "7",
           "from": OTHER, "to": ME, "contractAddress": ""})
}

fn of_url(url: &str, name: &str) -> String {
    url.split('&')
        .find_map(|p| p.strip_prefix(&format!("{name}=")))
        .unwrap_or_default()
        .to_string()
}

fn none() -> Value {
    json!({"status": "0", "message": "No internal transactions found", "result": []})
}

/// The service with `rows` in its list of payments by contracts, every wallet new; the receipt of
/// transaction 2 says it failed.
fn scripted(rows: Vec<Value>, unread: bool) -> Arc<Scripted> {
    let lists = move |url: &str| {
        let (low, high): (u64, u64) = (
            of_url(url, "startblock").parse().unwrap(),
            of_url(url, "endblock").parse().unwrap(),
        );
        if of_url(url, "action") != "txlistinternal" {
            return none();
        }
        let most: usize = of_url(url, "offset").parse().unwrap();
        let mut rows: Vec<Value> = rows
            .iter()
            .filter(|r| (low..=high).contains(&number(r, "blockNumber").unwrap()))
            .cloned()
            .collect();
        if of_url(url, "sort") == "desc" {
            rows.reverse();
        }
        rows.truncate(most);
        match (unread, rows.is_empty()) {
            (true, _) => json!({"status": "2", "result": rows, "message":
                "Some internal transactions within this block range have not yet been processed"}),
            (_, true) => none(),
            _ => json!({"status": "1", "message": "OK", "result": rows}),
        }
    };
    let blocks: BTreeMap<String, u64> = (0..5_000).map(|n| (hash(n), 19_000_000 + n)).collect();
    let node = move |method: &str, params: &Value| match method {
        "eth_blockNumber" => json!("0x1400000"),
        "eth_getTransactionReceipt" => {
            let h = params[0].as_str().unwrap();
            let status = if h == hash(2) { "0x0" } else { "0x1" };
            json!({"blockNumber": format!("0x{:x}", blocks[h]), "status": status})
        }
        _ => json!("0x0"),
    };
    Arc::new(Scripted {
        lists: Box::new(lists),
        node: Box::new(node),
        asked: AtomicUsize::new(0),
    })
}

fn question(order: &str, rows: usize, key: Option<&str>) -> Value {
    let mut q = json!({"category": ["internal"], "toAddress": ME, "order": order, "fromBlock": "0x0",
        "toBlock": "latest", "maxCount": format!("0x{rows:x}"), "excludeZeroValue": true, "withMetadata": true});
    if let Some(k) = key {
        q["pageKey"] = json!(k);
    }
    q
}

#[tokio::test]
async fn only_calls_that_moved_ether_in_a_transaction_that_succeeded_count() {
    let rows = vec![
        call(19_000_001, 1, "call"),
        call(19_000_002, 2, "call"),
        call(19_000_003, 3, "delegatecall"),
        call(19_000_004, 4, "callcode"),
        call(19_000_005, 5, "call"),
    ];
    let b = Blockscout::new(scripted(rows, false));
    let v = b.transfers(&question("asc", 100, None)).await.unwrap();
    let got: Vec<&str> = v["transfers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["hash"].as_str().unwrap())
        .collect();
    assert_eq!(got, [hash(1), hash(5)]);
    assert!(v.get("pageKey").is_none());
}

#[tokio::test]
async fn a_block_not_read_yet_is_an_error_not_an_empty_list() {
    let b = Blockscout::new(scripted(Vec::new(), true));
    let e = b.transfers(&question("asc", 100, None)).await.unwrap_err();
    assert!(matches!(e, ProviderError::Unavailable { .. }), "{e}");
}

/// 2,500 payments, more than one answer of the service holds, in both orders and with page keys.
#[tokio::test]
async fn long_lists_are_read_whole() {
    let rows: Vec<Value> = (3..2_503)
        .map(|n| call(19_000_000 + n, n, "call"))
        .collect();
    for order in ["asc", "desc"] {
        let t = scripted(rows.clone(), false);
        let b = Blockscout::new(t.clone());
        let (mut got, mut key) = (Vec::new(), None::<String>);
        loop {
            let v = b
                .transfers(&question(order, 400, key.as_deref()))
                .await
                .unwrap();
            let page = v["transfers"].as_array().unwrap().clone();
            assert!(page.len() <= 400 && !page.is_empty());
            got.extend(page.iter().map(|r| hex_u64(&r["blockNum"]).unwrap()));
            key = v["pageKey"].as_str().map(str::to_string);
            if key.is_none() {
                break;
            }
        }
        if order == "desc" {
            got.reverse();
        }
        assert!(got.iter().copied().eq(19_000_003..19_002_503), "{order}");
        // Every stretch was asked for once, whatever the page.
        assert!(t.asked.load(Ordering::SeqCst) < 12);
    }
}

#[test]
fn amounts_of_any_length_are_read() {
    assert_eq!(decimal("0x0").unwrap(), "0");
    assert_eq!(decimal("0x00ff").unwrap(), "255");
    assert_eq!(
        decimal(&format!("0x{}", "f".repeat(64))).unwrap(),
        "115792089237316195423570985008687907853269984665640564039457584007913129639935"
    );
    assert!(decimal("zz").is_none());
}

/// Alchemy, refused by its host.
struct Refused;

#[async_trait]
impl Transport for Refused {
    async fn get_text(&self, name: &str, _: &str) -> Result<String> {
        Err(ProviderError::Unsupported(name.into()))
    }
    async fn post_json_text_bearer(&self, name: &str, _: &str, _: &str, _: &str) -> Result<String> {
        Err(ProviderError::RateLimited(name.into()))
    }
}

fn with_backup(set: &str, keyed: bool) -> FallbackAccount {
    let key = Arc::new(|| Some("TESTKEY".to_string()));
    let a = Alchemy::with_transport(ALCHEMY_HOST, ALCHEMY_URL, key, Arc::new(Refused)).unpaced();
    let b = reader(Arc::new(Fixtures::new("blockscout", set)), move || keyed);
    FallbackAccount::new(vec![Box::new(a), Box::new(b)])
}

#[tokio::test]
async fn it_answers_while_alchemy_does_not() {
    let p = with_backup("young", true);
    let (page, source) = p.history_sourced(&eth(YOUNG), None, None).await.unwrap();
    assert!(!page.transfers.is_empty());
    assert_eq!(source, BLOCKSCOUT_HOST);
    assert_eq!(p.history_source(), ALCHEMY_HOST);
    // What a trace reads through passes the name on.
    let stop = std::sync::atomic::AtomicBool::new(false);
    let s = crate::account::Stoppable::new(&p, &stop);
    let ahead = crate::account_ahead::AccountReadAhead::new(&s);
    let (_, source) = ahead
        .history_sourced(&eth(YOUNG), None, None)
        .await
        .unwrap();
    assert_eq!(source, BLOCKSCOUT_HOST);
    // Older payments: said, also while Alchemy is passed over for a minute.
    let p = with_backup("old", true);
    for _ in 0..2 {
        let e = p.history(&eth(OLD), None, None).await.unwrap_err();
        assert_eq!(e.to_string(), ONLY_SINCE_2024);
    }
    // Without a key for it, everything is as if it were not there.
    let p = with_backup("young", false);
    for _ in 0..2 {
        let e = p.history(&eth(YOUNG), None, None).await.unwrap_err();
        assert!(
            matches!(&e, ProviderError::RateLimited(s) if s == ALCHEMY_HOST),
            "{e}"
        );
    }
}

/// A history Alchemy began is gone on with from the block its cursor names, and not the other way round.
#[tokio::test]
async fn a_history_alchemy_began_goes_on() {
    let b = saved("young");
    let whole = said(
        b.history(&eth(YOUNG), Some(&eth(USDT)), None)
            .await
            .unwrap(),
    );
    let second = whole.transfers[1].block_height;
    let b = saved("goes_on");
    let rest = b
        .history(
            &eth(YOUNG),
            Some(&eth(USDT)),
            Some(&format!("al1:a:{second}")),
        )
        .await
        .unwrap();
    assert_eq!(rest.transfers, whole.transfers[1..]);
    let e = alchemy("blockscout_young")
        .history(&eth(YOUNG), None, Some("bs2:a:20000000"))
        .await
        .unwrap_err();
    assert!(matches!(e, ProviderError::Unsupported(_)), "{e}");
}

#[test]
fn keys_by_their_shape() {
    assert!(is_blockscout_key("proapi_not-a-real-key"));
    assert!(!is_blockscout_key("not a key at all"));
    assert!(!is_blockscout_key("short"));
}
