//! The change comes home (TRACING.md §3.4c, ADR-0181, ADR-0195): whom it names, and all it asks before.

use ct_core::{Address, Claim, Confidence, EntityCategory, Label, ScriptType, UtxoTx};
use ct_providers::BitcoinProvider;
use ct_providers::ahead::ReadAhead;
use ct_trace::testing::{MemoryBitcoin, Recorder, Replay, addr, tx, txid, with_funding};
use ct_trace::{
    LabelLookup, Lead, LeadKind, Seed, StopReason, TraceConfig, TraceReport, trace_bitcoin,
};

use EntityCategory::{Exchange, Mixer, PaymentProcessor, Scam};

const DEPOSIT: u64 = 500_000_000;
/// The deposit, an address of an old type, and the first change.
const D: u8 = 3;
const CHANGE: u8 = 60;
/// A coin of the company at an address of the deposit's type, and a second one at the change's type
/// that another customer's deposit left.
const COMPANY: u8 = 100;
const OTHER_CHANGE: u8 = 101;
const OTHER_DEPOSIT: u8 = 102;

struct Labels(Vec<(u8, &'static str, EntityCategory, Confidence)>);

impl LabelLookup for Labels {
    fn lookup(&self, address: &Address) -> Option<Label> {
        let (_, entity, category, confidence) = self.0.iter().find(|l| addr(l.0) == *address)?;
        Some(Label {
            address: address.clone(),
            entity: (*entity).into(),
            category: *category,
            claim: Claim::Attribution {
                source: "test pack".into(),
                url: None,
                as_of: Some("2026-12-31".into()),
                confidence: *confidence,
            },
            note: None,
        })
    }
}

fn company() -> Labels {
    Labels(vec![(
        COMPANY,
        "Example Exchange",
        Exchange,
        Confidence::High,
    )])
}

fn with(more: &[(u8, &'static str, EntityCategory, Confidence)]) -> Labels {
    let mut l = company();
    l.0.extend_from_slice(more);
    l
}

/// Every address from [`CHANGE`] up to 99, and the other change, is of a newer type.
fn typed(mut t: UtxoTx) -> UtxoTx {
    let new: Vec<Address> = (CHANGE..100).chain([OTHER_CHANGE]).map(addr).collect();
    for i in &mut t.inputs {
        if i.address.as_ref().is_some_and(|a| new.contains(a)) {
            i.script_type = Some(ScriptType::P2wpkh);
        }
    }
    for o in &mut t.outputs {
        if o.address.as_ref().is_some_and(|a| new.contains(a)) {
            o.script_type = ScriptType::P2wpkh;
        }
    }
    t
}

/// The person's coin goes to the deposit; that is spent on two customers with change, `steps`
/// more payments follow out of the change alone, and the last change is gathered with the
/// company's coins. In order: the two before, the payments, the other customer's, the gathering.
fn wallet(steps: u8) -> Vec<UtxoTx> {
    let mut txs = vec![
        tx(
            &txid(1),
            100,
            &[(&txid(90), 0, &addr(1), DEPOSIT + 2_000)],
            &[(&addr(2), DEPOSIT + 1_000)],
        ),
        tx(
            &txid(2),
            110,
            &[(&txid(1), 0, &addr(2), DEPOSIT + 1_000)],
            &[(&addr(D), DEPOSIT)],
        ),
    ];
    let (mut from, mut left, mut at) = ((txid(2), 0), DEPOSIT, addr(D));
    for k in 0..=steps {
        let id = txid(10 + u32::from(k));
        let change = addr(CHANGE + k);
        let next = left - 323_000;
        txs.push(tx(
            &id,
            120 + u64::from(k),
            &[(&from.0, from.1, &at, left)],
            &[
                (&addr(20 + 2 * k), 90_000),
                (&change, next),
                (&addr(21 + 2 * k), 110_000),
                (&addr(110 + 2 * k), 60_000),
                (&addr(111 + 2 * k), 60_000),
            ],
        ));
        (from, left, at) = ((id, 1), next, change);
    }
    txs.push(tx(
        &txid(40),
        118,
        &[(&txid(91), 0, &addr(OTHER_DEPOSIT), 800_000)],
        &[(&addr(103), 300_000), (&addr(OTHER_CHANGE), 499_000)],
    ));
    txs.push(tx(
        &txid(50),
        140,
        &[
            (&from.0, from.1, &at, left),
            (&txid(92), 0, &addr(COMPANY), 7_000_000),
            (&txid(40), 1, &addr(OTHER_CHANGE), 499_000),
        ],
        &[(&addr(104), left), (&addr(105), 7_400_000)],
    ));
    txs.into_iter().map(typed).collect()
}

fn on() -> TraceConfig {
    TraceConfig {
        change_home: true,
        ..TraceConfig::default()
    }
}

/// The trace, the same from its recording alone and with answers read ahead.
async fn trace(p: &dyn BitcoinProvider, labels: &Labels, config: TraceConfig) -> TraceReport {
    let start = || Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let rec = Recorder::new(p);
    let r = trace_bitcoin(&rec, labels, start(), config.clone(), &mut |_| {})
        .await
        .unwrap();
    let again = Replay::new(rec.into_recording());
    let ahead = ReadAhead::new(p);
    let sources: [&dyn BitcoinProvider; 2] = [&again, &ahead];
    for source in sources {
        let same = trace_bitcoin(source, labels, start(), config.clone(), &mut |_| {})
            .await
            .unwrap();
        let of = |r: &TraceReport| serde_json::to_value(r).unwrap();
        assert_eq!(of(&same).get("leads"), of(&r).get("leads"));
    }
    let sum: u64 = r.leads.iter().map(|l| l.amount).sum();
    assert_eq!(sum + r.stats.fees + r.stats.below_threshold, r.seed_amount);
    r
}

fn found(r: &TraceReport) -> Option<&Lead> {
    r.leads.iter().find(|l| {
        matches!(&l.claim, Claim::Inference { heuristic, .. } if heuristic == "label.change_home")
    })
}

async fn names(txs: Vec<UtxoTx>, labels: &Labels) -> bool {
    let p = MemoryBitcoin::new(with_funding(txs));
    found(&trace(&p, labels, on()).await).is_some()
}

/// The wallet of `wallet(0)` after a change to its payment number `at`.
async fn after(at: usize, change: impl Fn(&mut UtxoTx)) -> bool {
    let mut txs = wallet(0);
    change(&mut txs[at]);
    names(txs, &company()).await
}

/// Where the payments of `wallet(0)` stand.
const FIRST: usize = 2;
const OTHER: usize = 3;
const HOME: usize = 4;

#[tokio::test]
async fn the_change_names_the_wallet_that_spent_the_deposit() {
    for steps in [0, 1, 12] {
        let p = MemoryBitcoin::new(with_funding(wallet(steps)));
        let r = trace(&p, &company(), on()).await;
        assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
        let lead = &r.leads[0];
        assert_eq!(lead.kind, LeadKind::Endpoint);
        assert_eq!(
            lead.title,
            "Likely Example Exchange (exchange): the change went to its wallet"
        );
        assert_eq!(lead.address, Some(addr(D)));
        assert_eq!(lead.amount, DEPOSIT);
        assert_eq!(lead.confidence, Confidence::Medium);
        assert_eq!(lead.category, Some(Exchange));
        let said = serde_json::to_string(&lead.claim).unwrap();
        assert!(said.contains(&txid(50)), "{said}");
        assert_eq!(said.contains(&format!("{steps} payments later")), steps > 0);
    }
    assert!(!names(wallet(13), &company()).await);

    // Off, as in every trace recorded before the rule, or where a stop is wanted only at High.
    let p = MemoryBitcoin::new(with_funding(wallet(0)));
    let r = trace(&p, &company(), TraceConfig::default()).await;
    assert!(found(&r).is_none());
    assert!(!serde_json::to_string(&r).unwrap().contains("change_home"));
    let config = TraceConfig {
        stop_confidence: Confidence::High,
        ..on()
    };
    assert!(found(&trace(&p, &company(), config).await).is_none());
}

#[tokio::test]
async fn the_payment_that_spent_the_deposit() {
    assert!(after(FIRST, |_| ()).await);
    // The deposit is of an old type, the change of a newer one.
    assert!(
        !after(FIRST, |t| t.inputs[0].script_type =
            Some(ScriptType::P2wpkh))
        .await
    );
    assert!(!after(FIRST, |t| t.outputs[1].script_type = ScriptType::P2sh).await);
    // Five addresses paid or more: a company that pays customers.
    assert!(
        !after(FIRST, |t| t.outputs[4].address =
            t.outputs[3].address.clone())
        .await
    );
    // A later payment of the run pays two or more.
    for (keeps, named) in [(2, true), (1, false)] {
        let mut txs = wallet(1);
        for at in [0, 2, 3, 4].into_iter().skip(keeps - 1) {
            txs[FIRST + 1].outputs[at].address = None;
        }
        assert_eq!(names(txs, &company()).await, named, "{keeps}");
    }
    // Money paid back to the deposit is the change: the new address is somebody else's.
    assert!(!after(FIRST, |t| t.outputs[2].address = Some(addr(D))).await);
    let mut txs = wallet(1);
    txs[FIRST + 1].outputs[2].address = Some(addr(CHANGE));
    assert!(!names(txs, &company()).await);
    // Within 48 hours, and no later.
    let hours = |h: u64| move |t: &mut UtxoTx| t.block.as_mut().unwrap().time = 1_700_072_000 + h;
    assert!(after(HOME, hours(48 * 3_600)).await);
    assert!(!after(HOME, hours(48 * 3_600 + 1)).await);
}

/// The deposit is moved whole into one new address first, with a coin of another customer.
fn moved() -> Vec<UtxoTx> {
    let mut txs = wallet(1);
    let (spends, pays) = (txs[FIRST].clone(), DEPOSIT + 700_000);
    txs[FIRST] = typed(tx(
        &txid(70),
        118,
        &[
            (&txid(2), 0, &addr(D), DEPOSIT),
            (&txid(93), 0, &addr(106), 701_000),
        ],
        &[(&addr(90), pays)],
    ));
    let mut p = spends;
    p.inputs = typed(tx(
        &txid(70),
        118,
        &[(&txid(70), 0, &addr(90), pays)],
        &[(&addr(1), 1)],
    ))
    .inputs;
    txs.push(p);
    txs
}

#[tokio::test]
async fn the_coin_moved_whole_is_named_by_the_next_payment() {
    let txs = moved();
    let p = MemoryBitcoin::new(with_funding(txs.clone()));
    let r = trace(&p, &company(), on()).await;
    let lead = found(&r).expect("named");
    assert_eq!(lead.address, Some(addr(D)));
    assert_eq!(lead.amount, DEPOSIT);
    let said = serde_json::to_string(&lead.claim).unwrap();
    assert!(said.contains("moves everything to"), "{said}");
    let change = async |at: usize, f: &dyn Fn(&mut UtxoTx)| {
        let mut txs = txs.clone();
        f(&mut txs[at]);
        names(txs, &company()).await
    };
    let pays = txs.len() - 1;
    assert!(change(pays, &|_| ()).await);
    // The address is of a newer type and new; its coin is spent alone, on five or more, and alike.
    assert!(!change(FIRST, &|t| t.outputs[0].script_type = ScriptType::P2sh).await);
    assert!(!change(FIRST, &|t| t.version = 1).await);
    assert!(
        !change(pays, &|t| t.outputs[4].address =
            t.outputs[3].address.clone())
        .await
    );
    let p = MemoryBitcoin::new(with_funding(txs.clone())).with_summary(&addr(90), 2, 1);
    assert!(found(&trace(&p, &company(), on()).await).is_none());
}

/// The deposit is spent on one person, beside the change of a payment to five that spent another.
fn beside() -> Vec<UtxoTx> {
    let mut txs = wallet(0);
    txs.push(typed(tx(
        &txid(71),
        118,
        &[(&txid(94), 0, &addr(107), 900_000)],
        &[
            (&addr(31), 90_000),
            (&addr(91), 500_000),
            (&addr(32), 91_000),
            (&addr(33), 92_000),
            (&addr(34), 93_000),
        ],
    )));
    let mut other = typed(tx(
        &txid(72),
        119,
        &[(&txid(71), 1, &addr(91), 500_000)],
        &[(&addr(1), 1)],
    ));
    txs[FIRST].inputs.append(&mut other.inputs);
    for at in [3, 4] {
        txs[FIRST].outputs[at].address = None;
    }
    txs
}

#[tokio::test]
async fn the_coin_spent_beside_a_change_is_named() {
    let txs = beside();
    let p = MemoryBitcoin::new(with_funding(txs.clone()));
    let r = trace(&p, &company(), on()).await;
    let said = serde_json::to_string(&found(&r).expect("named").claim).unwrap();
    assert!(
        said.contains("this payment also spends the coin at"),
        "{said}"
    );
    let change = async |f: &dyn Fn(&mut UtxoTx)| {
        let mut txs = txs.clone();
        f(txs.last_mut().unwrap());
        names(txs, &company()).await
    };
    assert!(change(&|_| ()).await);
    assert!(!change(&|t| t.version = 1).await);
    assert!(!change(&|t| t.outputs[4].address = None).await);
    assert!(!change(&|t| t.inputs[0].script_type = Some(ScriptType::P2sh)).await);
    let p = MemoryBitcoin::new(with_funding(txs.clone())).with_summary(&addr(91), 2, 1);
    assert!(found(&trace(&p, &company(), on()).await).is_none());
}

/// Whether the deposit itself is named. A later payment can name a coin further on: each is asked anew.
async fn names_it(txs: Vec<UtxoTx>, labels: &Labels) -> bool {
    let p = MemoryBitcoin::new(with_funding(txs));
    found(&trace(&p, labels, on()).await).is_some_and(|l| l.address == Some(addr(D)))
}

/// The deposit is spent on one customer, a round amount, `steps` more such payments follow out of the
/// rest, and the last rest is gathered with a coin of the company. All addresses are of the old type.
fn rounds(steps: u8) -> Vec<UtxoTx> {
    let mut txs: Vec<UtxoTx> = wallet(0).drain(..FIRST).collect();
    let (mut from, mut left, mut at) = ((txid(2), 0), DEPOSIT, addr(D));
    for k in 0..=steps {
        let (id, change) = (txid(10 + u32::from(k)), addr(160 + k));
        let next = left - 10_000_000 - 1_234;
        txs.push(tx(
            &id,
            120 + u64::from(k),
            &[(&from.0, from.1, &at, left)],
            &[(&change, next), (&addr(20 + k), 10_000_000)],
        ));
        (from, left, at) = ((id, 0), next, change);
    }
    txs.push(tx(
        &txid(50),
        140,
        &[
            (&from.0, from.1, &at, left),
            (&txid(92), 0, &addr(COMPANY), 7_000_000),
        ],
        &[(&addr(104), left), (&addr(105), 6_900_000)],
    ));
    txs
}

#[tokio::test]
async fn a_round_amount_to_one_customer_is_named_by_where_the_rest_went() {
    for steps in [0, 1, 5] {
        let p = MemoryBitcoin::new(with_funding(rounds(steps)));
        let r = trace(&p, &company(), on()).await;
        assert_eq!(r.leads.len(), 1, "{:#?}", r.leads);
        let lead = found(&r).expect("named");
        assert_eq!((&lead.address, lead.amount), (&Some(addr(D)), DEPOSIT));
        let said = serde_json::to_string(&lead.claim).unwrap();
        assert!(said.contains("a round amount to one address"), "{said}");
        assert_eq!(said.contains(&format!("next {steps} payments")), steps > 0);
    }
    assert!(!names_it(rounds(6), &company()).await);
}

#[tokio::test]
async fn which_amount_is_the_change() {
    let change = async |at: usize, f: &dyn Fn(&mut UtxoTx)| {
        let mut txs = rounds(1);
        f(&mut txs[at]);
        names_it(txs, &company()).await
    };
    // Outputs: the rest, then what is paid. The fee takes up what is changed.
    let paid = |v: u64| move |t: &mut UtxoTx| t.outputs[1].value = v;
    assert!(change(FIRST, &paid(9_900_000)).await);
    assert!(!change(FIRST, &paid(9_910_000)).await);
    let rest = |v: u64| {
        move |t: &mut UtxoTx| {
            t.outputs[0].value = v;
            t.outputs[1].value = 9_000_000;
        }
    };
    let gathered = async |v: u64| {
        let mut txs = rounds(0);
        rest(v)(&mut txs[FIRST]);
        let last = txs.len() - 1;
        txs[last].inputs[0].value = v;
        txs[last].outputs[0].value = v - 1_000;
        names_it(txs, &company()).await
    };
    assert!(gathered(489_000_010).await);
    assert!(!gathered(489_000_100).await);
    assert!(!gathered(489_000_000).await);
    for at in [FIRST, FIRST + 1] {
        assert!(change(at, &|_| ()).await);
        // To a new address of the payer's own type, not back to it, and nobody else paid.
        assert!(!change(at, &|t| t.outputs[0].script_type = ScriptType::P2sh).await);
        assert!(!change(at, &|t| t.outputs[1].address = t.inputs[0].address.clone()).await);
        assert!(!change(at, &|t| t.outputs[1].address = None).await);
    }
    for used in [160, 161] {
        let p = MemoryBitcoin::new(with_funding(rounds(1))).with_summary(&addr(used), 2, 1);
        let r = trace(&p, &company(), on()).await;
        assert!(!found(&r).is_some_and(|l| l.address == Some(addr(D))));
    }
}

#[tokio::test]
async fn whose_coins_gather_the_rest() {
    let home = FIRST + 1;
    let change = async |f: &dyn Fn(&mut UtxoTx)| {
        let mut txs = rounds(0);
        f(&mut txs[home]);
        names_it(txs, &company()).await
    };
    assert!(change(&|_| ()).await);
    assert!(!change(&|t| t.version = 1).await);
    assert!(!change(&|t| t.inputs[1].script_type = Some(ScriptType::P2sh)).await);
    assert!(!change(&|t| t.inputs[1].signed_alone = Some(true)).await);
    let hours = |h: u64| move |t: &mut UtxoTx| t.block.as_mut().unwrap().time = 1_700_072_000 + h;
    assert!(change(&hours(48 * 3_600)).await);
    assert!(!change(&hours(48 * 3_600 + 1)).await);
    // What was paid is gathered too: then nobody else was paid.
    assert!(
        !change(&|t| {
            t.inputs[1].prev_txid = Some(txid(10));
            t.inputs[1].prev_vout = 1;
            t.inputs[1].value = 10_000_000;
        })
        .await
    );
    let other = (160, "Other Pay", PaymentProcessor, Confidence::Low);
    assert!(!names_it(rounds(0), &with(&[other])).await);
    assert!(!names_it(rounds(0), &Labels(vec![])).await);
}

#[tokio::test]
async fn the_change_address_is_new_and_the_payments_are_alike() {
    let p = MemoryBitcoin::new(with_funding(wallet(0))).with_summary(&addr(CHANGE), 2, 1);
    assert!(found(&trace(&p, &company(), on()).await).is_none());
    // So is each on the way.
    let p = MemoryBitcoin::new(with_funding(wallet(2))).with_summary(&addr(CHANGE + 1), 2, 1);
    assert!(found(&trace(&p, &company(), on()).await).is_none());
    for at in [HOME, OTHER] {
        assert!(after(at, |_| ()).await);
        assert!(!after(at, |t| t.version = 1).await);
        assert!(!after(at, |t| t.locktime = 100).await);
        assert!(!after(at, |t| t.inputs[0].sequence = 0).await);
    }
    // Signs that several people built the payment that gathers.
    assert!(!after(HOME, |t| t.inputs[1].signed_alone = Some(true)).await);
}

#[tokio::test]
async fn another_wallet_of_the_company_is_gathered_with_it() {
    // The other coin of the change's type is of another type: nothing shows it is a wallet's.
    assert!(!after(HOME, |t| t.inputs[2].script_type = Some(ScriptType::P2sh)).await);
    // Or came more than three days before: too old to count.
    let days = |s: u64| move |t: &mut UtxoTx| t.block.as_mut().unwrap().time = 1_700_084_000 - s;
    assert!(after(OTHER, days(3 * 24 * 3_600)).await);
    assert!(!after(OTHER, days(3 * 24 * 3_600 + 1)).await);
}

#[tokio::test]
async fn one_company_and_nobody_else() {
    let ok = |l: Labels| names(wallet(0), Box::leak(Box::new(l)));
    assert!(ok(company()).await);
    assert!(!ok(Labels(vec![])).await);
    // The same company once more hinders nothing, whatever its level.
    assert!(
        ok(with(&[(
            OTHER_CHANGE,
            "EXAMPLE exchange",
            Exchange,
            Confidence::Low
        )]))
        .await
    );
    // Another name on a coin gathered, on the payer of one, on the change: nobody is named.
    for at in [OTHER_CHANGE, OTHER_DEPOSIT, CHANGE] {
        for level in [Confidence::Low, Confidence::High] {
            assert!(
                !ok(with(&[(at, "Other Pay", PaymentProcessor, level)])).await,
                "{at}"
            );
        }
    }
    // A name on the change's type alone, a guess, or one that stands on other people's addresses.
    for l in [
        (OTHER_CHANGE, "Example Exchange", Exchange, Confidence::High),
        (COMPANY, "Example Exchange", Exchange, Confidence::Low),
        (COMPANY, "Some mixer", Mixer, Confidence::High),
        (COMPANY, "A scam", Scam, Confidence::High),
    ] {
        assert!(!ok(Labels(vec![l])).await, "{l:?}");
    }
    // A label on the deposit itself is asked by the rules before.
    assert!(!ok(with(&[(D, "A scam", Scam, Confidence::High)])).await);
}

#[tokio::test]
async fn the_start_itself_is_followed() {
    let p = MemoryBitcoin::new(with_funding(wallet(0)));
    let r = trace_bitcoin(
        &p,
        &company(),
        Seed::Output {
            txid: txid(2),
            vout: 0,
        },
        on(),
        &mut |_| {},
    )
    .await
    .unwrap();
    assert!(found(&r).is_none());
}

#[tokio::test]
async fn an_answer_that_cannot_be_read_leaves_the_coin_not_followed() {
    let txs = with_funding(wallet(0));
    let missing = txs.into_iter().filter(|t| t.txid != txid(40));
    let p = MemoryBitcoin::new(missing);
    let start = Seed::Output {
        txid: txid(1),
        vout: 0,
    };
    let r = trace_bitcoin(&p, &company(), start, on(), &mut |_| {})
        .await
        .unwrap();
    assert!(
        matches!(&r.leads[0].kind, LeadKind::Unexplored { stop: StopReason::Error(e) }
            if e.starts_with("could not read the next payments of the wallet that spent this")),
        "{:#?}",
        r.leads
    );
}

/// Two uneven amounts, `steps` more such payments, and the change gathered with a coin of the company;
/// each payment pays ten satoshis per virtual byte.
fn same_rate(steps: u8) -> Vec<UtxoTx> {
    let mut txs = rounds(steps);
    for t in &mut txs[FIRST..] {
        if t.inputs.len() == 1 {
            t.outputs[1].value = 10_000_017;
        }
        (t.vsize, t.fee) = (200, 2_000);
    }
    txs
}

#[tokio::test]
async fn the_same_fee_rate_tells_the_change() {
    for steps in [0, 1, 5] {
        let p = MemoryBitcoin::new(with_funding(same_rate(steps)));
        let r = trace(&p, &company(), on()).await;
        let lead = found(&r).expect("named");
        assert_eq!((&lead.address, lead.amount), (&Some(addr(D)), DEPOSIT));
        let said = serde_json::to_string(&lead.claim).unwrap();
        assert!(said.contains("at the same fee rate"), "{said}");
    }
    assert!(!names_it(same_rate(6), &company()).await);
    let change = async |at: usize, f: &dyn Fn(&mut UtxoTx)| {
        let mut txs = same_rate(0);
        f(&mut txs[at]);
        names_it(txs, &company()).await
    };
    let home = FIRST + 1;
    let pays = |v: u64| move |t: &mut UtxoTx| t.fee = v;
    assert!(change(home, &pays(2_020)).await);
    assert!(change(home, &pays(1_980)).await);
    assert!(!change(home, &pays(2_021)).await);
    assert!(!change(home, &pays(1_979)).await);
    assert!(!change(home, &|t| t.version = 1).await);
    let hours = |h: u64| move |t: &mut UtxoTx| t.block.as_mut().unwrap().time = 1_700_072_000 + h;
    assert!(change(home, &hours(48 * 3_600)).await);
    assert!(!change(home, &hours(48 * 3_600 + 1)).await);
    // Two satoshis per virtual byte, and less.
    let both = async |fee: u64| {
        let mut txs = same_rate(0);
        for t in &mut txs[FIRST..] {
            t.fee = fee;
        }
        names_it(txs, &company()).await
    };
    assert!(both(400).await);
    assert!(!both(399).await);
}

/// What was paid goes on in the same way: neither amount is told from the other. And a payment of more
/// than a hundred coins is a company gathering what it was paid.
#[tokio::test]
async fn one_of_the_two_and_no_large_gathering() {
    let mut txs = same_rate(0);
    let mut on = tx(
        &txid(51),
        139,
        &[(&txid(10), 1, &addr(20), 10_000_017)],
        &[(&addr(106), 9_998_017)],
    );
    (on.vsize, on.fee) = (200, 2_000);
    txs.push(on.clone());
    assert!(!names_it(txs.clone(), &company()).await);
    on.fee = 3_000;
    *txs.last_mut().unwrap() = on;
    assert!(names_it(txs, &company()).await);
    for (more, named) in [(98, true), (99, false)] {
        let mut txs = same_rate(0);
        let home = &mut txs[FIRST + 1];
        for k in 0..more {
            let mut i = home.inputs[1].clone();
            i.prev_txid = Some(txid(1_000 + k));
            home.inputs.push(i);
        }
        assert_eq!(names_it(txs, &company()).await, named, "{more} more");
    }
}

/// `wallet(0)` whose gathering also spends a coin at `address`, an output of `from` (its txid and number).
fn gathers_also(address: u8, from: (String, u32)) -> Vec<UtxoTx> {
    let mut txs = wallet(0);
    let more = typed(tx(
        &txid(50),
        140,
        &[(&from.0, from.1, &addr(address), 110_000)],
        &[(&addr(1), 1)],
    ));
    txs[HOME].inputs.extend(more.inputs);
    txs
}

#[tokio::test]
async fn a_gathering_with_a_coin_of_the_start_is_not_the_companys() {
    // The address the trace starts at is the person's: who spends from it is not the company.
    for (address, named) in [(108, true), (2, false)] {
        let txs = gathers_also(address, (txid(95), 0));
        assert_eq!(names(txs, &company()).await, named, "{address}");
    }
}

#[tokio::test]
async fn two_outputs_gathered_together_are_no_change() {
    // One of two new addresses can be the change only where the other is not gathered with it.
    let mut txs = wallet(0);
    txs[FIRST].outputs[2].address = Some(addr(61));
    txs[FIRST].outputs[2].script_type = ScriptType::P2wpkh;
    assert!(names(txs.clone(), &company()).await);
    txs[HOME] = gathers_also(61, (txid(10), 2)).remove(HOME);
    assert!(!names(txs, &company()).await);
}

#[tokio::test]
async fn a_label_where_the_payment_spends_from_is_left_to_its_own_rules() {
    // Even one that names the same company: it is too unsure to end the trace, and stays so.
    let low = [(D, "Example Exchange", Exchange, Confidence::Low)];
    assert!(names(wallet(0), &company()).await);
    assert!(!names(wallet(0), &with(&low)).await);
}
