//! A service that pays its customers out of other customers' deposit coins, known by the address
//! it returns its change to (ADR-0125, TRACING.md "Labels during a trace"): a trace ends at the
//! service and never goes on to a stranger, forward or backward.
//! Every test also checks conservation: leads + fees + dust = the traced amount.

use ct_core::{Address, Chain, Claim, Confidence, EntityCategory, Label, UtxoTx};
use ct_trace::testing::{MemoryBitcoin, Recorder, Replay, addr, tx, txid, with_funding};
use ct_trace::{
    Direction, LabelLookup, LeadKind, MemoryLabels, NoLabels, Seed, TraceConfig, TraceReport,
    trace_bitcoin,
};

const BTC: u64 = 100_000_000;
/// The person's payment into the service, and the address the service made for it.
const DEPOSIT: u8 = 9;
/// Where the service returns the change of its payouts.
const CHANGE: u8 = 200;
/// Another customer, paid out of the person's coin.
const STRANGER: u8 = 60;
/// Whoever made one of the other deposits the payout spent.
const OTHER: u8 = 50;

async fn run(p: &MemoryBitcoin, labels: &dyn LabelLookup, seed: Seed) -> TraceReport {
    run_as(p, labels, seed, forward()).await
}

async fn run_as(
    p: &MemoryBitcoin,
    labels: &dyn LabelLookup,
    seed: Seed,
    config: TraceConfig,
) -> TraceReport {
    let recorder = Recorder::new(p);
    let r = trace_bitcoin(&recorder, labels, seed.clone(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    assert_eq!(r.accounted(), r.seed_amount, "conservation: {r:#?}");
    let graph = ct_trace::graph::build(&r);
    assert_eq!(ct_trace::sums::bitcoin_fault(&r, &graph), None, "{r:#?}");
    // The facts it read are enough to make the same result again.
    let replay = Replay::new(recorder.into_recording());
    let again = trace_bitcoin(&replay, labels, seed, config, &mut |_| {})
        .await
        .unwrap();
    // (The made-up chain and the replay word a transaction they do not hold differently.)
    let text = |r: &TraceReport| {
        serde_json::to_string(r)
            .unwrap()
            .replace("not found: transaction ", "not found: ")
    };
    assert_eq!(text(&again), text(&r));
    r
}

fn forward() -> TraceConfig {
    TraceConfig {
        min_amount: Some(1),
        ..Default::default()
    }
}

fn backward() -> TraceConfig {
    TraceConfig {
        direction: Direction::Backward,
        ..forward()
    }
}

fn output(n: u32, vout: u32) -> Seed {
    Seed::Output {
        txid: txid(n),
        vout,
    }
}

fn label(
    n: u8,
    entity: &str,
    category: EntityCategory,
    confidence: Confidence,
    note: &str,
) -> Label {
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
        note: Some(note.into()),
    }
}

fn swap(n: u8, note: &str) -> Label {
    label(
        n,
        "Example Swap",
        EntityCategory::SwapService,
        Confidence::High,
        note,
    )
}

/// The service's label as a pack writes it.
fn known() -> MemoryLabels {
    MemoryLabels::new([swap(CHANGE, "its bridge's Bitcoin wallet; change address")])
}

/// The person (address 1) pays 1 BTC to the address the service made for them (`txid(1):0`).
/// The service pays a stranger out of that coin and another customer's (`txid(5)`), with its
/// change to its one change address; `with_change_coin`: it spends an earlier change too. The
/// stranger pays it on (`txid(6)`), and the other deposit was made by address 40 (`txid(2)`).
fn swapped(with_change_coin: bool) -> MemoryBitcoin {
    let paid = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(DEPOSIT), BTC)],
    );
    let other = tx(
        &txid(2),
        101,
        &[(&txid(901), 0, &addr(40), BTC + 10_000)],
        &[(&addr(OTHER), BTC)],
    );
    let earlier = txid(902);
    let (one, two) = (txid(1), txid(2));
    let (deposit, second, change) = (addr(DEPOSIT), addr(OTHER), addr(CHANGE));
    let mut ins = vec![(one.as_str(), 0, &deposit, BTC), (&two, 0, &second, BTC)];
    if with_change_coin {
        ins.push((&earlier, 1, &change, 5_000_000));
    }
    let total: u64 = ins.iter().map(|i| i.3).sum();
    let payout = tx(
        &txid(5),
        110,
        &ins,
        &[
            (&addr(STRANGER), 190_000_000),
            (&change, total - 190_000_000 - 1_000),
        ],
    );
    let on = tx(
        &txid(6),
        120,
        &[(&txid(5), 0, &addr(STRANGER), 190_000_000)],
        &[(&addr(61), 189_990_000)],
    );
    MemoryBitcoin::new(with_funding([paid, other, payout, on]))
}

/// Every address the trace names as holding or having held the money.
fn reached(r: &TraceReport) -> Vec<Address> {
    let flows = r.flows.iter().flat_map(|f| [f.from.clone(), f.to.clone()]);
    let leads = r.leads.iter().map(|l| l.address.clone());
    flows.chain(leads).flatten().collect()
}

fn evidence(claim: &Claim) -> &[String] {
    match claim {
        Claim::Inference {
            heuristic,
            evidence,
            ..
        } => {
            assert_eq!(heuristic, "label.change_address");
            evidence
        }
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_deposit_spent_in_a_strangers_payout_ends_at_the_service() {
    for (with_change_coin, level) in [(true, Confidence::High), (false, Confidence::Medium)] {
        let p = swapped(with_change_coin);
        let r = run(&p, &known(), output(1, 0)).await;
        assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
        let lead = &r.leads[0];
        assert_eq!(lead.kind, LeadKind::Endpoint);
        assert_eq!(lead.category, Some(EntityCategory::SwapService));
        assert_eq!(
            lead.title,
            "Likely Example Swap (swap service): deposit spent in one of its own payouts"
        );
        // At the address the person paid, with all of it, shown by the transaction that spent it.
        assert_eq!(lead.address, Some(addr(DEPOSIT)));
        assert_eq!(lead.amount, r.seed_amount);
        assert_eq!(lead.txid.as_deref(), Some(txid(5).as_str()));
        assert_eq!(lead.path, vec![txid(1), txid(5)]);
        // Sure only where a coin of the change address itself was spent with it: anybody can
        // pay an address.
        assert_eq!(lead.confidence, level);
        let said = evidence(&lead.claim);
        assert!(said[0].contains(addr(CHANGE).as_str()), "{said:?}");
        assert!(said[1].contains("https://example.org/list"), "{said:?}");
        assert_eq!(
            said.iter().any(|e| e.contains("was spent in it too")),
            with_change_coin
        );
        // The stranger it paid is nowhere in the result.
        assert!(!reached(&r).contains(&addr(STRANGER)), "{:?}", r.flows);
        assert!(!reached(&r).contains(&addr(CHANGE)), "{:?}", r.flows);
    }
}

/// What the trace did before, and still does where nothing says whose the change address is.
#[tokio::test]
async fn without_the_words_change_address_the_coin_is_followed() {
    let p = swapped(true);
    let named = MemoryLabels::new([swap(CHANGE, "its bridge's Bitcoin wallet")]);
    let labels: [&dyn LabelLookup; 2] = [&NoLabels, &named];
    for l in labels {
        let r = run(&p, l, output(1, 0)).await;
        assert!(reached(&r).contains(&addr(61)), "{:?}", r.leads);
    }
    // One part of the note, never words inside it.
    let other = MemoryLabels::new([swap(CHANGE, "not a change address; seen in 2026")]);
    let r = run(&p, &other, output(1, 0)).await;
    assert!(reached(&r).contains(&addr(61)), "{:?}", r.leads);
}

#[tokio::test]
async fn a_deposit_reached_along_the_way_ends_at_the_service_too() {
    let before = tx(
        &txid(20),
        90,
        &[(&txid(903), 0, &addr(70), 3 * BTC)],
        &[(&addr(1), BTC + 10_000), (&addr(71), 2 * BTC - 20_000)],
    );
    let paid = tx(
        &txid(1),
        100,
        &[(&txid(20), 0, &addr(1), BTC + 10_000)],
        &[(&addr(DEPOSIT), BTC)],
    );
    let payout = tx(
        &txid(5),
        110,
        &[
            (&txid(1), 0, &addr(DEPOSIT), BTC),
            (&txid(901), 0, &addr(OTHER), BTC),
        ],
        &[(&addr(STRANGER), 190_000_000), (&addr(CHANGE), 9_999_000)],
    );
    let p = MemoryBitcoin::new(with_funding([before, paid, payout]));
    let r = run(&p, &known(), output(20, 0)).await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    assert_eq!(r.leads[0].address, Some(addr(DEPOSIT)));
    assert_eq!(r.leads[0].amount, BTC);
    assert_eq!(r.leads[0].path, vec![txid(20), txid(1), txid(5)]);
    assert!(!reached(&r).contains(&addr(STRANGER)));
}

#[tokio::test]
async fn deposits_gathered_into_its_own_wallet_are_said_so() {
    let paid = tx(
        &txid(1),
        100,
        &[(&txid(900), 0, &addr(1), BTC + 10_000)],
        &[(&addr(DEPOSIT), BTC)],
    );
    let gathered = tx(
        &txid(5),
        110,
        &[
            (&txid(1), 0, &addr(DEPOSIT), BTC),
            (&txid(901), 0, &addr(OTHER), BTC),
        ],
        &[(&addr(CHANGE), 2 * BTC - 1_000)],
    );
    let p = MemoryBitcoin::new(with_funding([paid, gathered]));
    let r = run(&p, &known(), output(1, 0)).await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    assert_eq!(
        r.leads[0].title,
        "Likely Example Swap (swap service): deposit gathered into its own wallet"
    );
    assert!(
        !evidence(&r.leads[0].claim)
            .iter()
            .any(|e| e.contains("payout pays"))
    );
}

#[tokio::test]
async fn money_a_service_paid_out_came_from_it_not_from_strangers() {
    for (with_change_coin, level) in [(true, Confidence::High), (false, Confidence::Medium)] {
        let p = swapped(with_change_coin);
        // From what the stranger was paid, from their next payment, and from the whole payout.
        for (seed, path) in [
            (output(5, 0), vec![txid(5)]),
            (output(6, 0), vec![txid(6), txid(5)]),
            (Seed::Tx { txid: txid(5) }, vec![txid(5)]),
        ] {
            let r = run_as(&p, &known(), seed, backward()).await;
            assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
            let lead = &r.leads[0];
            assert_eq!(lead.kind, LeadKind::Endpoint);
            assert_eq!(
                lead.title,
                "Likely Example Swap (swap service): paid out by it"
            );
            assert_eq!(lead.category, Some(EntityCategory::SwapService));
            assert_eq!(lead.confidence, level);
            assert_eq!(lead.path, path);
            // Drawn as the payout, not as one of the deposit addresses it spent.
            assert_eq!(lead.address, None);
            assert_eq!(lead.txid.as_deref(), Some(txid(5).as_str()));
            evidence(&lead.claim);
            for stranger in [DEPOSIT, OTHER, 40, 1] {
                assert!(!reached(&r).contains(&addr(stranger)), "{:?}", r.flows);
            }
        }
    }
}

/// Whoever starts at the service's own change address chose to: its coins are followed.
#[tokio::test]
async fn a_trace_started_at_the_change_address_is_followed() {
    let next = tx(
        &txid(7),
        130,
        &[
            (&txid(5), 1, &addr(CHANGE), 14_999_000),
            (&txid(905), 0, &addr(52), BTC),
        ],
        &[(&addr(62), 90_000_000), (&addr(CHANGE), 24_000_000)],
    );
    let payout = tx(
        &txid(5),
        110,
        &[
            (&txid(1), 0, &addr(DEPOSIT), BTC),
            (&txid(2), 0, &addr(OTHER), 105_000_000),
        ],
        &[(&addr(STRANGER), 190_000_000), (&addr(CHANGE), 14_999_000)],
    );
    let p = MemoryBitcoin::new(with_funding([payout, next]));
    let r = run(&p, &known(), output(5, 1)).await;
    assert!(reached(&r).contains(&addr(62)), "{:?}", r.leads);
    let r = run_as(&p, &known(), output(5, 1), backward()).await;
    assert!(reached(&r).contains(&addr(DEPOSIT)), "{:?}", r.leads);
}

/// A thief who pays the change address from their own wallet is followed like anywhere else.
#[tokio::test]
async fn a_wallet_labelled_as_a_thiefs_is_not_the_services() {
    let thief = |n| {
        label(
            n,
            "Example theft",
            EntityCategory::Scam,
            Confidence::High,
            "taken to",
        )
    };
    let change = || swap(CHANGE, "change address");
    let own = MemoryLabels::new([change(), thief(DEPOSIT)]);
    // One of the two addresses spent is theirs.
    let r = run(&swapped(false), &own, output(1, 0)).await;
    assert!(reached(&r).contains(&addr(STRANGER)), "{:?}", r.leads);
    let r = run_as(&swapped(false), &own, output(5, 0), backward()).await;
    assert!(reached(&r).contains(&addr(OTHER)), "{:?}", r.leads);
    // With a coin of the change address spent beside it, it is the service's payout, and the
    // address the thief paid is said to be listed as theirs.
    let r = run(&swapped(true), &own, output(1, 0)).await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    assert_eq!(
        r.leads[0].title,
        "Likely Example Swap (swap service): deposit of Example theft (scam) spent in one of its \
         own payouts"
    );
    assert!(
        evidence(&r.leads[0].claim)
            .iter()
            .any(|e| e.contains("is listed as Example theft"))
    );
    assert!(r.labels_seen.iter().any(|l| l.entity == "Example theft"));
}

#[tokio::test]
async fn weak_or_contradicting_labels_end_nothing() {
    let p = swapped(false);
    let weak = MemoryLabels::new([label(
        CHANGE,
        "Example Swap",
        EntityCategory::SwapService,
        Confidence::Low,
        "change address",
    )]);
    let r = run(&p, &weak, output(1, 0)).await;
    assert!(reached(&r).contains(&addr(STRANGER)), "{:?}", r.leads);
    // Two services' change addresses paid at once say nothing about whose transaction it is.
    let two = MemoryLabels::new([
        swap(CHANGE, "change address"),
        label(
            STRANGER,
            "Another Swap",
            EntityCategory::SwapService,
            Confidence::High,
            "change address",
        ),
    ]);
    let r = run(&p, &two, output(1, 0)).await;
    assert!(
        r.leads.iter().all(|l| !l.title.contains("deposit")),
        "{:?}",
        r.leads
    );
    // An address whose holder no trace stops at (a person's, a thief's) is no service's.
    let person = MemoryLabels::new([label(
        CHANGE,
        "Example theft",
        EntityCategory::Scam,
        Confidence::High,
        "change address",
    )]);
    let r = run(&p, &person, output(1, 0)).await;
    assert!(reached(&r).contains(&addr(STRANGER)), "{:?}", r.leads);
}

/// Who asks for High stops only is given only those.
#[tokio::test]
async fn the_stop_level_asked_for_holds() {
    let strict = TraceConfig {
        stop_confidence: Confidence::High,
        ..forward()
    };
    let r = run_as(&swapped(false), &known(), output(1, 0), strict.clone()).await;
    assert!(reached(&r).contains(&addr(STRANGER)), "{:?}", r.leads);
    let r = run_as(&swapped(true), &known(), output(1, 0), strict).await;
    assert_eq!(r.leads[0].address, Some(addr(DEPOSIT)));
}

/// The payment that showed the fault, as mempool.space gave it (2026-12-24). 220,000 sats were
/// paid into NEAR Intents on 2026-12-16; four blocks later the service paid 2.03 BTC to somebody
/// else out of that coin and sixteen others. Before, the trace said 89.94% rests at that
/// stranger's address.
#[tokio::test]
async fn a_real_payment_into_near_intents_no_longer_ends_at_a_stranger() {
    let real = |name: &str| {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ct-providers/tests/fixtures/esplora/"
        );
        let json = std::fs::read_to_string(format!("{dir}{name}")).unwrap();
        ct_providers::esplora::parse_tx_json(&json).unwrap()
    };
    let bitcoin = |a: &str| Address::parse(Chain::Bitcoin, a).unwrap();
    let change = bitcoin("bc1qp42j7hn3lup7gck6y6eks6x2lmnp800t6gy7sk");
    let stranger = bitcoin("bc1qs9pks3xujxx9a8n8kjpkmhuqaj6mxjnklmlu4a");
    let paid = real("tx_swap_deposit_0e81a89e.json");
    let payout = real("tx_swap_payout_1da01c33.json");
    let seed = |tx: &UtxoTx| Seed::Output {
        txid: tx.txid.clone(),
        vout: 0,
    };
    let (from_deposit, from_payout) = (seed(&paid), seed(&payout));
    let made_for_it = paid.outputs[0].address.clone();
    let p = MemoryBitcoin::new([paid, payout.clone()]).with_summary(&change, 216_323, 230_757);
    let named = |note: &str| {
        MemoryLabels::new([Label {
            address: change.clone(),
            entity: "NEAR Intents".into(),
            ..swap(CHANGE, note)
        }])
    };

    // The wallet's name alone does not help: the stranger's part is still followed.
    let before = run(
        &p,
        &named("its bridge's Bitcoin wallet"),
        from_deposit.clone(),
    )
    .await;
    assert_eq!(before.leads[0].address.as_ref(), Some(&stranger));
    assert_eq!(before.leads[0].amount, 197_871);

    // As the built-in pack writes it, a sentence with its full stop.
    let known = named("Its bridge's Bitcoin wallet; change address.");
    let after = run(&p, &known, from_deposit).await;
    assert_eq!(after.leads.len(), 1, "{:?}", after.leads);
    let lead = &after.leads[0];
    assert_eq!(
        lead.title,
        "Likely NEAR Intents (swap service): deposit spent in one of its own payouts"
    );
    assert_eq!(
        (lead.amount, lead.confidence),
        (220_000, Confidence::High),
        "all of it, sure as the label: a coin of the change address was spent in it too"
    );
    assert_eq!(lead.address, made_for_it);
    assert!(!reached(&after).contains(&stranger));

    // And back from what the stranger was paid: from the service, not from its other customers.
    let back = run_as(&p, &known, from_payout, backward()).await;
    assert_eq!(back.leads.len(), 1, "{:?}", back.leads);
    assert_eq!(
        back.leads[0].title,
        "Likely NEAR Intents (swap service): paid out by it"
    );
    assert_eq!(back.leads[0].amount, 203_263_155);
}

/// What counting on the ledger adds to a label's note (ADR-0149).
fn counted(entity: &str) -> Label {
    label(
        CHANGE,
        entity,
        EntityCategory::SwapService,
        Confidence::High,
        &format!("named by a report; {}", ct_core::entity::CHANGE_COMES_BACK),
    )
}

/// The person's coin and another customer's, spent to pay a stranger, with `left` for the
/// change address and `more` outputs after it.
fn paid_out_of(second: u64, left: u64, more: &[(u8, u64)]) -> MemoryBitcoin {
    paid_by(OTHER, second, left, more, |_| {})
}

/// The same payment, its second coin from `with`, and `change` made to it.
fn paid_by(
    with: u8,
    second: u64,
    left: u64,
    more: &[(u8, u64)],
    change_it: impl Fn(&mut UtxoTx),
) -> MemoryBitcoin {
    let deposit = |n: u32, from: u8, to: u8, sats: u64| {
        tx(
            &txid(n),
            100,
            &[(&txid(900 + n), 0, &addr(from), sats + 10_000)],
            &[(&addr(to), sats)],
        )
    };
    let given: u64 = more.iter().map(|m| m.1).sum();
    let addresses: Vec<(Address, u64)> = more.iter().map(|&(n, v)| (addr(n), v)).collect();
    let (stranger, change) = (addr(STRANGER), addr(CHANGE));
    let mut outs = vec![
        (&stranger, BTC + second - left - given - 1_000),
        (&change, left),
    ];
    outs.extend(addresses.iter().map(|(a, v)| (a, *v)));
    let mut payout = tx(
        &txid(5),
        110,
        &[
            (&txid(1), 0, &addr(DEPOSIT), BTC),
            (&txid(2), 0, &addr(with), second),
        ],
        &outs,
    );
    change_it(&mut payout);
    MemoryBitcoin::new(with_funding([
        deposit(1, 1, DEPOSIT, BTC),
        deposit(2, 40, with, second),
        payout,
    ]))
}

/// Where only counting says that a wallet's change comes back to an address, a payment that
/// leaves its change there is the service's, never surer than Medium.
#[tokio::test]
async fn an_address_counted_as_the_change_address_ends_a_payment_that_left_something_over() {
    let labels = MemoryLabels::new([counted("Example Swap")]);
    let left = 80_000_000;
    let r = run(&paid_out_of(90_000_000, left, &[]), &labels, output(1, 0)).await;
    assert_eq!(r.leads.len(), 1, "{:?}", r.leads);
    let lead = &r.leads[0];
    assert_eq!(
        lead.title,
        "Likely Example Swap (swap service): deposit spent in one of its own payouts"
    );
    assert_eq!(
        (lead.confidence, &lead.address, lead.amount),
        (Confidence::Medium, &Some(addr(DEPOSIT)), BTC)
    );
    let said = evidence(&lead.claim);
    assert!(
        said.iter().any(|e| e.contains("counted on the ledger")),
        "{said:?}"
    );
    assert!(!reached(&r).contains(&addr(STRANGER)));
}

/// Anybody can pay such an address: what is not left over, or was not counted, is followed on.
#[tokio::test]
async fn a_payment_to_a_counted_address_that_is_no_change_is_followed() {
    let labels = MemoryLabels::new([counted("Example Swap")]);
    let followed = |r: &TraceReport| r.leads.iter().all(|l| !l.title.contains("own payouts"));
    // Worth as much as a coin spent: somebody may have meant to pay it.
    let r = run(
        &paid_out_of(90_000_000, 90_000_000, &[]),
        &labels,
        output(1, 0),
    )
    .await;
    assert!(followed(&r), "{:?}", r.leads);
    // A third payment in it: not the form that was counted.
    let three = paid_out_of(90_000_000, 80_000_000, &[(61, 5_000_000)]);
    let r = run(&three, &labels, output(1, 0)).await;
    assert!(followed(&r), "{:?}", r.leads);
    // Both coins at one address: nobody chose to spend the second one.
    let one = paid_by(DEPOSIT, 90_000_000, 80_000_000, &[], |_| {});
    let r = run(&one, &labels, output(1, 0)).await;
    assert!(followed(&r), "{:?}", r.leads);
    // A coin signed for itself alone, as in a sale between two people.
    let sale = paid_by(OTHER, 90_000_000, 80_000_000, &[], |t| {
        t.inputs[0].signed_alone = Some(true);
    });
    let r = run(&sale, &labels, output(1, 0)).await;
    assert!(followed(&r), "{:?}", r.leads);
    // A coin of another service's was spent in it.
    let other = Label {
        address: addr(OTHER),
        ..swap(OTHER, "its wallet")
    };
    let another = Label {
        entity: "Another Swap".into(),
        ..other.clone()
    };
    let p = paid_out_of(90_000_000, 80_000_000, &[]);
    let r = run(
        &p,
        &MemoryLabels::new([counted("Example Swap"), another]),
        output(1, 0),
    )
    .await;
    assert!(followed(&r), "{:?}", r.leads);
}
