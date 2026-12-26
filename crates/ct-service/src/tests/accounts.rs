//! The Ethereum and Tron pages and traces.

use super::*;
use crate::requests::{MAX_SEED_SYMBOL, MAX_TRAIL, normalize_account_trail};

#[tokio::test]
async fn account_tx_and_trace_views() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash, token};
    let tok = token(500);
    let p = MemoryAccount::new([
        atx(
            1,
            100,
            0,
            &eth(1),
            21_000,
            &[(eth(1), eth(2), tok.clone(), 5_000_000)],
        ),
        atx(
            2,
            101,
            0,
            &eth(2),
            21_000,
            &[(eth(2), eth(3), tok.clone(), 5_000_000)],
        ),
        atx(
            3,
            102,
            0,
            &eth(4),
            0,
            &[(eth(4), eth(5), ether(), 10u128.pow(20))],
        ),
    ]);
    let s = service().with_account_provider(Box::new(p));
    let v = s
        .account_tx(AccountTxRequest {
            chain: Chain::Ethereum,
            hash: hash(1).to_uppercase().replace("0X", "0x"),
        })
        .await
        .unwrap();
    assert_eq!(v.transfers.len(), 1);
    assert_eq!(v.transfers[0].asset.symbol, "TOK");
    let json = serde_json::to_string(&v).unwrap();
    assert!(json.contains("\"amount\":\"5000000\""), "{json}");
    let req = |to: u16, token: Option<String>, tx: u32| AccountTraceRequest {
        more: Vec::new(),
        chain: Chain::Ethereum,
        hash: hash(tx),
        to: eth(to).to_string(),
        token,
        direction: ct_trace::Direction::Forward,
        max_hops: None,
        max_addresses: None,
        max_history: None,
        min_units: Some("1".into()),
        rule: None,
        check_addresses: Some(true),
        share_units: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
    };
    let t = s
        .account_trace(req(2, Some(eth(500).to_string()), 1), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(t.report.seed_amount, 5_000_000);
    assert_eq!(t.report.leads[0].address, Some(eth(3)));
    assert!(!t.graph.edges.is_empty());
    let d = t.data.as_ref().unwrap();
    // The memory source puts its tip 100 blocks past its last transaction.
    assert_eq!((d.chain, d.tip_height), (Chain::Ethereum, Some(202)));
    let json = serde_json::to_value(&t).unwrap();
    let back: AccountTraceView = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&back).unwrap(), json);
    // 100 ETH in wei does not fit a JavaScript number: written as a string.
    let t = s.account_trace(req(5, None, 3), &mut |_| {}).await.unwrap();
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains("\"seed_amount\":\"100000000000000000000\""));
    // Bad input is refused with a clear message.
    let mut bad = req(2, None, 1);
    bad.min_units = Some("0.5".into());
    assert!(s.account_trace(bad, &mut |_| {}).await.is_err());
    let mut tron = req(2, None, 1);
    tron.chain = Chain::Tron;
    let e = s.account_trace(tron, &mut |_| {}).await.unwrap_err();
    assert!(e.message.contains("not available"), "{}", e.message);
    // The address page: newest first, with direction and counterparty, paged.
    let a = s
        .account_address(AccountAddressRequest {
            chain: Chain::Ethereum,
            address: eth(2).to_string().to_uppercase().replace("0X", "0x"),
            cursor: None,
        })
        .await
        .unwrap();
    assert_eq!(a.address, eth(2).to_string());
    assert_eq!(a.native.symbol, "ETH");
    assert_eq!(a.transfers.len(), 2);
    assert_eq!(a.transfers[0].direction, "out");
    assert_eq!(a.transfers[0].counterparty, eth(3).to_string());
    assert_eq!(a.transfers[1].direction, "in");
    assert_eq!(a.transfers[1].counterparty, eth(1).to_string());
    assert!(a.next.is_none());
    let json = serde_json::to_string(&a).unwrap();
    assert!(json.contains("\"amount\":\"5000000\""), "{json}");
}

#[test]
fn account_trails_are_checked_and_normalised() {
    let h = "AB".repeat(32);
    let t = format!(
        "0x{h} → 0x00000000000000000000000000000000000000AA (USDT) > 0x{h} → 0x0000000000000000000000000000000000000002"
    );
    let n = normalize_account_trail(Chain::Ethereum, &t).unwrap();
    let lower = "ab".repeat(32);
    assert_eq!(
        n,
        format!(
            "0x{lower} → 0x00000000000000000000000000000000000000aa (USDT) > 0x{lower} → 0x0000000000000000000000000000000000000002"
        )
    );
    // A token's symbol is the contract's own text: whatever a trace wrote in its seed
    // continues (audit LA-4).
    for symbol in ["UNI-V2", "?", "USD₮0", "Wrapped Ether", "$PEPE (v2)"] {
        let t = format!("0x{lower} → 0x0000000000000000000000000000000000000002 ({symbol})");
        assert_eq!(normalize_account_trail(Chain::Ethereum, &t).unwrap(), t);
        let through = format!("{t} [through a service]");
        assert_eq!(
            normalize_account_trail(Chain::Ethereum, &through).unwrap(),
            through
        );
    }
    for bad in [
        "nonsense".to_string(),
        format!("0x{h} → bc1qxyz"),
        format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{202e}b)"),
        format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{200b}b)"),
        format!("0x{h} → 0x0000000000000000000000000000000000000002 (a\u{7}b)"),
        format!("0x{h} → 0x0000000000000000000000000000000000000002 ()"),
        format!("0x{h} → 0x0000000000000000000000000000000000000002 USDT"),
        format!(
            "0x{h} → 0x0000000000000000000000000000000000000002 ({})",
            "x".repeat(MAX_SEED_SYMBOL + 1)
        ),
        format!("{h} → TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d"),
    ] {
        assert!(
            normalize_account_trail(Chain::Ethereum, &bad).is_err(),
            "{bad}"
        );
    }
    let long = vec![format!("{lower} → TVmYFoST9AGCoxryWJCfMSa6wB2fzkqm2d"); 30].join(" > ");
    let n = normalize_account_trail(Chain::Tron, &long).unwrap();
    assert_eq!(n.split(" > ").count(), MAX_TRAIL);
}

/// A running account trace tells what it reads as each request starts, and that the last
/// lookups for its result run once the trace itself is done (a Tron trace's page
/// looked frozen). The page receives it as `TraceProgress`, without empty fields.
#[tokio::test]
async fn an_account_trace_tells_what_it_reads() {
    use ct_trace::Reading;
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let txs = [
        atx(
            1,
            100,
            0,
            &eth(1),
            21_000,
            &[(eth(1), eth(2), ether(), 5_000)],
        ),
        atx(2, 110, 0, &eth(2), 0, &[(eth(2), eth(3), ether(), 5_000)]),
    ];
    let s = service().with_account_provider(Box::new(MemoryAccount::new(txs)));
    let mut seen = Vec::new();
    let view = s
        .account_trace(
            AccountTraceRequest {
                more: Vec::new(),
                chain: Chain::Ethereum,
                hash: hash(1),
                to: eth(2).to_string(),
                token: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_addresses: None,
                max_history: None,
                min_units: Some("1".into()),
                rule: None,
                check_addresses: Some(true),
                share_units: None,
                mixed_in: None,
                continued_from: None,
                as_of_height: None,
            },
            &mut |p| seen.push(p),
        )
        .await
        .unwrap();
    assert!(!view.report.leads.is_empty());
    assert_eq!(
        seen.first().and_then(|p| p.reading.clone()),
        Some(Reading::Transaction { hash: hash(1) })
    );
    assert!(seen.iter().any(|p| matches!(
        &p.reading,
        Some(Reading::History { address, asset, page: 1, .. })
            if *address == eth(2).as_str() && asset == "ETH"
    )));
    let last = seen.last().unwrap();
    assert_eq!(last.reading, Some(Reading::Finishing));
    assert_eq!((last.pending, last.leads), (0, 1));

    let json = serde_json::to_value(views::TraceProgress::new(Some("t1".into()), last)).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "id": "t1",
            "txs_examined": last.txs_examined,
            "pending": 0,
            "leads": 1,
            "reading": { "kind": "finishing" },
        })
    );
    let reading = seen
        .iter()
        .find(|p| matches!(p.reading, Some(Reading::History { .. })))
        .unwrap();
    let json = serde_json::to_value(views::TraceProgress::new(None, reading)).unwrap();
    assert_eq!(
        json["reading"],
        serde_json::json!({ "kind": "history", "address": eth(2).as_str(), "asset": "ETH", "page": 1, "movements": 0, "most": 2_000 })
    );
    assert!(json.get("id").is_none() && json.get("checking").is_none());
}

/// ADR-0059: an address that begins and ends like one the wallet paid earlier is named on
/// the wallet's page and on a trace that starts at it, as a fact about the characters and a
/// Low inference about why; the transactions named are kept with the trace's facts.
#[tokio::test]
async fn a_look_alike_address_is_named_on_the_page_and_the_trace() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let a = |s: &str| Address::parse(Chain::Ethereum, s).unwrap();
    let real = a("0xabc4567890123456789012345678901234def012");
    let copy = a("0xabc4000000000000000000000000000000def012");
    let txs = [
        atx(
            1,
            100,
            0,
            &eth(1),
            21_000,
            &[(eth(1), real.clone(), ether(), 5_000)],
        ),
        atx(
            2,
            110,
            0,
            &copy,
            21_000,
            &[(copy.clone(), eth(1), ether(), 1)],
        ),
        atx(
            3,
            120,
            0,
            &eth(1),
            21_000,
            &[(eth(1), copy.clone(), ether(), 7_000)],
        ),
        atx(
            4,
            130,
            0,
            &copy,
            21_000,
            &[(copy.clone(), eth(9), ether(), 6_000)],
        ),
    ];
    let s = service().with_account_provider(Box::new(MemoryAccount::new(txs)));
    let page = s
        .account_address(AccountAddressRequest {
            chain: Chain::Ethereum,
            address: eth(1).to_string(),
            cursor: None,
        })
        .await
        .unwrap();
    assert_eq!(page.lookalikes.len(), 1);
    let l = &page.lookalikes[0];
    assert_eq!(
        (l.address.as_str(), l.like.as_str()),
        (copy.as_str(), real.as_str())
    );
    assert_eq!((l.shared_start, l.shared_end, l.paid), (4, 6, 1));
    assert!(l.first_seen.incoming && !l.like_is_wallet);
    assert_eq!(l.first_paid.as_ref().unwrap().tx_hash, hash(3));
    match &l.claim {
        ct_core::Claim::Inference {
            heuristic,
            confidence,
            evidence,
        } => {
            assert_eq!(heuristic, "address.lookalike");
            assert_eq!(*confidence, ct_core::Confidence::Low);
            assert!(evidence[0].contains("first 4 and last 6 characters after \"0x\""));
        }
        other => panic!("{other:?}"),
    }
    // The other wallets' pages name nothing.
    let other = s
        .account_address(AccountAddressRequest {
            chain: Chain::Ethereum,
            address: eth(9).to_string(),
            cursor: None,
        })
        .await
        .unwrap();
    assert!(other.lookalikes.is_empty());

    let req = |tx: u32, to: &Address| AccountTraceRequest {
        more: Vec::new(),
        chain: Chain::Ethereum,
        hash: hash(tx),
        to: to.to_string(),
        token: None,
        direction: ct_trace::Direction::Forward,
        max_hops: None,
        max_addresses: None,
        max_history: None,
        min_units: Some("1".into()),
        rule: None,
        check_addresses: Some(true),
        share_units: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
    };
    let t = s.account_trace(req(3, &copy), &mut |_| {}).await.unwrap();
    let l = t.lookalike.as_ref().expect("the start is a look-alike");
    assert_eq!(l.wallet, eth(1).to_string());
    assert_eq!(
        (l.address.as_str(), l.like.as_str()),
        (copy.as_str(), real.as_str())
    );
    // The payment to the earlier address and the look-alike's first appearance are in
    // the trace's record, where "Verify facts" checks every transaction.
    let id = t.data.as_ref().unwrap().evidence.clone().unwrap();
    let evidence = s.evidence.get(&id).unwrap();
    let evidence::Evidence::Account { recording } = evidence.as_ref() else {
        panic!("an account trace")
    };
    for n in [1, 2, 3] {
        assert!(recording.txs.contains_key(&hash(n)), "transaction {n}");
    }
    // The record is handed out as the evidence file's text (the evidence bundle's
    // facts.json, ADR-0060), and the trace carries the list of its requests: none
    // here, where nothing was read over the network.
    let text = s
        .trace_evidence(VerifyRequest {
            evidence: Some(id.clone()),
            ..VerifyRequest::default()
        })
        .unwrap()
        .text
        .expect("the record is held");
    assert!(matches!(
        evidence::Evidence::from_file(text.as_bytes()),
        Ok(evidence::Evidence::Account { .. })
    ));
    let none = s.trace_evidence(VerifyRequest {
        evidence: Some("e0-0".into()),
        ..VerifyRequest::default()
    });
    assert!(none.unwrap().text.is_none());
    assert!(s.trace_evidence(VerifyRequest::default()).is_err());
    let requests = t.data.as_ref().unwrap().requests.as_ref().unwrap();
    assert!(requests.requests.is_empty() && requests.not_listed == 0);
    // The answers as received are held for the trace (none here: nothing was read over
    // the network); asked for, the ones naming the transactions asked for are handed out,
    // never one holding a key saved in Settings (ADR-0072).
    let answers = |txs: Vec<String>| {
        s.trace_answers(TraceAnswersRequest {
            evidence: id.clone(),
            txs,
        })
        .unwrap()
    };
    let held = answers(vec![t.report.seed_tx.clone()]);
    assert!(held.held && held.answers.is_empty());
    let named = answers::tx_name(&hash(3));
    let body = |text: String| answers::HeldAnswer {
        sha256: ct_providers::sha256_hex(text.as_bytes()),
        host: "h.example".into(),
        body: text.into_bytes(),
        names: vec![named.clone()],
    };
    s.settings
        .update(|x| x.alchemy_key = Some("saved-key-123".into()))
        .unwrap();
    s.evidence.set_answers(
        &id,
        answers::HeldAnswers {
            answers: vec![
                body(format!(r#"{{"hash":"0x{named}"}}"#)),
                body(format!(r#"{{"hash":"0x{named}","echo":"saved-key-123"}}"#)),
            ],
            not_kept: 0,
            withheld: 1,
        },
    );
    let got = answers(vec![hash(3).to_uppercase().replace("0X", "0x")]);
    assert_eq!(got.answers.len(), 1);
    assert_eq!(got.withheld, 2);
    assert_eq!(got.answers[0].names, std::slice::from_ref(&named));
    assert_eq!(
        got.answers[0].base64,
        answers::base64(format!(r#"{{"hash":"0x{named}"}}"#).as_bytes())
    );
    assert!(answers(vec![hash(1)]).answers.is_empty());
    assert!(
        !s.trace_answers(TraceAnswersRequest {
            evidence: "e0-0".into(),
            txs: vec![hash(3)],
        })
        .unwrap()
        .held
    );
    s.settings.update(|x| x.alchemy_key = None).unwrap();
    let json = serde_json::to_value(&t).unwrap();
    let back: AccountTraceView = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&back).unwrap(), json);
    // A trace that starts at the earlier address and one that goes on from another
    // trace say nothing, and nothing is written for them.
    let t = s.account_trace(req(1, &real), &mut |_| {}).await.unwrap();
    assert!(t.lookalike.is_none());
    assert!(!serde_json::to_string(&t).unwrap().contains("lookalike"));
    let mut on = req(3, &copy);
    on.continued_from = Some(format!("{} → {}", hash(1), eth(1)));
    let t = s.account_trace(on, &mut |_| {}).await.unwrap();
    assert!(t.lookalike.is_none());
}

#[tokio::test]
async fn account_address_pages_newest_first() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};
    let txs = (1..=5u32).map(|n| {
        atx(
            n,
            100 + u64::from(n),
            0,
            &eth(1),
            21_000,
            &[(eth(1), eth(2), ether(), u128::from(n))],
        )
    });
    let s = service().with_account_provider(Box::new(MemoryAccount::new(txs).with_page(2)));
    let req = |cursor: Option<String>| AccountAddressRequest {
        chain: Chain::Ethereum,
        address: eth(2).to_string(),
        cursor,
    };
    let mut seen = Vec::new();
    let mut cursor = None;
    loop {
        let v = s.account_address(req(cursor)).await.unwrap();
        seen.extend(v.transfers.iter().map(|t| t.amount));
        match v.next {
            Some(n) => cursor = Some(n),
            None => break,
        }
    }
    assert_eq!(seen, [5, 4, 3, 2, 1]);
    let bad = s
        .account_address(AccountAddressRequest {
            chain: Chain::Ethereum,
            address: "bc1qnotanethaddress".into(),
            cursor: None,
        })
        .await;
    assert!(bad.is_err());
}

/// An account source whose whole-address reads never answer: only a page of payments does.
struct OnlyPayments(ct_trace::account::testing::MemoryAccount);

#[async_trait::async_trait]
impl AccountProvider for OnlyPayments {
    fn name(&self) -> &str {
        self.0.name()
    }
    fn chain(&self) -> Chain {
        self.0.chain()
    }
    async fn tip_height(&self) -> ct_providers::Result<u64> {
        self.0.tip_height().await
    }
    async fn account(&self, _: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
        std::future::pending().await
    }
    async fn history(
        &self,
        a: &Address,
        t: Option<&Address>,
        c: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.history(a, t, c).await
    }
    async fn tx(&self, h: &str) -> ct_providers::Result<ct_core::AccountTx> {
        self.0.tx(h).await
    }
    async fn recent(
        &self,
        a: &Address,
        c: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.recent(a, c).await
    }
    async fn token_balances(
        &self,
        _: &Address,
    ) -> ct_providers::Result<Vec<ct_core::TokenBalance>> {
        std::future::pending().await
    }
    async fn freeze_state(
        &self,
        _: &ct_core::FreezeList,
        _: &Address,
    ) -> ct_providers::Result<ct_core::FreezeState> {
        std::future::pending().await
    }
}

/// ADR-0124: an address's payments and labels wait for nothing else that is read of it.
#[tokio::test]
async fn an_addresss_payments_wait_for_neither_its_facts_nor_its_holdings() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};
    let tx = || atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
    let page = |s: AppService| async move {
        s.account_address(AccountAddressRequest {
            chain: Chain::Ethereum,
            address: eth(2).to_string(),
            cursor: None,
        })
        .await
        .unwrap()
    };
    let slow = service().with_account_provider(Box::new(OnlyPayments(MemoryAccount::new([tx()]))));
    let v = tokio::time::timeout(std::time::Duration::from_secs(20), page(slow))
        .await
        .expect("the page waited for a slower read");
    assert_eq!(v.transfers.len(), 1);
    // What it no longer carries is asked for on its own.
    let s = service().with_account_provider(Box::new(MemoryAccount::new([tx()])));
    let place = || AccountPlaceRequest {
        chain: Chain::Ethereum,
        address: eth(2).to_string(),
    };
    let facts = s.account_facts(place()).await.unwrap();
    assert!(!facts.is_contract);
    let held = s.account_holdings(place()).await.unwrap();
    assert!(held.tokens.is_some() || held.tokens_error.is_some());
}
