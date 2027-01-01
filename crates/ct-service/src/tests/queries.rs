//! What the search box resolves, and the Bitcoin pages.

use super::*;
use crate::requests::{MAX_TRAIL, normalize_trail};

#[tokio::test]
async fn resolves_queries() {
    let s = service();
    // A Bitcoin transaction the source knows.
    assert!(matches!(
        s.resolve(ResolveRequest { query: format!(" {} ", txid(1).to_uppercase()) }).await.unwrap(),
        ResolveView::Transaction { txid: t, chain: Chain::Bitcoin } if t == txid(1)
    ));
    // 0x + 64 hex: Ethereum.
    assert!(matches!(
        s.resolve(ResolveRequest {
            query: format!("0x{}", "A".repeat(64))
        })
        .await
        .unwrap(),
        ResolveView::Transaction {
            chain: Chain::Ethereum,
            ..
        }
    ));
    // Unknown on Bitcoin, no Tron source in this test: not found.
    assert!(
        s.resolve(ResolveRequest {
            query: "b".repeat(64)
        })
        .await
        .is_err()
    );
    assert!(matches!(
        s.resolve(ResolveRequest {
            query: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".into()
        })
        .await
        .unwrap(),
        ResolveView::Address {
            supported: false,
            ..
        }
    ));
    let err = s
        .resolve(ResolveRequest {
            query: "hello".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(err.kind, ErrorKind::InvalidInput);
    // In plain words, without the address parser's own reason.
    assert_eq!(err.message, NOT_AN_ID);
    let cut = s
        .resolve(ResolveRequest {
            query: "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfseg".into(),
        })
        .await
        .unwrap_err();
    assert!(!cut.message.contains("bech32"), "{}", cut.message);
    assert!(cut.message.contains("Check that you copied all of it"));
    // About 60,000 addresses: the mining-pool set of 2019 is back from its authors' CC BY release.
    let n = s.status().labelled_addresses;
    assert!(n > 50_000, "{n}");
}

/// An account source that cannot be read (its host is down).
struct Down(Chain);

#[async_trait::async_trait]
impl AccountProvider for Down {
    fn name(&self) -> &str {
        "down"
    }
    fn chain(&self) -> Chain {
        self.0
    }
    async fn tip_height(&self) -> ct_providers::Result<u64> {
        Err(self.down())
    }
    async fn account(&self, _: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
        Err(self.down())
    }
    async fn history(
        &self,
        _: &Address,
        _: Option<&Address>,
        _: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        Err(self.down())
    }
    async fn tx(&self, _: &str) -> ct_providers::Result<ct_core::AccountTx> {
        Err(self.down())
    }
    async fn recent(
        &self,
        _: &Address,
        _: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        Err(self.down())
    }
}

impl Down {
    fn down(&self) -> ProviderError {
        ProviderError::Unavailable {
            source_name: "down".into(),
            detail: "no answer".into(),
        }
    }
}

/// An id Bitcoin does not have while Tron cannot be asked opened the Bitcoin page, which called the
/// payment not found. It says what is not known instead.
#[tokio::test]
async fn an_id_tron_could_not_be_asked_about_is_not_called_a_bitcoin_payment() {
    let s = service().with_account_provider(Box::new(Down(Chain::Tron)));
    let ask = |query: String| s.resolve(ResolveRequest { query });
    let e = ask("b".repeat(64)).await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unavailable);
    assert!(
        e.message
            .starts_with("This payment is not on Bitcoin, and Tron's sources are not answering"),
        "{}",
        e.message
    );
    // One that Bitcoin has never waits for Tron.
    assert!(matches!(
        ask(txid(1)).await.unwrap(),
        ResolveView::Transaction {
            chain: Chain::Bitcoin,
            ..
        }
    ));
}

/// Bitcoin as `Down` is, or answering after so many seconds that it does not have the payment.
struct SlowBitcoin(Option<u64>);

#[async_trait::async_trait]
impl BitcoinProvider for SlowBitcoin {
    fn name(&self) -> &str {
        "slow"
    }
    async fn tip_height(&self) -> ct_providers::Result<u64> {
        unreachable!()
    }
    async fn address_summary(&self, _: &Address) -> ct_providers::Result<ct_core::AddressSummary> {
        unreachable!()
    }
    async fn address_txs(
        &self,
        _: &Address,
        _: Option<&str>,
    ) -> ct_providers::Result<Vec<ct_core::UtxoTx>> {
        unreachable!()
    }
    async fn tx(&self, id: &str) -> ct_providers::Result<ct_core::UtxoTx> {
        let Some(seconds) = self.0 else {
            return Err(Down(Chain::Bitcoin).down());
        };
        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
        Err(ProviderError::NotFound(id.into()))
    }
    async fn outspends(&self, _: &str) -> ct_providers::Result<Vec<ct_core::OutputSpend>> {
        unreachable!()
    }
}

/// A Tron payment could not be found while Bitcoin's sources were down, or not before they had
/// answered (ADR-0185).
#[tokio::test(start_paused = true)]
async fn a_tron_payment_is_found_while_bitcoin_does_not_answer() {
    use ct_trace::account::testing::{atx, eth, ether};
    let t = || atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
    for (bitcoin, seconds) in [(None, 0), (Some(60), 1)] {
        let mut s = service().with_account_provider(Box::new(SoonOnly(Down(Chain::Tron), t())));
        s.provider = Box::new(SlowBitcoin(bitcoin));
        let asked = tokio::time::Instant::now();
        let query = "b".repeat(64);
        let found = s.resolve(ResolveRequest { query }).await;
        assert!(
            matches!(
                &found,
                Ok(ResolveView::Transaction {
                    chain: Chain::Tron,
                    ..
                })
            ),
            "{found:?}"
        );
        assert_eq!(asked.elapsed().as_secs(), seconds);
    }
    // Neither answers: said so, and no Bitcoin page is opened that asks it all again.
    let mut s = service().with_account_provider(Box::new(Down(Chain::Tron)));
    s.provider = Box::new(SlowBitcoin(None));
    let query = "b".repeat(64);
    let e = s.resolve(ResolveRequest { query }).await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unavailable);
    assert!(
        e.message.starts_with(
            "Bitcoin's and Tron's sources are not answering right now. Try again in a minute."
        ),
        "{}",
        e.message
    );
}

/// Nobody waits minutes for a look-up because Tron's sources hang.
#[tokio::test(start_paused = true)]
async fn a_look_up_gives_tron_up_after_a_while() {
    struct Hangs(Down);
    #[async_trait::async_trait]
    impl AccountProvider for Hangs {
        fn name(&self) -> &str {
            "hangs"
        }
        fn chain(&self) -> Chain {
            self.0.0
        }
        async fn tip_height(&self) -> ct_providers::Result<u64> {
            self.0.tip_height().await
        }
        async fn account(&self, a: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
            self.0.account(a).await
        }
        async fn history(
            &self,
            a: &Address,
            token: Option<&Address>,
            cursor: Option<&str>,
        ) -> ct_providers::Result<ct_core::HistoryPage> {
            self.0.history(a, token, cursor).await
        }
        async fn tx(&self, _: &str) -> ct_providers::Result<ct_core::AccountTx> {
            std::future::pending().await
        }
        async fn recent(
            &self,
            a: &Address,
            cursor: Option<&str>,
        ) -> ct_providers::Result<ct_core::HistoryPage> {
            self.0.recent(a, cursor).await
        }
    }
    let s = service().with_account_provider(Box::new(Hangs(Down(Chain::Tron))));
    let asked = tokio::time::Instant::now();
    let query = "b".repeat(64);
    let e = s.resolve(ResolveRequest { query }).await.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unavailable);
    assert_eq!(asked.elapsed().as_secs(), 20);
}

/// A source that answers a single look-up at once ([`AccountProvider::tx_soon`]), and refuses the call a trace makes.
struct SoonOnly(Down, ct_core::AccountTx);

#[async_trait::async_trait]
impl AccountProvider for SoonOnly {
    fn name(&self) -> &str {
        "soon"
    }
    fn chain(&self) -> Chain {
        self.0.0
    }
    async fn tip_height(&self) -> ct_providers::Result<u64> {
        self.0.tip_height().await
    }
    async fn account(&self, a: &Address) -> ct_providers::Result<ct_core::AccountSummary> {
        self.0.account(a).await
    }
    async fn history(
        &self,
        a: &Address,
        token: Option<&Address>,
        cursor: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.history(a, token, cursor).await
    }
    async fn tx(&self, hash: &str) -> ct_providers::Result<ct_core::AccountTx> {
        self.0.tx(hash).await
    }
    async fn tx_soon(&self, _: &str) -> ct_providers::Result<(ct_core::AccountTx, String)> {
        Ok((self.1.clone(), "soon".into()))
    }
    async fn recent(
        &self,
        a: &Address,
        cursor: Option<&str>,
    ) -> ct_providers::Result<ct_core::HistoryPage> {
        self.0.recent(a, cursor).await
    }
}

/// Somebody waits for a look-up: it takes the first source that answers, never the call that waits a slow one out.
#[tokio::test]
async fn a_look_up_does_not_wait_a_slow_source_out() {
    use ct_trace::account::testing::{atx, eth, ether};
    let t = atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
    let s = service().with_account_provider(Box::new(SoonOnly(Down(Chain::Tron), t)));
    let found = s
        .resolve(ResolveRequest {
            query: "b".repeat(64),
        })
        .await;
    assert!(
        matches!(
            &found,
            Ok(ResolveView::Transaction {
                chain: Chain::Tron,
                ..
            })
        ),
        "{found:?}"
    );
}

/// A rollup that cannot be read does not end the search, and is not answered with
/// "Ethereum has no such transaction" (audit ER-13).
#[tokio::test]
async fn resolving_goes_on_past_a_rollup_that_cannot_be_read() {
    use ct_trace::account::testing::{MemoryAccount, atx, eth, ether, hash};
    let on = |chain: Chain, txs: Vec<ct_core::AccountTx>| {
        let mut p = MemoryAccount::new(txs);
        p.chain = Some(chain);
        Box::new(p)
    };
    let t = atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
    // Ethereum has none, Arbitrum is down, Base has it: Base.
    let s = service()
        .with_account_provider(on(Chain::Ethereum, vec![]))
        .with_account_provider(Box::new(Down(Chain::Arbitrum)))
        .with_account_provider(on(Chain::Base, vec![t.clone()]));
    assert!(matches!(
        s.resolve(ResolveRequest { query: hash(1) }).await.unwrap(),
        ResolveView::Transaction {
            chain: Chain::Base,
            ..
        }
    ));
    // None of those that answer has it: the failed read is said, with its chain.
    let e = s
        .resolve(ResolveRequest { query: hash(2) })
        .await
        .unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unavailable);
    assert!(e.message.contains("Arbitrum One"), "{e}");
    // Ethereum itself cannot answer: its page says why, as before.
    let s = service()
        .with_account_provider(Box::new(Down(Chain::Ethereum)))
        .with_account_provider(on(Chain::Base, vec![t]));
    assert!(matches!(
        s.resolve(ResolveRequest { query: hash(1) }).await.unwrap(),
        ResolveView::Transaction {
            chain: Chain::Ethereum,
            ..
        }
    ));
}

#[tokio::test]
async fn tx_and_trace_views() {
    let s = service();
    let v = s.btc_tx(TxRequest { txid: txid(1) }).await.unwrap();
    assert_eq!(v.outputs.len(), 1);
    assert!(v.outputs[0].spent);
    assert_eq!(v.outputs[0].spent_by.as_deref(), Some(txid(2).as_str()));
    let t = s
        .btc_trace(
            TraceRequest {
                more: Vec::new(),
                txid: txid(1),
                vout: Some(0),
                to: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_txs: None,
                min_sats: Some(1),
                check_addresses: Some(false),
                share_sats: None,
                mixed_in: None,
                continued_from: None,
                as_of_height: None,
                past_start: false,
            },
            &mut |_| {},
        )
        .await
        .unwrap();
    assert_eq!(t.report.leads.len(), 1);
    assert!(t.graph.nodes.len() >= 2);
    // The trace records what it was made with: the chain tip when it finished and the
    // exact label data (each pack's file digest, and one for all of them).
    let d = t.data.as_ref().unwrap();
    assert_eq!(d.chain, Chain::Bitcoin);
    assert_eq!(d.tip_height, Some(101));
    // Its facts are judged against the tip read before its first request (ADR-0088).
    let evidence::Evidence::Bitcoin { recording } = s
        .evidence
        .get(d.evidence.as_ref().unwrap())
        .unwrap()
        .as_ref()
        .clone()
    else {
        panic!("a Bitcoin trace keeps Bitcoin evidence");
    };
    assert_eq!(recording.start_height, Some(101));
    assert_eq!(recording.tip_height, Some(101));
    assert_eq!(d.source, "memory");
    assert!(!d.cached);
    assert_eq!(d.app_version, app_version());
    assert_eq!(d.labels.digest, s.labels().digest());
    assert_eq!(d.labels.digest.len(), 64);
    let builtin = d
        .labels
        .packs
        .iter()
        .find(|p| p.origin == "built-in")
        .unwrap();
    // A built-in pack names its file in data/labels, whose digest it records.
    let file = builtin
        .file
        .as_deref()
        .expect("built-in packs name their file");
    assert!(!file.contains('/') && file.ends_with(".toml"), "{file}");
    let text = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data/labels")
            .join(file),
    )
    .unwrap();
    assert_eq!(builtin.digest, ct_labels::sha3_hex(&text));
    assert_eq!(d.labels.packs.len(), s.label_packs().len());
    // A saved trace reads back as it was written.
    let json = serde_json::to_value(&t).unwrap();
    let back: TraceView = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&back).unwrap(), json);
    // Traces saved before the record existed still read.
    let mut old = json.clone();
    old.as_object_mut().unwrap().remove("data");
    assert!(
        serde_json::from_value::<TraceView>(old)
            .unwrap()
            .data
            .is_none()
    );
    // Continuing an earlier trace follows only its share of the output, and keeps the
    // earlier mixing (amounts stay allocations).
    let share = t.report.seed_amount / 4;
    let c = s
        .btc_trace(
            TraceRequest {
                more: Vec::new(),
                txid: txid(1),
                vout: Some(0),
                to: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_txs: None,
                min_sats: Some(1),
                check_addresses: Some(false),
                share_sats: Some(share),
                mixed_in: Some(txid(9)),
                continued_from: Some(format!(
                    "{} → 1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
                    txid(7).to_uppercase()
                )),
                as_of_height: None,
                past_start: false,
            },
            &mut |_| {},
        )
        .await
        .unwrap();
    assert_eq!(c.report.seed_amount, share);
    assert_eq!(c.report.accounted(), share);
    assert_eq!(c.report.config.seed_share, Some(share));
    assert!(c.report.leads.iter().all(|l| l.mixed_in == Some(txid(9))));
    assert_eq!(
        c.report.config.continued_from,
        Some(format!("{} → 1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2", txid(7)))
    );
    // A chain back to the first trace is kept, each seed checked; very long chains keep
    // the first and the latest.
    assert_eq!(
        normalize_trail(&format!("{}:1 > {}", txid(5).to_uppercase(), txid(7))).unwrap(),
        format!("{}:1 > {}", txid(5), txid(7))
    );
    assert!(normalize_trail(&format!("{} > nope", txid(5))).is_err());
    let long = (0..20)
        .map(|i| format!("{}:{i}", txid(5)))
        .collect::<Vec<_>>();
    let kept = normalize_trail(&long.join(" > ")).unwrap();
    let kept: Vec<&str> = kept.split(" > ").collect();
    assert_eq!(kept.len(), MAX_TRAIL);
    assert_eq!(kept[0], long[0]);
    assert_eq!(kept[MAX_TRAIL - 1], long[19]);
    // How the trace went on from a seed is kept with it, and is not lost with a seed left out.
    let chain = " [past a possible payout chain]";
    let on = format!("{}:1{chain} > {}", txid(5), txid(7));
    assert_eq!(normalize_trail(&on).unwrap(), on);
    let mut far = long.clone();
    far[2].push_str(chain);
    let kept = normalize_trail(&far.join(" > ")).unwrap();
    assert!(
        kept.starts_with(&format!("{}{chain} > ", long[0])),
        "{kept}"
    );
    // The stronger one is kept where both went, and only known words are taken.
    far[3].push_str(" [through a service]");
    let kept = normalize_trail(&far.join(" > ")).unwrap();
    assert!(
        kept.starts_with(&format!("{} [through a service] > ", long[0])),
        "{kept}"
    );
    assert!(normalize_trail(&format!("{} [something]", txid(5))).is_err());
    let bad = s
        .btc_trace(
            TraceRequest {
                more: Vec::new(),
                txid: "nope".into(),
                vout: None,
                to: None,
                direction: ct_trace::Direction::Forward,
                max_hops: None,
                max_txs: None,
                min_sats: None,
                check_addresses: None,
                share_sats: None,
                mixed_in: None,
                continued_from: None,
                as_of_height: None,
                past_start: false,
            },
            &mut |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(bad.kind, ErrorKind::InvalidInput);
}

/// Blocking work runs on either kind of runtime and with none.
#[test]
fn blocking_work_runs_whatever_the_runtime() {
    assert_eq!(off_the_async_workers(|| 1), 1);
    let single = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    assert_eq!(single.block_on(async { off_the_async_workers(|| 2) }), 2);
    let multi = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .build()
        .unwrap();
    let out = multi.block_on(async {
        tokio::spawn(async { off_the_async_workers(|| 3) })
            .await
            .unwrap()
    });
    assert_eq!(out, 3);
}
