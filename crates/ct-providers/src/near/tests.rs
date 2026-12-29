//! The saved answers are the index's own of 24 December 2026, cut down to the fields the reader
//! reads (`tests/fixtures/near/README.md`): real payments into the service, one set each.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use async_trait::async_trait;
use ct_core::{Address, Chain};

use super::*;
use crate::fixtures::{Altered, Fixtures};

static ETH: LazyLock<Asset> = LazyLock::new(|| Asset::native(Chain::Ethereum));
static BTC: LazyLock<Asset> = LazyLock::new(|| Asset::native(Chain::Bitcoin));
static USDT: LazyLock<Asset> = LazyLock::new(|| {
    let c = Address::parse(
        Chain::Ethereum,
        "0xdac17f958d2ee523a2206206994597c13d831ec7",
    );
    Asset::token(Chain::Ethereum, c.unwrap(), "USDT", 6)
});

fn payment<'a>(id: &'a str, coin: &'a Asset, amount: u128, at: u64) -> IntentsPayment<'a> {
    IntentsPayment {
        id,
        coin,
        amount,
        at,
    }
}

async fn found(set: &str, p: &IntentsPayment<'_>) -> IntentsFound {
    let ledger = NearLedger::with_transport(Arc::new(Fixtures::new("near", set)));
    ledger.record(p).await.unwrap()
}

async fn record(set: &str, p: IntentsPayment<'_>) -> IntentsRecord {
    match found(set, &p).await {
        IntentsFound::Recorded(r) => *r,
        other => panic!("{set}: {other:?}"),
    }
}

/// The one payment out of a payment that is over.
fn only_out(r: IntentsRecord) -> IntentsOut {
    match r.way {
        IntentsWay::Followed {
            mut outs,
            inside,
            pending: false,
        } if outs.len() == 1 && inside.is_empty() => outs.remove(0),
        other => panic!("{other:?}"),
    }
}

fn on(code: &str, address: &str) -> IntentsTo {
    IntentsTo::Chain {
        code: code.into(),
        address: address.into(),
    }
}

#[tokio::test]
async fn usdt_paid_in_on_ethereum_and_out_on_tron() {
    let id = "0xe82da1bd1b72ad1ff21ad61baa417db2606bf3e28b10059d149d2236adf24875";
    let r = record("to_tron", payment(id, &USDT, 720_183_388, 1_797_422_531)).await;
    assert_eq!(r.credit.tx, "HrcHv8Exhc6AkDpM67hFNJJFrjt37WmwYKTyiSUne5jz");
    assert_eq!(r.credit.at, 1_797_422_595);
    let out = only_out(r);
    assert_eq!(out.tx, "3hRtRjr5C2SvkY5mLnPbVbRxczMWFqLkURJcuq8a7Ai3");
    assert_eq!((out.at, out.amount), (1_797_422_610, 719_348_028));
    assert_eq!(out.decimals, Some(6));
    assert_eq!(out.to, on("tron", "TPngVF5XQuUYRgKe2pSwK4mkvWAbuEywt3"));
    assert_eq!(out.paid_by, None);
}

#[tokio::test]
#[ignore = "live: asks FastNEAR's index"]
async fn live_the_index_still_answers_as_saved() {
    let id = "0xe82da1bd1b72ad1ff21ad61baa417db2606bf3e28b10059d149d2236adf24875";
    let p = payment(id, &USDT, 720_183_388, 1_797_422_531);
    let live = NearLedger::new(crate::default_http_client().unwrap());
    let IntentsFound::Recorded(now) = live.record(&p).await.unwrap() else {
        panic!("no record")
    };
    assert_eq!(*now, record("to_tron", p).await);
}

#[tokio::test]
async fn a_payout_on_bitcoin_is_named_by_its_transaction() {
    let id = "0xd983b3c8ee6a5a258937f9593e6894879594a3b1d8d4b72562047513ed025328";
    let r = record("to_bitcoin", payment(id, &USDT, 90_000_000, 1_797_422_495)).await;
    let out = only_out(r);
    assert_eq!(out.token, "nep141:nbtc.bridge.near");
    assert_eq!((out.amount, out.decimals), (203_367, Some(8)));
    let to = "bc1q4h5wrr7thjpgfcvz58rktmsvaqn2kra2fqywd5";
    assert_eq!(out.to, on("btc", to));
    assert_eq!(
        out.paid_by.as_deref(),
        Some("2a85569f51c4f693c4646cab2b54835f18a17e5951e59691b6a588e040a21448")
    );
}

#[tokio::test]
async fn a_payment_given_back_leaves_in_its_own_coin() {
    let id = "0x2af9dd6ddc4cc89979a5bcfdf146cd063a30ad4206e0f11b23b41db63a23843d";
    let r = record("given_back", payment(id, &USDT, 9_000_000, 1_797_422_555)).await;
    let paid = r.credit.token.clone();
    let out = only_out(r);
    // Three hours later, whole.
    assert_eq!((out.at, out.amount), (1_797_433_270, 9_000_000));
    assert_eq!(out.token, paid);
    let to = "0xd7a5da7610bcc2cdca4ac7eff5298564f6935ffa";
    assert_eq!(out.to, on("eth", to));
}

#[tokio::test]
async fn bitcoin_is_found_by_its_output_and_a_bridges_fee_is_no_payout() {
    let id = "0e302398c0f2f22e2bafdcf362325fd96d859e37bf40a512c5aafd95cdbd8047@0";
    let r = record("from_bitcoin", payment(id, &BTC, 20_000, 1_797_421_574)).await;
    let out = only_out(r);
    assert_eq!(out.token, "nep141:sol.omft.near");
    assert_eq!((out.amount, out.decimals), (157_256_590, Some(9)));
    let to = "AJAfrG9GEcrEFEcgbSLzRevVEmkqySV4KPQVmxQgnBmc";
    assert_eq!(out.to, on("sol", to));
}

const ONE_ETHER: &str = "0xecd648fe3e0591487cbda32f810b4d26f92b1f80ea63aeb30ee7275dae216ed0";

/// A payment of 1 ETH in February 2025, the only one of that size or more in its day.
fn one_ether(id: &str) -> IntentsPayment<'_> {
    payment(id, &ETH, 1_000_000_000_000_000_000, 1_738_384_859)
}

#[tokio::test]
async fn payments_of_2025_in_the_forms_the_ledger_had_then() {
    // October: the swap and the withdrawal in one transaction, through the other bridge.
    let id = "0x3fabe8392b50acdcb0c8ea27a1d30f5bb6c324e9b1c0e8d5b96f7e67e0920af4";
    let p = payment(id, &ETH, 13_283_217_609_873_194, 1_760_486_710);
    let out = only_out(record("october_2025", p).await);
    assert_eq!(out.token, "nep245:v2_1.omni.hot.tg:56_11111111111111111111");
    let IntentsTo::Chain { code, address } = &out.to else {
        panic!("{out:?}")
    };
    assert_eq!(code, "bnb");
    assert!(
        Address::parse(Chain::Ethereum, address).is_ok(),
        "{address}"
    );
    // February: a customer's own account, and a recipient only the coin's contract states.
    let r = record("february_2025", one_ether(ONE_ETHER)).await;
    let account = "0x26805b6b3d54c39eae37acea769ac6f59b33b70c";
    assert_eq!(r.credit.account, account);
    let out = only_out(r);
    assert_eq!(out.amount, 14_190_747_986);
    let to = "9BGJYuoYGQD1eq6QRHm9ZWcjttjBPDdYEfFuVnLVdpok";
    assert_eq!(out.to, on("sol", to));
}

#[tokio::test]
async fn an_account_that_gathers_other_money_ends_the_trail() {
    // An app's one account for all its customers: the payment is moved there and not followed.
    let id = "ce4c1dbba71f1e84f5598b863c8a7bb520ea48e909f99346b58b90245812fc5c@0";
    let r = record("gathered", payment(id, &BTC, 142_453_000, 1_797_421_569)).await;
    let hub = "d0b3a1f97d986501b08dcd254907e851266b84d594eaaedf520ce5f99327d3b3";
    assert_eq!(
        r.way,
        IntentsWay::Followed {
            outs: vec![],
            inside: vec![hub.into()],
            pending: false
        }
    );
    // A customer's own account that held some of the coin already.
    let id = "0x9e30b118d5fca2cd3cb2240dd6309c4299f5ab7ae3d5784912352f15456b5c9e";
    let p = payment(id, &ETH, 15_000_000_000_000_000, 1_738_481_915);
    let r = record("own_account", p).await;
    assert_eq!(r.credit.account, "hoangvietanh.near");
    assert_eq!(r.way, IntentsWay::Mixed);
    // Taken out at once to its own account on NEAR, asked of the contract directly.
    let id = "a8e2137a83033d8b7c22f146d489adf744a637ac05c13c61212b05c4daf56636@0";
    let r = record("to_near", payment(id, &BTC, 24_997_752, 1_797_421_587)).await;
    let account = r.credit.account.clone();
    let out = only_out(r);
    assert_eq!(out.to, IntentsTo::Near(account));
    assert_eq!((out.amount, out.paid_by), (24_997_752, None));
}

/// How a test changes an answer.
type Change = fn(&mut Value);

/// [`ONE_ETHER`] read through answers changed by `alter`.
async fn altered(
    part: &'static str,
    alter: impl Fn(&mut Value) + Send + Sync + 'static,
) -> Result<IntentsFound> {
    let inner = Fixtures::new("near", "february_2025");
    let ledger = NearLedger::with_transport(Arc::new(Altered { inner, part, alter }));
    ledger.record(&one_ether(ONE_ETHER)).await
}

/// Changes every step of the transactions in an answer.
fn steps(v: &mut Value, change: impl Fn(&mut Value)) {
    for t in v["transactions"].as_array_mut().unwrap() {
        let receipts = t["receipts"].as_array_mut().unwrap();
        receipts.iter_mut().for_each(&change);
    }
}

/// Replaces `old` in every log of the transactions in an answer.
fn in_logs(v: &mut Value, old: &str, new: &str) {
    steps(v, |r| {
        let logs = &mut r["execution_outcome"]["outcome"]["logs"];
        for l in logs.as_array_mut().unwrap() {
            *l = json!(l.as_str().unwrap().replace(old, new));
        }
    });
}

#[tokio::test]
async fn a_credit_counts_only_as_the_bridge_itself_wrote_it() {
    let found = altered(NEAR_TX_HOST, |_| ()).await.unwrap();
    assert!(matches!(found, IntentsFound::Recorded(_)));
    // Each change is a record a stranger could write in a transaction of their own, or a step
    // that failed or has not run.
    let forged: [(&str, Change); 6] = [
        ("another owner of the coin passed it on", |v| {
            let (old, new) = (r#""old_owner_id":"omft"#, r#""old_owner_id":"x"#);
            in_logs(v, old, new);
        }),
        ("passed on to another contract", |v| {
            let (old, new) = (r#""new_owner_id":"intents"#, r#""new_owner_id":"x"#);
            in_logs(v, old, new);
        }),
        ("the note names another payment", |v| {
            in_logs(v, "0xecd648fe3e05", "0xecd648fe3e06");
        }),
        ("another contract wrote it", |v| {
            steps(v, |r| r["receipt"]["receiver_id"] = json!("x.near"));
        }),
        ("the step failed", |v| {
            steps(v, |r| {
                r["execution_outcome"]["outcome"]["status"] = json!({"Failure": ""});
            });
        }),
        ("the step has not run", |v| {
            steps(v, |r| {
                r.as_object_mut().unwrap().remove("execution_outcome");
            });
        }),
    ];
    for (what, change) in forged {
        let answer = altered(NEAR_TX_HOST, change).await.unwrap();
        assert_eq!(answer, IntentsFound::NotCredited, "{what}");
    }
    // One transaction paid two deposit addresses the same amount: two credits name it.
    let twice = altered(NEAR_TX_HOST, |v| {
        steps(v, |r| {
            let logs = &mut r["execution_outcome"]["outcome"]["logs"];
            let logs = logs.as_array_mut().unwrap();
            let mint = logs
                .iter()
                .find(|l| l.as_str().unwrap().contains("mt_mint"));
            logs.extend(mint.cloned());
        });
    });
    assert_eq!(twice.await.unwrap(), IntentsFound::Unclear(TWO_CREDITS));
}

/// [`ONE_ETHER`] with the ledger's page of credits filled up by others, and a second credit that
/// names it on the page after, as many seconds before the first as said.
struct NextPage {
    inner: Fixtures,
    apart: u64,
    pages: AtomicUsize,
}

#[async_trait]
impl Transport for NextPage {
    async fn get_text(&self, _: &str, _: &str) -> Result<String> {
        unreachable!("only posts")
    }
    async fn post_json_text(&self, name: &str, url: &str, body: &str) -> Result<String> {
        let mut asked: Value = serde_json::from_str(body).unwrap();
        let credits = asked["account_id"] == json!(INTENTS);
        let next = asked["resume_token"].as_str() == Some("next");
        let second = asked["tx_hashes"] == json!(["SECOND"]);
        if next {
            asked.as_object_mut().unwrap().remove("resume_token");
        }
        if second {
            asked["tx_hashes"] = json!([self.first().await]);
        }
        let asked = asked.to_string();
        let answer = self.inner.post_json_text(name, url, &asked).await?;
        let mut v: Value = serde_json::from_str(&answer).unwrap();
        if second {
            v["transactions"][0]["transaction"]["hash"] = json!("SECOND");
        }
        if credits {
            self.pages.fetch_add(1, Ordering::SeqCst);
            let row = v["transfers"][0].clone();
            let at: u64 = row["block_timestamp"].as_str().unwrap().parse().unwrap();
            let at = json!((at - self.apart * 1_000_000_000).to_string());
            let mut other = row.clone();
            other["block_timestamp"] = at.clone();
            if next {
                other["transaction_id"] = json!("SECOND");
                v["transfers"] = json!([other]);
            } else {
                other["amount"] = json!("2000000000000000000");
                let mut rows = vec![other; PAGE_ROWS];
                rows[0] = row;
                v = json!({"transfers": rows, "resume_token": "next"});
            }
        }
        Ok(v.to_string())
    }
}

impl NextPage {
    /// The name of the ledger's transaction that credits the payment.
    async fn first(&self) -> String {
        match found("february_2025", &one_ether(ONE_ETHER)).await {
            IntentsFound::Recorded(r) => r.credit.tx,
            other => panic!("{other:?}"),
        }
    }
}

#[tokio::test]
async fn a_second_equal_credit_on_the_next_page_is_seen() {
    let read = |apart| async move {
        let inner = Fixtures::new("near", "february_2025");
        let pages = AtomicUsize::new(0);
        let answers = Arc::new(NextPage {
            inner,
            apart,
            pages,
        });
        let ledger = NearLedger::with_transport(answers.clone());
        let said = ledger.record(&one_ether(ONE_ETHER)).await.unwrap();
        (said, answers.pages.load(Ordering::SeqCst))
    };
    let (said, pages) = read(5).await;
    assert_eq!((said, pages), (IntentsFound::Unclear(TWO_CREDITS), 2));
    // A page that ends long before the credit leaves no room for its twin: nothing more is asked.
    let (said, pages) = read(TWIN_WITHIN_SECS + 1).await;
    assert!(matches!(said, IntentsFound::Recorded(_)), "{said:?}");
    assert_eq!(pages, 1);
}

#[tokio::test]
async fn answers_that_were_not_asked_for_are_refused() {
    let refused: [(&str, &str, Change); 5] = [
        ("another account's rows", NEAR_TRANSFERS_HOST, |v| {
            v["transfers"][0]["account_id"] = json!("someone.near");
        }),
        ("a transaction left out", NEAR_TX_HOST, |v| {
            v["transactions"] = json!([]);
        }),
        ("another transaction", NEAR_TX_HOST, |v| {
            v["transactions"][0]["transaction"]["hash"] = json!("another");
        }),
        ("a name no account can have", NEAR_TX_HOST, |v| {
            in_logs(v, r#""owner_id":"0x268"#, r#""owner_id":"0 268"#);
        }),
        // The account's own movements do not hold the payment the credit names.
        ("movements of other amounts", NEAR_TRANSFERS_HOST, |v| {
            for r in v["transfers"].as_array_mut().unwrap() {
                if r["asset_id"] == "nep245:intents.near:nep141:eth.omft.near" {
                    r["amount"] = json!("1");
                }
            }
        }),
    ];
    for (what, host, change) in refused {
        let answer = altered(host, change).await;
        let bad = matches!(answer, Err(ProviderError::BadResponse { .. }));
        assert!(bad, "{what}: {answer:?}");
    }
}

/// Pages of made-up credits, each full and with more to come.
struct Endless(AtomicUsize);

#[async_trait]
impl Transport for Endless {
    async fn get_text(&self, _: &str, _: &str) -> Result<String> {
        unreachable!("only posts")
    }
    async fn post_json_text(&self, _: &str, url: &str, body: &str) -> Result<String> {
        let body: Value = serde_json::from_str(body).unwrap();
        assert!(url.contains(NEAR_TRANSFERS_HOST), "{url}");
        let page = self.0.fetch_add(1, Ordering::SeqCst);
        assert_eq!(body["resume_token"].is_null(), page == 0);
        let row = json!({
            "block_timestamp": "1738384905111736630", "transaction_id": "T",
            "account_id": INTENTS, "asset_id": "nep141:eth.omft.near", "amount": "8",
            "other_account_id": BRIDGE, "start_of_block_balance": "0", "human_amount": 0.0,
        });
        let rows = vec![row; PAGE_ROWS];
        Ok(json!({"transfers": rows, "resume_token": page.to_string()}).to_string())
    }
}

#[tokio::test]
async fn a_payment_not_credited_and_one_among_too_many() {
    // The same day and amount, asked about under another id.
    let id = "0x1111111111111111111111111111111111111111111111111111111111111111";
    let other = found("february_2025", &one_ether(id)).await;
    assert_eq!(other, IntentsFound::NotCredited);
    let endless = Arc::new(Endless(AtomicUsize::new(0)));
    let ledger = NearLedger::with_transport(endless.clone());
    let small = IntentsPayment {
        amount: 7,
        ..one_ether(id)
    };
    let answer = ledger.record(&small).await.unwrap();
    assert_eq!(answer, IntentsFound::Unclear(TOO_MANY));
    assert_eq!(endless.0.load(Ordering::SeqCst), CREDIT_PAGES);
    // A coin the service does not take is asked about nowhere, and a wrong id is refused.
    let op = Asset::native(Chain::Optimism);
    let none = IntentsPayment {
        coin: &op,
        ..one_ether(id)
    };
    assert_eq!(
        ledger.record(&none).await.unwrap(),
        IntentsFound::NotCredited
    );
    let long = format!("{}@x", "1".repeat(64));
    for id in ["", "0x12", "abc@1", &long] {
        let bad = ledger.record(&one_ether(id)).await;
        assert!(matches!(bad, Err(ProviderError::InvalidInput(_))), "{id}");
    }
    assert_eq!(endless.0.load(Ordering::SeqCst), CREDIT_PAGES);
}

#[test]
fn two_equal_withdrawals_of_one_transaction_keep_their_own_recipients() {
    let paid = |to: &str| Event {
        contract: INTENTS.into(),
        name: "dip4 ft_withdraw".into(),
        data: json!({"account_id": "a", "token": "eth.omft.near", "receiver_id": "eth.omft.near",
            "amount": "5", "memo": format!("WITHDRAW_TO:{to}")}),
    };
    let events = [paid("0x1"), paid("0x2")];
    let m = IntentsMove {
        tx: "t".into(),
        at: 0,
        token: "nep141:eth.omft.near".into(),
        amount: 5,
        incoming: false,
        other: None,
        held_before: 10,
        decimals: None,
    };
    assert_eq!(paid_to(&events, "a", &m, 0), Some(on("eth", "0x1")));
    assert_eq!(paid_to(&events, "a", &m, 1), Some(on("eth", "0x2")));
    // A third would be one without a record; another account's records are not this one's.
    assert_eq!(paid_to(&events, "a", &m, 2), Some(IntentsTo::Unread));
    assert_eq!(paid_to(&events, "b", &m, 0), Some(IntentsTo::Unread));
}

#[test]
fn decimals_come_from_the_amount_stated_twice() {
    assert_eq!(decimals(719_348_028, Some(719.348028)), Some(6));
    assert_eq!(decimals(203_367, Some(-0.00203367)), Some(8));
    let near = 4_586_503_215_236_117_485_084_900;
    assert_eq!(decimals(near, Some(4.586503215236117)), Some(24));
    assert_eq!(decimals(5, Some(5.0)), Some(0));
    // Amounts that do not fit each other, or no second amount, give none.
    for (raw, coins) in [
        (5, Some(0.7)),
        (0, Some(0.0)),
        (5, None),
        (5, Some(f64::NAN)),
    ] {
        assert_eq!(decimals(raw, coins), None, "{raw} {coins:?}");
    }
}

/// Paid to an address made for a payment, and lying there unspent on 24 December 2026.
const WAITING: &str = "f0ba067b81886d4c27976aa1ca4e95785b5f7a2886bf91c605bfebd32218c1e8@0";
/// A coin of the bridge's own change on the same day.
const CHANGE: &str = "648b1a89ec6521c9e0b3de3e89814ad6b108855872c463ad01d39917fff76eb1@1";
/// A coin paid in and spent eight days before.
const SPENT: &str = "0e81a89ea7e8ad7e1d7deb68d5e2060e978c8f40ea20c6b06d24165f2c52b0f3@0";

#[tokio::test]
async fn the_bridge_says_which_coins_lie_at_a_payments_address() {
    let ledger = NearLedger::with_transport(Arc::new(Fixtures::new("near", "waiting")));
    let asked = [WAITING, CHANGE, SPENT].map(str::to_string);
    let held = ledger.waiting(&asked).await.unwrap();
    assert_eq!(held, BTreeSet::from([WAITING.to_string()]));
    let alone = ledger.waiting(&asked[..1]).await.unwrap();
    assert_eq!(alone, held);
    // Nothing is asked for no coin, and a text that is no coin is refused before it is sent.
    assert!(ledger.waiting(&[]).await.unwrap().is_empty());
    let no_coin = ledger.waiting(&["a coin".to_string()]).await;
    assert!(matches!(no_coin, Err(ProviderError::InvalidInput(_))));
}

#[tokio::test]
async fn a_coin_that_still_waits_was_paid_out_long_ago() {
    // 0.01399 BTC of the morning of 24 December, unspent on Bitcoin hours later.
    let p = payment(WAITING, &BTC, 1_399_000, 1_798_126_411);
    let out = only_out(record("waiting", p).await);
    assert_eq!(out.to, on("tron", "TTDhEs5EzJQANFj5hixt6KYbnyN2YvRoxL"));
    assert_eq!((out.amount, out.decimals), (682_784_151, Some(6)));
}

#[tokio::test]
async fn an_answer_about_other_coins_is_refused() {
    let refused: [Change; 3] = [
        // Another coin than the ones asked about.
        |v| {
            let other = br#"{"00@0":{"path":"a"}}"#;
            v["result"]["result"] = json!(other.to_vec());
        },
        // The contract failed: a node says so inside its result.
        |v| v["result"] = json!({"error": "wasm execution failed"}),
        |v| v["result"]["result"] = json!([123, 34]),
    ];
    for change in refused {
        let inner = Fixtures::new("near", "waiting");
        let ledger = NearLedger::with_transport(Arc::new(Altered {
            inner,
            part: NEAR_RPC_HOST,
            alter: change,
        }));
        let answer = ledger
            .waiting(&[WAITING, CHANGE, SPENT].map(str::to_string))
            .await;
        let bad = matches!(answer, Err(ProviderError::BadResponse { .. }));
        assert!(bad, "{answer:?}");
    }
}
