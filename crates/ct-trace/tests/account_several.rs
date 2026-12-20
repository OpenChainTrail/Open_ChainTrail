//! An account trace from several starts (ADR-0095): one trace, one accounting.

use ct_core::Claim;
use ct_trace::account::testing::{MemoryAccount, atx, eth, hash, token};
use ct_trace::account::{
    AccountSeed, AccountStart, AccountTraceConfig, AccountTraceReport, trace_account,
};
use ct_trace::{Direction, LeadKind, NoLabels, StopReason};

fn tok() -> ct_core::Asset {
    token(500)
}

/// What transaction `tx` paid `to`, and the same of each `(tx, to)` in `more`.
fn starts(tx: u32, to: u16, more: &[(u32, u16)]) -> AccountSeed {
    AccountSeed {
        tx_hash: hash(tx),
        to: eth(to),
        token: Some(eth(500)),
        more: more
            .iter()
            .map(|&(tx, to)| AccountStart {
                tx_hash: hash(tx),
                to: eth(to),
                share: None,
                mixed_in: None,
            })
            .collect(),
    }
}

fn fwd() -> AccountTraceConfig {
    AccountTraceConfig {
        min_amount: Some(1),
        ..Default::default()
    }
}

fn back() -> AccountTraceConfig {
    AccountTraceConfig {
        direction: Direction::Backward,
        ..fwd()
    }
}

async fn run(
    p: &MemoryAccount,
    seed: AccountSeed,
    config: AccountTraceConfig,
) -> AccountTraceReport {
    let r = trace_account(p, &NoLabels, seed, config, &mut |_| {})
        .await
        .expect("trace runs");
    assert_eq!(
        r.accounted(),
        r.seed_amount + r.stats.over_allocated,
        "accounting: {r:#?}"
    );
    let graph = ct_trace::account::graph::build(&r);
    assert_eq!(ct_trace::sums::account_fault(&r, &graph), None, "{r:#?}");
    r
}

async fn refused(p: &MemoryAccount, seed: AccountSeed, config: AccountTraceConfig) -> String {
    trace_account(p, &NoLabels, seed, config, &mut |_| {})
        .await
        .unwrap_err()
        .to_string()
}

/// A payment of `amount` tokens from `from` to `to` in transaction `n` (block 100 + n).
fn pay(n: u32, from: u16, to: u16, amount: u128) -> ct_core::AccountTx {
    atx(
        n,
        100 + u64::from(n),
        0,
        &eth(from),
        0,
        &[(eth(from), eth(to), tok(), amount)],
    )
}

fn at_start() -> LeadKind {
    LeadKind::Unexplored {
        stop: StopReason::AtStart,
    }
}

fn amount_at(r: &AccountTraceReport, kind: &LeadKind, n: u16) -> u128 {
    r.leads
        .iter()
        .filter(|l| &l.kind == kind && l.address == Some(eth(n)))
        .map(|l| l.amount)
        .sum()
}

/// Two victims pay one wallet, which sends all of it on: traced together, the whole payment
/// on is traced funds, a fact. Traced alone, each is a share of it.
#[tokio::test]
async fn two_payments_to_one_wallet_are_one_trace() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(2, 7, 2, 50), pay(3, 2, 3, 150)]);
    let r = run(&p, starts(1, 2, &[(2, 2)]), fwd()).await;
    assert_eq!(r.seed_amount, 150);
    assert_eq!(r.seed_transfer_amount, 150);
    assert_eq!(
        r.seed,
        format!(
            "2 starts: {} → {}; {} → {} (TOK)",
            hash(1),
            eth(2),
            hash(2),
            eth(2)
        ),
    );
    assert_eq!(
        (r.seed_tx.clone(), r.seed_from.clone(), r.seed_to.clone()),
        (hash(1), eth(1), eth(2))
    );
    let listed: Vec<_> = r
        .starts
        .iter()
        .map(|s| (s.tx.clone(), s.from.clone(), s.to.clone(), s.amount))
        .collect();
    assert_eq!(
        listed,
        vec![
            (hash(1), eth(1), eth(2), 100),
            (hash(2), eth(7), eth(2), 50)
        ]
    );
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    assert_eq!(r.leads[0].kind, LeadKind::AtRest);
    assert_eq!(r.leads[0].address, Some(eth(3)));
    assert_eq!(r.leads[0].amount, 150);
    assert_eq!(r.leads[0].claim, Claim::Fact);

    let alone = run(&p, starts(1, 2, &[]), fwd()).await;
    assert!(alone.starts.is_empty());
    assert_eq!(alone.leads[0].amount, 100);
    assert!(alone.leads[0].mixed_in.is_some());
}

/// Starts at two addresses: each is a seed address, and their funds meet further on.
#[tokio::test]
async fn starts_at_two_addresses_meet() {
    let p = MemoryAccount::new([
        pay(1, 1, 2, 100),
        pay(2, 7, 4, 50),
        pay(3, 2, 5, 100),
        pay(4, 4, 5, 50),
        pay(5, 5, 6, 150),
    ]);
    let r = run(&p, starts(1, 2, &[(2, 4)]), fwd()).await;
    assert_eq!(r.seed_amount, 150);
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    assert_eq!(r.leads[0].address, Some(eth(6)));
    assert_eq!(r.leads[0].amount, 150);
    assert_eq!(r.leads[0].claim, Claim::Fact);
    let g = ct_trace::account::graph::build(&r);
    let mut seeds: Vec<_> = g
        .nodes
        .iter()
        .filter(|n| n.seed)
        .map(|n| n.id.clone())
        .collect();
    seeds.sort();
    assert_eq!(seeds, vec![eth(2).to_string(), eth(4).to_string()]);
}

/// One start's funds are paid on in the transfer that is another start: that part is counted
/// at the other start already and is followed once.
#[tokio::test]
async fn funds_reaching_another_start_end_there() {
    let p = MemoryAccount::new([
        pay(1, 1, 2, 100),
        pay(2, 2, 3, 60),
        pay(3, 3, 6, 60),
        pay(4, 2, 4, 40),
    ]);
    for seed in [starts(1, 2, &[(2, 3)]), starts(2, 3, &[(1, 2)])] {
        let r = run(&p, seed, fwd()).await;
        assert_eq!(r.seed_amount, 160);
        assert_eq!(amount_at(&r, &at_start(), 3), 60, "{:#?}", r.leads);
        assert_eq!(amount_at(&r, &LeadKind::AtRest, 6), 60, "{:#?}", r.leads);
        assert_eq!(amount_at(&r, &LeadKind::AtRest, 4), 40, "{:#?}", r.leads);
        assert_eq!(r.leads.len(), 3, "{:#?}", r.leads);
        let l = r.leads.iter().find(|l| l.kind == at_start()).unwrap();
        assert_eq!(l.title, ct_trace::btc::AT_START_TITLE);
        assert_eq!(l.tx_hash, Some(hash(2)));
        assert_eq!(l.via, Some(eth(2)));
        assert_eq!(l.claim, Claim::Fact);
        assert_eq!(l.seed_equivalent, 60);
        // The transfer into the other start is still a flow of the trace.
        assert!(
            r.flows
                .iter()
                .any(|f| f.tx_hash == hash(2) && f.amount == 60)
        );
    }
}

/// Backward: every payment a source made to the address, traced back as one trace (a lead's
/// several transfers, ADR-0088 part C).
#[tokio::test]
async fn all_of_a_sources_payments_are_traced_back_together() {
    let p = MemoryAccount::new([pay(1, 11, 10, 100), pay(2, 10, 2, 30), pay(3, 10, 2, 70)]);
    let both = run(&p, starts(2, 2, &[(3, 2)]), back()).await;
    assert_eq!(both.seed_amount, 100);
    let a = run(&p, starts(2, 2, &[]), back()).await;
    let b = run(&p, starts(3, 2, &[]), back()).await;
    let from11 = |r: &AccountTraceReport| -> u128 {
        r.leads
            .iter()
            .filter(|l| l.address == Some(eth(11)))
            .map(|l| l.amount)
            .sum()
    };
    assert_eq!(from11(&both), 100, "{:#?}", both.leads);
    assert_eq!(from11(&a) + from11(&b), 100);
    assert!(both.leads.iter().all(|l| l.kind != at_start()));
    let g = ct_trace::account::graph::build(&both);
    assert!(
        g.nodes
            .iter()
            .any(|n| n.seed && n.id == eth(10).to_string())
    );
}

/// Backward: tracing one start back reaches the transfer that is another start.
#[tokio::test]
async fn backward_funding_that_is_another_start_ends_there() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(2, 2, 3, 100)]);
    for seed in [starts(2, 3, &[(1, 2)]), starts(1, 2, &[(2, 3)])] {
        let r = run(&p, seed, back()).await;
        assert_eq!(r.seed_amount, 200);
        assert_eq!(amount_at(&r, &at_start(), 1), 100, "{:#?}", r.leads);
        let rest: u128 = r
            .leads
            .iter()
            .filter(|l| l.kind != at_start())
            .map(|l| l.seed_equivalent)
            .sum();
        assert_eq!(rest, 100, "{:#?}", r.leads);
    }
}

#[tokio::test]
async fn starts_the_rules_do_not_cover_are_refused() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(2, 7, 2, 50), pay(3, 2, 3, 150)]);
    let why = refused(&p, starts(1, 2, &[(1, 2)]), fwd()).await;
    assert!(why.contains("named by two starts"), "{why}");

    let mut seed = starts(1, 2, &[(2, 2)]);
    seed.more[0].share = Some(51);
    let why = refused(&p, seed.clone(), fwd()).await;
    assert!(why.contains("more than the transfer (50)"), "{why}");
    seed.more[0].share = Some(0);
    let why = refused(&p, seed, fwd()).await;
    assert!(why.contains("share to follow is 0"), "{why}");

    // A start whose transaction paid the address nothing in the trace's asset.
    let why = refused(&p, starts(1, 2, &[(3, 2)]), fwd()).await;
    assert!(why.contains("paid") && why.contains("nothing"), "{why}");

    let many: Vec<(u32, u16)> = (0..200).map(|_| (2, 2)).collect();
    let why = refused(&p, starts(1, 2, &many), fwd()).await;
    assert!(why.contains("at most 200"), "{why}");
}

/// A trace from one start is written as before: no new field in its seed or its report.
#[tokio::test]
async fn one_start_reads_and_writes_as_before() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(3, 2, 3, 100)]);
    let seed = starts(1, 2, &[]);
    let text = serde_json::to_string(&seed).unwrap();
    assert!(!text.contains("more"), "{text}");
    let old: AccountSeed = serde_json::from_str(&text).unwrap();
    assert_eq!(old, seed);
    let r = run(&p, seed, fwd()).await;
    let text = serde_json::to_string(&r).unwrap();
    assert!(!text.contains("\"starts\""), "{text}");
}

/// A follow-up of a lead's transfers continues each with its own traced share and mixing
/// point: the first start's are the settings', each other one's its own.
#[tokio::test]
async fn each_start_continues_with_its_own_share() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(2, 7, 2, 50), pay(3, 2, 3, 150)]);
    let mut seed = starts(1, 2, &[(2, 2)]);
    seed.more[0].share = Some(20);
    seed.more[0].mixed_in = Some(hash(9));
    let config = AccountTraceConfig {
        seed_share: Some(60),
        ..fwd()
    };
    let r = run(&p, seed, config).await;
    assert_eq!(r.seed_amount, 80);
    assert_eq!(r.seed_transfer_amount, 150);
    let traced: Vec<_> = r.starts.iter().map(|s| (s.amount, s.traced)).collect();
    assert_eq!(traced, vec![(100, 60), (50, 20)]);
    assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
    let l = &r.leads[0];
    assert_eq!(l.amount, 80);
    // 60 came unmixed and was then mixed here with the rest of the wallet's funds; 20 came
    // as an allocation already.
    assert!(l.mixed_in.is_some());
    assert!(l.certain <= 60, "{l:#?}");
}

/// A part reaching a start that is traced only in part joins the rest of its transfer, as a
/// transfer reached again does; only what is beyond the transfer is counted twice.
#[tokio::test]
async fn a_partly_traced_start_takes_what_its_transfer_has_left() {
    let p = MemoryAccount::new([pay(1, 1, 2, 100), pay(2, 2, 3, 100), pay(3, 3, 6, 100)]);
    // The second start follows 40 of the 100 that 2 paid 3; the first start's 100 arrive in
    // the same transfer: 60 of them fit beside the 40, the other 40 are the start's own.
    let mut seed = starts(1, 2, &[(2, 3)]);
    seed.more[0].share = Some(40);
    let r = run(&p, seed, fwd()).await;
    assert_eq!(r.seed_amount, 140);
    assert_eq!(amount_at(&r, &at_start(), 3), 40, "{:#?}", r.leads);
    assert_eq!(amount_at(&r, &LeadKind::AtRest, 6), 100, "{:#?}", r.leads);
}
