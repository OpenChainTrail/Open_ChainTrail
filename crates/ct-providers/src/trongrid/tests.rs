use std::sync::Mutex;

use super::*;
use crate::fixtures::Fixtures;

/// An early (2018-2019) account: TRX in and out, TRX sent to a dice contract, a reverted
/// call, TRC-10 tokens (ignored), staking, USDT and other TRC-20 tokens.
const ACCOUNT: &str = "TWhM1wFtEbqMNXiffbhDFEmzuS7r4tGj2h";
const USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
/// A TRC-20 token whose list for `ACCOUNT` holds an Approval event between transfers.
const ANTE: &str = "TCN77KWWyUyi2A4Cu7vrh5dnmRyvUuME1E";
/// 10 USDT to `ACCOUNT` (Apr 2019).
const USDT_TX: &str = "1c0004bccd78c4be3b304ef5fd7824f9dea3a6a1340968f2fdbead864fa8e759";
/// 1,898.301 TRX to `ACCOUNT` (Dec 2018), 0.1 TRX bandwidth fee.
const TRX_TX: &str = "78b5e1044c72e378d248dcadffa42556543ed03f18b1c38cbd1f1afddbfc9a3c";
/// A reverted JustSwap call that still paid 0.1141 TRX (Sep 2020).
const FAILED_TX: &str = "fb01a0f0eee8352a12723a80a379b1a3a452ff000768b71d59f96704791b615f";
/// A JustSwap swap paying 62,460.416712 TRX out of the pair contract internally (Sep 2020).
const INTERNAL_TX: &str = "1d7e3bf1c6c2d7a3dd28f53bff1eed2d622e69b012942dc28c32ac439dd88757";

/// A JustSwap purchase of an exact amount of USDT (Sep 2020): 2,483.431581 TRX sent along with
/// the call, and what was too much of it paid back by the pair contract in the same transaction.
const BUY_TOKEN_TX: &str = "74fa6211ac5295dcd6efc68761617112514c7341ba515fc1fd19a8f211427718";

fn tron(a: &str) -> Address {
    Address::parse(Chain::Tron, a).unwrap()
}

fn api(set: &str) -> (TronGrid, Arc<Fixtures>) {
    let f = Arc::new(Fixtures::new("trongrid", set));
    let t = TronGrid::with_transport("api.trongrid.io", "https://api.trongrid.io", f.clone());
    (t, f)
}

async fn all_pages(t: &TronGrid, address: &Address, token: Option<&Address>) -> Vec<HistoryPage> {
    let mut pages = Vec::new();
    let mut cursor = None;
    loop {
        let page = t.history(address, token, cursor.as_deref()).await.unwrap();
        cursor = page.next.clone();
        pages.push(page);
        if cursor.is_none() || pages.len() >= 3 {
            return pages;
        }
    }
}

#[tokio::test]
async fn trx_history_first_pages() {
    let (t, _) = api("trx_history");
    let t = t.with_page_rows(50);
    let me = tron(ACCOUNT);
    let pages = all_pages(&t, &me, None).await;
    let page = &HistoryPage {
        unaddressed: Vec::new(),
        transfers: pages[..2]
            .iter()
            .flat_map(|p| p.transfers.clone())
            .collect(),
        fees: pages[..2].iter().flat_map(|p| p.fees.clone()).collect(),
        next: pages[1].next.clone(),
        unlisted: Vec::new(),
        complete_to: None,
    };
    // Pages end at block boundaries and continue after the last block.
    let last = page.transfers.iter().map(|t| t.time).max().unwrap();
    assert!(page.next.as_deref().unwrap().starts_with("tg1:a:"));
    let first_of_next = pages[2].transfers.iter().map(|t| t.time).min().unwrap();
    assert!(last < first_of_next);
    let heights: Vec<u64> = page.transfers.iter().map(|t| t.block_height).collect();
    assert!(heights.windows(2).all(|w| w[0] <= w[1]));
    assert!(
        page.transfers
            .iter()
            .all(|t| t.asset.is_native() && t.amount.raw > 0)
    );
    assert!(page.transfers.iter().all(|t| t.from == me || t.to == me));

    // The first movement: 1,898.301 TRX received in block 5251381.
    let first = &page.transfers[0];
    assert_eq!(first.tx_hash, TRX_TX);
    assert_eq!(first.block_height, 5_251_381);
    assert_eq!(first.amount, Amount::new(1_898_301_000, 6));
    assert_eq!(first.to, me);
    assert_eq!(first.kind, TransferKind::Native);
    assert_eq!(first.time, 1_545_806_358);
    // The sender paid that fee, not this account.
    assert!(!page.fees.iter().any(|f| f.tx_hash == TRX_TX));

    // 50 TRX sent to a dice contract as call value.
    let dice = page
        .transfers
        .iter()
        .find(|t| t.tx_hash.starts_with("243d0e385684"))
        .unwrap();
    assert_eq!(dice.from, me);
    assert_eq!(dice.amount.raw, 50_000_000);
    assert_eq!(dice.block_height, 5_251_564);

    // A reverted call moves nothing (its fee was covered by frozen energy: no fee either).
    assert!(
        !page
            .transfers
            .iter()
            .any(|t| t.tx_hash.starts_with("eac129dd1713"))
    );
    // TRC-10 transfers are not TRX.
    assert!(
        !page
            .transfers
            .iter()
            .any(|t| t.tx_hash.starts_with("aa34c6926b55"))
    );
    assert!(page.fees.iter().all(|f| f.payer == me && f.amount > 0));
}

#[tokio::test]
async fn usdt_history_with_block_heights() {
    let (t, f) = api("usdt_history");
    let t = t.with_page_rows(50);
    let me = tron(ACCOUNT);
    let usdt = tron(USDT);
    let pages = all_pages(&t, &me, Some(&usdt)).await;
    // The blocks are in the built-in list: nothing is asked but the payments.
    assert_eq!((pages.len(), f.requested("https://")), (1, 1));
    let page = &pages[0];
    assert!(page.fees.is_empty());
    let rows: Vec<(u64, String)> = page
        .transfers
        .iter()
        .map(|t| {
            let sign = if t.from == me { "-" } else { "+" };
            (t.block_height, format!("{sign}{}", t.amount))
        })
        .collect();
    let r = |b, a: &str| (b, a.to_string());
    assert_eq!(
        rows,
        vec![
            r(8_442_197, "+0.00001"),
            r(8_442_244, "-0.000001"),
            r(8_442_309, "-0.000007"),
            r(8_442_424, "+0.00001"),
            r(8_442_674, "-0.00001"),
            r(8_443_048, "+0.000001"),
            r(10_878_950, "-0.000003"),
            r(21_979_962, "+0.000243"),
        ]
    );
    assert_eq!(page.transfers[0].tx_hash, USDT_TX);
    assert!(page.transfers.iter().all(|t| t.asset.symbol == "USDT"
        && t.asset.decimals == 6
        && t.asset.contract.as_ref() == Some(&usdt)
        && t.kind == TransferKind::Token));
}

#[tokio::test]
async fn approval_events_are_not_transfers() {
    let (t, _) = api("ante_history");
    let t = t.with_page_rows(50);
    let me = tron(ACCOUNT);
    let ante = tron(ANTE);
    let page = &all_pages(&t, &me, Some(&ante)).await[0];
    // Eight Transfer events; the Approval among them is skipped.
    assert_eq!(page.transfers.len(), 8);
    assert!(
        !page
            .transfers
            .iter()
            .any(|t| t.tx_hash.starts_with("88dc8e9ec53e"))
    );
}

#[tokio::test]
async fn recent_activity_newest_first() {
    let (t, _) = api("recent");
    let me = tron(ACCOUNT);
    let page = t.recent(&me, None).await.unwrap();
    assert!(page.fees.is_empty());
    let heights: Vec<u64> = page.transfers.iter().map(|t| t.block_height).collect();
    assert!(heights.windows(2).all(|w| w[0] >= w[1]), "{heights:?}");
    assert!(page.transfers.iter().any(|t| t.kind == TransferKind::Token));
    let next = page.next.clone().unwrap();
    assert!(next.starts_with("tg1:d:"));
    let older = t.recent(&me, Some(&next)).await.unwrap();
    assert!(older.transfers[0].block_height < *heights.last().unwrap());
}

/// One way only, newest first, and no other token than those asked for.
#[tokio::test]
async fn the_newest_payments_one_way() {
    let (t, _) = api("newest_paid");
    let (me, usdt) = (tron(ACCOUNT), [tron(USDT)]);
    let out = t.newest_paid(&me, true, &usdt, 20, true).await.unwrap();
    let come = t.newest_paid(&me, false, &usdt, 20, true).await.unwrap();
    for list in [&out, &come] {
        assert!(!list.is_empty() && list.len() <= 20);
        assert!(list.windows(2).all(|w| w[0].when >= w[1].when));
        assert!(
            list.iter()
                .all(|p| p.raw > 0 && p.contract.as_ref() == Some(&usdt[0]))
        );
    }
    assert_ne!(out, come);
}

#[tokio::test]
async fn trx_transfer() {
    let (t, f) = api("tx_trx");
    let tx = t.tx(TRX_TX).await.unwrap();
    assert!(tx.success);
    assert_eq!(tx.chain, Chain::Tron);
    assert_eq!(tx.to, Some(tron(ACCOUNT)));
    assert_eq!(tx.fee, 100_000);
    assert_eq!(tx.transfers.len(), 1);
    assert_eq!(tx.transfers[0].amount.raw, 1_898_301_000);
    let b = tx.block.unwrap();
    assert_eq!(b.height, 5_251_381);
    assert_eq!(b.time, 1_545_806_358);
    // The block's id is in neither answer, and is not asked for on its own.
    assert_eq!(b.hash, "");
    assert_eq!((f.requested("/wallet/"), f.requested("getblock")), (2, 0));
}

#[tokio::test]
async fn a_block_time_the_info_lacks_is_the_header_s_and_never_1970() {
    use crate::fixtures::Altered;
    let reader = |part, alter: fn(&mut serde_json::Value)| {
        TronGrid::with_transport(
            "api.trongrid.io",
            "https://api.trongrid.io",
            Arc::new(Altered {
                inner: Fixtures::new("trongrid", "tx_trx"),
                part,
                alter,
            }),
        )
    };
    // The transaction's info without its block time: the block header states it.
    let t = reader("gettransactioninfobyid", |v| {
        v.as_object_mut().unwrap().remove("blockTimeStamp").unwrap();
    });
    assert_eq!(
        t.tx(TRX_TX).await.unwrap().block.unwrap().time,
        1_545_806_358
    );
    // Neither states it: an error, not a made-up time.
    let t = reader("/wallet/get", |v| {
        if let Some(o) = v.as_object_mut() {
            o.remove("blockTimeStamp");
        }
        if let Some(raw) = v.pointer_mut("/block_header/raw_data") {
            raw.as_object_mut().unwrap().remove("timestamp").unwrap();
        }
    });
    assert!(matches!(
        t.tx(TRX_TX).await,
        Err(ProviderError::BadResponse { detail, .. }) if detail.contains("block time")
    ));
}

#[tokio::test]
async fn trc20_transfer_from_logs() {
    let (t, _) = api("tx_usdt");
    let tx = t.tx(USDT_TX).await.unwrap();
    assert!(tx.success);
    assert_eq!(tx.fee, 296_310);
    assert_eq!(tx.to, Some(tron(USDT)));
    assert_eq!(tx.method.as_deref(), Some("0xa9059cbb"));
    assert_eq!(tx.transfers.len(), 1);
    let tr = &tx.transfers[0];
    assert_eq!(tr.kind, TransferKind::Token);
    assert_eq!(tr.asset.symbol, "USDT");
    assert_eq!(tr.amount, Amount::new(10, 6));
    assert_eq!(tr.from, tron("TEAxH9kfc28syd1cBrwbsBz88QG5wPL8Ek"));
    assert_eq!(tr.to, tron(ACCOUNT));
    assert_eq!(tr.index, 0);
    assert_eq!(tr.block_height, 8_442_197);
}

#[tokio::test]
async fn failed_transaction_pays_its_fee() {
    let (t, _) = api("tx_failed");
    let tx = t.tx(FAILED_TX).await.unwrap();
    assert!(!tx.success);
    assert_eq!(tx.fee, 114_100);
    assert!(tx.transfers.is_empty());
    assert_eq!(tx.block.unwrap().height, 23_241_533);
}

#[tokio::test]
async fn trx_moved_by_a_contract() {
    let (t, _) = api("tx_internal");
    let tx = t.tx(INTERNAL_TX).await.unwrap();
    assert!(tx.success);
    let internal: Vec<_> = tx
        .transfers
        .iter()
        .filter(|t| t.kind == TransferKind::Internal)
        .collect();
    assert_eq!(internal.len(), 1);
    assert_eq!(internal[0].amount, Amount::new(62_460_416_712, 6));
    assert_eq!(
        internal[0].from,
        Address::tron_from_hex("41a2726afbecbd8e936000ed684cef5e2f5cf43008").unwrap()
    );
    assert_eq!(
        internal[0].to,
        Address::tron_from_hex("41021bef512c6486d4ae482e2cba95843e0e802629").unwrap()
    );
    assert!(tx.transfers.iter().any(|t| t.kind == TransferKind::Token));
}

/// The TRX a person sends along with a contract call is a transfer of the transaction, beside
/// what the contract pays back and the tokens it sends.
#[tokio::test]
async fn trx_sent_along_with_a_contract_call() {
    let (t, _) = api("tx_call_value");
    let tx = t.tx(BUY_TOKEN_TX).await.unwrap();
    assert!(tx.success);
    let payer = tron("TRAjf2H94QbwPpXPnWiEMXJo3Ka3p2DvqZ");
    let pair = tron("TQn9Y2khEsLJW1ChVWFMSMeRDow5KcbLSE");
    let moves: Vec<_> = tx
        .transfers
        .iter()
        .map(|t| (t.kind, t.index, t.amount.raw, &t.from, &t.to))
        .collect();
    assert_eq!(
        moves,
        [
            (TransferKind::Native, 0, 2_483_431_581, &payer, &pair),
            // The second of the calls the contract made itself: the first carried no TRX.
            (TransferKind::Internal, 2, 12_390_082, &pair, &payer),
            (TransferKind::Token, 0, 70_000_000, &pair, &payer),
        ]
    );
}

/// The saved answers of a set, its lists cut after their first page.
struct FirstPages(Fixtures);

#[async_trait]
impl Transport for FirstPages {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        if url.contains("&fingerprint=") {
            return Ok(r#"{"data":[],"success":true,"meta":{}}"#.into());
        }
        self.0.get_text(source_name, url).await
    }
}

#[tokio::test]
async fn contract_and_account_summaries() {
    let first = Arc::new(FirstPages(Fixtures::new("trongrid", "accounts")));
    let t = TronGrid::with_transport("api.trongrid.io", "https://api.trongrid.io", first)
        .with_page_rows(50);
    let usdt = t.account(&tron(USDT)).await.unwrap();
    assert!(usdt.is_contract);
    assert_eq!(usdt.contract_name.as_deref(), Some("TetherToken"));
    let acc = t.account(&tron(ACCOUNT)).await.unwrap();
    assert!(!acc.is_contract);
    assert_eq!(acc.first_seen, Some(1_545_806_355));
    // The pages of this set: fifty transactions and as many tokens.
    assert!((50..=100).contains(&acc.tx_count) && !acc.tx_count_at_least);
}

/// Target Property 36 whole, as TronGrid gave it on 2026-12-31: its lists are read to their end, so
/// every number is the exact one, and its histories ask for nothing more.
#[tokio::test]
async fn a_quiet_account_is_counted_exactly_and_its_lists_are_used_again() {
    let (t, f) = api("quiet_account");
    let me = tron("TL192dbA29m2pyaug7m7gHCurzGbzFnLEx");
    let s = t.account(&me).await.unwrap();
    // Eight payments of tokens, and seventeen transactions that moved none.
    assert_eq!((s.token_transfer_count, s.tx_count), (8, 25));
    assert!(!s.token_transfer_count_at_least && !s.tx_count_at_least);
    assert_eq!(f.requested("https://"), 3);
    let all = t.history(&me, None, None).await.unwrap();
    let usdt = t.history(&me, Some(&tron(USDT)), None).await.unwrap();
    assert_eq!((all.transfers.len(), usdt.transfers.len()), (13, 6));
    assert_eq!((&all.next, &usdt.next), (&None, &None));
    let fees = t.fee_page(&me).await.unwrap();
    assert_eq!(f.requested("https://"), 3);
    // Read page by page they are the same.
    let (fresh, _) = api("quiet_account");
    assert_eq!(fresh.history(&me, None, None).await.unwrap(), all);
    assert_eq!(
        fresh.history(&me, Some(&tron(USDT)), None).await.unwrap(),
        usdt
    );
    assert_eq!(fresh.fee_page(&me).await.unwrap(), fees);
}

/// The nodes that stand in for TronGrid, with their real answers of 2026-12-31.
fn node(set: &str) -> (TronGrid, Arc<Fixtures>) {
    let f = Arc::new(Fixtures::new("tron_nodes", set));
    let keys = crate::HostKeys::default();
    crate::set_alchemy_tron_key(&keys, Some("a-key".into()));
    let t = match set {
        "alchemy" => TronGrid::alchemy_node(f.clone(), keys),
        _ => TronGrid::zan_node(f.clone()),
    };
    (t, f)
}

/// Single payments read from another company's node are TronGrid's, down to the last digit; a token
/// is called what its contract says ("Pearl"), where TronGrid's list has it in capitals.
#[tokio::test]
async fn another_node_gives_the_transactions_trongrid_gives() {
    let told = |mut tx: AccountTx| {
        for t in &mut tx.transfers {
            t.asset.symbol = t.asset.symbol.to_uppercase();
        }
        tx
    };
    for (set, tx) in [
        ("tx_trx", TRX_TX),
        ("tx_usdt", USDT_TX),
        ("tx_failed", FAILED_TX),
        ("tx_internal", INTERNAL_TX),
        ("tx_call_value", BUY_TOKEN_TX),
    ] {
        let first = told(api(set).0.tx(tx).await.unwrap());
        let (alchemy, _) = node("alchemy");
        let second = told(alchemy.tx(tx).await.unwrap());
        assert_eq!(second, first, "{set} at Alchemy");
        // ZAN's keeps no payments made by contracts, and says so of every contract call.
        let mut without = first.clone();
        without
            .transfers
            .retain(|t| t.kind != TransferKind::Internal);
        without.internal_unlisted = set != "tx_trx";
        let (zan, _) = node("zan");
        assert_eq!(told(zan.tx(tx).await.unwrap()), without, "{set} at ZAN");
    }
}

/// What a node does not hold is no "there is no such transaction", unless it holds them all.
#[tokio::test]
async fn a_transaction_a_node_does_not_hold_is_not_said_to_be_missing() {
    let nowhere = "ab".repeat(32);
    let (zan, _) = node("zan");
    for tx in [EARLY_TX, &nowhere] {
        let e = zan.tx(tx).await.unwrap_err();
        assert!(matches!(e, ProviderError::NotHeld { .. }), "{e}");
    }
    let (alchemy, _) = node("alchemy");
    assert_eq!(
        alchemy.tx(EARLY_TX).await.unwrap(),
        api("early").0.tx(EARLY_TX).await.unwrap()
    );
    let e = alchemy.tx(&nowhere).await.unwrap_err();
    assert!(matches!(e, ProviderError::NotFound(_)), "{e}");
}

/// A node says the newest block and what a contract answers now. Lists of an address's movements,
/// and what is only in them, it has none; and Alchemy's is not asked without a key.
#[tokio::test]
async fn a_node_offers_no_lists_and_none_is_asked_without_its_key() {
    let me = tron(ACCOUNT);
    let usdt = tron(USDT);
    let list = &Asset::freeze_lists(Chain::Tron)[0];
    for set in ["alchemy", "zan"] {
        let (t, f) = node(set);
        assert!(t.tip_height().await.unwrap() > 89_000_000);
        let frozen = tron("TZ8Rni5ixMx6SKVFY4Qz7QdZYnbtRuGCVR");
        assert!(t.freeze_state(list, &frozen).await.unwrap().listed);
        let asked = f.requested("");
        let errors = [
            t.account(&me).await.err(),
            t.history(&me, None, None).await.err(),
            t.history(&me, Some(&usdt), None).await.err(),
            t.recent(&me, None).await.err(),
            t.token_balances(&me).await.err(),
            t.signed_by(&me).await.err(),
            t.own_signature(&me).await.err(),
            t.fee_page(&me).await.err(),
            t.owner_right(&me).await.err(),
            t.prices_at(NOON).await.err(),
        ];
        for e in errors {
            let e = e.expect("a node has no lists");
            assert!(matches!(e, ProviderError::Unsupported(_)), "{e}");
        }
        assert_eq!(f.requested(""), asked);
    }
    let f = Arc::new(Fixtures::new("tron_nodes", "alchemy"));
    let keyless = TronGrid::alchemy_node(f.clone(), crate::HostKeys::default());
    let e = keyless.tx(USDT_TX).await.unwrap_err();
    assert!(matches!(e, ProviderError::Unsupported(_)), "{e}");
    assert_eq!(f.requested(""), 0);
}

#[test]
fn hex_words() {
    assert_eq!(hex_u128(&format!("{:064x}", 10u128)), Some(10));
    assert_eq!(hex_u128(&"0".repeat(64)), Some(0));
    assert_eq!(hex_u128(&format!("{:064x}", u128::MAX)), Some(u128::MAX));
    // A spam token's 256-bit amount.
    assert_eq!(hex_u128(&"f".repeat(64)), None);
}

/// Live check against api.trongrid.io. Run with `cargo test -- --ignored`.
#[tokio::test]
#[ignore = "network"]
async fn live_trongrid() {
    let http = HttpClient::new(crate::public_http_config()).unwrap();
    let t = TronGrid::mainnet(http);
    assert!(t.tip_height().await.unwrap() > 80_000_000);
    let tx = t.tx(USDT_TX).await.unwrap();
    assert_eq!(tx.fee, 296_310);
    let page = t
        .history(&tron(ACCOUNT), Some(&tron(USDT)), None)
        .await
        .unwrap();
    assert_eq!(page.transfers.len(), 8);
    assert!(
        !t.recent(&tron(ACCOUNT), None)
            .await
            .unwrap()
            .transfers
            .is_empty()
    );
}

/// Binance deposit address "Target Property 37" (Hamas donations affidavit, 2025): USDT
/// received from others, so its transaction list gives no TRC-20 heights.
const DEPOSIT: &str = "TKmyTRdBaKXviN5MCJHD7nvfmoSTQ6zzmS";

/// The block numbers the built-in list gives a history's payments are those the node gives for each
/// (ADR-0179); with it, the list of payments is the only request.
#[tokio::test]
async fn the_blocks_of_the_built_in_list_are_those_the_node_gives() {
    let me = tron(DEPOSIT);
    let usdt = tron(USDT);
    let (asking, fs) = api("heights_lookups");
    let asking = asking.without_block_list();
    let looked_up = all_pages(&asking, &me, Some(&usdt)).await;
    let (listed, ff) = api("heights_lookups");
    let listed = all_pages(&listed, &me, Some(&usdt)).await;
    let heights = |pages: &[HistoryPage]| -> Vec<(String, u64)> {
        pages
            .iter()
            .flat_map(|p| &p.transfers)
            .map(|t| (t.tx_hash.clone(), t.block_height))
            .collect()
    };
    assert!(heights(&looked_up).len() >= 5);
    assert_eq!(heights(&looked_up), heights(&listed));
    assert!(fs.requested("gettransactioninfobyid") > 0);
    assert_eq!((ff.requested("https://"), listed.len()), (1, 1));
}

/// Target Property 36 (Hamas donations affidavit) holds one TRC-20 token (a look-alike's
/// dust token), with its decimals and symbol from the token list.
#[tokio::test]
async fn token_balances_from_the_account() {
    let (t, f) = api("token_balances");
    let me = tron("TL192dbA29m2pyaug7m7gHCurzGbzFnLEx");
    let b = t.token_balances(&me).await.unwrap();
    assert!(!b.more);
    let b = b.tokens;
    assert_eq!(f.requested("/v1/accounts/TL192"), 1);
    assert_eq!(b.len(), 1, "{b:?}");
    assert_eq!(
        b[0].asset.contract,
        Some(tron("THxYWbzAgzQgQaYi9G4mjeL1tq1hdrZe55"))
    );
    assert_eq!(b[0].amount, 138_138);
}

/// A June 2018 TRX transfer: results then held only the fee, no contract result.
const EARLY_TX: &str = "00b43c3a766b35c2e72fd5c695b46fb8de3f6b271b090cb61ba6ca5b585cb9ec";
const EARLY_SENDER: &str = "TBA6CypYJizwA9XdC7Ubgc5F1bxrQ7SqPt";

#[tokio::test]
async fn transfers_from_before_contract_results_executed() {
    // A block holds a system contract only once it executed: no result is not "failed".
    let (t, _) = api("early");
    let tx = t.tx(EARLY_TX).await.unwrap();
    assert!(tx.success);
    assert_eq!(tx.transfers.len(), 1);
    assert_eq!(tx.transfers[0].amount.raw, 23_648_900_000);
    assert_eq!(
        tx.transfers[0].to,
        tron("TJZA9568grrnpu3JRb2FCtcboHCYhDHkhq")
    );
    // The sender's first page: its transfers, not only their fees.
    let page = t
        .with_page_rows(50)
        .history(&tron(EARLY_SENDER), None, None)
        .await
        .unwrap();
    let sent: Vec<&Transfer> = page
        .transfers
        .iter()
        .filter(|x| x.from == tron(EARLY_SENDER))
        .collect();
    assert!(sent.len() >= 10, "{}", sent.len());
    assert!(page.transfers.iter().any(|x| x.tx_hash == EARLY_TX));
    // Every fee the page holds is a transaction it lists as sent (each a TRX transfer here).
    for f in &page.fees {
        assert!(sent.iter().any(|x| x.tx_hash == f.tx_hash), "{}", f.tx_hash);
    }
}

/// 93 TRX in a block whose producer wrote no results (June 2019): `ret` is `[{"fee": …}]`.
const JUNE_2019_TX: &str = "c8191d350a6a4e2795803042bc9439dce759c84db87f0be1159241ab06e168f8";

#[tokio::test]
async fn transfers_in_blocks_without_results_executed() {
    let (t, _) = api("june2019");
    let tx = t.tx(JUNE_2019_TX).await.unwrap();
    assert!(tx.success);
    assert_eq!(tx.transfers.len(), 1);
    assert_eq!(tx.transfers[0].amount.raw, 93_000_000);
    assert_eq!(
        tx.transfers[0].to,
        tron("THveZzpunqVpyp6JRzXozV1oHV28yxY28b")
    );
    assert_eq!(tx.block.unwrap().height, 10_420_080);
}

#[test]
fn a_result_is_read_by_who_ran_the_contract() {
    let (t, _) = api("unused");
    let ret = |r: Option<&str>| Ret {
        contract_ret: r.map(str::to_string),
        fee: Some(100_000),
    };
    let transfer = "TransferContract";
    let call = "TriggerSmartContract";
    // A system contract in a block executed, recorded or not; a contract call can fail.
    assert!(
        t.executed("h", transfer, Some(&ret(Some("SUCCESS"))))
            .unwrap()
    );
    assert!(t.executed("h", transfer, Some(&ret(None))).unwrap());
    assert!(t.executed("h", transfer, None).unwrap());
    assert!(
        t.executed("h", transfer, Some(&ret(Some("DEFAULT"))))
            .unwrap()
    );
    assert!(t.executed("h", call, Some(&ret(Some("SUCCESS")))).unwrap());
    assert!(!t.executed("h", call, Some(&ret(Some("REVERT")))).unwrap());
    assert!(
        !t.executed(
            "h",
            "CreateSmartContract",
            Some(&ret(Some("OUT_OF_ENERGY")))
        )
        .unwrap()
    );
    // Never a guess: a contract call without a result, a system contract "failed".
    assert!(t.executed("h", call, Some(&ret(None))).is_err());
    assert!(t.executed("h", call, None).is_err());
    assert!(
        t.executed("h", transfer, Some(&ret(Some("REVERT"))))
            .is_err()
    );
}

/// Bought 1 TRX of SEED (TRC-10 token 1000001) at its sale (June 2018).
const BUYER: &str = "TDJwXv5WrJ2aNFXtQGWJNZ2Dw6BPdatSgr";
/// SEED's issuer, which the chain requires a sale's `to_address` to be.
const ISSUER: &str = "TGzz8gjYiYRqpfmDwnLxfgPuLVNmpCswVp";
const PARTICIPATE_TX: &str = "d3a71f4c31b2401371fd1d3204136374e4bc0d1471fde1502764ddfe49a6aa19";
/// The creator of Bancor exchange 1 (LuckyChipsCoin and TRX, October 2018), which also
/// traded on it and added to it.
const EXCHANGER: &str = "TYMmLJeReBpsGT1nA51LkjJf3ipP9JD2ej";
/// Creates exchange 1 with 100 TRX (and pays its 1,024 TRX fee).
const CREATE_TX: &str = "faf0df38457d11d426ceea966792a33b2795cf78849dd1481f0ded02d891d87a";
/// Sells 1 TRX to exchange 1.
const SELL_TRX_TX: &str = "d58c7f61a97df2a19ccd701273eee00d9ef847aa0b35351fd930eb00b1432859";
/// Sells 1 LuckyChipsCoin to exchange 1 for 0.000112 TRX (`exchange_received_amount`).
const BUY_TRX_TX: &str = "1c071048ecac8168232a6dcac2786a9cb1ad9aaf480d361cc0863c8685839dd2";
/// Adds 10,000 LuckyChipsCoin and 20.116431 TRX (`exchange_inject_another_amount`).
const INJECT_TX: &str = "2fc669286f98254ef5327101a6bbb102ce74d030f3fbc46c827af506cd6fde37";

#[tokio::test]
async fn trx_paid_at_a_token_sale_goes_to_the_issuer() {
    let (t, _) = api("participate");
    let t = t.with_page_rows(5);
    let page = t
        .history(&tron(BUYER), None, Some("tg1:a:1530022149"))
        .await
        .unwrap();
    let paid: Vec<_> = page
        .transfers
        .iter()
        .filter(|x| x.tx_hash == PARTICIPATE_TX)
        .collect();
    assert_eq!(paid.len(), 1, "{page:#?}");
    assert_eq!(paid[0].from, tron(BUYER));
    assert_eq!(paid[0].to, tron(ISSUER));
    assert_eq!(paid[0].amount.raw, 1_000_000);
    assert_eq!(paid[0].kind, TransferKind::Native);
    assert_eq!(paid[0].block_height, 43_525);
    assert!(page.unaddressed.is_empty());
    let tx = t.tx(PARTICIPATE_TX).await.unwrap();
    assert!(tx.success);
    assert_eq!(tx.to, Some(tron(ISSUER)));
    assert_eq!(tx.transfers.len(), 1, "{tx:#?}");
    assert_eq!(tx.transfers[0].from, tron(BUYER));
    assert_eq!(tx.transfers[0].to, tron(ISSUER));
    assert_eq!(tx.transfers[0].amount.raw, 1_000_000);
}

#[tokio::test]
async fn trx_through_a_bancor_exchange_is_stated_not_transferred() {
    let (t, _) = api("exchange");
    let t = t.with_page_rows(3);
    let me = tron(EXCHANGER);
    // (cursor at the transaction's block time, transaction, into the address, sun)
    let cases = [
        ("tg1:a:1539673401", CREATE_TX, false, 100_000_000),
        ("tg1:a:1539678780", SELL_TRX_TX, false, 1_000_000),
        ("tg1:a:1542029637", BUY_TRX_TX, true, 112),
        ("tg1:a:1542257169", INJECT_TX, false, 20_116_431),
    ];
    for (cursor, hash, inflow, amount) in cases {
        let page = t.history(&me, None, Some(cursor)).await.unwrap();
        let legs: Vec<_> = page
            .unaddressed
            .iter()
            .filter(|u| u.tx_hash == hash)
            .collect();
        assert_eq!(legs.len(), 1, "{hash}: {page:#?}");
        assert_eq!(legs[0].inflow, inflow, "{hash}");
        assert_eq!(legs[0].amount, amount, "{hash}");
        assert_eq!(legs[0].via, "Bancor exchange 1");
        assert!(
            page.transfers.iter().all(|x| x.tx_hash != hash),
            "{hash}: not a transfer: {page:#?}"
        );
        if hash == CREATE_TX {
            let fee = page.fees.iter().find(|f| f.tx_hash == hash).unwrap();
            assert_eq!(fee.amount, 1_024_000_000);
        }
    }
    let tx = t.tx(SELL_TRX_TX).await.unwrap();
    assert!(tx.success && tx.transfers.is_empty(), "{tx:#?}");
}

/// Tether's USDT freeze list on Tron: one of the 47 addresses of D.D.C. 1:25-cv-03943 (listed
/// when this was recorded, 2026-12-14) and a Binance wallet that is not.
#[tokio::test]
async fn freeze_list_from_the_contract() {
    let (t, f) = api("freezes");
    let list = &Asset::freeze_lists(Chain::Tron)[0];
    let s = t
        .freeze_state(list, &tron("TZ8Rni5ixMx6SKVFY4Qz7QdZYnbtRuGCVR"))
        .await
        .unwrap();
    assert!(s.listed && s.block.is_none() && s.listing.is_none());
    let s = t
        .freeze_state(list, &tron("TV6MuMXfmLbBqPZvBHdwFsDnQeVfnmiuSi"))
        .await
        .unwrap();
    assert!(!s.listed);
    assert_eq!(f.requested("triggerconstantcontract"), 2);
}

/// Answers every list request with the same rows (block timestamps in seconds) and a
/// fingerprint.
struct Rows(Vec<u64>);

#[async_trait]
impl Transport for Rows {
    async fn get_text(&self, _: &str, _: &str) -> Result<String> {
        let data: Vec<_> = self
            .0
            .iter()
            .map(|t| serde_json::json!({ "block_timestamp": t * 1000 }))
            .collect();
        Ok(
            serde_json::json!({ "data": data, "success": true, "meta": { "fingerprint": "f" } })
                .to_string(),
        )
    }
}

#[tokio::test]
async fn a_full_answer_with_a_row_outside_the_range_does_not_end_the_list() {
    let window = |rows: &[u64]| {
        let t = TronGrid::with_transport("t", "https://t", Arc::new(Rows(rows.to_vec())));
        async move {
            let me = tron(ACCOUNT);
            let q = ListQuery {
                address: &me,
                list: List::Txs,
                token: None,
                dir: Dir::Asc,
                only: None,
            };
            t.window::<serde_json::Value>(&q, Some(100), 3).await
        }
    };
    // Three rows asked, three answered, one of them before the range: the list goes on.
    let (rows, reach) = window(&[99, 100, 105]).await.unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(reach, Reach::Through(Some(104)));
    // A short answer ends it, as before; a full one in range goes on, as before.
    assert_eq!(window(&[100, 105]).await.unwrap().1, Reach::End);
    assert_eq!(
        window(&[100, 102, 105]).await.unwrap().1,
        Reach::Through(Some(104))
    );
    // A full answer with nothing in the range says nothing of where the list goes on.
    assert!(matches!(
        window(&[97, 98, 99]).await,
        Err(ProviderError::BadResponse { .. })
    ));
}

/// Answers the solidified block from one saved set and everything else from another.
struct Split {
    lists: Arc<Fixtures>,
    solid: Arc<Fixtures>,
}

#[async_trait]
impl Transport for Split {
    async fn get_text(&self, source_name: &str, url: &str) -> Result<String> {
        if url.contains("/walletsolidity/") {
            self.solid.get_text(source_name, url).await
        } else {
            self.lists.get_text(source_name, url).await
        }
    }
}

#[tokio::test]
async fn each_history_page_says_how_far_its_lists_were_complete() {
    let lists = Arc::new(Fixtures::new("trongrid", "trx_history"));
    let solid = Arc::new(Fixtures::new("trongrid", "solidified"));
    let split = Arc::new(Split {
        lists,
        solid: solid.clone(),
    });
    let me = tron(ACCOUNT);
    // Off unless asked for: the page says nothing.
    let t = TronGrid::with_transport("api.trongrid.io", "https://api.trongrid.io", split.clone())
        .with_page_rows(50);
    let page = t.history(&me, None, None).await.unwrap();
    assert_eq!(page.complete_to, None);
    assert_eq!(solid.requested("walletsolidity"), 0);
    // Asked for: the solidified block read before the lists, less a minute of blocks
    // (ADR-0088), read once for every page read within the reuse time.
    let t = TronGrid::with_transport("api.trongrid.io", "https://api.trongrid.io", split)
        .with_page_rows(50)
        .with_listed_heights();
    let pages = all_pages(&t, &me, None).await;
    assert!(pages.len() >= 2);
    assert_eq!(solid.requested("walletsolidity"), 1);
    let h = t.solidified_height().await.unwrap();
    assert!(h > 80_000_000, "{h}");
    for p in &pages {
        assert_eq!(
            p.complete_to,
            Some(h - crate::account::listing_margin(Chain::Tron))
        );
    }
}

/// The wallet FixedFloat pays its customers on Tron from.
const SWAPPER: &str = "TDoXUNZ6PajKuiUkcYg3EDSV9bnqGqsbcf";
/// 2026-12-24 12:00:00 UTC.
const NOON: u64 = 1_798_113_600;

#[tokio::test]
async fn payments_between_two_times_are_read_page_by_page() {
    let (mut t, f) = api("between");
    // Twenty rows an answer, so that ten minutes take several.
    t.limit = 20;
    let mut asked = PaymentsAsked {
        address: tron(SWAPPER),
        side: Side::Out,
        other: None,
        coins: vec![None, Some(tron(USDT))],
        from: NOON,
        to: NOON + 612,
    };
    let list = t.payments_between(&asked).await.unwrap();
    assert!(list.complete);
    let p = &list.payments;
    assert!(p.iter().all(|p| p.from == tron(SWAPPER) && p.to != p.from));
    assert!(p.iter().all(|p| (NOON..=NOON + 612).contains(&p.time)));
    assert!(p.is_sorted_by_key(|p| p.time));
    let ids: HashSet<&str> = p.iter().map(|p| p.tx_hash.as_str()).collect();
    assert_eq!(ids.len(), p.len(), "a payment twice");
    let of = |symbol: &str| p.iter().filter(|p| p.asset.symbol == symbol).count();
    assert_eq!((of("TRX"), of("USDT")), (29, 11));
    // The first and the last second asked for are in it, and nothing after.
    assert_eq!((p[0].time, p[p.len() - 1].time), (NOON + 9, NOON + 612));
    // A transaction says its block; the token list does not, and none is made up.
    assert!(
        p.iter()
            .all(|p| p.block_height.is_some() == p.asset.contract.is_none())
    );
    let big = p.iter().max_by_key(|p| {
        if p.asset.contract.is_some() {
            p.amount.raw
        } else {
            0
        }
    });
    let big = big.unwrap();
    assert_eq!(big.to, tron("TC2LdioQyiLmwskodvDhdLBy5vpGhLAZsD"));
    assert_eq!((big.amount.raw, big.amount.decimals), (12_924_752_000, 6));
    assert!(f.requested("only_from=true") >= 4 && f.requested("only_to") == 0);

    // The other way round, from this wallet alone: two payments that reached one customer.
    let me = tron("TWteoN1j8r8BTuTfMTDrwf7PskKGJXhgLY");
    asked.other = Some(std::mem::replace(&mut asked.address, me));
    asked.side = Side::In;
    asked.to = NOON + 1_199;
    let list = t.payments_between(&asked).await.unwrap();
    assert!(list.complete);
    let got: Vec<_> = list
        .payments
        .iter()
        .map(|p| (p.time - NOON, p.amount.raw))
        .collect();
    assert_eq!(got, [(600, 1_342_952_000), (903, 1_342_954_000)]);
    assert!(list.payments.iter().all(|p| p.from == tron(SWAPPER)));
    assert_eq!(
        f.requested("only_to=true"),
        1,
        "the list of tokens that reached it"
    );
}

/// A wallet that pays a dollar every second, listed as TronGrid lists it.
struct Steady(Mutex<usize>);

#[async_trait]
impl Transport for Steady {
    async fn get_text(&self, _: &str, url: &str) -> Result<String> {
        *self.0.lock().unwrap() += 1;
        let of = |name: &str| {
            let (_, rest) = url.split_once(name).unwrap();
            let end = rest.find('&').unwrap_or(rest.len());
            rest[..end].parse::<u64>().unwrap()
        };
        let (from, limit) = (of("min_timestamp="), of("limit="));
        let first = from.div_ceil(1000);
        let data: Vec<_> = (first..first + limit)
            .map(|t| {
                serde_json::json!({
                    "transaction_id": format!("{t:064x}"), "block_timestamp": t * 1000,
                    "token_info": {"symbol": "USDT", "address": USDT, "decimals": 6, "name": "T"},
                    "from": SWAPPER, "to": ACCOUNT, "type": "Transfer", "value": "1000000"
                })
            })
            .collect();
        let v = serde_json::json!({
            "data": data, "success": true, "meta": {"fingerprint": "f", "page_size": limit}
        });
        Ok(v.to_string())
    }
}

#[tokio::test]
async fn more_payments_than_are_read_are_never_said_to_be_all() {
    let steady = Arc::new(Steady(Mutex::new(0)));
    let mut t = TronGrid::with_transport("t", "https://t", steady.clone());
    t.limit = 5;
    let asked = |seconds: u64| PaymentsAsked {
        address: tron(SWAPPER),
        side: Side::Out,
        other: None,
        coins: vec![Some(tron(USDT))],
        from: NOON,
        to: NOON + seconds - 1,
    };
    let list = t.payments_between(&asked(1_000)).await.unwrap();
    assert!(!list.complete);
    assert_eq!(*steady.0.lock().unwrap(), 25);
    let times: Vec<u64> = list.payments.iter().map(|p| p.time).collect();
    assert_eq!(
        times,
        (NOON..NOON + 100).collect::<Vec<_>>(),
        "the oldest, each once"
    );
    let list = t.payments_between(&asked(42)).await.unwrap();
    assert!(list.complete);
    assert_eq!(list.payments.len(), 42);
}

/// Real accounts (read 2026-12-25): one whose owner's right takes 3, which another key has alone and
/// its own has not; one with five signers of whom three are needed; one that never changed its rights.
#[tokio::test]
async fn who_holds_the_owners_right_is_read_from_the_account() {
    let (t, _) = api("owner_right");
    let right = async |a: &str| t.owner_right(&tron(a)).await.unwrap().unwrap();
    let (over, holder) = (
        tron("TGxRByXGFTomgdmgQQcvu2SC8kjrcEu7Gn"),
        tron("TAADWx8eJPZoqzhDwi3tCRqfp8vRrXBH7P"),
    );
    let r = right(over.as_str()).await;
    assert_eq!(r.threshold, 3);
    assert_eq!(r.keys, [(over.clone(), 1), (holder.clone(), 3)]);
    assert!(r.alone(&holder) && !r.alone(&over));
    let shared = right("TUzbViguhmwsTYLg9yqKYnfhRv65PjwKi3").await;
    assert_eq!((shared.threshold, shared.keys.len()), (3, 5));
    assert!(shared.keys.iter().all(|(k, _)| !shared.alone(k)));
    let me = tron("TL192dbA29m2pyaug7m7gHCurzGbzFnLEx");
    let own = right(me.as_str()).await;
    assert!(own.alone(&me) && own.keys.len() == 1);
    // The holder of the first is a key that was never used as an account.
    assert_eq!(t.owner_right(&holder).await.unwrap(), None);
}

/// The price of TRX is the last trade's before the time (2026-12-23 12:50 UTC), and none where
/// the last one is long past.
#[tokio::test]
async fn the_price_of_trx_is_the_last_trades() {
    let f = Arc::new(Fixtures::new("trongrid", "prices"));
    let t = TronGrid::with_transport("t", "https://api.trongrid.io", f);
    let prices = t.prices_at(1_798_030_200).await.unwrap();
    assert!((prices.own - 0.283452).abs() < 1e-6, "{}", prices.own);
    assert_eq!(prices.bitcoin, None);
    let stale = r#"{"data":[{"block_timestamp":1000000,"result":{"sqrtPriceX96":"1"}}]}"#;
    let old = TronGrid::with_transport("t", "https://t", Arc::new(Says(stale)));
    assert!(old.prices_at(2_000).await.is_ok());
    assert!(old.prices_at(9_000).await.is_err());
    let none = TronGrid::with_transport("t", "https://t", Arc::new(Says(r#"{"data":[]}"#)));
    assert!(none.prices_at(2_000).await.is_err());
}

struct Says(&'static str);

#[async_trait]
impl Transport for Says {
    async fn get_text(&self, _: &str, _: &str) -> Result<String> {
        Ok(self.0.to_string())
    }
}

/// An address TronGrid has no account for, that holds `1f4` (500) of each token asked about.
struct NoAccount;

#[async_trait]
impl Transport for NoAccount {
    async fn get_text(&self, _: &str, _: &str) -> Result<String> {
        Ok(r#"{"data":[],"success":true}"#.into())
    }
    async fn post_json_text(&self, _: &str, url: &str, body: &str) -> Result<String> {
        assert!(url.ends_with("/wallet/triggerconstantcontract") && body.contains("balanceOf"));
        let word = format!("{:0>64}", "1f4");
        Ok(format!(
            r#"{{"result":{{"result":true}},"constant_result":["{word}"]}}"#
        ))
    }
}

/// A new address that only received USDT has no account, and what it holds is shown.
#[tokio::test]
async fn an_address_without_an_account_shows_the_tokens_it_holds() {
    let t = TronGrid::with_transport("t", "https://t", Arc::new(NoAccount));
    let held = t
        .token_balances(&tron("THveZzpunqVpyp6JRzXozV1oHV28yxY28b"))
        .await;
    let held = held.unwrap().tokens;
    let usdt = held.iter().find(|b| b.asset.symbol == "USDT").unwrap();
    assert_eq!(usdt.amount, 500);
}

/// A call that pays in a TRC-10 token (here wrapping BTT) gives the token's id as a number,
/// where exchanges give text. One such row used to stop the whole list it stands in.
#[test]
fn a_call_paid_in_a_trc10_token_is_read() {
    let row: TxRow = serde_json::from_str(include_str!(
        "../../tests/fixtures/trongrid/call-with-trc10.json"
    ))
    .unwrap();
    let value = &row.raw_data.contract[0].parameter.value;
    assert_eq!(value.token_id.as_deref(), Some("1002000"));
    assert_eq!(value.call_value, None, "no TRX was paid");
}

/// Two real payments into Bridgers' contract (June 2026): 1,000 USDT for USDT on Ethereum, and TRX for USDT
/// on Tron. A transaction of another contract holds no order (ADR-0177).
#[tokio::test]
async fn the_order_a_payment_into_bridgers_writes_is_read() {
    let (t, _) = api("bridgers_orders");
    let one = async |tx: &str| {
        let mut all = t.bridgers_orders(tx).await.unwrap();
        assert_eq!(all.len(), 1, "{all:?}");
        all.remove(0)
    };
    let o = one("6b9106d35744e58690866b4879a9548e80989149e443d42f8f54bca415f1c093").await;
    assert_eq!(o.token, Some(tron(USDT)));
    assert_eq!((o.paid, o.least), (1_000_000_000, 995_500_000));
    assert_eq!(o.asked, "USDT(ERC20)|5wutqp|0.05|bridgers|0");
    assert_eq!(o.address, "0x301eA01cE043A3fCaD69429819061D3fa0b6f80F");
    assert_eq!(o.coin.chain, Some(Chain::Ethereum));
    let o = one("f3b1a9d7ffa1b72c2f543ef67e8e48c3c3ff32c1e74d367accf2ef9d4c49e100").await;
    assert_eq!((o.token, o.paid), (None, 3_214_927_636));
    assert_eq!((o.least, o.coin.chain), (1_024_034_770, Some(Chain::Tron)));
    assert_eq!(o.address, "TS2tpc3ibMxuw41RbfJN7Rqgjt2PXXWMPj");
    assert_eq!(t.bridgers_orders(USDT_TX).await.unwrap(), []);
}
