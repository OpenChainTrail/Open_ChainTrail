//! Engine tests on small synthetic transaction graphs.
//! Every test also checks conservation: leads + fees + dust = seed amount.

use ct_core::{
    Address, AddressSummary, Claim, Confidence, EntityCategory, Label, OutputSpend, UtxoTx,
};
use ct_providers::ahead::ReadAhead;
use ct_providers::bitcoin::AddressStart;
use ct_providers::{BitcoinProvider, ProviderError};
use ct_trace::testing::{
    MemoryBitcoin, Recorder, Recording, Replay, addr, coinbase, memory_history, tx, txid,
    with_funding,
};
use ct_trace::{
    Direction, FlowRole, LeadKind, MemoryLabels, NoLabels, Seed, StopReason, TraceConfig,
    TraceReport, trace_bitcoin,
};

const BTC: u64 = 100_000_000;

async fn run(p: &MemoryBitcoin, seed: Seed, config: TraceConfig) -> TraceReport {
    run_with_labels(p, &NoLabels, seed, config).await
}

/// Reading ahead changes when an answer is fetched, never what is found or recorded: the same
/// recorded chain, traced with and without it.
async fn same_when_read_ahead(
    chain: Recording,
    labels: &dyn ct_trace::LabelLookup,
    seed: Seed,
    config: TraceConfig,
) {
    let replay = Replay::new(chain);
    let mut found = Vec::new();
    for read_ahead in [false, true] {
        let ahead = ReadAhead::new(&replay);
        let recorder = Recorder::new(if read_ahead { &ahead } else { &replay });
        let report = trace_bitcoin(&recorder, labels, seed.clone(), config.clone(), &mut |_| {})
            .await
            .unwrap();
        found.push((
            serde_json::to_value(&report).unwrap(),
            serde_json::to_value(recorder.into_recording()).unwrap(),
        ));
    }
    assert_eq!(found[0].0, found[1].0);
    // Where a coin went is kept as the page read ahead shows it, or as its transaction's list.
    let but_for_spends = |kept: &serde_json::Value| {
        let mut r = kept.as_object().unwrap().clone();
        r.remove("shown_spends");
        r.remove("outspends");
        r
    };
    assert_eq!(but_for_spends(&found[0].1), but_for_spends(&found[1].1));

    // A source whose address pages show the spending transactions (ADR-0119): the same report,
    // no spend list asked for a coin whose page shows its spend, and the recording replays.
    let paged = Paged(replay);
    let ahead = ReadAhead::new(&paged);
    let recorder = Recorder::new(&ahead);
    let report = trace_bitcoin(&recorder, labels, seed.clone(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(&report).unwrap(), found[0].0);
    let kept = recorder.into_recording();
    for (coin, spend) in &kept.shown_spends {
        let (txid, vout) = coin.rsplit_once(':').unwrap();
        let by = &paged.0.recording().txs[spend.spending_txid.as_ref().unwrap()];
        let shown = ct_core::OutputSpend::shown_by(by, txid, vout.parse().unwrap());
        assert_eq!(shown.as_ref(), Some(spend));
    }
    let whole = serde_json::to_value(&kept).unwrap();
    assert_eq!(but_for_spends(&whole), but_for_spends(&found[0].1));
    let again = Replay::new(kept);
    let report = trace_bitcoin(&again, labels, seed, config, &mut |_| {})
        .await
        .unwrap();
    assert_eq!(serde_json::to_value(&report).unwrap(), found[0].0);
}

/// A recorded chain whose address pages hold the address's transactions, as Esplora's do.
struct Paged(Replay);

#[async_trait::async_trait]
impl BitcoinProvider for Paged {
    fn name(&self) -> &str {
        self.0.name()
    }
    async fn tip_height(&self) -> Result<u64, ProviderError> {
        self.0.tip_height().await
    }
    async fn address_summary(&self, a: &Address) -> Result<AddressSummary, ProviderError> {
        self.0.address_summary(a).await
    }
    async fn address_start(&self, a: &Address) -> Result<AddressStart, ProviderError> {
        Ok(AddressStart {
            summary: Some(self.0.address_summary(a).await?),
            txs: memory_history(self.0.recording().txs.values(), a),
        })
    }
    async fn address_txs(
        &self,
        a: &Address,
        after: Option<&str>,
    ) -> Result<Vec<UtxoTx>, ProviderError> {
        self.0.address_txs(a, after).await
    }
    async fn tx(&self, t: &str) -> Result<UtxoTx, ProviderError> {
        self.0.tx(t).await
    }
    async fn outspends(&self, t: &str) -> Result<Vec<OutputSpend>, ProviderError> {
        self.0.outspends(t).await
    }
}

async fn run_with_labels(
    p: &MemoryBitcoin,
    labels: &dyn ct_trace::LabelLookup,
    seed: Seed,
    config: TraceConfig,
) -> TraceReport {
    let recorder = Recorder::new(p);
    let r = trace_bitcoin(&recorder, labels, seed.clone(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    same_when_read_ahead(recorder.into_recording(), labels, seed, config).await;
    assert_eq!(r.accounted(), r.seed_amount, "conservation: {r:#?}");
    // Every sum a saved result is checked by (ADR-0088 part B) holds for the engine's own.
    let graph = ct_trace::graph::build(&r);
    assert_eq!(ct_trace::sums::bitcoin_fault(&r, &graph), None, "{r:#?}");
    r
}

fn forward() -> TraceConfig {
    TraceConfig {
        min_amount: Some(1),
        ..Default::default()
    }
}

/// Victim (addr 1) pays scammer (addr 2) 1 BTC in tx 1.
fn victim_payment() -> ct_core::UtxoTx {
    tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(2), BTC)],
    )
}

#[tokio::test]
async fn simple_chain_ends_at_rest() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 10_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Payment {
            txid: txid(1),
            address: addr(2),
        },
        forward(),
    )
    .await;

    assert_eq!(r.seed_amount, BTC);
    assert_eq!(r.leads.len(), 1);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::AtRest);
    assert_eq!(lead.address, Some(addr(3)));
    assert_eq!(lead.amount, BTC - 10_000);
    assert_eq!(lead.hops, 1);
    assert_eq!(lead.confidence, Confidence::Certain);
    // Nothing mixed on the way: the amount is an on-chain fact.
    assert_eq!(lead.mixed_in, None);
    assert_eq!(lead.claim, Claim::Fact);
    assert_eq!(lead.path, vec![txid(1), txid(2)]);
    assert_eq!(r.stats.fees, 10_000);
}

/// Re-run as of a block (a saved trace's recorded tip): a spend in a later block had not
/// happened, so the funds are at rest where they were; at or after it they are followed.
#[tokio::test]
async fn as_of_a_block_later_spends_are_ignored() {
    let t2 = tx(
        &txid(2),
        102,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 10_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let seed = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let as_of = |h| TraceConfig {
        as_of_height: Some(h),
        ..forward()
    };
    let r = run(&p, seed(), as_of(101)).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::AtRest);
    assert_eq!(l.address, Some(addr(2)));
    assert_eq!(l.amount, BTC);
    assert_eq!(l.claim, Claim::Fact);
    assert_eq!(l.title, "Funds at rest (unspent as of block 101)");
    assert_eq!(r.config.as_of_height, Some(101));

    let r = run(&p, seed(), as_of(102)).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    assert_eq!(r.leads[0].address, Some(addr(3)));

    // A seed after the block (or unconfirmed) did not exist then.
    let e = trace_bitcoin(&p, &NoLabels, seed(), as_of(99), &mut |_| {})
        .await
        .unwrap_err();
    assert!(e.to_string().contains("after block 99"), "{e}");
}

#[tokio::test]
async fn mixed_funds_split_pro_rata() {
    // Scammer spends the 1 BTC together with 3 BTC of other funds into 2 + 1.999 BTC.
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), BTC),
            (&txid(800), 0, &addr(4), 3 * BTC),
        ],
        &[(&addr(5), 2 * BTC), (&addr(6), 1_999 * BTC / 1000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    let at = |n: u8| {
        r.leads
            .iter()
            .find(|l| l.address == Some(addr(n)))
            .unwrap()
            .amount
    };
    assert_eq!(at(5), BTC / 2); // 1 × 2/4
    assert_eq!(at(6), 49_975_000); // 1 × 1.999/4
    // Every transfer out of the mixing transaction is marked too.
    assert!(
        r.flows
            .iter()
            .filter(|f| f.txid == txid(2))
            .all(|f| f.mixed_in == Some(txid(2)))
    );
    // The amounts are a pro-rata allocation after mixing, not on-chain facts.
    for l in &r.leads {
        assert_eq!(l.mixed_in, Some(txid(2)), "{l:#?}");
        assert_eq!(l.confidence, Confidence::Medium);
        match &l.claim {
            Claim::Inference {
                heuristic,
                evidence,
                ..
            } => {
                assert_eq!(heuristic, "allocation.pro_rata");
                assert!(evidence[0].contains(&txid(2)), "{evidence:?}");
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(r.stats.fees, 25_000);
}

#[tokio::test]
async fn coinjoin_is_a_mixer_endpoint() {
    let cj_inputs: Vec<(String, u32, ct_core::Address, u64)> = (0..5)
        .map(|i| {
            if i == 0 {
                (txid(1), 0, addr(2), BTC)
            } else {
                (txid(700 + i), 0, addr(50 + i as u8), BTC)
            }
        })
        .collect();
    let ins: Vec<(&str, u32, &ct_core::Address, u64)> = cj_inputs
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let outs_addrs: Vec<_> = (0..5).map(|i| addr(60 + i)).collect();
    let outs: Vec<(&ct_core::Address, u64)> = outs_addrs.iter().map(|a| (a, BTC / 2)).collect();
    let cj = tx(&txid(2), 101, &ins, &outs);
    let p = MemoryBitcoin::new([victim_payment(), cj]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    assert_eq!(r.leads.len(), 1);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.category, Some(EntityCategory::Mixer));
    assert_eq!(lead.amount, BTC);
    assert_eq!(lead.confidence, Confidence::High);
    assert!(matches!(lead.claim, Claim::Inference { .. }));
}

#[tokio::test]
async fn busy_wallet_stops_the_trace() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(7), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(7), BTC - 1_000)],
        &[(&addr(8), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]).with_summary(&addr(7), 20_000, 5_000);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.category, Some(EntityCategory::UnknownService));
    assert_eq!(lead.address, Some(addr(7)));
    assert_eq!(lead.confidence, Confidence::High);
    // tx 3 is never fetched: the trace stopped at the service.
    assert_eq!(p.call_count("tx"), 2);
}

#[tokio::test]
async fn labelled_scam_wallet_is_followed_however_busy() {
    // Address 7 collected many victim payments (busy), but it is labelled as a scam: the
    // trace follows it on instead of calling it a service.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(7), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(7), BTC - 1_000)],
        &[(&addr(8), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]).with_summary(&addr(7), 20_000, 5_000);
    let labels = MemoryLabels::new([label(
        7,
        "Example scam",
        EntityCategory::Scam,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::UnknownService)),
        "{:#?}",
        r.leads
    );
    assert_eq!(r.leads[0].address, Some(addr(8)));
    assert_eq!(r.leads[0].kind, LeadKind::AtRest);
    assert!(r.labels_seen.iter().any(|l| l.address == addr(7)));
}

#[tokio::test]
async fn whirlpool_tx0_premix_is_a_mixer_and_change_is_followed() {
    // The scammer's coin goes into a Tx0: 6 premix outputs of 5,010,000 sats (0.05 BTC
    // pool), an OP_RETURN, the coordinator fee and change.
    const PREMIX: u64 = 5_010_000;
    let coin = 6 * PREMIX + 250_000 + 2_000_000 + 1_000;
    let pay = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), coin), (&addr(4), BTC - coin - 1_000)],
    );
    let mut outs: Vec<(ct_core::Address, u64)> = (0..6).map(|i| (addr(40 + i), PREMIX)).collect();
    outs.push((addr(50), 250_000));
    outs.push((addr(51), 2_000_000));
    let outs: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    let mut tx0 = tx(&txid(3), 102, &[(&txid(2), 0, &addr(3), coin)], &outs);
    tx0.outputs.push(ct_core::TxOutput {
        index: tx0.outputs.len() as u32,
        address: None,
        value: 0,
        script_type: ct_core::ScriptType::OpReturn,
        script_pubkey: String::new(),
    });
    let p = MemoryBitcoin::new([victim_payment(), pay, tx0]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let mixer = r
        .leads
        .iter()
        .find(|l| l.category == Some(EntityCategory::Mixer))
        .expect("a Whirlpool lead");
    assert_eq!(mixer.txid.as_deref(), Some(txid(3).as_str()));
    assert_eq!(mixer.amount, 6 * PREMIX);
    assert_eq!(mixer.confidence, Confidence::High);
    assert!(mixer.title.contains("Whirlpool"), "{}", mixer.title);
    // Change and the coordinator fee are followed as ordinary outputs (here: at rest).
    for (a, v) in [(addr(51), 2_000_000), (addr(50), 250_000)] {
        let l = r
            .leads
            .iter()
            .find(|l| l.address == Some(a.clone()))
            .expect("lead");
        assert_eq!(l.kind, LeadKind::AtRest);
        assert_eq!(l.amount, v);
    }
    // No service: the Tx0's 9 outputs are not a batch payout.
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::UnknownService))
    );
}

#[tokio::test]
async fn oversized_share_or_minimum_is_refused() {
    let p = MemoryBitcoin::new([victim_payment()]);
    let seed = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    for config in [
        TraceConfig {
            seed_share: Some(BTC + 1),
            ..forward()
        },
        TraceConfig {
            min_amount: Some(BTC + 1),
            ..forward()
        },
    ] {
        let e = trace_bitcoin(&p, &NoLabels, seed(), config, &mut |_| {})
            .await
            .unwrap_err();
        assert!(e.to_string().contains("larger than"), "{e}");
    }
    let zero = TraceConfig {
        seed_share: Some(0),
        ..forward()
    };
    let e = trace_bitcoin(&p, &NoLabels, seed(), zero, &mut |_| {})
        .await
        .unwrap_err();
    assert!(e.to_string().contains("nothing to trace"), "{e}");
    assert_eq!(ct_trace::btc::default_min_amount(540), 5);
    assert_eq!(ct_trace::btc::default_min_amount(50_000_000), 50_000);
    assert_eq!(ct_trace::btc::default_min_amount(200_000), 1_000);
}

/// TRACING.md §2 "The start": a whole transaction whose outputs outside OP_RETURN hold
/// nothing (a burn) has no seed outputs. Backward its amount is still the sum of all its
/// outputs, traced back to the coins that paid it; forward its amount is 0, refused under the
/// default minimum and traced to nothing under a minimum of 0.
#[tokio::test]
async fn a_whole_transaction_burning_everything() {
    // A coinbase (block 98) pays 1,000,000 sats to addr 1; tx 2 sends 990,000 of them to an
    // OP_RETURN and pays 10,000 in fees.
    let mined = coinbase(&txid(10), 98, &addr(1), 1_000_000);
    let mut burn = tx(&txid(2), 100, &[(&txid(10), 0, &addr(1), 1_000_000)], &[]);
    burn.outputs.push(ct_core::TxOutput {
        index: 0,
        address: None,
        value: 990_000,
        script_type: ct_core::ScriptType::OpReturn,
        script_pubkey: String::new(),
    });
    burn.fee = 10_000;
    let p = MemoryBitcoin::new([mined, burn]);
    let seed = || Seed::Tx { txid: txid(2) };

    let back = TraceConfig {
        direction: Direction::Backward,
        ..Default::default()
    };
    let r = run(&p, seed(), back).await;
    assert_eq!(r.seed_amount, 990_000);
    assert!(r.seed_outputs.is_empty(), "{:#?}", r.seed_outputs);
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::Mined);
    assert_eq!(l.title, "Newly mined coins (block 98)");
    assert_eq!(l.amount, 990_000);
    assert_eq!(l.claim, Claim::Fact);

    let e = trace_bitcoin(&p, &NoLabels, seed(), TraceConfig::default(), &mut |_| {})
        .await
        .unwrap_err();
    assert!(
        e.to_string()
            .contains("larger than the amount traced (0 sats)"),
        "{e}"
    );

    let none = TraceConfig {
        min_amount: Some(0),
        ..Default::default()
    };
    let r = run(&p, seed(), none).await;
    assert_eq!(r.seed_amount, 0);
    assert!(r.seed_outputs.is_empty());
    assert!(r.leads.is_empty() && r.flows.is_empty() && r.small_branches.is_empty());
    assert_eq!(r.stats.txs_examined, 1);
}

#[tokio::test]
async fn whole_tx_seed_outputs_are_checked_as_endpoints() {
    // Tracing a whole transaction: its output to a labelled exchange is an endpoint at once
    // (hop 0), not followed into the exchange's next payout.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(10), BTC / 2), (&addr(11), BTC / 2 - 1_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let labels = MemoryLabels::new([label(
        10,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(&p, &labels, Seed::Tx { txid: txid(2) }, forward()).await;
    let ex = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(10)))
        .expect("exchange lead");
    assert_eq!(ex.kind, LeadKind::Endpoint);
    assert_eq!(ex.category, Some(EntityCategory::Exchange));
    assert_eq!(ex.hops, 0);
    assert_eq!(ex.amount, BTC / 2);
    assert!(r.labels_seen.iter().all(|l| l.address != addr(10)));
}

/// A coin of exactly the minimum is followed; one satoshi under it is a small branch.
#[tokio::test]
async fn a_coin_at_the_minimum_is_followed_and_one_under_it_is_not() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 101_000), (&addr(4), 100_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    for (min, below) in [(99_999, 0), (100_000, 0), (100_001, 100_000)] {
        let r = run(
            &p,
            Seed::Output {
                txid: txid(1),
                vout: 0,
            },
            TraceConfig {
                min_amount: Some(min),
                ..forward()
            },
        )
        .await;
        assert_eq!(r.stats.below_threshold, below, "minimum {min}");
        let led = r.leads.iter().any(|l| l.address == Some(addr(4)));
        assert_eq!(led, below == 0, "minimum {min}");
    }
}

#[tokio::test]
async fn small_branches_are_listed_with_their_coins() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 101_000), (&addr(4), 100_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            min_amount: Some(1_000_000),
            ..forward()
        },
    )
    .await;
    assert_eq!(r.stats.below_threshold, 100_000);
    let b = &r.small_branches[0];
    assert_eq!(
        (b.txid.as_str(), b.vout, b.amount, b.hop),
        (txid(2).as_str(), Some(1), 100_000, 1)
    );
    assert_eq!(b.address, Some(addr(4)));
}

#[tokio::test]
async fn unconfirmed_funds_at_rest_are_not_a_fact() {
    let mut t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 1_000)],
    );
    t2.block = None;
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::AtRest);
    assert_eq!(l.title, "Funds at rest (unconfirmed)");
    assert_eq!(l.confidence, Confidence::Medium);
    assert!(matches!(l.claim, Claim::Inference { .. }));

    // An endpoint reached through the unconfirmed transaction is at most Medium too.
    let mut t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 1_000)],
    );
    t2.block = None;
    let p = MemoryBitcoin::new([victim_payment(), t2]).with_summary(&addr(3), 20_000, 5_000);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::Endpoint);
    assert_eq!(l.confidence, Confidence::Medium);
    let Claim::Inference { evidence, .. } = &l.claim else {
        panic!("{:?}", l.claim)
    };
    assert!(evidence.iter().any(|e| e.contains("not confirmed")));
}

#[tokio::test]
async fn a_coin_reached_again_after_it_was_followed_is_not_split() {
    // The seed splits into A (0.6) and B (0.4); tx 3 spends both into X (0.9) and Y (0.1).
    // A is followed first, so X is reached twice: 0.54 from A, then 0.36 from B. The 0.36
    // part is under the minimum (0.39 BTC) but X was already followed, so it goes the same way
    // and the lead at X gets both parts; only Y is a small branch.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), 60_000_000), (&addr(4), 40_000_000 - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(3), 60_000_000),
            (&txid(2), 1, &addr(4), 40_000_000 - 1_000),
        ],
        &[(&addr(5), 90_000_000), (&addr(6), 10_000_000 - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            min_amount: Some(39_000_000),
            ..forward()
        },
    )
    .await;
    let x = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(5)))
        .expect("lead at X");
    assert!(x.amount > 89_000_000, "{}", x.amount);
    assert!(
        r.small_branches.iter().all(|b| b.address == Some(addr(6))),
        "{:#?}",
        r.small_branches
    );
    // One flow per transfer, not one per part.
    assert_eq!(
        r.flows
            .iter()
            .filter(|f| f.txid == txid(3) && f.to == Some(addr(5)))
            .count(),
        2,
        "one from each input coin"
    );
}

#[tokio::test]
async fn change_back_to_the_start_address_does_not_make_it_an_endpoint() {
    // The start address (2, busy) pays 0.1 BTC on and sends the rest back to itself; the
    // trace continues from it instead of calling it a service one hop later.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(6), 10_000_000), (&addr(2), BTC - 10_001_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 1, &addr(2), BTC - 10_001_000)],
        &[(&addr(7), BTC - 10_002_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]).with_summary(&addr(2), 20_000, 5_000);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert!(
        r.leads.iter().all(|l| l.address != Some(addr(2))),
        "{:#?}",
        r.leads
    );
    assert!(r.leads.iter().any(|l| l.address == Some(addr(7))));
}

#[tokio::test]
async fn sanctioned_individuals_are_followed_and_entities_stop() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(7), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(7), BTC - 1_000)],
        &[(&addr(8), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let seed = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let sdn = |kind: &str| {
        let mut l = label(
            7,
            "EXAMPLE PERSON",
            EntityCategory::Sanctioned,
            Confidence::High,
        );
        l.note = Some(format!("SDN uid 1; {kind}; programs: CYBER2"));
        l
    };
    // A person on the list: followed through, listed as passed.
    let r = run_with_labels(
        &p,
        &MemoryLabels::new([sdn("Individual")]),
        seed(),
        forward(),
    )
    .await;
    assert_eq!(r.leads[0].address, Some(addr(8)));
    assert!(r.labels_seen.iter().any(|l| l.address == addr(7)));
    // An entity on the list (an exchange, a mixer): the trace stops there.
    let r = run_with_labels(&p, &MemoryLabels::new([sdn("Entity")]), seed(), forward()).await;
    assert_eq!(r.leads[0].address, Some(addr(7)));
    assert_eq!(r.leads[0].category, Some(EntityCategory::Sanctioned));
}

#[tokio::test]
async fn coinjoin_change_matched_by_amount_is_followed() {
    // A JoinMarket-style round: 4 participants each put in one coin and get 0.1 BTC; the
    // traced participant (1 BTC in) gets 0.9 BTC + 400 sats fee back as change. The change
    // is followed; only 0.1 BTC (minus the fee received) counts as mixed.
    const E: u64 = 10_000_000;
    let mut cj_in: Vec<(String, u32, ct_core::Address, u64)> = vec![(txid(1), 0, addr(2), BTC)];
    for i in 0..3u8 {
        cj_in.push((
            txid(50 + u32::from(i)),
            0,
            addr(50 + i),
            30_000_000 + u64::from(i) * 7_000_000,
        ));
    }
    let cj_in_ref: Vec<(&str, u32, &ct_core::Address, u64)> = cj_in
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let mut outs: Vec<(ct_core::Address, u64)> = (0..4u8).map(|i| (addr(60 + i), E)).collect();
    outs.push((addr(70), BTC - E + 400));
    for i in 0..3u64 {
        outs.push((addr(71 + i as u8), 30_000_000 + i * 7_000_000 - E - 900));
    }
    let outs_ref: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    let cj = tx(&txid(2), 101, &cj_in_ref, &outs_ref);
    let p = MemoryBitcoin::new([victim_payment(), cj]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let mixer = r
        .leads
        .iter()
        .find(|l| l.category == Some(EntityCategory::Mixer))
        .expect("mixer lead");
    let change = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(70)))
        .expect("change followed");
    assert_eq!(change.amount, BTC - E + 400);
    assert_eq!(mixer.amount, E - 400);
    // Amounts after the CoinJoin rest on the change match: not on-chain facts.
    assert_eq!(change.mixed_in.as_deref(), Some(txid(2).as_str()));
    // The change flow says how it was matched.
    let flow = r
        .flows
        .iter()
        .find(|f| f.to == Some(addr(70)))
        .expect("change flow");
    let FlowRole::Change { evidence, .. } = &flow.role else {
        panic!("{flow:?}")
    };
    assert!(evidence[0].contains("matched by amount"), "{evidence:?}");
}

#[tokio::test]
async fn a_failed_address_check_is_reported_not_skipped() {
    // Address 7 cannot be checked (data source down): the branch stops there as "not
    // followed: data error", instead of being treated as a plain address and followed on.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(7), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(7), BTC - 1_000)],
        &[(&addr(8), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]).with_failing_summary(&addr(7));
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.address, Some(addr(7)));
    assert!(
        matches!(&l.kind, LeadKind::Unexplored { stop: StopReason::Error(e) } if e.contains("address check failed")),
        "{:?}",
        l.kind
    );
    assert_eq!(r.stats.address_checks_failed, 1);
}

#[tokio::test]
async fn the_budget_also_limits_lookups() {
    // tx 2 fans out to 40 addresses; with a budget of 2 transactions nothing more is
    // fetched or looked up for those 40 coins.
    let outs: Vec<(ct_core::Address, u64)> =
        (0..40u8).map(|i| (addr(100 + i), 2_000_000)).collect();
    let outs: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    let t2 = tx(&txid(2), 101, &[(&txid(1), 0, &addr(2), BTC)], &outs);
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_txs: 2,
            ..forward()
        },
    )
    .await;
    assert!(r.stats.budget_exhausted);
    assert_eq!(p.call_count("address_summary"), 0);
    assert!(
        p.call_count("outspends") <= 2,
        "{}",
        p.call_count("outspends")
    );
    assert_eq!(r.leads.len(), 40);
}

#[tokio::test]
async fn a_payout_of_newly_mined_coins_is_a_mining_pool() {
    // Two coinbase outputs paid out to 60 miners: traced back, the funds come from mining.
    let cb1 = coinbase(&txid(21), 100, &addr(9), 3 * BTC);
    let cb2 = coinbase(&txid(22), 101, &addr(9), 3 * BTC);
    let outs: Vec<(ct_core::Address, u64)> =
        (0..60u8).map(|i| (addr(100 + i), 9_000_000)).collect();
    let outs: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    let payout = tx(
        &txid(23),
        110,
        &[
            (&txid(21), 0, &addr(9), 3 * BTC),
            (&txid(22), 0, &addr(9), 3 * BTC),
        ],
        &outs,
    );
    let p = MemoryBitcoin::new([cb1, cb2, payout]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(23),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            ..forward()
        },
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.category, Some(EntityCategory::MiningPool));
    assert!(l.title.contains("mining pool"), "{}", l.title);
}

#[tokio::test]
async fn a_lightning_channel_close_makes_amounts_allocations() {
    // The traced coin funds a channel (2-of-2); its close pays the two parties' balances,
    // which can include off-chain payments: not on-chain facts.
    let mut close = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), 60_000_000), (&addr(4), 40_000_000 - 1_000)],
    );
    close.inputs[0].witness_script = Some(format!(
        "OP_PUSHNUM_2 OP_PUSHBYTES_33 02{a} OP_PUSHBYTES_33 03{a} OP_PUSHNUM_2 OP_CHECKMULTISIG",
        a = "11".repeat(32)
    ));
    let p = MemoryBitcoin::new([victim_payment(), close]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    for l in &r.leads {
        assert_eq!(l.mixed_in.as_deref(), Some(txid(2).as_str()), "{l:?}");
        assert!(l.confidence <= Confidence::Medium);
        // No lower bound past a channel close (TRACING.md §5).
        assert_eq!(l.certain, 0, "{l:?}");
    }
    assert!(
        r.flows
            .iter()
            .any(|f| f.note.as_deref().is_some_and(|n| n.contains("Lightning")))
    );
}

#[tokio::test]
async fn deposit_consolidation_is_a_service_endpoint() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    // addr 9 (deposit address) is swept with 59 other deposits.
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> =
        vec![(txid(2), 0, addr(9), BTC - 1_000)];
    for i in 0..59u8 {
        ins.push((txid(1000 + i as u32), 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let sweep = tx(&txid(3), 102, &ins_ref, &[(&addr(250), 150 * BTC / 100)]);
    let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, sweep]));
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.address, Some(addr(9)));
    assert_eq!(lead.txid, Some(txid(3)));
    assert!(
        lead.title
            .contains("deposit swept together with 59 other addresses"),
        "{}",
        lead.title
    );
    assert_eq!(lead.confidence, Confidence::Medium);
}

#[tokio::test]
async fn labels_take_priority() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(10), BTC - 1_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let labels = MemoryLabels::new([Label {
        address: addr(10),
        entity: "Example Exchange".into(),
        category: EntityCategory::Exchange,
        claim: Claim::Attribution {
            source: "test".into(),
            confidence: Confidence::High,
            as_of: None,
            url: None,
        },
        note: None,
    }]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let lead = &r.leads[0];
    assert_eq!(lead.title, "Example Exchange (exchange)");
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert!(matches!(lead.claim, Claim::Attribution { .. }));
}

#[tokio::test]
async fn hop_limit_and_budget() {
    // Chain: 1 → 2 → 3 → 4.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(11), BTC)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(11), BTC)],
        &[(&addr(12), BTC)],
    );
    let t4 = tx(
        &txid(4),
        103,
        &[(&txid(3), 0, &addr(12), BTC)],
        &[(&addr(13), BTC)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3, t4]);

    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_hops: 2,
            ..forward()
        },
    )
    .await;
    let lead = &r.leads[0];
    assert_eq!(
        lead.kind,
        LeadKind::Unexplored {
            stop: StopReason::HopLimit
        }
    );
    assert_eq!(lead.address, Some(addr(12)));
    assert_eq!(lead.hops, 2);

    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_txs: 2,
            ..forward()
        },
    )
    .await;
    assert_eq!(
        r.leads[0].kind,
        LeadKind::Unexplored {
            stop: StopReason::Budget
        }
    );
    assert!(r.stats.budget_exhausted);
    assert_eq!(r.stats.txs_examined, 2);
}

/// Two parts of one payment spent together: once the budget is used up the second still goes
/// where the first went, whether the trace read the payment's spend list or was shown the
/// first part's spend by its address's page (`run` traces both ways).
#[tokio::test]
async fn a_part_whose_sibling_was_followed_goes_the_same_way_past_the_budget() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(11), 60_000_000), (&addr(12), 40_000_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(11), 60_000_000),
            (&txid(2), 1, &addr(12), 40_000_000),
        ],
        &[(&addr(13), 50_000_000), (&addr(14), 50_000_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_txs: 3,
            ..forward()
        },
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.address != Some(addr(12)) && l.address != Some(addr(11))),
        "{:?}",
        r.leads
    );
    assert_eq!(r.leads.iter().map(|l| l.amount).sum::<u64>(), BTC);
}

#[tokio::test]
async fn small_branches_are_accounted_as_dust() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(14), BTC - 500_000), (&addr(15), 400_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            min_amount: Some(1_000_000),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(r.leads.len(), 1);
    assert_eq!(r.stats.below_threshold, 400_000);
}

#[tokio::test]
async fn converging_paths_add_up_without_refetching() {
    // Seed pays the scammer twice in one tx; both outputs are spent together.
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(2), BTC / 2), (&addr(3), BTC / 2)],
    );
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), BTC / 2),
            (&txid(1), 1, &addr(3), BTC / 2),
        ],
        &[(&addr(16), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([t1, t2]);
    let r = run(&p, Seed::Tx { txid: txid(1) }, forward()).await;
    assert_eq!(r.leads.len(), 1);
    assert_eq!(r.leads[0].amount, BTC - 2_000);
    assert_eq!(p.call_count("tx"), 2);
}

#[tokio::test]
async fn peel_chain_is_followed_along_change() {
    // 10 BTC peels 0.1 BTC (round payment) twice; change is non-round and 5x+ larger.
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), 10 * BTC + 1_000)],
        &[(&addr(2), 10 * BTC)],
    );
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), 10 * BTC)],
        &[(&addr(20), 10_000_000), (&addr(21), 989_987_651)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 1, &addr(21), 989_987_651)],
        &[(&addr(22), 10_000_000), (&addr(23), 979_975_303)],
    );
    let p = MemoryBitcoin::new([t1, t2, t3]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    assert_eq!(r.stats.peel_steps, 2);
    let change_flows: Vec<_> = r
        .flows
        .iter()
        .filter(|f| matches!(f.role, FlowRole::Change { .. }))
        .collect();
    assert_eq!(change_flows.len(), 2);
    assert!(change_flows.iter().all(|f| f.peel));
    // Each change flow says which signals picked it ("Why am I seeing this?", ADR-0036).
    for f in &change_flows {
        let FlowRole::Change { evidence, .. } = &f.role else {
            unreachable!()
        };
        assert!(!evidence.is_empty(), "{f:?}");
    }
    // Peeled payments and the remaining balance are all leads.
    assert_eq!(r.leads.len(), 3);
}

#[tokio::test]
async fn backward_finds_mined_coins_and_service_withdrawals() {
    // addr 30 mined 6.25 BTC; a service paid addr 31 1 BTC in a 60-output batch.
    let cb = coinbase(&txid(10), 50, &addr(30), 625_000_000);
    let batch_addrs: Vec<_> = (0..59u8).map(|i| addr(120 + i)).collect();
    let a31 = addr(31);
    let mut batch_outs: Vec<(&ct_core::Address, u64)> = vec![(&a31, BTC)];
    batch_outs.extend(batch_addrs.iter().map(|a| (a, 1_000_000)));
    let hot = addr(200);
    let batch = tx(
        &txid(11),
        60,
        &[(&txid(999), 0, &hot, 200 * BTC)],
        &batch_outs,
    );
    // Seed: addr 30 and addr 31 fund a payment to addr 32.
    let seed = tx(
        &txid(12),
        70,
        &[
            (&txid(10), 0, &addr(30), 625_000_000),
            (&txid(11), 0, &addr(31), BTC),
        ],
        &[(&addr(32), 725_000_000 - 5_000)],
    );
    let p = MemoryBitcoin::new([cb, batch, seed]);
    let r = run(
        &p,
        Seed::Tx { txid: txid(12) },
        TraceConfig {
            direction: Direction::Backward,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;

    let mined = r.leads.iter().find(|l| l.kind == LeadKind::Mined).unwrap();
    let service = r
        .leads
        .iter()
        .find(|l| l.kind == LeadKind::Endpoint)
        .unwrap();
    assert_eq!(mined.txid, Some(txid(10)));
    assert_eq!(service.category, Some(EntityCategory::UnknownService));
    // The service is the payout transaction as a whole, not one of its input addresses.
    assert_eq!(service.address, None);
    assert!(service.txid.is_some());
    let _ = hot;
    // Pro-rata by input value: 6.25 : 1, rounded down; the rounding (under one unit per
    // input) is counted with fees.
    assert_eq!(mined.amount + service.amount + r.stats.fees, r.seed_amount);
    assert!(r.stats.fees < 2);
    assert!(mined.amount > 6 * service.amount);
}

#[tokio::test]
async fn bad_seed_is_an_error() {
    let p = MemoryBitcoin::new([victim_payment()]);
    let err = trace_bitcoin(
        &p,
        &NoLabels,
        Seed::Payment {
            txid: txid(1),
            address: addr(99),
        },
        forward(),
        &mut |_| {},
    )
    .await;
    assert!(err.is_err());
    assert!(
        trace_bitcoin(
            &p,
            &NoLabels,
            Seed::Tx { txid: txid(77) },
            forward(),
            &mut |_| {}
        )
        .await
        .is_err()
    );
}

fn label(n: u8, entity: &str, category: EntityCategory, confidence: Confidence) -> Label {
    Label {
        address: addr(n),
        entity: entity.into(),
        category,
        claim: Claim::Attribution {
            source: "test-pack".into(),
            confidence,
            as_of: None,
            url: Some("https://example.org/list".into()),
        },
        note: None,
    }
}

/// Deposit address 9 is swept with 59 others; one co-spent address (100) is a labelled
/// exchange wallet, so the deposit is that exchange's.
fn sweep_graph() -> MemoryBitcoin {
    sweep_with(59)
}

/// The coin at address 9 swept together with `others` addresses, 100 and up.
fn sweep_with(others: u8) -> MemoryBitcoin {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> =
        vec![(txid(2), 0, addr(9), BTC - 1_000)];
    for i in 0..others {
        ins.push((txid(1000 + i as u32), 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let paid = (100 + u64::from(others) * 50 / 59) * BTC / 100;
    let sweep = tx(&txid(3), 102, &ins_ref, &[(&addr(250), paid)]);
    MemoryBitcoin::new(with_funding([victim_payment(), t2, sweep]))
}

#[tokio::test]
async fn consolidation_is_named_by_a_co_spent_label() {
    let p = sweep_graph();
    let labels = MemoryLabels::new([label(
        100,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let lead = &r.leads[0];
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert!(
        lead.title
            .starts_with("Likely Example Exchange (exchange): deposit swept"),
        "{}",
        lead.title
    );
    assert_eq!(lead.address, Some(addr(9)));
    // Shape (Medium, 60 inputs) and label (High) must both hold: Medium.
    assert_eq!(lead.confidence, Confidence::Medium);
    match &lead.claim {
        Claim::Inference {
            heuristic,
            evidence,
            ..
        } => {
            assert_eq!(heuristic, "label.same_wallet");
            assert!(
                evidence
                    .iter()
                    .any(|e| e.contains("https://example.org/list"))
            );
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn consolidation_named_by_swept_destination_is_capped_at_medium() {
    let p = sweep_graph();
    let labels = MemoryLabels::new([label(
        250,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let lead = &r.leads[0];
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert_eq!(lead.confidence, Confidence::Medium);
}

#[tokio::test]
async fn weak_labels_are_reported_but_do_not_stop() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(10), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(10), BTC - 1_000)],
        &[(&addr(11), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let labels = MemoryLabels::new([label(
        10,
        "Rumoured Exchange",
        EntityCategory::Exchange,
        Confidence::Low,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert_eq!(r.leads[0].kind, LeadKind::AtRest);
    assert_eq!(r.leads[0].address, Some(addr(11)));
    assert_eq!(r.labels_seen.len(), 1);
    assert_eq!(r.labels_seen[0].entity, "Rumoured Exchange");
}

#[tokio::test]
async fn backward_batch_payout_is_named_by_sender_label() {
    let hot = addr(200);
    let batch_addrs: Vec<_> = (0..59u8).map(|i| addr(120 + i)).collect();
    let a31 = addr(31);
    let mut outs: Vec<(&ct_core::Address, u64)> = vec![(&a31, BTC)];
    outs.extend(batch_addrs.iter().map(|a| (a, 1_000_000)));
    let batch = tx(&txid(11), 60, &[(&txid(999), 0, &hot, 200 * BTC)], &outs);
    let p = MemoryBitcoin::new([batch]);
    let labels = MemoryLabels::new([label(
        200,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(11),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    let lead = &r.leads[0];
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert!(
        lead.title
            .starts_with("Likely Example Exchange (exchange): funds sent in a batch payout"),
        "{}",
        lead.title
    );
    // Drawn as the payout transaction; the labelled sender is in the evidence.
    assert_eq!(lead.address, None);
}

#[tokio::test]
async fn recorded_traces_replay_identically() {
    use ct_trace::testing::{Recorder, Recording, Replay};
    let p = sweep_graph();
    let seed = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let recorder = Recorder::new(&p);
    let live = trace_bitcoin(&recorder, &NoLabels, seed(), forward(), &mut |_| {})
        .await
        .unwrap();
    // Round-trip through JSON, as a fixture file would.
    let json = serde_json::to_string(&recorder.into_recording()).unwrap();
    let replay = Replay::new(serde_json::from_str::<Recording>(&json).unwrap());
    let again = trace_bitcoin(&replay, &NoLabels, seed(), forward(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&live.leads).unwrap(),
        serde_json::to_value(&again.leads).unwrap()
    );
    assert_eq!(live.flows.len(), again.flows.len());
}

#[tokio::test]
async fn consolidation_of_long_dormant_coins_is_followed_not_called_a_service() {
    // The traced coin and 59 others were created at height 100 and swept ~139 days later
    // (20,000 blocks): an owner consolidating old coins, as the 2016 Bitfinex thief did.
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(2), BTC)],
    );
    let mut prevs = vec![t1];
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> = vec![(txid(1), 0, addr(2), BTC)];
    for i in 0..59u8 {
        let id = txid(1000 + i as u32);
        prevs.push(tx(
            &id,
            100,
            &[(&txid(5000 + i as u32), 0, &addr(1), 2_000_000)],
            &[(&addr(100 + i), 1_000_000)],
        ));
        ins.push((id, 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    prevs.push(tx(
        &txid(3),
        20_100,
        &ins_ref,
        &[(&addr(250), 159 * BTC / 100)],
    ));
    let p = MemoryBitcoin::new(prevs);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;

    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::UnknownService)),
        "{r:#?}"
    );
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::AtRest);
    assert_eq!(lead.address, Some(addr(250)));
    let note = r.flows.iter().find_map(|f| f.note.clone()).unwrap();
    assert!(note.contains("not a service sweep"), "{note}");
}

#[tokio::test]
async fn graph_of_a_trace() {
    use ct_trace::graph::{NodeKind, build};
    // Victim → scammer (seed) → split; one branch into a CoinJoin, one at rest.
    let cj_ins: Vec<(String, u32, ct_core::Address, u64)> = (0..5)
        .map(|i| {
            if i == 0 {
                (txid(2), 0, addr(5), BTC / 2)
            } else {
                (txid(700 + i), 0, addr(50 + i as u8), BTC / 2)
            }
        })
        .collect();
    let ins: Vec<(&str, u32, &ct_core::Address, u64)> = cj_ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let outs_addrs: Vec<_> = (0..5).map(|i| addr(60 + i)).collect();
    let outs: Vec<(&ct_core::Address, u64)> = outs_addrs.iter().map(|a| (a, BTC / 4)).collect();
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(5), BTC / 2), (&addr(6), BTC / 2 - 1_000)],
    );
    let cj = tx(&txid(3), 102, &ins, &outs);
    let p = MemoryBitcoin::new([victim_payment(), t2, cj]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let g = build(&r);
    // The coin entering the CoinJoin has its own edge into the transaction.
    assert!(
        r.flows
            .iter()
            .any(|f| f.to_coin.as_deref() == Some(txid(3).as_str()) && f.from == Some(addr(5))),
        "{:#?}",
        r.flows
    );

    let node = |id: &str| g.nodes.iter().find(|n| n.id == id).unwrap();
    let seed = node(addr(2).as_str());
    assert!(seed.seed);
    assert_eq!(seed.hop, 0);
    assert_eq!(seed.amount_out, BTC - 1_000);
    let rest = node(addr(6).as_str());
    assert!(rest.lead.is_some());
    assert_eq!(rest.hop, 1);
    // The CoinJoin is a transaction node reached from addr 5.
    let mixer = g
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Transaction)
        .unwrap();
    assert_eq!(mixer.category, Some(EntityCategory::Mixer));
    assert!(
        g.edges
            .iter()
            .any(|e| e.source == addr(5).as_str() && e.target == mixer.id)
    );
    // Every edge connects existing nodes.
    for e in &g.edges {
        assert!(g.nodes.iter().any(|n| n.id == e.source));
        assert!(g.nodes.iter().any(|n| n.id == e.target));
    }
    // Every lead appears on some node.
    for i in 0..r.leads.len() {
        assert!(
            g.nodes
                .iter()
                .any(|n| n.lead.as_ref().is_some_and(|l| l.index == i)),
            "lead {i}"
        );
    }
}

#[tokio::test]
async fn graph_node_totals_never_exceed_the_traced_amount() {
    use ct_trace::graph::build;
    // addr 2 pays itself twice before moving on: the self-transfers must not be counted.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(2), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(2), BTC - 1_000)],
        &[(&addr(2), BTC - 2_000)],
    );
    let t4 = tx(
        &txid(4),
        103,
        &[(&txid(3), 0, &addr(2), BTC - 2_000)],
        &[(&addr(7), BTC - 3_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3, t4]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let g = build(&r);
    for n in &g.nodes {
        assert!(
            n.amount_in <= r.seed_amount && n.amount_out <= r.seed_amount,
            "{n:?}"
        );
    }
}

#[tokio::test]
async fn graph_keeps_every_lead_that_ends_at_the_same_address() {
    use ct_trace::graph::build;
    // addr 3 gets part of the funds directly (left unspent) and the rest via addr 4, which
    // it spends again after the hop limit: two different leads at one address.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC / 4), (&addr(4), BTC / 2 + BTC / 4 - 10_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 1, &addr(4), BTC / 2 + BTC / 4 - 10_000)],
        &[(&addr(3), BTC / 2 + BTC / 4 - 20_000)],
    );
    let t4 = tx(
        &txid(4),
        103,
        &[(&txid(3), 0, &addr(3), BTC / 2 + BTC / 4 - 20_000)],
        &[(&addr(5), BTC / 2 + BTC / 4 - 30_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3, t4]);
    let r = run(
        &p,
        Seed::Payment {
            txid: txid(1),
            address: addr(2),
        },
        TraceConfig {
            max_hops: 2,
            ..forward()
        },
    )
    .await;
    let at3: Vec<usize> = (0..r.leads.len())
        .filter(|&i| r.leads[i].address == Some(addr(3)))
        .collect();
    assert_eq!(at3.len(), 2, "{:#?}", r.leads);
    let g = build(&r);
    let node = g
        .nodes
        .iter()
        .find(|n| n.id == addr(3).to_string())
        .unwrap();
    let lead = node.lead.as_ref().unwrap();
    let mut all: Vec<usize> = std::iter::once(lead.index)
        .chain(lead.others.iter().copied())
        .collect();
    all.sort_unstable();
    assert_eq!(all, at3);
    assert_eq!(
        lead.amount,
        at3.iter().map(|&i| r.leads[i].amount).sum::<u64>()
    );
    // The main lead is the larger one.
    assert_eq!(
        lead.index,
        *at3.iter().max_by_key(|&&i| r.leads[i].amount).unwrap()
    );
}

#[tokio::test]
async fn graph_of_a_whole_transaction_has_one_root_paying_each_output() {
    use ct_trace::NodeKind;
    use ct_trace::graph::build;
    // tx 2 pays a labelled exchange (an endpoint at once), an address that keeps the funds,
    // and an address that moves them on.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[
            (&addr(10), BTC / 2),
            (&addr(3), BTC / 4),
            (&addr(4), BTC / 4 - 10_000),
        ],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 2, &addr(4), BTC / 4 - 10_000)],
        &[(&addr(5), BTC / 4 - 20_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let labels = MemoryLabels::new([label(
        10,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(&p, &labels, Seed::Tx { txid: txid(2) }, forward()).await;
    assert_eq!(r.seed_outputs.len(), 3);
    let g = build(&r);

    let seeds: Vec<_> = g.nodes.iter().filter(|n| n.seed).collect();
    assert_eq!(seeds.len(), 1, "{seeds:#?}");
    assert_eq!(seeds[0].kind, NodeKind::Transaction);
    let root = &seeds[0].id;
    for (a, amount) in [(10, BTC / 2), (3, BTC / 4), (4, BTC / 4 - 10_000)] {
        let e = g
            .edges
            .iter()
            .find(|e| &e.source == root && e.target == addr(a).to_string())
            .unwrap_or_else(|| panic!("no edge to addr {a}: {:#?}", g.edges));
        assert_eq!(e.amount, amount);
    }
    // Every node is reachable from the root.
    let mut seen = std::collections::HashSet::from([root.clone()]);
    let mut queue = vec![root.clone()];
    while let Some(id) = queue.pop() {
        for e in g.edges.iter().filter(|e| e.source == id) {
            if seen.insert(e.target.clone()) {
                queue.push(e.target.clone());
            }
        }
    }
    assert_eq!(seen.len(), g.nodes.len(), "unreachable: {:#?}", g.nodes);

    // A traced part of 0 (a share rounded down) is 0, not "an old report": that output gets
    // no edge. Only a report where every seed output says 0 (made before `traced` existed)
    // draws the outputs' whole values.
    let edge_to = |g: &ct_trace::GraphView, a: u8| {
        g.edges
            .iter()
            .find(|e| &e.source == root && e.target == addr(a).to_string())
            .map(|e| e.amount)
    };
    let mut part = r.clone();
    for o in &mut part.seed_outputs {
        o.traced = if o.address == Some(addr(3)) {
            0
        } else {
            o.amount
        };
    }
    let g = build(&part);
    assert_eq!(edge_to(&g, 3), None);
    assert_eq!(edge_to(&g, 10), Some(BTC / 2));
    let mut old = r.clone();
    for o in &mut old.seed_outputs {
        o.traced = 0;
    }
    let g = build(&old);
    assert_eq!(edge_to(&g, 3), Some(BTC / 4));
    assert_eq!(edge_to(&g, 10), Some(BTC / 2));
}

#[tokio::test]
async fn graph_of_one_output_has_no_extra_root() {
    use ct_trace::graph::build;
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 10_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let g = build(&r);
    let seeds: Vec<_> = g.nodes.iter().filter(|n| n.seed).collect();
    assert_eq!(seeds.len(), 1);
    assert_eq!(seeds[0].id, addr(2).to_string());
}

#[tokio::test]
async fn graph_follows_funds_through_an_output_without_an_address() {
    use ct_core::ScriptType;
    use ct_trace::graph::build;
    // tx 2 pays a P2PK output (no address), which tx 3 spends to addr 4.
    let mut t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 10_000)],
    );
    t2.outputs[0].address = None;
    t2.outputs[0].script_type = ScriptType::P2pk;
    let mut t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(3), BTC - 10_000)],
        &[(&addr(4), BTC - 20_000)],
    );
    t3.inputs[0].address = None;
    t3.inputs[0].script_type = Some(ScriptType::P2pk);
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let r = run(
        &p,
        Seed::Payment {
            txid: txid(1),
            address: addr(2),
        },
        forward(),
    )
    .await;
    let g = build(&r);
    // One node for the addressless coin, with the funds going in and out of it.
    let coin = format!("noaddr:{}:0", txid(2));
    assert!(g.edges.iter().any(|e| e.target == coin), "{:#?}", g.edges);
    assert!(
        g.edges
            .iter()
            .any(|e| e.source == coin && e.target == addr(4).to_string())
    );
    assert_eq!(
        g.nodes
            .iter()
            .filter(|n| n.id.starts_with("noaddr:"))
            .count(),
        1
    );
}

#[tokio::test]
async fn small_test_payment_to_an_endpoint_counts_toward_it() {
    // The scammer first sends a 20,000-sat test payment to the exchange, then the rest.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(10), 20_000), (&addr(3), BTC - 30_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[(&txid(2), 1, &addr(3), BTC - 30_000)],
        &[(&addr(10), BTC - 40_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let labels = MemoryLabels::new([label(
        10,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Payment {
            txid: txid(1),
            address: addr(2),
        },
        TraceConfig {
            min_amount: Some(100_000),
            ..Default::default()
        },
    )
    .await;
    let ex: Vec<_> = r
        .leads
        .iter()
        .filter(|l| l.address == Some(addr(10)))
        .collect();
    assert_eq!(ex.len(), 1, "{:#?}", r.leads);
    assert_eq!(ex[0].kind, LeadKind::Endpoint);
    assert_eq!(ex[0].amount, 20_000 + BTC - 40_000);
    assert_eq!(r.stats.below_threshold, 0);
}

#[tokio::test]
async fn backward_credits_each_traced_output_with_its_own_share() {
    // tx 20 pays addr 30 (1 BTC) and addr 31 (2 BTC); the seed tx 21 spends both.
    let t19 = tx(
        &txid(19),
        90,
        &[(&txid(900), 0, &addr(28), 3 * BTC + 10_000)],
        &[(&addr(29), 3 * BTC)],
    );
    let t20 = tx(
        &txid(20),
        100,
        &[(&txid(19), 0, &addr(29), 3 * BTC)],
        &[(&addr(30), BTC), (&addr(31), 2 * BTC - 10_000)],
    );
    let t21 = tx(
        &txid(21),
        101,
        &[
            (&txid(20), 0, &addr(30), BTC),
            (&txid(20), 1, &addr(31), 2 * BTC - 10_000),
        ],
        &[(&addr(40), 3 * BTC - 20_000)],
    );
    let p = MemoryBitcoin::new([t19, t20, t21]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(21),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 3,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    // In tx 20, each output is credited only with what the seed drew from it.
    let into = |a: u8| -> u64 {
        r.flows
            .iter()
            .filter(|f| f.txid == txid(20) && f.to == Some(addr(a)))
            .map(|f| f.amount)
            .sum()
    };
    let (a30, a31) = (into(30), into(31));
    assert!(a30 > 0 && a31 > 0, "{:#?}", r.flows);
    assert!(a31 > a30 * 19 / 10 && a31 < a30 * 21 / 10, "{a30} vs {a31}");
    assert!(a30 <= BTC && a31 <= 2 * BTC);
    // Leads are never further back than the hop limit.
    assert!(r.leads.iter().all(|l| l.hops <= 3), "{:#?}", r.leads);
}

#[tokio::test]
async fn backward_leads_respect_the_hop_limit() {
    let t20 = tx(
        &txid(20),
        100,
        &[(&txid(19), 0, &addr(29), BTC)],
        &[(&addr(30), BTC - 10_000)],
    );
    let t21 = tx(
        &txid(21),
        101,
        &[(&txid(20), 0, &addr(30), BTC - 10_000)],
        &[(&addr(40), BTC - 20_000)],
    );
    let p = MemoryBitcoin::new([t20, t21]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(21),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 1,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert!(r.leads.iter().all(|l| l.hops <= 1), "{:#?}", r.leads);
    // The branch not followed names the coin exactly.
    let nf = r
        .leads
        .iter()
        .find(|l| matches!(l.kind, LeadKind::Unexplored { .. }))
        .unwrap();
    assert_eq!(nf.txid, Some(txid(20)));
    assert_eq!(nf.vout, Some(0));
}

#[tokio::test]
async fn backward_fees_are_not_mixing() {
    // One input, one output at every step: only fees leave. Amounts stay facts.
    let t20 = tx(
        &txid(20),
        100,
        &[(&txid(19), 0, &addr(29), BTC)],
        &[(&addr(30), BTC - 1_000)],
    );
    let t21 = tx(
        &txid(21),
        101,
        &[(&txid(20), 0, &addr(30), BTC - 1_000)],
        &[(&addr(40), BTC - 2_000)],
    );
    let p = MemoryBitcoin::new([t20, t21]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(21),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 2,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert!(
        r.leads.iter().all(|l| l.mixed_in.is_none()),
        "{:#?}",
        r.leads
    );
    assert!(r.flows.iter().all(|f| f.mixed_in.is_none()));
}

#[tokio::test]
async fn following_a_share_of_an_output_is_an_allocation() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 10_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            seed_share: Some(BTC / 2),
            ..forward()
        },
    )
    .await;
    assert_eq!(r.seed_amount, BTC / 2);
    // The rest of the output is other funds: the seed transaction is where they mix.
    assert!(
        r.leads.iter().all(|l| l.mixed_in == Some(txid(1))),
        "{:#?}",
        r.leads
    );
    assert!(r.leads.iter().all(|l| l.claim != Claim::Fact));
}

#[tokio::test]
async fn funds_at_rest_are_one_lead_per_coin() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC / 2), (&addr(3), BTC / 2 - 10_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let rest: Vec<_> = r
        .leads
        .iter()
        .filter(|l| l.kind == LeadKind::AtRest)
        .collect();
    assert_eq!(rest.len(), 2, "{rest:#?}");
    let mut vouts: Vec<_> = rest.iter().map(|l| l.vout).collect();
    vouts.sort();
    assert_eq!(vouts, vec![Some(0), Some(1)]);
    assert_eq!(rest.iter().map(|l| l.amount).sum::<u64>(), BTC - 10_000);
}

#[tokio::test]
async fn a_coin_reached_by_a_shorter_route_is_not_stopped_by_the_hop_limit() {
    // T1 splits 90/10 to A and B. A goes on through T2 to C. T3 spends C (hop 2) and B
    // (hop 1) together into O, which T4 spends to P. The big part reaches O by the longer
    // route first; O is still within 3 hops by the shorter one.
    let t1 = tx(
        &txid(31),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(50), 9 * BTC / 10), (&addr(51), BTC / 10 - 1_000)],
    );
    let t2 = tx(
        &txid(32),
        102,
        &[(&txid(31), 0, &addr(50), 9 * BTC / 10)],
        &[(&addr(52), 9 * BTC / 10 - 1_000)],
    );
    let t3 = tx(
        &txid(33),
        103,
        &[
            (&txid(32), 0, &addr(52), 9 * BTC / 10 - 1_000),
            (&txid(31), 1, &addr(51), BTC / 10 - 1_000),
        ],
        &[(&addr(53), BTC - 3_000)],
    );
    let t4 = tx(
        &txid(34),
        104,
        &[(&txid(33), 0, &addr(53), BTC - 3_000)],
        &[(&addr(54), BTC - 4_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t1, t2, t3, t4]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_hops: 3,
            ..forward()
        },
    )
    .await;
    // Nothing is left "not followed" at O: all of it went on to P.
    assert!(
        r.leads
            .iter()
            .all(|l| !(matches!(l.kind, LeadKind::Unexplored { .. }) && l.txid == Some(txid(33)))),
        "{:#?}",
        r.leads
    );
    let at_p: u64 = r
        .leads
        .iter()
        .filter(|l| l.address == Some(addr(54)))
        .map(|l| l.amount)
        .sum();
    // All of it (pro-rata shares are rounded down to the sat; rounding goes to fees).
    assert!((BTC - 4_000 - 5..=BTC - 4_000).contains(&at_p), "{at_p}");
}

#[tokio::test]
async fn backward_from_a_consolidation_follows_its_inputs() {
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> = Vec::new();
    for i in 0..60u8 {
        ins.push((txid(1000 + i as u32), 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let sweep = tx(&txid(3), 102, &ins_ref, &[(&addr(250), 59_000_000)]);
    let p = MemoryBitcoin::new(with_funding([sweep]));
    let r = run(
        &p,
        Seed::Output {
            txid: txid(3),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 1,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    // Not one "service" lead at the start: the 60 inputs are where the funds came from.
    assert!(r.leads.iter().all(|l| l.hops >= 1), "{:#?}", r.leads);
    assert_eq!(r.flows.iter().filter(|f| f.txid == txid(3)).count(), 60);
}

/// 60-input sweep of deposit address 9 (reached from the victim's payment), with the other
/// 59 inputs from addresses 100.. (funding transactions included).
fn sweep_of(labels_on_others: bool) -> (MemoryBitcoin, MemoryLabels) {
    let p = sweep_graph();
    let labels = if labels_on_others {
        MemoryLabels::new((0..59u8).map(|i| {
            label(
                100 + i,
                "Example Scammer",
                EntityCategory::Scam,
                Confidence::High,
            )
        }))
    } else {
        MemoryLabels::new([])
    };
    (p, labels)
}

#[tokio::test]
async fn sweep_with_perpetrator_inputs_is_their_own_and_followed() {
    // The co-spent inputs are the scammer's own addresses: one wallet gathering its coins,
    // not a service sweeping deposits. The funds are followed on.
    let (p, labels) = sweep_of(true);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::UnknownService)),
        "{:#?}",
        r.leads
    );
    assert!(r.leads.iter().any(|l| l.address == Some(addr(250))));
    assert!(!r.labels_seen.is_empty());
}

#[tokio::test]
async fn failed_input_check_is_a_data_error_not_a_verdict() {
    // One funding transaction of the sweep's inputs cannot be fetched: whether this is a
    // service sweep cannot be decided, so the branch is a data error.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> =
        vec![(txid(2), 0, addr(9), BTC - 1_000)];
    for i in 0..59u8 {
        ins.push((txid(1000 + i as u32), 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let sweep = tx(&txid(3), 102, &ins_ref, &[(&addr(250), 150 * BTC / 100)]);
    let all: Vec<_> = with_funding([victim_payment(), t2, sweep])
        .into_iter()
        .filter(|t| t.txid != txid(1000))
        .collect();
    let p = MemoryBitcoin::new(all);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert!(
        matches!(&l.kind, LeadKind::Unexplored { stop: StopReason::Error(e) } if e.contains("could not check")),
        "{l:#?}"
    );
}

#[tokio::test]
async fn labelled_endpoint_through_unconfirmed_route_says_so() {
    let mut t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), BTC - 1_000)],
    );
    t2.block = None;
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let labels = MemoryLabels::new([label(
        3,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::Endpoint);
    assert_eq!(l.confidence, Confidence::Medium);
    assert!(l.title.contains("unconfirmed"), "{}", l.title);
}

/// Backward from a payout of `mined` coinbase inputs (10 BTC each) and `other` ordinary
/// inputs (1 BTC each).
async fn payout_lead(mined: u32, other: u32) -> ct_trace::Lead {
    let mut all = vec![];
    let mut inputs = vec![];
    for k in 0..mined {
        all.push(coinbase(&txid(400 + k), 50 + k as u64, &addr(1), 10 * BTC));
        inputs.push((txid(400 + k), 0u32, addr(1), 10 * BTC));
    }
    for k in 0..other {
        let id = txid(450 + k);
        all.push(tx(
            &id,
            60,
            &[(&txid(4500 + k), 0, &addr(3), BTC + 1_000)],
            &[(&addr(4), BTC)],
        ));
        inputs.push((id, 0, addr(4), BTC));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = inputs
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let total: u64 = inputs.iter().map(|i| i.3).sum();
    let outs: Vec<(ct_core::Address, u64)> = (0..120u32)
        .map(|k| {
            (
                ct_core::Address::bitcoin_p2pkh([
                    7,
                    (k / 250) as u8,
                    (k % 250) as u8,
                    1,
                    2,
                    3,
                    4,
                    5,
                    6,
                    7,
                    8,
                    9,
                    10,
                    11,
                    12,
                    13,
                    14,
                    15,
                    16,
                    17,
                ]),
                total / 121,
            )
        })
        .collect();
    let outs_ref: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    all.push(tx(&txid(499), 70, &ins_ref, &outs_ref));
    let p = MemoryBitcoin::new(all);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(499),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    r.leads
        .into_iter()
        .find(|l| l.category == Some(EntityCategory::MiningPool))
        .expect("mining payout lead")
}

#[tokio::test]
async fn mining_payout_is_high_only_when_most_value_is_seen_mined() {
    // 5 × 10 BTC mined of 90 BTC: 55% checked.
    assert_eq!(payout_lead(5, 40).await.confidence, Confidence::High);
    // 5 × 10 BTC mined of 130 BTC: the sampled inputs hold 38%; the rest is unchecked.
    let l = payout_lead(5, 80).await;
    assert_eq!(l.confidence, Confidence::Medium, "{:#?}", l.claim);
}

#[tokio::test]
async fn long_peel_chain_is_followed_past_the_hop_limit_and_budget() {
    // 30 peel steps of 0.1 BTC each: the chain is one flow; its steps use neither hops nor
    // the transaction budget, and every payment peeled off is a lead.
    let mut all = vec![tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), 10 * BTC + 1_000)],
        &[(&addr(2), 10 * BTC)],
    )];
    let mut value = 10 * BTC;
    let mut prev = (txid(1), 0u32, addr(2));
    for k in 0..30u32 {
        let change = value - 10_000_000 - 1_237;
        let id = txid(10 + k);
        all.push(tx(
            &id,
            101 + k as u64,
            &[(&prev.0, prev.1, &prev.2, value)],
            &[
                (&addr(100 + k as u8), 10_000_000),
                (&addr(200 + k as u8), change),
            ],
        ));
        prev = (id, 1, addr(200 + k as u8));
        value = change;
    }
    let p = MemoryBitcoin::new(all);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            max_hops: 3,
            max_txs: 5,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(r.stats.peel_steps, 30);
    assert!(r.stats.chain_txs >= 25, "{:?}", r.stats);
    assert!(!r.stats.budget_exhausted, "{:?}", r.stats);
    // 30 payments and the final balance are funds at rest, the last 30 hops out.
    assert_eq!(
        r.leads
            .iter()
            .filter(|l| l.kind == LeadKind::AtRest)
            .count(),
        31,
        "{:#?}",
        r.leads
    );
    assert!(r.leads.iter().any(|l| l.hops == 30));
}

/// A peel chain of 30 steps paying 0.1 BTC each out of 10 newly mined BTC at address 2. The
/// change goes to a fresh address at every step, or back to address 2 every time (address
/// reuse). Returns the transactions and the last step's id.
fn peel_chain_from_mined_coins(reuse: bool) -> (Vec<ct_core::UtxoTx>, String) {
    let mut all = vec![coinbase(&txid(1), 100, &addr(2), 10 * BTC)];
    let mut value = 10 * BTC;
    let mut prev = (txid(1), 0u32, addr(2));
    for k in 0..30u32 {
        let change = value - 10_000_000 - 1_237;
        let id = txid(10 + k);
        let to = if reuse { addr(2) } else { addr(200 + k as u8) };
        all.push(tx(
            &id,
            101 + k as u64,
            &[(&prev.0, prev.1, &prev.2, value)],
            &[(&addr(100 + k as u8), 10_000_000), (&to, change)],
        ));
        prev = (id, 1, to);
        value = change;
    }
    (all, prev.0)
}

#[tokio::test]
async fn long_peel_chain_is_followed_back_past_the_hop_limit_and_budget() {
    // Traced back from the last payment peeled off: one hop to the chain, then the chain is
    // one flow, as forward. Its steps use neither hops nor the transaction budget, and the
    // funds are found to be newly mined 31 transactions back.
    let (all, last) = peel_chain_from_mined_coins(false);
    let p = MemoryBitcoin::new(all);
    let r = run(
        &p,
        Seed::Output {
            txid: last.clone(),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 3,
            max_txs: 5,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert!(r.stats.peel_steps >= 29, "{:?}", r.stats);
    assert!(r.stats.chain_txs >= 25, "{:?}", r.stats);
    assert!(!r.stats.budget_exhausted, "{:?}", r.stats);
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let mined = &r.leads[0];
    assert_eq!(mined.kind, LeadKind::Mined, "{:#?}", r.leads);
    assert_eq!(mined.txid, Some(txid(1)));
    assert_eq!(mined.hops, 30);
    assert_eq!(mined.amount, r.seed_amount);
    // The steps along the chain are drawn as peel-chain steps; the payment's is not.
    assert!(r.flows.iter().any(|f| f.peel));
    assert!(r.flows.iter().any(|f| !f.peel && f.txid == last));
}

#[tokio::test]
async fn change_back_to_the_same_address_is_one_flow_backward() {
    // A wallet that pays from one address and sends its change back to it: traced back from
    // its last transaction as a whole, the 29 earlier payments are steps of one peel chain
    // and do not use up the hops (they had: "hop limit reached" at the wallet's own address).
    let (all, last) = peel_chain_from_mined_coins(true);
    let p = MemoryBitcoin::new(all);
    let r = run(
        &p,
        Seed::Tx { txid: last },
        TraceConfig {
            direction: Direction::Backward,
            max_hops: 3,
            max_txs: 5,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| !matches!(l.kind, LeadKind::Unexplored { .. })),
        "{:#?}",
        r.leads
    );
    let mined = r.leads.iter().find(|l| l.kind == LeadKind::Mined).unwrap();
    assert_eq!(mined.txid, Some(txid(1)));
    assert_eq!(mined.amount, r.seed_amount);
    assert!(!r.stats.budget_exhausted, "{:?}", r.stats);
}

#[tokio::test]
async fn backward_through_a_peel_payment_counts_a_hop() {
    // Only the change side of a peel step is the chain: going back from a payment peeled off
    // to the chain is a hop like any other. With one hop, the trace stops at the chain.
    let (all, last) = peel_chain_from_mined_coins(false);
    let p = MemoryBitcoin::new(all);
    let config = |max_hops| TraceConfig {
        direction: Direction::Backward,
        max_hops,
        min_amount: Some(1),
        ..Default::default()
    };
    let seed = || Seed::Output {
        txid: last.clone(),
        vout: 0,
    };
    let r = run(&p, seed(), config(1)).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let nf = &r.leads[0];
    assert!(
        matches!(
            &nf.kind,
            LeadKind::Unexplored {
                stop: StopReason::HopLimit
            }
        ),
        "{nf:#?}"
    );
    assert_eq!((nf.txid.clone(), nf.vout), (Some(txid(38)), Some(1)));
    // With a second hop, the whole chain back to the mined coins.
    let r = run(&p, seed(), config(2)).await;
    let mined = r.leads.iter().find(|l| l.kind == LeadKind::Mined).unwrap();
    assert_eq!(mined.hops, 30);
}

/// The victim's coin reaches deposit address 9, swept with 59 coins of 1.5 BTC whose
/// funding transactions are each paid from `funder(i)`; the sweep pays `outputs`.
fn regather_graph(funder: impl Fn(u8) -> ct_core::Address, outputs: &[(u8, u64)]) -> MemoryBitcoin {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let mut all = vec![victim_payment(), t2];
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> =
        vec![(txid(2), 0, addr(9), BTC - 1_000)];
    for i in 0..59u8 {
        let id = txid(1000 + i as u32);
        all.push(tx(
            &id,
            95,
            &[(&txid(5000 + i as u32), 0, &funder(i), 2 * BTC)],
            &[(&addr(100 + i), 150_000_000), (&funder(i), 49_990_000)],
        ));
        ins.push((id, 0, addr(100 + i), 150_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let outs: Vec<(ct_core::Address, u64)> = outputs.iter().map(|(a, v)| (addr(*a), *v)).collect();
    let outs_ref: Vec<(&ct_core::Address, u64)> = outs.iter().map(|(a, v)| (a, *v)).collect();
    all.push(tx(&txid(3), 102, &ins_ref, &outs_ref));
    MemoryBitcoin::new(all)
}

#[tokio::test]
async fn regathered_coins_paying_a_chosen_amount_are_followed() {
    // 60 addresses funded from one wallet, paying exactly 80 BTC plus change: one owner
    // gathering what it spread out (the 2018 Lazarus pattern), not a deposit sweep.
    let p = regather_graph(|_| addr(240), &[(250, 80 * BTC), (251, 949_980_000)]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::UnknownService)),
        "{:#?}",
        r.leads
    );
    assert!(r.flows.iter().any(|f| {
        f.note
            .as_deref()
            .is_some_and(|n| n.contains("chosen amount (80 BTC)"))
    }));

    // Funded by different senders, or sweeping everything: a service sweep as before.
    let p = regather_graph(|i| addr(160 + i), &[(250, 80 * BTC), (251, 949_980_000)]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert_eq!(r.leads[0].category, Some(EntityCategory::UnknownService));
    let p = regather_graph(|_| addr(240), &[(250, 8_949_980_000)]);
    let r = run(
        &p,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert_eq!(r.leads[0].category, Some(EntityCategory::UnknownService));
}

#[tokio::test]
async fn listed_persons_deposit_swept_by_a_service_is_an_endpoint() {
    // Deposit address 9 is on a sanctions list as a person's; it is swept with 24 others
    // (fewer than the usual 50): their account at a service. The lead says whose.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let mut ins: Vec<(String, u32, ct_core::Address, u64)> =
        vec![(txid(2), 0, addr(9), BTC - 1_000)];
    for i in 0..24u8 {
        ins.push((txid(1000 + i as u32), 0, addr(100 + i), 1_000_000));
    }
    let ins_ref: Vec<(&str, u32, &ct_core::Address, u64)> = ins
        .iter()
        .map(|(t, v, a, x)| (t.as_str(), *v, a, *x))
        .collect();
    let sweep = tx(&txid(3), 102, &ins_ref, &[(&addr(250), 120_000_000)]);
    let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, sweep]));
    let mut person = label(
        9,
        "Example Person",
        EntityCategory::Sanctioned,
        Confidence::High,
    );
    person.note = Some("SDN uid 1; Individual; test".into());
    let labels = MemoryLabels::new([person]);
    let r = run_with_labels(
        &p,
        &labels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    let l = &r.leads[0];
    assert_eq!(l.kind, LeadKind::Endpoint);
    assert_eq!(l.address, Some(addr(9)));
    assert_eq!(l.confidence, Confidence::Medium);
    assert!(
        l.title
            .contains("deposit of Example Person (sanctioned) swept together with 24 other"),
        "{}",
        l.title
    );
    assert!(r.labels_seen.iter().any(|s| s.address == addr(9)));
}

/// Three traced coins spent together: each output's share was once rounded per
/// coin with the remainder on the largest output, so an unspent output could be credited a
/// few sats more than it holds while its amount stayed a fact. Shares are now taken of the
/// total traced into the transaction (TRACING.md §5): all of it traced, exactly the outputs.
#[tokio::test]
async fn coins_spent_together_pass_on_exactly_their_outputs() {
    let (a, b, c) = (423_452_626u64, 112_728_629u64, 50_400_481u64);
    let t1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), a + b + c)],
        &[(&addr(2), a), (&addr(3), b), (&addr(4), c)],
    );
    let outs = [30_437_867u64, 388_116_153, 167_995_544];
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), a),
            (&txid(1), 1, &addr(3), b),
            (&txid(1), 2, &addr(4), c),
        ],
        &[
            (&addr(5), outs[0]),
            (&addr(6), outs[1]),
            (&addr(7), outs[2]),
        ],
    );
    let fee = a + b + c - outs.iter().sum::<u64>();
    let p = MemoryBitcoin::new([t1, t2]);
    let r = run(&p, Seed::Tx { txid: txid(1) }, forward()).await;
    for (k, v) in outs.iter().enumerate() {
        let l = r
            .leads
            .iter()
            .find(|l| l.kind == LeadKind::AtRest && l.vout == Some(k as u32))
            .unwrap();
        assert_eq!(l.amount, *v, "{l:?}");
        assert_eq!(l.claim, Claim::Fact);
    }
    assert_eq!(r.stats.fees, fee);
}

/// Random coins meeting in one transaction, forward and backward: no coin is ever credited
/// with more than it holds, and a transaction whose inputs are all traced passes on exactly
/// its outputs' values.
#[tokio::test]
async fn no_share_exceeds_its_coin() {
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut below = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n.max(1)
    };
    let mut checked_backward = 0;
    for round in 0..300u32 {
        // t1: one funding input, k outputs (all traced from the seed); t2 spends some of
        // them, maybe with an untraced coin, into m outputs with a fee of a few sats.
        let base = 10_000 + round * 10;
        let (t1id, t2id, otherid) = (txid(base), txid(base + 3), txid(base + 2));
        let k = 2 + below(4) as usize;
        let outs1: Vec<_> = (0..k)
            .map(|i| (addr(10 + i as u8), 1_000 + below(500_000_000)))
            .collect();
        let total: u64 = outs1.iter().map(|o| o.1).sum();
        let t1 = tx(
            &t1id,
            100,
            &[(&txid(base + 1), 0, &addr(1), total)],
            &outs1.iter().map(|(a, v)| (a, *v)).collect::<Vec<_>>(),
        );
        let mut spent: Vec<usize> = (0..k).filter(|_| below(4) != 0).collect();
        if spent.is_empty() {
            spent.push(0);
        }
        let extra = (below(3) == 0).then(|| 1_000 + below(100_000_000));
        let a9 = addr(9);
        let mut ins: Vec<(&str, u32, &ct_core::Address, u64)> = spent
            .iter()
            .map(|&i| (t1id.as_str(), i as u32, &outs1[i].0, outs1[i].1))
            .collect();
        if let Some(x) = extra {
            ins.push((otherid.as_str(), 0, &a9, x));
        }
        let t_in: u64 = ins.iter().map(|i| i.3).sum();
        let fee = below(ins.len() as u64 * 3 + 1);
        let m = 1 + below(5) as usize;
        let out_addrs: Vec<_> = (0..m).map(|j| addr(40 + j as u8)).collect();
        let mut rest = t_in - fee;
        let mut outs2 = Vec::new();
        for (j, a) in out_addrs.iter().enumerate() {
            let v = if j + 1 == m {
                rest
            } else {
                1 + below(rest / 2)
            };
            rest -= v;
            outs2.push((a, v));
        }
        let t2 = tx(&t2id, 101, &ins, &outs2);
        let mut txs = vec![t1, t2.clone()];
        if let Some(x) = extra {
            txs.push(tx(
                &otherid,
                50,
                &[(&txid(base + 4), 0, &a9, x)],
                &[(&a9, x)],
            ));
        }
        let p = MemoryBitcoin::new(txs);
        let config = TraceConfig {
            check_addresses: false,
            ..forward()
        };
        let r = run(&p, Seed::Tx { txid: t1id.clone() }, config).await;
        let all_traced = extra.is_none() && spent.len() == k;
        for l in r.leads.iter().filter(|l| l.kind == LeadKind::AtRest) {
            if l.txid.as_deref() == Some(t2id.as_str()) {
                let v = outs2[l.vout.unwrap() as usize].1;
                assert!(l.amount <= v, "round {round}: {} > {v}", l.amount);
                if all_traced {
                    assert_eq!(l.amount, v, "round {round}: all inputs traced");
                }
            }
        }
        // Backward over t2: no input is credited with more than it holds.
        let back = TraceConfig {
            direction: Direction::Backward,
            max_hops: 1,
            check_addresses: false,
            ..forward()
        };
        let r = run(&p, Seed::Tx { txid: t2id.clone() }, back).await;
        let mut credited: std::collections::HashMap<String, u64> = Default::default();
        for f in r.flows.iter().filter(|f| f.txid == t2id) {
            *credited.entry(f.from_coin.clone().unwrap()).or_default() += f.amount;
        }
        checked_backward += usize::from(!credited.is_empty());
        for i in &t2.inputs {
            let coin = format!("{}:{}", i.prev_txid.as_deref().unwrap(), i.prev_vout);
            let got = credited.get(&coin).copied().unwrap_or(0);
            assert!(
                got <= i.value,
                "round {round}: {coin} credited {got} > {}",
                i.value
            );
        }
    }
    assert!(checked_backward > 250, "{checked_backward}");
}

// ---- Deposit forwarding (§3.3a, ADR-0045) ----

/// The scammer (addr 2) pays address 30, which three earlier customers (40–42) also paid; each
/// payment there is swept within hours with two other deposits (50–57) to the exchange's wallet
/// (addr 60). Address 30 shows 8 transactions.
fn deposit_graph() -> Vec<ct_core::UtxoTx> {
    let mut txs = vec![victim_payment()];
    // The traced payment: 1 BTC from the scammer to 30, then swept.
    txs.push(tx(
        &txid(2),
        200,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(30), BTC - 1_000)],
    ));
    txs.push(tx(
        &txid(3),
        210,
        &[
            (&txid(2), 0, &addr(30), BTC - 1_000),
            (&txid(700), 0, &addr(50), BTC),
            (&txid(701), 0, &addr(51), BTC),
        ],
        &[(&addr(60), 3 * BTC - 2_000)],
    ));
    // Three earlier customers' payments into 30, each swept the same way.
    for k in 0..3u32 {
        let r = 10 + 2 * k;
        let h = 100 + 20 * u64::from(k);
        txs.push(tx(
            &txid(r),
            h,
            &[(&txid(800 + k), 0, &addr(40 + k as u8), BTC / 2)],
            &[(&addr(30), BTC / 2 - 500)],
        ));
        txs.push(tx(
            &txid(r + 1),
            h + 5,
            &[
                (&txid(r), 0, &addr(30), BTC / 2 - 500),
                (&txid(710 + 2 * k), 0, &addr(52 + 2 * k as u8), BTC),
                (&txid(711 + 2 * k), 0, &addr(53 + 2 * k as u8), BTC),
            ],
            &[(&addr(60), 2 * BTC)],
        ));
    }
    txs
}

fn deposit_seed() -> Seed {
    Seed::Payment {
        txid: txid(1),
        address: addr(2),
    }
}

#[tokio::test]
async fn a_deposit_address_ends_the_trace() {
    let p = MemoryBitcoin::new(deposit_graph()).with_summary(&addr(30), 8, 4);
    let r = run(&p, deposit_seed(), forward()).await;
    let lead = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(30)))
        .expect("a lead at the deposit address");
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.title, "Likely service: deposit address");
    assert_eq!(lead.category, Some(EntityCategory::UnknownService));
    assert_eq!(lead.txid.as_deref(), Some(txid(2).as_str()));
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = &lead.claim
    else {
        panic!("{:?}", lead.claim)
    };
    assert_eq!(heuristic, "service.deposit_address");
    assert_eq!(*confidence, Confidence::Medium);
    assert!(
        evidence[0].contains("4 payments from 4 different sets of senders"),
        "{evidence:?}"
    );
    assert!(
        evidence[1].contains("newest 8 confirmed transactions to date"),
        "{evidence:?}"
    );
    assert!(evidence[2].contains("the other reading"), "{evidence:?}");
    // One summary and one history page read for the address; the sweep is not followed.
    assert_eq!(p.call_count("address_txs"), 1);
    assert!(!r.flows.iter().any(|f| f.txid == txid(3)));
}

#[tokio::test]
async fn the_sweeps_labelled_destination_names_the_deposit() {
    let p = MemoryBitcoin::new(deposit_graph()).with_summary(&addr(30), 8, 4);
    let labels = MemoryLabels::new([label(
        60,
        "Exchange X",
        EntityCategory::Exchange,
        Confidence::High,
    )]);
    let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
    let lead = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(30)))
        .unwrap();
    assert_eq!(lead.title, "Likely Exchange X (exchange): deposit address");
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert_eq!(lead.claim.confidence(), Confidence::Medium);
}

/// The title of the lead at the deposit address, with `labels` at Medium.
async fn deposit_title(txs: Vec<ct_core::UtxoTx>, labels: &[(u8, &str)]) -> String {
    let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 8, 4);
    let put = |(n, who): &(u8, &str)| label(*n, who, EntityCategory::Exchange, Confidence::Medium);
    let labels = MemoryLabels::new(labels.iter().map(put).collect::<Vec<_>>());
    let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
    let lead = r.leads.iter().find(|l| l.address == Some(addr(30)));
    lead.expect("a lead at the deposit address").title.clone()
}

/// A service that gathers into more than one wallet (ADR-0159).
#[tokio::test]
async fn sweeps_to_two_wallets_of_one_service_name_the_deposit() {
    let mut txs = deposit_graph();
    let s = txs.iter_mut().find(|t| t.txid == txid(11)).unwrap();
    s.outputs[0].address = Some(addr(61));
    let named = "Likely Exchange X (exchange): deposit address";
    let nobody = "Likely service: deposit address";
    let x = (60, "Exchange X");
    assert_eq!(
        deposit_title(txs.clone(), &[x, (61, "Exchange X")]).await,
        named
    );
    assert_eq!(
        deposit_title(txs.clone(), &[x, (61, "Another")]).await,
        nobody
    );
    assert_eq!(deposit_title(txs, &[x]).await, nobody);
}

/// Only one of the two wallets has a name (ADR-0195): a High label is enough, where two spends paid it
/// and nobody else is named.
#[tokio::test]
async fn the_named_one_of_two_wallets_names_the_deposit() {
    let title = async |to_61: &[u32], labels: &[(u8, &str, Confidence)]| {
        let mut txs = deposit_graph();
        for t in txs.iter_mut() {
            if to_61.iter().any(|n| t.txid == txid(*n)) {
                t.outputs[0].address = Some(addr(61));
            }
        }
        let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 8, 4);
        let put =
            |(n, who, c): &(u8, &str, Confidence)| label(*n, who, EntityCategory::Exchange, *c);
        let labels = MemoryLabels::new(labels.iter().map(put).collect::<Vec<_>>());
        let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
        let lead = r.leads.iter().find(|l| l.address == Some(addr(30)));
        let lead = lead.expect("a lead at the deposit address");
        assert_eq!(lead.claim.confidence(), Confidence::Medium);
        lead.title.clone()
    };
    let (high, medium, low) = (Confidence::High, Confidence::Medium, Confidence::Low);
    let named = "Likely Exchange X (exchange): deposit address";
    let nobody = "Likely service: deposit address";
    let x = (60, "Exchange X", high);
    assert_eq!(title(&[11, 13], &[x]).await, named, "two of four");
    assert_eq!(title(&[3, 11, 13], &[x]).await, nobody, "one of four");
    let m = (60, "Exchange X", medium);
    assert_eq!(title(&[11, 13], &[m]).await, nobody, "a Medium label");
    let other = (61, "Another", low);
    assert_eq!(title(&[11, 13], &[x, other]).await, nobody, "another's");
    let same = (61, "exchange x", low);
    assert_eq!(title(&[11, 13], &[x, same]).await, named, "its own, Low");
}

/// A busy address that hands every payment on, whole and alone, to one company's account at another
/// exchange is that company's deposit address (ADR-0195); any other way of paying leaves it a busy wallet.
#[tokio::test]
async fn a_busy_address_that_pays_a_companys_account_elsewhere_gets_its_name() {
    // The second label, by whom and noted how; how many of the four payments go there; the counts.
    let title = async |second: Option<(&str, bool)>, there: u32, spent: u64, change: bool| {
        let mut txs = vec![victim_payment()];
        for k in 0..4u32 {
            let (r, h) = (900 + 2 * k, 200 + 20 * u64::from(k));
            let from = if k == 0 {
                (txid(1), 0, addr(2), BTC)
            } else {
                (txid(950 + k), 0, addr(70 + k as u8), BTC)
            };
            txs.push(tx(
                &txid(r),
                h,
                &[(&from.0, from.1, &from.2, from.3)],
                &[(&addr(30), BTC - 1_000)],
            ));
            let to = addr(if k < there { 61 } else { 60 });
            let mut outs = vec![(&to, BTC - 20_000)];
            let left = addr(31);
            if change && k == 3 {
                outs.push((&left, 15_000));
            }
            txs.push(tx(
                &txid(r + 1),
                h + 5,
                &[(&txid(r), 0, &addr(30), BTC - 1_000)],
                &outs,
            ));
        }
        let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 2_000, spent);
        let noted = |n: u8, who: &str, account: bool| Label {
            note: account
                .then(|| "Exchange X's account at Y; it collects customers' deposits".into()),
            ..label(n, who, EntityCategory::Exchange, Confidence::High)
        };
        let mut labels = vec![noted(60, "Exchange X", true)];
        labels.extend(second.map(|(who, account)| noted(61, who, account)));
        let labels = MemoryLabels::new(labels);
        let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
        let lead = r.leads.iter().find(|l| l.address == Some(addr(30)));
        let lead = lead.expect("a lead at the busy address");
        assert!(lead.claim.confidence() <= Confidence::Medium);
        lead.title.clone()
    };
    let named = "Likely Exchange X (exchange): deposit address";
    let busy = "Likely service (busy wallet)";
    assert_eq!(
        title(None, 0, 1_000, false).await,
        named,
        "all to the account"
    );
    let own = Some(("exchange x", false));
    assert_eq!(
        title(own, 2, 1_000, false).await,
        named,
        "two of four to it"
    );
    assert_eq!(title(own, 3, 1_000, false).await, busy, "one of four");
    assert_eq!(
        title(None, 1, 1_000, false).await,
        busy,
        "one to nobody named"
    );
    let other = Some(("Another", false));
    assert_eq!(title(other, 1, 1_000, false).await, busy, "one to another");
    assert_eq!(title(None, 0, 1_000, true).await, busy, "one left change");
    assert_eq!(title(None, 0, 900, false).await, named, "45 in a hundred");
    assert_eq!(title(None, 0, 1_100, false).await, named, "55 in a hundred");
    assert_eq!(title(None, 0, 899, false).await, busy, "fewer spends");
    assert_eq!(title(None, 0, 1_101, false).await, busy, "more spends");
}

/// A busy address whose payments out are sweeps together with a company's other addresses is that
/// company's deposit address (ADR-0201); change back to it, or too little beside it, leaves it a busy wallet.
#[tokio::test]
async fn a_busy_address_swept_with_others_gets_their_companys_name() {
    let title = async |labels: &[(u8, &str, Confidence)], change: &dyn Fn(&mut ct_core::UtxoTx)| {
        let mut txs = deposit_graph();
        let sweep = txs.iter_mut().find(|t| t.txid == txid(13)).unwrap();
        change(sweep);
        let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 2_000, 300);
        let put =
            |(n, who, c): &(u8, &str, Confidence)| label(*n, who, EntityCategory::Exchange, *c);
        let labels = MemoryLabels::new(labels.iter().map(put).collect::<Vec<_>>());
        let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
        let lead = r.leads.iter().find(|l| l.address == Some(addr(30)));
        let lead = lead.expect("a lead at the busy address");
        assert!(lead.claim.confidence() <= Confidence::Medium);
        lead.title.clone()
    };
    let (high, medium, low) = (Confidence::High, Confidence::Medium, Confidence::Low);
    let named = "Likely Exchange X (exchange): deposit address";
    let busy = "Likely service (busy wallet)";
    let same = |_: &mut ct_core::UtxoTx| ();
    let x = |n: u8| (n, "Exchange X", medium);
    // Spent with it: 50 and 51, 52 and 53, 54 and 55, 56 and 57.
    assert_eq!(title(&[x(50), x(52), x(54)], &same).await, named);
    assert_eq!(title(&[x(50), x(52)], &same).await, busy, "two addresses");
    assert_eq!(title(&[x(50), x(51)], &same).await, busy, "one of four");
    let other = (54, "Another", medium);
    assert_eq!(
        title(&[x(50), x(52), x(56), other], &same).await,
        busy,
        "two companies"
    );
    // Nobody beside it has a name: the wallet they paid, by a High label.
    let paid = (60, "Exchange X", high);
    assert_eq!(title(&[paid], &same).await, named);
    assert_eq!(title(&[x(60)], &same).await, busy, "a Medium label");
    assert_eq!(
        title(&[paid, (50, "Exchange X", low)], &same).await,
        busy,
        "a name beside it that falls short"
    );
    // Change back to it, or one payment out of it alone: three of four is under 80 in a hundred.
    let back = |t: &mut ct_core::UtxoTx| t.outputs[0].address = Some(addr(30));
    let alone = |t: &mut ct_core::UtxoTx| {
        t.inputs.truncate(1);
        t.outputs[0].value = t.inputs[0].value - 1_000;
    };
    let all = [x(50), x(52), x(54)];
    assert_eq!(title(&all, &back).await, busy, "paid back");
    assert_eq!(title(&all, &alone).await, busy, "spent alone");
}

/// The service changed its wallet: nobody on the newest page names the deposit address, two older
/// payments to a named wallet do (ADR-0195). One is not enough.
#[tokio::test]
async fn an_older_page_names_the_deposit_where_the_first_names_nobody() {
    let title = async |older: std::ops::Range<u32>| {
        let mut txs = deposit_graph();
        // Twelve more payments in and out after those; the newest page holds only them.
        for k in 0..12u32 {
            let (r, h) = (900 + 2 * k, 300 + 20 * u64::from(k));
            let coin = (txid(r), 0, addr(30), BTC / 2 - 500);
            txs.push(tx(
                &coin.0,
                h,
                &[(&txid(950 + k), 0, &addr(70 + k as u8), BTC / 2)],
                &[(&addr(30), BTC / 2 - 500)],
            ));
            txs.push(tx(
                &txid(r + 1),
                h + 5,
                &[
                    (&coin.0, 0, &addr(30), BTC / 2 - 500),
                    (&txid(980 + 2 * k), 0, &addr(90 + 2 * k as u8), BTC),
                    (&txid(981 + 2 * k), 0, &addr(91 + 2 * k as u8), BTC),
                ],
                &[(&addr(61), 2 * BTC)],
            ));
        }
        for n in older {
            let t = txs.iter_mut().find(|t| t.txid == txid(11 + 2 * n));
            t.expect("a sweep").outputs[0].address = Some(addr(62));
        }
        let fix = txs.iter_mut().find(|t| t.txid == txid(3)).unwrap();
        fix.outputs[0].address = Some(addr(61));
        let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 32, 16);
        let x = label(62, "Exchange X", EntityCategory::Exchange, Confidence::High);
        let labels = MemoryLabels::new(vec![x]);
        let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
        let lead = r.leads.iter().find(|l| l.address == Some(addr(30)));
        lead.expect("a lead at the deposit address").title.clone()
    };
    let named = "Likely Exchange X (exchange): deposit address";
    assert_eq!(title(1..3).await, named, "two older payments");
    assert_eq!(title(2..3).await, "Likely service: deposit address", "one");
}

/// Other customers' deposits, spent with it each time, name the service (ADR-0159).
#[tokio::test]
async fn labelled_addresses_spent_with_it_name_the_deposit() {
    let named = "Likely Exchange X (exchange): deposit address";
    let nobody = "Likely service: deposit address";
    let x = "Exchange X";
    // Addresses 50 and 51 are swept with it once, 52 to 57 in pairs in the three other sweeps.
    let three = [(50, x), (52, x), (54, x)];
    assert_eq!(deposit_title(deposit_graph(), &three).await, named);
    assert_eq!(
        deposit_title(deposit_graph(), &three[..2]).await,
        nobody,
        "two addresses"
    );
    let one_sweep = [(50, x), (51, x)];
    assert_eq!(
        deposit_title(deposit_graph(), &one_sweep).await,
        nobody,
        "one sweep of four"
    );
    // Three named addresses, all in that one sweep: enough addresses, too few sweeps.
    let mut txs = deposit_graph();
    let s = txs.iter_mut().find(|t| t.txid == txid(3)).unwrap();
    let mut third = s.inputs[2].clone();
    third.prev_txid = Some(txid(702));
    third.address = Some(addr(58));
    s.inputs.push(third);
    s.outputs[0].value += BTC;
    let in_one = [(50, x), (51, x), (58, x)];
    assert_eq!(deposit_title(txs, &in_one).await, nobody, "in one sweep");
    let two_names = [(50, x), (52, x), (54, x), (56, "Another")];
    assert_eq!(
        deposit_title(deposit_graph(), &two_names).await,
        nobody,
        "two services"
    );
}

#[tokio::test]
async fn the_deposit_rule_needs_its_conditions() {
    // Too few transactions by the counts: the page is never read.
    let p = MemoryBitcoin::new(deposit_graph()).with_summary(&addr(30), 5, 4);
    let r = run(&p, deposit_seed(), forward()).await;
    assert_eq!(p.call_count("address_txs"), 0);
    assert!(r.flows.iter().any(|f| f.txid == txid(3)));
    // As of a block: not tried (the page would show later activity).
    let p = MemoryBitcoin::new(deposit_graph()).with_summary(&addr(30), 8, 4);
    let r = run(
        &p,
        deposit_seed(),
        TraceConfig {
            as_of_height: Some(1_000),
            ..forward()
        },
    )
    .await;
    assert_eq!(p.call_count("address_txs"), 0);
    assert!(r.flows.iter().any(|f| f.txid == txid(3)));
    // Backward: not tried.
    let p = MemoryBitcoin::new(deposit_graph()).with_summary(&addr(30), 8, 4);
    run(
        &p,
        Seed::Output {
            txid: txid(3),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Backward,
            min_amount: Some(1),
            ..Default::default()
        },
    )
    .await;
    assert_eq!(p.call_count("address_txs"), 0);
    // Change back to the address on one sweep: an owner's wallet, followed.
    let mut txs = deposit_graph();
    let s = txs.iter_mut().find(|t| t.txid == txid(11)).unwrap();
    s.outputs[0].value -= 1_000;
    s.outputs.push(ct_core::TxOutput {
        index: 1,
        address: Some(addr(30)),
        value: 1_000,
        script_type: ct_core::ScriptType::P2pkh,
        script_pubkey: String::new(),
    });
    let p = MemoryBitcoin::new(txs).with_summary(&addr(30), 8, 4);
    let r = run(&p, deposit_seed(), forward()).await;
    assert!(r.flows.iter().any(|f| f.txid == txid(3)));
}

/// The scammer (addr 2) pays address 30, a swap network's vault: each of its `noted` payments out carries
/// the network's note, and its last payment is to the next vault (addr 61).
fn vault_graph(noted: u32) -> Vec<ct_core::UtxoTx> {
    let with_note = |mut t: ct_core::UtxoTx, note: &str| {
        let hex: String = note.bytes().map(|b| format!("{b:02x}")).collect();
        t.outputs.push(ct_core::TxOutput {
            index: t.outputs.len() as u32,
            address: None,
            value: 0,
            script_type: ct_core::ScriptType::OpReturn,
            script_pubkey: format!("6a{:02x}{hex}", note.len()),
        });
        t
    };
    let mut txs = vec![
        victim_payment(),
        tx(
            &txid(2),
            200,
            &[(&txid(1), 0, &addr(2), BTC)],
            &[(&addr(30), BTC - 1_000)],
        ),
    ];
    let (mut from, mut left) = ((txid(2), 0), BTC - 1_000);
    for i in 0..noted {
        let next = left - 1_001_000;
        let paid = tx(
            &txid(10 + i),
            201 + u64::from(i),
            &[(&from.0, from.1, &addr(30), left)],
            &[(&addr(40 + i as u8), 1_000_000), (&addr(30), next)],
        );
        txs.push(with_note(paid, "OUT:0A1B2C"));
        (from, left) = ((txid(10 + i), 1), next);
    }
    let on = tx(
        &txid(90),
        300,
        &[(&from.0, from.1, &addr(30), left)],
        &[(&addr(61), left - 1_000)],
    );
    txs.push(with_note(on, "MIGRATE:27000000"));
    txs
}

#[tokio::test]
async fn a_swap_networks_vault_ends_the_trace() {
    let at = |r: &TraceReport| {
        let at = |l: &&ct_trace::Lead| l.address == Some(addr(30));
        r.leads.iter().find(at).cloned()
    };
    let p = MemoryBitcoin::new(vault_graph(10)).with_summary(&addr(30), 12, 11);
    let lead = at(&run(&p, deposit_seed(), forward()).await).expect("a lead at the vault");
    assert_eq!(lead.kind, LeadKind::Endpoint);
    let unnamed = "Likely a swap network's vault, built like THORChain";
    assert_eq!(lead.title, unnamed);
    assert_eq!(lead.category, Some(EntityCategory::Bridge));
    assert_eq!(lead.confidence, Confidence::Medium);
    assert!(
        matches!(&lead.claim, Claim::Inference { heuristic, .. } if heuristic == "service.swap_vault")
    );
    // The page the deposit rule reads, and no other request.
    assert_eq!(p.call_count("address_txs"), 1);

    // The next vault is listed: the network's name.
    let labels = MemoryLabels::new([label(
        61,
        "THORChain",
        EntityCategory::Bridge,
        Confidence::High,
    )]);
    let r = run_with_labels(&p, &labels, deposit_seed(), forward()).await;
    assert_eq!(at(&r).unwrap().title, "Likely THORChain (bridge): vault");

    // One payment short of the line: followed on, as before.
    let p = MemoryBitcoin::new(vault_graph(9)).with_summary(&addr(30), 11, 10);
    let r = run(&p, deposit_seed(), forward()).await;
    assert!(r.leads.iter().all(|l| l.title != unnamed));
    assert!(r.flows.iter().any(|f| f.txid == txid(10)));
}

#[tokio::test]
async fn a_failed_history_read_is_a_data_error() {
    let p = MemoryBitcoin::new(deposit_graph())
        .with_summary(&addr(30), 8, 4)
        .with_failing_history(&addr(30));
    let r = run(&p, deposit_seed(), forward()).await;
    let lead = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(30)))
        .unwrap();
    match &lead.kind {
        LeadKind::Unexplored {
            stop: StopReason::Error(e),
        } => assert!(e.starts_with("address history could not be read: "), "{e}"),
        k => panic!("{k:?}"),
    }
    assert_eq!(r.stats.address_checks_failed, 1);
}

fn seed_out1() -> Seed {
    Seed::Output {
        txid: txid(1),
        vout: 0,
    }
}

#[tokio::test]
async fn dust_mixed_in_can_leave_the_amount_all_certain() {
    // 1 BTC traced and 1,693 sats of other funds pay one output (fee 1,000): whatever the
    // rule, at least the output less the other funds is traced (TRACING.md §5).
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), BTC),
            (&txid(901), 0, &addr(8), 1_693),
        ],
        &[(&addr(3), BTC + 693)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(&p, seed_out1(), forward()).await;
    let l = r
        .leads
        .iter()
        .find(|l| l.address.as_ref() == Some(&addr(3)))
        .unwrap();
    assert_eq!(
        l.amount,
        (BTC as u128 * (BTC + 693) as u128 / (BTC + 1_693) as u128) as u64
    );
    assert_eq!(l.certain, BTC - 1_000);
    // Rounded down, the pro-rata share is the bound too: all certain, a fact again.
    assert_eq!(l.amount, l.certain);
    assert_eq!(l.claim, Claim::Fact);
}

#[tokio::test]
async fn other_funds_leave_an_allocation_with_a_lower_bound() {
    // 1 BTC traced and 0.01 BTC of other funds, fee 1,000: the pro-rata share is above the
    // bound, so the lead stays an allocation stating its certain part.
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), BTC),
            (&txid(901), 0, &addr(8), 1_000_000),
        ],
        &[(&addr(3), BTC + 999_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(&p, seed_out1(), forward()).await;
    let l = r
        .leads
        .iter()
        .find(|l| l.address.as_ref() == Some(&addr(3)))
        .unwrap();
    assert_eq!((l.amount, l.certain), (99_999_009, 99_999_000));
    assert!(
        matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "allocation.pro_rata")
    );
    for l in &r.leads {
        assert!(l.certain <= l.amount, "{l:?}");
    }
}

#[tokio::test]
async fn a_lead_all_certain_after_mixing_is_a_fact() {
    // Other funds join without a fee: the output holds all of the traced coin, and the
    // lead's amount is all certain, so it is a fact again (TRACING.md §5).
    let t2 = tx(
        &txid(2),
        101,
        &[
            (&txid(1), 0, &addr(2), BTC),
            (&txid(901), 0, &addr(8), 5_000),
        ],
        &[(&addr(3), BTC + 5_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2]);
    let r = run(&p, seed_out1(), forward()).await;
    let l = r
        .leads
        .iter()
        .find(|l| l.address.as_ref() == Some(&addr(3)))
        .unwrap();
    assert_eq!((l.amount, l.certain), (BTC, BTC));
    assert_eq!(l.mixed_in.as_deref(), Some(txid(2).as_str()));
    assert_eq!(l.claim, Claim::Fact);
    assert_eq!(l.confidence, Confidence::Certain);
}

#[tokio::test]
async fn unmixed_leads_are_all_certain_and_bounds_pass_on() {
    // An unmixed split: every lead all certain. Then a mix two hops on keeps the bound.
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), 60_000_000), (&addr(4), 40_000_000 - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(3), 60_000_000),
            (&txid(902), 0, &addr(8), 10_000_000),
        ],
        &[(&addr(5), 35_000_000), (&addr(6), 35_000_000 - 2_000)],
    );
    let p = MemoryBitcoin::new([victim_payment(), t2, t3]);
    let r = run(&p, seed_out1(), forward()).await;
    let at = |a| {
        r.leads
            .iter()
            .find(|l| l.address.as_ref() == Some(&addr(a)))
            .unwrap()
    };
    assert_eq!(at(4).certain, at(4).amount);
    assert_eq!(at(4).claim, Claim::Fact);
    // Other funds 10,000,000: each 35 M output holds at least 25 M traced.
    assert_eq!(at(5).certain, 25_000_000);
    assert_eq!(at(6).certain, 25_000_000 - 2_000);
    assert!(at(5).amount > at(5).certain);
}

/// A CoinJoin output at least as large as an input is not that input's change (TRACING.md
/// §3.3): the participant took an equal output too. Equal outputs of 5,000 sats: the
/// tolerance is max(1 % of e, 10,000 sats) = 10,000 sats, so for the 50,000-sat input (want
/// 45,000) outputs up to 55,000 are within it. At or above 50,000 the coin enters the mix
/// whole; just under it is the change.
#[tokio::test]
async fn coinjoin_change_is_smaller_than_its_input() {
    const E: u64 = 5_000;
    for (change, matched) in [
        (52_000, false),
        (50_001, false),
        (50_000, false),
        (49_999, true),
    ] {
        let pay = tx(
            &txid(1),
            100,
            &[(&txid(900), 0, &addr(1), 60_000)],
            &[(&addr(2), 50_000)],
        );
        let cj = tx(
            &txid(2),
            101,
            &[
                (&txid(1), 0, &addr(2), 50_000),
                (&txid(50), 0, &addr(50), 30_000),
                (&txid(51), 0, &addr(51), 6_000),
            ],
            &[
                (&addr(60), E),
                (&addr(61), E),
                (&addr(62), E),
                (&addr(70), change),
                (&addr(71), 18_000),
            ],
        );
        let info = ct_heuristics::btc::detect_coinjoin(&cj).expect("a generic CoinJoin");
        let pairs = ct_heuristics::btc::coinjoin::change_pairs(&cj, &info);
        assert_eq!(
            pairs.iter().any(|p| p.input == 0 && p.output == 3),
            matched,
            "{change}: {pairs:?}"
        );
        assert!(
            pairs.iter().all(|p| p.input != 0 || matched),
            "{change}: {pairs:?}"
        );
        // The other participant's change is matched either way.
        assert!(
            pairs.iter().any(|p| p.input == 1 && p.output == 4),
            "{pairs:?}"
        );
        let p = MemoryBitcoin::new([pay, cj]);
        let r = run(
            &p,
            Seed::Output {
                txid: txid(1),
                vout: 0,
            },
            forward(),
        )
        .await;
        assert_eq!(r.accounted(), r.seed_amount);
        let followed = r.leads.iter().find(|l| l.address == Some(addr(70)));
        let mixer: u64 = r
            .leads
            .iter()
            .filter(|l| l.title.starts_with("Likely mixed in"))
            .map(|l| l.amount)
            .sum();
        if matched {
            // 50,000 × 49,999 ÷ 50,000 = 49,999 followed; the 1 sat left enters the mix.
            assert_eq!(followed.map(|l| l.amount), Some(49_999));
            assert_eq!(mixer, 1);
        } else {
            assert!(followed.is_none(), "{change}: not followed as change");
            assert_eq!(mixer, 50_000, "{change}: the whole coin enters the mix");
        }
    }
}

/// The whole of a later part of the coin is matched change (nothing of it enters the mix):
/// the "no lower bound" mark of the rest must not reach the next, unrelated coin's lead.
/// The coin (50,000 sats, change 49,999) arrives in two parts, 30,000 and 20,000, from the
/// two inputs of the transaction before: the first part's change is 29,999 (1 sat mixed),
/// the second raises it to 49,999, its whole 20,000.
#[tokio::test]
async fn coinjoin_all_change_does_not_take_the_next_leads_bound() {
    const E: u64 = 5_000;
    let pay = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), 110_000)],
        // Equal amounts leave the queue by coin: 1:1 (giving 3:0, the coin's second part), 1:2
        // (giving 4:0), then 3:0 (all change, giving 5:3), then 4:0, the next lead made.
        &[(&addr(2), 30_000), (&addr(3), 20_000), (&addr(4), 20_000)],
    );
    let join = tx(
        &txid(3),
        101,
        &[
            (&txid(1), 0, &addr(2), 30_000),
            (&txid(1), 1, &addr(3), 20_000),
        ],
        &[(&addr(5), 50_000)],
    );
    let on = tx(
        &txid(4),
        101,
        &[(&txid(1), 2, &addr(4), 20_000)],
        &[(&addr(8), 20_000)],
    );
    let cj = tx(
        &txid(5),
        102,
        &[
            (&txid(3), 0, &addr(5), 50_000),
            (&txid(50), 0, &addr(50), 30_000),
            (&txid(51), 0, &addr(51), 6_000),
        ],
        &[
            (&addr(60), E),
            (&addr(61), E),
            (&addr(62), E),
            (&addr(70), 49_999),
            (&addr(71), 18_000),
        ],
    );
    let p = MemoryBitcoin::new([pay, join, on, cj]);
    let r = run(&p, Seed::Tx { txid: txid(1) }, forward()).await;
    assert_eq!(r.accounted(), r.seed_amount);
    let change: u64 = r
        .leads
        .iter()
        .filter(|l| l.address == Some(addr(70)))
        .map(|l| l.amount)
        .sum();
    assert_eq!(change, 49_999);
    let rest = r
        .leads
        .iter()
        .find(|l| l.address == Some(addr(8)))
        .expect("the unrelated coin");
    assert_eq!(rest.amount, 20_000);
    assert_eq!(rest.certain, 20_000, "never mixed: all of it is sure");
}

/// The trace starts at deposit address 9 itself (the output of transaction 2), which is
/// swept with 59 others.
fn from_the_swept_address() -> Seed {
    Seed::Output {
        txid: txid(2),
        vout: 0,
    }
}

fn exchange_labels(addresses: &[(u8, &str)]) -> MemoryLabels {
    MemoryLabels::new(
        addresses
            .iter()
            .map(|(n, entity)| label(*n, entity, EntityCategory::Exchange, Confidence::High)),
    )
}

#[tokio::test]
async fn the_starts_own_sweep_ends_at_a_service_its_labels_name() {
    let p = sweep_graph();
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8;
    let named: Vec<(u8, &str)> = (0..n).map(|i| (100 + i, "Example Exchange")).collect();
    let r = run_with_labels(
        &p,
        &exchange_labels(&named),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(lead.category, Some(EntityCategory::Exchange));
    assert!(
        lead.title
            .starts_with("Likely Example Exchange (exchange): deposit swept"),
        "{}",
        lead.title
    );
    // The lead is at the start address, with the whole traced amount.
    assert_eq!(lead.address, Some(addr(9)));
    assert_eq!(lead.amount, r.seed_amount);
    match &lead.claim {
        Claim::Inference {
            heuristic,
            evidence,
            ..
        } => {
            assert_eq!(heuristic, "label.same_wallet");
            assert!(
                evidence
                    .iter()
                    .any(|e| e.contains("the trace starts at this address")),
                "{evidence:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The labels that end the trace at its own start also name the end: the start's own label, of
/// another service and surer, does not.
#[tokio::test]
async fn the_starts_own_sweep_is_named_by_the_others_and_not_by_the_starts_label() {
    let p = sweep_graph();
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8;
    let exchange = |a, entity, sure| label(a, entity, EntityCategory::Exchange, sure);
    let labels = MemoryLabels::new(
        (0..n)
            .map(|i| exchange(100 + i, "Example Exchange", Confidence::Medium))
            .chain([exchange(9, "Other Exchange", Confidence::High)]),
    );
    let r = run_with_labels(&p, &labels, from_the_swept_address(), forward()).await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    let title = &r.leads[0].title;
    assert!(title.starts_with("Likely Example Exchange"), "{title}");
}

/// The start's coin and `others` more addresses spent in an ordinary payment to nine people.
fn the_start_spent_in_a_payout(others: u8, equal: bool) -> MemoryBitcoin {
    let deposit = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let ids: Vec<String> = (0..others).map(|i| txid(1000 + u32::from(i))).collect();
    let spent: Vec<_> = (0..others).map(|i| addr(100 + i)).collect();
    let start = (txid(2), addr(9));
    let mut ins = vec![(start.0.as_str(), 0, &start.1, BTC - 1_000)];
    ins.extend(ids.iter().zip(&spent).map(|(t, a)| (t.as_str(), 0, a, BTC)));
    let paid: Vec<(ct_core::Address, u64)> = (0..9u8)
        .map(|i| {
            let odd = 5_000_000 + 1_373_701 * u64::from(i);
            (addr(200 + i), if equal && i < 5 { 7_000_000 } else { odd })
        })
        .collect();
    let outs: Vec<_> = paid.iter().map(|(a, v)| (a, *v)).collect();
    let payment = tx(&txid(3), 102, &ins, &outs);
    MemoryBitcoin::new(with_funding([victim_payment(), deposit, payment]))
}

#[tokio::test]
async fn a_start_address_spent_in_a_services_own_payment_ends_there() {
    // A deposit the exchange spent in an ordinary payment: what it paid is other people's money.
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8;
    let all = |k: u8| {
        (0..k)
            .map(|i| (100 + i, "Example Exchange"))
            .collect::<Vec<_>>()
    };
    let p = the_start_spent_in_a_payout(n + 1, false);
    let ends = |r: &TraceReport| {
        r.leads.len() == 1
            && r.leads[0].kind == LeadKind::Endpoint
            && r.leads[0].category == Some(EntityCategory::Exchange)
            && r.leads[0].address == Some(addr(9))
            && r.leads[0].amount == r.seed_amount
    };
    let r = run_with_labels(
        &p,
        &exchange_labels(&all(n)),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert!(ends(&r), "{:?}", r.leads);
    let Claim::Inference {
        heuristic,
        confidence,
        evidence,
    } = &r.leads[0].claim
    else {
        panic!("{:?}", r.leads[0].claim)
    };
    assert_eq!(heuristic, "label.same_wallet");
    assert_eq!(*confidence, Confidence::Medium);
    assert!(
        evidence
            .iter()
            .any(|e| e.contains("the trace starts at this address"))
    );
    // One label too few, the start's own among them; two services; five equal payments.
    let mut own = all(n - 1);
    own.push((9, "Example Exchange"));
    let mut two = all(n);
    two.push((100 + n, "Another Exchange"));
    for (why, labels, p) in [
        ("too few", exchange_labels(&all(n - 1)), &p),
        ("the start's own does not count", exchange_labels(&own), &p),
        ("two services", exchange_labels(&two), &p),
        (
            "several people may have built it",
            exchange_labels(&all(n)),
            &the_start_spent_in_a_payout(n + 1, true),
        ),
        (
            "a mining pool's address among them",
            MemoryLabels::new(
                (0..n)
                    .map(|i| {
                        label(
                            100 + i,
                            "Example Exchange",
                            EntityCategory::Exchange,
                            Confidence::High,
                        )
                    })
                    .chain([label(
                        100 + n,
                        "Example Pool",
                        EntityCategory::MiningPool,
                        Confidence::High,
                    )]),
            ),
            &p,
        ),
    ] {
        let r = run_with_labels(p, &labels, from_the_swept_address(), forward()).await;
        assert!(!ends(&r), "{why}: {:?}", r.leads);
        assert_eq!(r.accounted(), r.seed_amount, "{why}");
    }
    // A listed person's deposit address is still the exchange's.
    let mut person = label(9, "A Person", EntityCategory::Sanctioned, Confidence::High);
    person.note = Some("SDN uid 1; Individual; test".into());
    let exchange = |i| {
        label(
            100 + i,
            "Example Exchange",
            EntityCategory::Exchange,
            Confidence::High,
        )
    };
    let listed = MemoryLabels::new((0..n).map(exchange).chain([person]));
    let r = run_with_labels(&p, &listed, from_the_swept_address(), forward()).await;
    assert!(ends(&r), "{:?}", r.leads);
    // Asked to go on through the service: past that end, into what the payment paid.
    let on = TraceConfig {
        past_start: true,
        ..forward()
    };
    let r = run_with_labels(&p, &exchange_labels(&all(n)), from_the_swept_address(), on).await;
    assert!(r.leads.len() > 5, "{:?}", r.leads);
    assert!(r.leads.iter().all(|l| l.address != Some(addr(9))));
    assert_eq!(r.accounted(), r.seed_amount);
}

#[tokio::test]
async fn the_starts_own_sweep_is_followed_with_fewer_labelled_addresses() {
    let p = sweep_graph();
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8 - 1;
    let named: Vec<(u8, &str)> = (0..n).map(|i| (100 + i, "Example Exchange")).collect();
    let r = run_with_labels(
        &p,
        &exchange_labels(&named),
        from_the_swept_address(),
        forward(),
    )
    .await;
    // Followed through the sweep to where the swept funds rest.
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::Exchange)),
        "{:?}",
        r.leads
    );
    assert!(r.leads.iter().any(|l| l.address == Some(addr(250))));
}

#[tokio::test]
async fn the_starts_own_sweep_is_followed_when_the_labels_name_two_services() {
    let p = sweep_graph();
    let r = run_with_labels(
        &p,
        &exchange_labels(&[
            (100, "Example Exchange"),
            (101, "Example Exchange"),
            (102, "Example Exchange"),
            (103, "Another Exchange"),
        ]),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::Exchange)),
        "{:?}",
        r.leads
    );
}

/// One company under two spellings (ADR-0165): the start's own label neither names nor hinders.
#[tokio::test]
async fn the_starts_own_label_does_not_hinder_its_sweeps_name() {
    let p = sweep_graph();
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8;
    let mut named: Vec<(u8, &str)> = (0..n).map(|i| (100 + i, "Example")).collect();
    named.push((9, "Example (EX)"));
    let r = run_with_labels(
        &p,
        &exchange_labels(&named),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    assert!(
        r.leads[0].title.starts_with("Likely Example (exchange)"),
        "{}",
        r.leads[0].title
    );
    assert_eq!(r.leads[0].address, Some(addr(9)));
}

/// ADR-0165: a listed person's deposit address keeps a small sweep (Low by its shape) a service's
/// once it goes by the service's label; the same label without the listing does not.
#[tokio::test]
async fn a_small_sweep_of_a_listed_persons_deposit_address_ends_at_the_service() {
    let p = sweep_with(29);
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8;
    let ends = |others: u8, note: &str| {
        let deposit = Label {
            note: Some(format!("deposit address of one customer; {note}")),
            ..label(
                9,
                "Example Exchange",
                EntityCategory::Exchange,
                Confidence::Medium,
            )
        };
        let named = (0..others).map(|i| {
            label(
                100 + i,
                "Example Exchange",
                EntityCategory::Exchange,
                Confidence::Medium,
            )
        });
        let labels = MemoryLabels::new(named.chain([deposit]));
        let p = &p;
        async move {
            let r = run_with_labels(p, &labels, from_the_swept_address(), forward()).await;
            assert_eq!(r.accounted(), r.seed_amount);
            r.leads[0].title.contains("swept together")
        }
    };
    let listed = ct_core::entity::LISTED_PERSONS_DEPOSIT;
    assert!(ends(n, listed).await);
    assert!(!ends(n, "listed since 2026-01-01").await);
    assert!(!ends(n - 1, listed).await);
    // Followed from the start, the small sweep is not marked as one of a service's.
    let deposit = Label {
        note: Some(format!("deposit address of one customer; {listed}")),
        ..label(
            9,
            "Example Exchange",
            EntityCategory::Exchange,
            Confidence::Medium,
        )
    };
    let r = run_with_labels(
        &p,
        &MemoryLabels::new([deposit]),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert!(!format!("{r:?}").contains("the start address was swept with others"));
}

#[tokio::test]
async fn a_label_on_the_start_address_alone_never_ends_the_trace() {
    let p = sweep_graph();
    let r = run_with_labels(
        &p,
        &exchange_labels(&[(9, "Example Exchange")]),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::Exchange)),
        "{:?}",
        r.leads
    );
}

#[tokio::test]
async fn a_label_on_the_start_address_does_not_count_toward_the_others() {
    let p = sweep_graph();
    let n = ct_trace::btc::START_WALLET_LABELLED_MIN as u8 - 1;
    let mut named: Vec<(u8, &str)> = (0..n).map(|i| (100 + i, "Example Exchange")).collect();
    named.push((9, "Example Exchange"));
    let r = run_with_labels(
        &p,
        &exchange_labels(&named),
        from_the_swept_address(),
        forward(),
    )
    .await;
    assert!(
        r.leads
            .iter()
            .all(|l| l.category != Some(EntityCategory::Exchange)),
        "{:?}",
        r.leads
    );
}

#[tokio::test]
async fn weak_labels_do_not_count_toward_the_starts_sweep() {
    let p = sweep_graph();
    let labels = MemoryLabels::new((0..10u8).map(|i| {
        label(
            100 + i,
            "Example Exchange",
            EntityCategory::Exchange,
            Confidence::Low,
        )
    }));
    let r = run_with_labels(&p, &labels, from_the_swept_address(), forward()).await;
    // Followed through the sweep, not stopped at it as an unnamed service either.
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(250))),
        "{:?}",
        r.leads
    );
}

#[tokio::test]
async fn a_backward_trace_does_not_stop_at_its_starts_sweep_for_labels_on_its_inputs() {
    let p = sweep_graph();
    let config = TraceConfig {
        direction: ct_trace::Direction::Backward,
        ..forward()
    };
    let named: Vec<(u8, &str)> = (0..5).map(|i| (100 + i, "Example Exchange")).collect();
    let r = run_with_labels(
        &p,
        &exchange_labels(&named),
        Seed::Output {
            txid: txid(3),
            vout: 0,
        },
        config,
    )
    .await;
    // Backward, a consolidation at the start is never the stop: its inputs are where the
    // funds came from (TRACING.md §2), labels or none.
    assert!(
        r.leads
            .iter()
            .all(|l| l.txid.as_deref() != Some(txid(3).as_str()) || l.kind != LeadKind::Endpoint),
        "{:?}",
        r.leads.iter().map(|l| &l.title).collect::<Vec<_>>()
    );
}

/// TRACING.md §3.3b (ADR-0139): the coin at address 9 is spent together with a coin of address
/// 50, 0.6 BTC go to address 60 and the rest back to address `back`.
fn paid_with_another(back: u8) -> MemoryBitcoin {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(9), BTC - 1_000),
            (&txid(700), 0, &addr(50), BTC),
        ],
        &[(&addr(60), 60_000_000), (&addr(back), 139_990_000)],
    );
    MemoryBitcoin::new(with_funding([victim_payment(), t2, t3]))
}

fn of(t: u32) -> Seed {
    Seed::Output {
        txid: txid(t),
        vout: 0,
    }
}

fn heuristic_of(l: &ct_trace::Lead) -> &str {
    match &l.claim {
        Claim::Inference { heuristic, .. } => heuristic,
        _ => "",
    }
}

#[tokio::test]
async fn a_coin_spent_by_a_busy_wallet_ends_there_whoever_that_wallet_pays() {
    let p = paid_with_another(50).with_summary(&addr(50), 20_000, 5_000);
    // The payee is an exchange: it is that wallet's payee, not the traced person's.
    let r = run_with_labels(
        &p,
        &exchange_labels(&[(60, "Payee Exchange")]),
        of(1),
        forward(),
    )
    .await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::Endpoint);
    assert_eq!(heuristic_of(lead), "service.same_wallet");
    assert_eq!(lead.category, Some(EntityCategory::UnknownService));
    // High by the wallet's activity, Medium at most by this rule.
    assert_eq!(lead.confidence, Confidence::Medium);
    assert_eq!(lead.address, Some(addr(9)));
    assert_eq!(lead.amount, BTC - 1_000);
    assert!(!format!("{r:?}").contains("Payee Exchange"));

    // Asked to stop at High only, the trace goes on.
    let config = TraceConfig {
        stop_confidence: Confidence::High,
        ..forward()
    };
    let r = run(&p, of(1), config).await;
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(60))),
        "{:#?}",
        r.leads
    );
}

#[tokio::test]
async fn a_coin_spent_by_a_labelled_services_wallet_is_named_after_it() {
    let labels = exchange_labels(&[(50, "Example Exchange"), (60, "Payee Exchange")]);
    let r = run_with_labels(&paid_with_another(50), &labels, of(1), forward()).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    assert_eq!(heuristic_of(&r.leads[0]), "label.same_wallet");
    assert_eq!(
        r.leads[0].title,
        "Likely Example Exchange (exchange): spent from the same wallet"
    );
}

#[tokio::test]
async fn a_shared_spend_without_a_payment_back_is_followed() {
    let ends_at_the_payee = |r: &TraceReport| r.leads.iter().any(|l| l.address == Some(addr(60)));
    // Address 50 is busy, and nothing goes back to it.
    let p = paid_with_another(61).with_summary(&addr(50), 20_000, 5_000);
    assert!(ends_at_the_payee(&run(&p, of(1), forward()).await));
    // It goes back to a quiet address.
    assert!(ends_at_the_payee(
        &run(&paid_with_another(50), of(1), forward()).await
    ));
}

/// The traced coin (address 9, no label) is spent with a coin of address 50 and one of address 51,
/// and the rest goes back to address 50. One name on the two is that wallet's name; two names say
/// that the addresses are not one service's, so neither is picked and the payment is followed.
#[tokio::test]
async fn a_shared_spend_that_two_services_labels_name_is_named_after_neither() {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(9), BTC - 1_000),
            (&txid(700), 0, &addr(50), BTC),
            (&txid(701), 0, &addr(51), BTC),
        ],
        &[(&addr(60), 60_000_000), (&addr(50), 239_990_000)],
    );
    let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, t3]));

    // The rule does apply to this payment: with one name it ends there.
    for other in ["Example Exchange", "EXAMPLE EXCHANGE"] {
        let one = exchange_labels(&[(50, "Example Exchange"), (51, other)]);
        let r = run_with_labels(&p, &one, of(1), forward()).await;
        assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
        assert_eq!(heuristic_of(&r.leads[0]), "label.same_wallet");
        assert!(r.leads[0].title.starts_with("Likely Example Exchange"));
    }

    let two = exchange_labels(&[(50, "Example Exchange"), (51, "Other Exchange")]);
    let r = run_with_labels(&p, &two, of(1), forward()).await;
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(60))),
        "{:#?}",
        r.leads
    );
    assert!(
        r.leads
            .iter()
            .all(|l| heuristic_of(l) != "label.same_wallet"),
        "{:#?}",
        r.leads
    );
}

#[tokio::test]
async fn the_starts_own_busy_wallet_is_followed() {
    let p = paid_with_another(50).with_summary(&addr(50), 20_000, 5_000);
    let r = run(&p, of(2), forward()).await;
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(60))),
        "{:#?}",
        r.leads
    );
}

#[tokio::test]
async fn an_address_paid_back_to_that_cannot_be_checked_is_said() {
    let p = paid_with_another(50).with_failing_summary(&addr(50));
    let r = run(&p, of(1), forward()).await;
    assert!(
        r.leads
            .iter()
            .any(|l| matches!(l.kind, LeadKind::Unexplored { .. })),
        "{:#?}",
        r.leads
    );
    assert!(!r.leads.iter().any(|l| l.address == Some(addr(60))));
}

#[tokio::test]
async fn a_payment_out_of_a_busy_wallet_is_traced_back_to_that_wallet_only() {
    let p = paid_with_another(50).with_summary(&addr(50), 20_000, 5_000);
    let config = TraceConfig {
        direction: Direction::Backward,
        ..forward()
    };
    let r = run(&p, of(3), config).await;
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    assert_eq!(heuristic_of(&r.leads[0]), "service.same_wallet");
    assert_eq!(r.leads[0].confidence, Confidence::Medium);
}

/// A real sale on a marketplace, and its coins' funding: the traced coin is the one the
/// seller's input (or the buyer's) spends, seeded at the output that created it.
fn sale(name: &str) -> (UtxoTx, MemoryBitcoin) {
    let path = format!(
        "{}/../ct-heuristics/tests/fixtures/btc/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let sale = ct_providers::esplora::parse_tx_json(&json).unwrap();
    // The payment before each coin, so that the sale is one step after the start.
    let before: Vec<UtxoTx> = sale
        .inputs
        .iter()
        .map(|i| {
            let outs = vec![(i.address.as_ref().unwrap(), i.value); i.prev_vout as usize + 1];
            let prev = i.prev_txid.as_deref().unwrap();
            let funds: u64 = outs.iter().map(|o| o.1).sum();
            tx(
                prev,
                100,
                &[(&txid(900), i.prev_vout, &addr(90), funds)],
                &outs,
            )
        })
        .collect();
    let chain = with_funding(before.into_iter().chain([sale.clone()]));
    (sale, MemoryBitcoin::new(chain))
}

/// TRACING.md §3.3b: a buyer and a seller are not one wallet, though one of them is paid back.
#[tokio::test]
async fn a_sale_does_not_put_one_partys_coin_into_the_others_wallet() {
    for name in ["sale_signed_alone_34302e3b", "sale_signed_alone_9a8eb67d"] {
        let (tx, chain) = sale(name);
        let paid: Vec<&Address> = tx
            .outputs
            .iter()
            .filter_map(|o| o.address.as_ref())
            .collect();
        let k = tx
            .inputs
            .iter()
            .position(|i| paid.contains(&i.address.as_ref().unwrap()))
            .expect("a party that is paid back");
        let (other, traced) = (tx.inputs[k].address.clone().unwrap(), &tx.inputs[1 - k]);
        let seed = Seed::Output {
            txid: traced.prev_txid.clone().unwrap(),
            vout: traced.prev_vout,
        };
        let config = TraceConfig {
            min_amount: Some(1),
            ..forward()
        };
        let mut named = label(
            1,
            "Example Exchange",
            EntityCategory::Exchange,
            Confidence::High,
        );
        named.address = other.clone();
        let labels = MemoryLabels::new([named]);
        let busy = chain.with_summary(&other, 20_000, 5_000);
        for named in [false, true] {
            let r = if named {
                run_with_labels(&busy, &labels, seed.clone(), config.clone()).await
            } else {
                run(&busy, seed.clone(), config.clone()).await
            };
            assert!(
                r.leads
                    .iter()
                    .all(|l| !heuristic_of(l).ends_with(".same_wallet")),
                "{name}: {:#?}",
                r.leads
            );
            assert!(
                r.flows.iter().any(|e| e.txid == tx.txid),
                "{name}: the sale is followed"
            );
        }
    }
}

/// The other signs of several parties (§3.5), and the one that is no sign here: the change of
/// a wallet that gathers coins is often more than its address put in.
#[tokio::test]
async fn only_a_larger_payment_back_is_no_sign_of_two_parties() {
    let p = paid_with_another(50).with_summary(&addr(50), 20_000, 5_000);
    let r = run(&p, of(1), forward()).await;
    assert_eq!(heuristic_of(&r.leads[0]), "service.same_wallet");

    // The traced coin passes on whole, to a buyer, after the first inscription.
    let coin = BTC - 1_000;
    let t2 = tx(
        &txid(2),
        800_001,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), coin)],
    );
    let t3 = tx(
        &txid(3),
        800_002,
        &[
            (&txid(2), 0, &addr(9), coin),
            (&txid(700), 0, &addr(50), BTC),
        ],
        &[
            (&addr(60), coin),
            (&addr(61), 60_000_000),
            (&addr(50), 39_990_000),
        ],
    );
    let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, t3])).with_summary(
        &addr(50),
        20_000,
        5_000,
    );
    let r = run(&p, of(1), forward()).await;
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(60))),
        "{:#?}",
        r.leads
    );
}

/// A sweep is named after who received it only when that is one service: one labelled payee
/// among several is a customer paid out, not the wallet.
#[tokio::test]
async fn a_sweep_is_not_named_after_one_of_its_payees() {
    let labels = |named: &[(u8, &str)]| exchange_labels(named);
    let sweep = |outs: &[(u8, u64)]| {
        let t2 = tx(
            &txid(2),
            101,
            &[(&txid(1), 0, &addr(2), BTC)],
            &[(&addr(9), BTC - 1_000)],
        );
        let own: Vec<Address> = (0..59u8).map(|i| addr(100 + i)).collect();
        let ids: Vec<String> = (0..59).map(|i| txid(1000 + i)).collect();
        let first = txid(2);
        let nine = addr(9);
        let mut ins = vec![(first.as_str(), 0, &nine, BTC - 1_000)];
        ins.extend(
            ids.iter()
                .zip(&own)
                .map(|(t, a)| (t.as_str(), 0, a, 1_000_000)),
        );
        let to: Vec<(Address, u64)> = outs.iter().map(|(a, v)| (addr(*a), *v)).collect();
        let to: Vec<(&Address, u64)> = to.iter().map(|(a, v)| (a, *v)).collect();
        let t3 = tx(&txid(3), 102, &ins, &to);
        MemoryBitcoin::new(with_funding([victim_payment(), t2, t3]))
    };
    let title = |r: &TraceReport| r.leads[0].title.clone();
    let two = sweep(&[(250, 80_000_000), (251, 70_000_000)]);
    for (named, starts) in [
        (
            &[(250, "Exchange A"), (251, "Exchange B")][..],
            "Likely service",
        ),
        (&[(251, "Exchange B")][..], "Likely service"),
        (
            &[(250, "Exchange A"), (251, "Exchange A")][..],
            "Likely Exchange A",
        ),
    ] {
        let r = run_with_labels(&two, &labels(named), of(1), forward()).await;
        assert!(title(&r).starts_with(starts), "{named:?}: {}", title(&r));
    }
    // What goes back to an address of the wallet itself is no payee.
    let change = sweep(&[(250, 80_000_000), (101, 70_000_000)]);
    let r = run_with_labels(&change, &labels(&[(250, "Exchange A")]), of(1), forward()).await;
    assert!(title(&r).starts_with("Likely Exchange A"), "{}", title(&r));
}

/// The exchange holds the keys of a company's account with it: what is spent together with the
/// account is the exchange's, and no second name beside the exchange's own addresses.
#[tokio::test]
async fn spent_with_a_companys_account_is_the_other_companys() {
    let account = Label {
        note: Some("Company N's account at Exchange K".into()),
        ..label(50, "Company N", EntityCategory::Mixer, Confidence::High)
    };
    let own = label(51, "Exchange K", EntityCategory::Exchange, Confidence::High);
    for labels in [vec![account.clone()], vec![account, own]] {
        let t2 = tx(
            &txid(2),
            101,
            &[(&txid(1), 0, &addr(2), BTC)],
            &[(&addr(9), BTC - 1_000)],
        );
        let t3 = tx(
            &txid(3),
            102,
            &[
                (&txid(2), 0, &addr(9), BTC - 1_000),
                (&txid(700), 0, &addr(50), BTC),
                (&txid(701), 0, &addr(51), 5_000_000),
            ],
            &[(&addr(60), 60_000_000), (&addr(50), 144_990_000)],
        );
        let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, t3]));
        let r = run_with_labels(&p, &MemoryLabels::new(labels), of(1), forward()).await;
        let lead = &r.leads[0];
        assert!(
            lead.title.starts_with("Likely Exchange K"),
            "{}",
            lead.title
        );
        assert_eq!(lead.category, Some(EntityCategory::Exchange));
    }
}

/// A sanctions list's label can be the listed company's account at an exchange: it does not
/// cancel the exchange's name, and gives the exchange's wallet none of its own.
#[tokio::test]
async fn a_sanctioned_customers_address_names_no_wallet() {
    let listed = |n| {
        label(
            n,
            "Listed Company",
            EntityCategory::Sanctioned,
            Confidence::High,
        )
    };
    let exchange = label(
        50,
        "Example Exchange",
        EntityCategory::Exchange,
        Confidence::Medium,
    );
    // Spent with the exchange's address, which is paid back.
    let labels = MemoryLabels::new([exchange, listed(51)]);
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let t3 = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(9), BTC - 1_000),
            (&txid(700), 0, &addr(50), BTC),
            (&txid(701), 0, &addr(51), 5_000_000),
        ],
        &[(&addr(60), 60_000_000), (&addr(50), 144_990_000)],
    );
    let p = MemoryBitcoin::new(with_funding([victim_payment(), t2, t3]));
    let r = run_with_labels(&p, &labels, of(1), forward()).await;
    assert!(
        r.leads[0].title.starts_with("Likely Example Exchange"),
        "{:#?}",
        r.leads
    );
    // Paid back to itself, it is no name: only its activity can end the trace.
    let labels = MemoryLabels::new([listed(50)]);
    let r = run_with_labels(&paid_with_another(50), &labels, of(1), forward()).await;
    assert!(
        r.leads.iter().any(|l| l.address == Some(addr(60))),
        "{:#?}",
        r.leads
    );
    let busy = paid_with_another(50).with_summary(&addr(50), 20_000, 5_000);
    let r = run_with_labels(&busy, &labels, of(1), forward()).await;
    assert_eq!(heuristic_of(&r.leads[0]), "service.same_wallet");
}

/// The victim's coin reaches address 9, which is spent with address 100 (and 101) in an
/// ordinary payment of `outputs`.
fn small_joint_spend(outputs: &[(&ct_core::Address, u64)]) -> MemoryBitcoin {
    let t2 = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(9), BTC - 1_000)],
    );
    let spend = tx(
        &txid(3),
        102,
        &[
            (&txid(2), 0, &addr(9), BTC - 1_000),
            (&txid(1000), 0, &addr(100), BTC / 2),
            (&txid(1001), 0, &addr(101), BTC / 3),
        ],
        outputs,
    );
    MemoryBitcoin::new(with_funding([victim_payment(), t2, spend]))
}

/// The lead at address 9 where the shared spend named it, with labels on 100 and 101.
async fn named_by_the_shared_spend(
    outputs: &[(&ct_core::Address, u64)],
    labels: impl IntoIterator<Item = Label>,
) -> Option<ct_trace::Lead> {
    let r = run_with_labels(
        &small_joint_spend(outputs),
        &MemoryLabels::new(labels),
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        forward(),
    )
    .await;
    r.leads.into_iter().find(|l| {
        matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "label.same_wallet")
    })
}

#[tokio::test]
async fn an_address_spent_with_a_labelled_one_is_in_that_services_wallet() {
    let (a, b) = (addr(250), addr(251));
    let ordinary = [(&a, BTC + 7_654_321), (&b, BTC / 5)];
    let exchange = |n, name, c| label(n, name, EntityCategory::Exchange, c);
    let lead = named_by_the_shared_spend(
        &ordinary,
        [exchange(100, "Example Exchange", Confidence::High)],
    )
    .await
    .expect("named");
    assert_eq!(lead.address, Some(addr(9)));
    assert_eq!(
        lead.title,
        "Likely Example Exchange (exchange): spent from the same wallet"
    );
    // The label is High; what carries it to this address is an inference.
    assert_eq!(lead.claim.confidence(), Confidence::Medium);

    // Two services' labels, a label too weak to stop at, a person's, a mixer's: no name.
    for labels in [
        vec![
            exchange(100, "Example Exchange", Confidence::High),
            exchange(101, "Another Exchange", Confidence::High),
        ],
        vec![exchange(100, "Example Exchange", Confidence::Low)],
        vec![label(
            100,
            "Somebody",
            EntityCategory::Scam,
            Confidence::High,
        )],
        vec![label(
            100,
            "A Mixer",
            EntityCategory::Mixer,
            Confidence::High,
        )],
        vec![label(
            100,
            "A Pool",
            EntityCategory::MiningPool,
            Confidence::High,
        )],
        vec![label(
            100,
            "A Listed Exchange",
            EntityCategory::Sanctioned,
            Confidence::High,
        )],
    ] {
        assert!(named_by_the_shared_spend(&ordinary, labels).await.is_none());
    }

    // A thief's address spent too, or a start address: not this rule's to name.
    let thief = [
        exchange(100, "Example Exchange", Confidence::High),
        label(101, "Somebody", EntityCategory::Scam, Confidence::High),
    ];
    assert!(named_by_the_shared_spend(&ordinary, thief).await.is_none());
    let r = run_with_labels(
        &small_joint_spend(&ordinary),
        &exchange_labels(&[(100, "Example Exchange")]),
        Seed::Output {
            txid: txid(2),
            vout: 0,
        },
        forward(),
    )
    .await;
    assert!(r.leads.iter().all(|l| l.address != Some(addr(9))));

    // A payment several parties may have built says nothing about one owner: an input address
    // gets back more than it put in, or five outputs are of one value.
    let paid_back = addr(101);
    let trade = [(&a, BTC), (&paid_back, BTC / 2)];
    let outs: Vec<ct_core::Address> = (0..5).map(|i| addr(240 + i)).collect();
    let mut equal: Vec<(&ct_core::Address, u64)> = outs.iter().map(|o| (o, BTC / 7)).collect();
    equal.push((&a, BTC / 11));
    for outputs in [&trade[..], &equal[..]] {
        let l = [exchange(100, "Example Exchange", Confidence::High)];
        assert!(named_by_the_shared_spend(outputs, l).await.is_none());
    }
}
