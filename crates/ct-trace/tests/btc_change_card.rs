//! The change card in a Bitcoin trace (TRACING.md §3.2, ADR-0123): what it adds, what its
//! silence takes away, and that a trace without it is as before.

use ct_core::{Confidence, UtxoTx};
use ct_providers::ahead::ReadAhead;
use ct_trace::testing::{MemoryBitcoin, Recorder, Replay, addr, tx, txid, with_funding};
use ct_trace::{FlowRole, NoLabels, Seed, TraceConfig, TraceReport, trace_bitcoin};

/// 1 pays 2 (the start); 2 pays 3 and keeps the rest at 4, or the other way round
/// (`change_first`); 3 and 4 are each spent on. `stranger`: 3's spend has other habits.
fn payment(paid: u64, change_first: bool, stranger: bool) -> Vec<UtxoTx> {
    let whole = 1_000_000_000;
    let rest = whole - paid - 1_777;
    let (three, four) = (addr(3), addr(4));
    let outs = if change_first {
        [(&four, rest), (&three, paid)]
    } else {
        [(&three, paid), (&four, rest)]
    };
    let n = u32::from(!change_first);
    let mut sweep = tx(
        &txid(3),
        120,
        &[(&txid(2), 1 - n, &three, paid)],
        &[(&addr(5), paid - 500)],
    );
    if stranger {
        sweep.version = 1;
        sweep.locktime = 119;
    }
    with_funding([
        tx(
            &txid(1),
            100,
            &[(&txid(90), 0, &addr(1), whole + 900)],
            &[(&addr(2), whole)],
        ),
        tx(&txid(2), 110, &[(&txid(1), 0, &addr(2), whole)], &outs),
        sweep,
        tx(
            &txid(4),
            130,
            &[(&txid(2), n, &four, rest)],
            &[(&addr(6), rest - 500)],
        ),
    ])
}

async fn trace(p: &MemoryBitcoin, change_card: bool) -> TraceReport {
    let seed = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let config = || TraceConfig {
        change_card,
        ..TraceConfig::default()
    };
    let rec = Recorder::new(p);
    let r = trace_bitcoin(&rec, &NoLabels, seed(), config(), &mut |_| {})
        .await
        .unwrap();
    // The same from its recording alone, and with answers read ahead.
    let again = Replay::new(rec.into_recording());
    let ahead = ReadAhead::new(p);
    let sources: [&dyn ct_providers::BitcoinProvider; 2] = [&again, &ahead];
    for source in sources {
        let same = trace_bitcoin(source, &NoLabels, seed(), config(), &mut |_| {})
            .await
            .unwrap();
        let of = |r: &TraceReport| serde_json::to_value(r).unwrap();
        assert_eq!(of(&same), of(&r));
    }
    assert!(again.misses().is_empty(), "{:?}", again.misses());
    r
}

/// What the card only compares, or looks an address up for, is recorded as that: "Verify facts"
/// then proves what the trace used and no more.
#[tokio::test]
async fn the_recording_keeps_what_the_card_read_and_no_more() {
    let p = MemoryBitcoin::new(payment(123_456_789, false, true)).with_summary(&addr(4), 3, 1);
    let rec = Recorder::new(&p);
    let config = TraceConfig {
        change_card: true,
        max_hops: 1,
        ..TraceConfig::default()
    };
    let seed = Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let r = trace_bitcoin(&rec, &NoLabels, seed.clone(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(change(&r), Some((addr(4).to_string(), Confidence::Medium)));
    let rec = rec.into_recording();
    // The trace follows the change and reads what spent it whole; what spent the other output
    // lies past its last hop and was compared only.
    let read: Vec<_> = rec.txs.keys().cloned().collect();
    assert_eq!(read, [txid(1), txid(2), txid(4)]);
    let compared: Vec<_> = rec.habits.keys().cloned().collect();
    assert_eq!(compared, [txid(3)]);
    assert_eq!(rec.habits[&txid(3)].locktime, 119);
    let used = vec![(txid(4), 130), (txid(2), 110)];
    assert_eq!(rec.uses[addr(4).as_str()], used);
    assert!(rec.histories.is_empty());
    // A replay reads the same from it, through a file too.
    let kept = serde_json::to_string(&rec).unwrap();
    let again = Replay::new(serde_json::from_str(&kept).unwrap());
    let same = trace_bitcoin(&again, &NoLabels, seed, config, &mut |_| {})
        .await
        .unwrap();
    assert!(again.misses().is_empty(), "{:?}", again.misses());
    let of = |r: &TraceReport| serde_json::to_value(r).unwrap();
    assert_eq!(of(&same), of(&r));
}

/// The address said to have taken the change of the payment, and how sure.
fn change(r: &TraceReport) -> Option<(String, Confidence)> {
    r.flows.iter().find_map(|f| match &f.role {
        FlowRole::Change { confidence, .. } if f.txid == txid(2) => {
            Some((f.to.as_ref()?.to_string(), *confidence))
        }
        _ => None,
    })
}

#[tokio::test]
async fn it_names_a_change_the_payment_alone_does_not_show() {
    let p = MemoryBitcoin::new(payment(123_456_789, false, true));
    assert_eq!(change(&trace(&p, false).await), None);
    let found = change(&trace(&p, true).await);
    assert_eq!(found, Some((addr(4).to_string(), Confidence::Medium)));
}

#[tokio::test]
async fn where_it_is_silent_a_medium_answer_stays_only_if_it_leans_that_way() {
    // A round payment; the change stands first, so the card leads by 38 of the 46 needed.
    let p = MemoryBitcoin::new(payment(100_000_000, true, false));
    let medium = Some((addr(4).to_string(), Confidence::Medium));
    for card in [false, true] {
        let r = trace(&p, card).await;
        assert_eq!(change(&r), medium);
        assert_eq!(r.stats.peel_steps, 1);
    }
    // The same at an address used before: the card cannot lean to it.
    let mut txs = payment(100_000_000, true, false);
    txs.push(tx(
        &txid(7),
        50,
        &[(&txid(91), 0, &addr(8), 9_000)],
        &[(&addr(4), 8_000)],
    ));
    let p = MemoryBitcoin::new(with_funding(txs)).with_summary(&addr(4), 3, 1);
    assert_eq!(change(&trace(&p, false).await), medium);
    let r = trace(&p, true).await;
    assert_eq!(change(&r), None);
    assert_eq!(r.stats.peel_steps, 0);
}

#[tokio::test]
async fn an_address_used_before_takes_no_change() {
    let mut txs = payment(123_456_789, false, true);
    txs.push(tx(
        &txid(7),
        50,
        &[(&txid(91), 0, &addr(8), 9_000)],
        &[(&addr(4), 8_000)],
    ));
    let p = MemoryBitcoin::new(with_funding(txs)).with_summary(&addr(4), 3, 1);
    assert_eq!(change(&trace(&p, true).await), None);
}

#[tokio::test]
async fn a_history_that_cannot_be_read_leaves_it_silent() {
    let p = MemoryBitcoin::new(payment(123_456_789, false, true))
        .with_summary(&addr(4), 3, 1)
        .with_failing_history(&addr(4));
    // The deposit rule reads the same page, so the branch itself says it could not be read.
    let r = trace_bitcoin(
        &p,
        &NoLabels,
        Seed::Output {
            txid: txid(1),
            vout: 0,
        },
        TraceConfig {
            change_card: true,
            ..TraceConfig::default()
        },
        &mut |_| {},
    )
    .await
    .unwrap();
    assert_eq!(change(&r), None);
}
