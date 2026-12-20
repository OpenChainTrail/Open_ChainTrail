//! A Bitcoin trace from several starts (ADR-0095): one trace, one accounting.
//! Every test also checks conservation: leads + fees + dust = the starts' sum.

use ct_core::Claim;
use ct_trace::testing::{MemoryBitcoin, addr, tx, txid};
use ct_trace::{
    Direction, LeadKind, NoLabels, Seed, StopReason, TraceConfig, TraceReport, trace_bitcoin,
};

const BTC: u64 = 100_000_000;

async fn run(p: &MemoryBitcoin, seed: Seed) -> TraceReport {
    let r = trace_bitcoin(p, &NoLabels, seed, config(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(r.accounted(), r.seed_amount, "conservation: {r:#?}");
    let graph = ct_trace::graph::build(&r);
    assert_eq!(ct_trace::sums::bitcoin_fault(&r, &graph), None, "{r:#?}");
    r
}

fn config() -> TraceConfig {
    TraceConfig {
        min_amount: Some(1),
        ..Default::default()
    }
}

fn output(n: u32, vout: u32) -> Seed {
    Seed::Output {
        txid: txid(n),
        vout,
    }
}

fn several(starts: impl IntoIterator<Item = Seed>) -> Seed {
    Seed::Several {
        starts: starts.into_iter().collect(),
    }
}

async fn refused(p: &MemoryBitcoin, seed: Seed, config: TraceConfig) -> String {
    trace_bitcoin(p, &NoLabels, seed, config, &mut |_| {})
        .await
        .unwrap_err()
        .to_string()
}

/// Two victims pay the same wallet in two transactions; the wallet spends both coins together.
fn two_payments_swept() -> MemoryBitcoin {
    let pay1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(9), BTC)],
    );
    let pay2 = tx(
        &txid(2),
        101,
        &[(&txid(901), 0, &addr(2), 2 * BTC + 10_000)],
        &[(&addr(9), 2 * BTC), (&addr(2), 5_000)],
    );
    let sweep = tx(
        &txid(3),
        102,
        &[
            (&txid(1), 0, &addr(9), BTC),
            (&txid(2), 0, &addr(9), 2 * BTC),
        ],
        &[(&addr(5), 3 * BTC - 20_000)],
    );
    MemoryBitcoin::new([pay1, pay2, sweep])
}

#[tokio::test]
async fn two_starts_are_one_trace_with_one_accounting() {
    let p = two_payments_swept();
    let r = run(&p, several([output(1, 0), output(2, 0)])).await;

    assert_eq!(r.seed_amount, 3 * BTC);
    assert_eq!(
        r.seed,
        format!("2 starts: {}:0; {}:0", txid(1), txid(2)),
        "the starts in the order given"
    );
    let starts: Vec<_> = r
        .seed_outputs
        .iter()
        .map(|o| (o.txid.clone(), o.vout, o.amount, o.traced))
        .collect();
    assert_eq!(
        starts,
        vec![(txid(1), 0, BTC, BTC), (txid(2), 0, 2 * BTC, 2 * BTC)]
    );
    // Every input of the sweep is traced: nothing was mixed, the amount is a fact.
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(lead.kind, LeadKind::AtRest);
    assert_eq!(lead.address, Some(addr(5)));
    assert_eq!(lead.amount, 3 * BTC - 20_000);
    assert_eq!(lead.mixed_in, None);
    assert_eq!(lead.claim, Claim::Fact);
    assert_eq!(r.stats.fees, 20_000);
}

/// Traced alone, each start sees the other's coin as other funds: the same end, as shares.
/// Together their amounts are the sum of the two, and no longer shares.
#[tokio::test]
async fn the_starts_together_end_where_each_ends_alone() {
    let p = two_payments_swept();
    let a = run(&p, output(1, 0)).await;
    let b = run(&p, output(2, 0)).await;
    let both = run(&p, several([output(1, 0), output(2, 0)])).await;
    assert!(a.leads[0].mixed_in.is_some() && b.leads[0].mixed_in.is_some());
    assert_eq!(a.leads[0].address, both.leads[0].address);
    let alone = a.leads[0].amount + b.leads[0].amount;
    // Each share is rounded down on its own, so alone they can fall short by a sat each.
    assert!(both.leads[0].amount >= alone && both.leads[0].amount - alone <= 2);
}

/// One start's coin is spent into the transaction whose output is another start: the part
/// reaching that output is counted there already, and is not followed twice.
#[tokio::test]
async fn a_part_reaching_another_start_ends_there() {
    let pay = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(2), BTC)],
    );
    // addr 2 pays on: 0.6 BTC to addr 3 (the other start), the rest to addr 4.
    let split = tx(
        &txid(2),
        101,
        &[(&txid(1), 0, &addr(2), BTC)],
        &[(&addr(3), 60_000_000), (&addr(4), 39_990_000)],
    );
    let on = tx(
        &txid(3),
        102,
        &[(&txid(2), 0, &addr(3), 60_000_000)],
        &[(&addr(6), 59_990_000)],
    );
    let p = MemoryBitcoin::new([pay, split, on]);
    let r = run(&p, several([output(1, 0), output(2, 0)])).await;

    assert_eq!(r.seed_amount, 160_000_000);
    let other: Vec<_> = r
        .leads
        .iter()
        .filter(|l| {
            l.kind
                == LeadKind::Unexplored {
                    stop: StopReason::OtherStart,
                }
        })
        .collect();
    assert_eq!(other.len(), 1, "{:#?}", r.leads);
    assert_eq!(other[0].amount, 60_000_000);
    assert_eq!(other[0].address, Some(addr(3)));
    assert_eq!(other[0].txid, Some(txid(2)));
    assert_eq!(other[0].vout, Some(0));
    assert_eq!(other[0].title, ct_trace::btc::OTHER_START_TITLE);
    assert_eq!(other[0].claim, Claim::Fact);
    // The money itself is followed once: 0.5999 at addr 6, 0.3999 at addr 4.
    let at = |n: u8| {
        r.leads
            .iter()
            .filter(|l| l.kind == LeadKind::AtRest && l.address == Some(addr(n)))
            .map(|l| l.amount)
            .sum::<u64>()
    };
    assert_eq!(at(6), 59_990_000);
    assert_eq!(at(4), 39_990_000);
    assert_eq!(r.stats.fees, 20_000);
    // The transfer into the other start is still drawn.
    assert!(
        r.flows
            .iter()
            .any(|f| f.to_coin == Some(format!("{}:0", txid(2))) && f.amount == 60_000_000)
    );
    // In either order of the starts.
    let swapped = run(&p, several([output(2, 0), output(1, 0)])).await;
    assert_eq!(swapped.leads.len(), r.leads.len());
    assert_eq!(swapped.accounted(), r.accounted());
}

#[tokio::test]
async fn starts_the_rules_do_not_cover_are_refused() {
    let p = two_payments_swept();
    let why = refused(&p, several([output(1, 0)]), config()).await;
    assert!(why.contains("at least two"), "{why}");

    let why = refused(
        &p,
        several([
            output(1, 0),
            Seed::Payment {
                txid: txid(1),
                address: addr(9),
            },
        ]),
        config(),
    )
    .await;
    assert!(why.contains("named by two starts"), "{why}");

    let why = refused(
        &p,
        several([output(1, 0), Seed::Tx { txid: txid(2) }]),
        config(),
    )
    .await;
    assert!(why.contains("not a whole transaction"), "{why}");

    let back = TraceConfig {
        direction: Direction::Backward,
        ..config()
    };
    let why = refused(&p, several([output(1, 0), output(2, 0)]), back).await;
    assert!(why.contains("forward only"), "{why}");

    let share = TraceConfig {
        seed_share: Some(5),
        ..config()
    };
    let why = refused(&p, several([output(1, 0), output(2, 0)]), share).await;
    assert!(why.contains("continuation"), "{why}");

    let why = refused(&p, several([output(1, 0), output(2, 7)]), config()).await;
    assert!(why.contains("has no output 7"), "{why}");

    let many = several((0..201).map(|_| output(1, 0)));
    let why = refused(&p, many, config()).await;
    assert!(why.contains("at most 200"), "{why}");
}

/// A payment's outputs and another transaction's output together, and the start addresses
/// exempt as in a trace from one start.
#[tokio::test]
async fn a_payment_and_an_output_start_together() {
    let p = two_payments_swept();
    let r = run(
        &p,
        several([
            Seed::Payment {
                txid: txid(2),
                address: addr(9),
            },
            output(1, 0),
        ]),
    )
    .await;
    assert_eq!(r.seed_amount, 3 * BTC);
    assert_eq!(r.seed_outputs[0].txid, txid(2));
    assert_eq!(r.leads[0].amount, 3 * BTC - 20_000);
}

/// The graph has a start point for each seed transaction, paying its own outputs.
#[tokio::test]
async fn the_graph_starts_at_each_seed_transaction() {
    let pay1 = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(7), BTC)],
    );
    let pay2 = tx(
        &txid(2),
        101,
        &[(&txid(901), 0, &addr(2), 2 * BTC + 10_000)],
        &[(&addr(8), 2 * BTC)],
    );
    let p = MemoryBitcoin::new([pay1, pay2]);
    let r = run(&p, several([output(1, 0), output(2, 0)])).await;
    let g = ct_trace::graph::build(&r);
    let mut starts: Vec<_> = g.nodes.iter().filter(|n| n.seed).map(|n| &n.id).collect();
    starts.sort();
    assert_eq!(
        starts,
        vec![&format!("tx:{}", txid(1)), &format!("tx:{}", txid(2))]
    );
    for (n, to, amount) in [(1, addr(7), BTC), (2, addr(8), 2 * BTC)] {
        assert!(
            g.edges.iter().any(|e| e.source == format!("tx:{}", txid(n))
                && e.target == to.to_string()
                && e.amount == amount),
            "{:#?}",
            g.edges
        );
    }
}
