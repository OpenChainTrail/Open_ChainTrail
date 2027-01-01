//! Synthetic cases with labels on (TRACING.md §2 "Labels during a trace", §3.3a, §3.3b): graphs
//! built so that one label rule decides, at its limit and beside it, and the random graphs of
//! `generator.rs` with labels strewn over them. They come beside the other cases, whose graphs and
//! random streams stay as they were.

use ct_core::{Claim, EntityCategory};

use super::*;

/// A label to put on an address: name, category, confidence.
type Put = (&'static str, EntityCategory, Confidence);

/// How many inputs one after another have which label.
type Many = &'static [(Put, usize)];

use Confidence::{Certain, High, Low, Medium};
use EntityCategory::{Exchange, Mixer, Sanctioned, Scam};

const ALPHA: Put = ("Alpha", Exchange, High);
const ALPHA_CASE: Put = ("ALPHA", Exchange, Medium);
const BETA: Put = ("Beta Pay", EntityCategory::PaymentProcessor, High);
const BETA_MEDIUM: Put = ("Beta Pay", EntityCategory::PaymentProcessor, Medium);
const BETA_LOW: Put = ("Beta Pay", EntityCategory::PaymentProcessor, Low);
const ALPHA_LOW: Put = ("Alpha", Exchange, Low);
const SCAM: Put = ("Pretender", Scam, High);
const COMPANY: Put = ("Listed Exchange", Sanctioned, Certain);
/// A sanctioned person's (the note says so, [`label`]).
const PERSON: Put = ("PERSON, Listed", Sanctioned, Certain);
/// A sanctioned person's deposit address at a service (the note says so, [`label`]).
/// A company's own account at another exchange (the note says so, [`label`]).
const ACCOUNT: Put = ("Alpha", EntityCategory::WalletService, Medium);
const LISTED_DEPOSIT: Put = ("Alpha", EntityCategory::PaymentProcessor, Medium);
/// Named as the property in a court record: no crime, no holder.
const FORFEITED: Put = ("Someone", EntityCategory::Forfeiture, High);
const FORFEITED_CERTAIN: Put = ("Someone", EntityCategory::Forfeiture, Certain);
const PRIVATE: Put = ("Somebody", EntityCategory::Individual, High);
const MIXER: Put = ("A mixer", Mixer, High);
const POOL: Put = ("A pool", EntityCategory::MiningPool, High);
const NAMELESS: Put = ("", Exchange, High);

fn label(a: &Address, (entity, category, confidence): Put) -> Label {
    let person = entity.starts_with("PERSON");
    Label {
        address: a.clone(),
        entity: entity.into(),
        category,
        claim: Claim::Attribution {
            source: if category == Sanctioned {
                "ofac-sdn"
            } else {
                "pack-a"
            }
            .into(),
            confidence,
            as_of: None,
            url: None,
        },
        note: if person {
            Some("program; Individual".into())
        } else if (entity, category, confidence) == ACCOUNT {
            Some("Alpha's account at Elsewhere; it collects customers' deposits".into())
        } else if (entity, category, confidence) == LISTED_DEPOSIT {
            Some("deposit address; on a sanctions list for the person paying in here".into())
        } else {
            None
        },
    }
}

pub fn case(i: usize, base: u64) -> Case {
    let base = base ^ 0x001a_be15;
    let mut w = World::new(
        base.wrapping_mul(0x1000_0000_01b3)
            .wrapping_add(i as u64)
            .wrapping_add(0x5a5a_0000_0000_0000),
    );
    let turn = i / 10;
    match i % 10 {
        0 if turn % 4 == 3 => busy_swept(&mut w, turn / 4),
        1 if turn % 8 == 3 => rates(&mut w, turn / 8),
        0..=2 => own_wallet(&mut w, turn * 3 + i % 10),
        3 | 4 => sweep(&mut w, turn * 2 + i % 10 - 3),
        5 if turn.is_multiple_of(3) => start_spent(&mut w, turn / 3),
        5 => start_sweep(&mut w, turn - turn / 3 - 1),
        6 if !turn.is_multiple_of(4) => homes(&mut w, turn - turn / 4 - 1),
        6 if turn.is_multiple_of(8) => ends(&mut w),
        6 => deposit_two_pages(&mut w, turn / 8),
        8 if turn % 4 == 1 => busy_hands_on(&mut w, turn / 4),
        7 if turn.is_multiple_of(4) => deposit(&mut w, turn / 4),
        7 if turn % 4 == 1 => vault(&mut w, turn / 4),
        7 => batches(&mut w, turn / 2 - 1 + turn % 2),
        n => {
            let mut c = if n == 9 && w.rng.chance(40) {
                several_case(turn, base)
            } else {
                super::case(turn * 3 + n - 7, base)
            };
            strew(&mut w.rng, &mut c);
            c.name = format!("labels-{}", c.name);
            c
        }
    }
}

/// A case with these labels and settings as they are.
fn labelled(
    w: &mut World,
    name: &str,
    seed: Seed,
    cfg: TraceConfig,
    put: &[(Address, Put)],
) -> Case {
    let mut c = boundaries::fixed(w, name, seed, cfg);
    c.name = format!("labels-{name}");
    for (a, p) in put {
        c.labels.insert(a.clone(), label(a, *p));
    }
    c
}

fn config(w: &mut World, direction: Direction) -> TraceConfig {
    let mut c = boundaries::config(direction);
    c.check_addresses = true;
    c.max_hops = w.rng.pick(&[2, 3, 4]);
    c
}

// ---- §3.3b the wallet that spent the coin ----

/// The coin at a quiet address is spent with one at `hot` and one at `other`.
#[derive(Clone, Copy)]
struct Own {
    hot: Option<Put>,
    other: Option<Put>,
    held: Option<Put>,
    /// Whether the transaction pays back to `hot`, and to `other` (first).
    back: bool,
    other_back: bool,
    busy: bool,
    checks: bool,
    stop: Confidence,
    /// An input's signature leaves the others open (§3.5).
    open: bool,
    /// How many outputs of one value the payment is made in.
    parts: u64,
    /// The coin of `other` is small, so what is paid back to it is more than it put in.
    small: bool,
    /// The coin comes from the start address, which is spent again beside it.
    start: bool,
    /// The trace starts at the coin itself: `held` is the start address.
    direct: bool,
    /// The person asked to go on past the end at the start.
    past: bool,
    /// Labels of more addresses spent beside.
    more: &'static [Put],
}

const OWN: Own = Own {
    hot: Some(ALPHA),
    other: None,
    held: None,
    back: true,
    other_back: false,
    busy: false,
    checks: true,
    stop: Medium,
    open: false,
    parts: 1,
    small: false,
    start: false,
    direct: false,
    past: false,
    more: &[],
};

/// Nothing is paid back to the labelled address.
const AWAY: Own = Own { back: false, ..OWN };

const OWN_PLANS: &[Own] = &[
    OWN,
    Own { back: false, ..OWN },
    Own {
        other: Some(ALPHA_CASE),
        ..OWN
    },
    // Its account at another company: that one spends the coins, so two names.
    Own {
        hot: Some(ACCOUNT),
        other: Some(ALPHA_CASE),
        back: false,
        ..OWN
    },
    Own {
        other: Some(BETA),
        ..OWN
    },
    Own {
        other: Some(BETA),
        back: false,
        ..OWN
    },
    Own {
        other: Some(BETA_MEDIUM),
        other_back: true,
        ..OWN
    },
    Own {
        other: Some(COMPANY),
        ..OWN
    },
    Own {
        hot: Some(COMPANY),
        ..OWN
    },
    Own {
        hot: Some(COMPANY),
        busy: true,
        ..OWN
    },
    Own {
        hot: Some(COMPANY),
        back: false,
        busy: true,
        ..OWN
    },
    Own {
        hot: Some(ALPHA_LOW),
        ..OWN
    },
    Own {
        hot: Some(ALPHA_LOW),
        busy: true,
        ..OWN
    },
    Own {
        hot: Some(ALPHA_LOW),
        back: false,
        ..OWN
    },
    Own {
        hot: Some(ALPHA_LOW),
        stop: Low,
        ..OWN
    },
    Own {
        other: Some(ALPHA_LOW),
        other_back: true,
        ..OWN
    },
    // One name on an address not paid back to, a busy one paid.
    Own {
        hot: None,
        other: Some(BETA),
        busy: true,
        ..OWN
    },
    // Two names beside a busy address no label names.
    Own {
        hot: None,
        other: Some(BETA),
        held: Some(ALPHA_LOW),
        busy: true,
        ..OWN
    },
    // A perpetrator's address: passed over; one of three; then two of three.
    Own {
        hot: Some(SCAM),
        busy: true,
        ..OWN
    },
    Own {
        other: Some(SCAM),
        other_back: true,
        busy: true,
        ..OWN
    },
    Own {
        other: Some(PERSON),
        other_back: true,
        busy: true,
        ..OWN
    },
    Own {
        other: Some(SCAM),
        held: Some(SCAM),
        ..OWN
    },
    Own {
        other: Some(PERSON),
        held: Some(PERSON),
        ..OWN
    },
    Own {
        checks: false,
        ..OWN
    },
    Own {
        hot: Some(COMPANY),
        busy: true,
        checks: false,
        ..OWN
    },
    Own { stop: High, ..OWN },
    Own { open: true, ..OWN },
    Own {
        hot: Some(NAMELESS),
        ..OWN
    },
    Own {
        hot: Some(NAMELESS),
        other: Some(ALPHA),
        ..OWN
    },
    Own {
        hot: Some(FORFEITED),
        busy: true,
        ..OWN
    },
    Own {
        other: Some(FORFEITED),
        held: Some(FORFEITED),
        ..OWN
    }, // A perpetrator's own, paid back to an address no label names, quiet or busy, and to one of
    // the perpetrator's.
    Own {
        hot: None,
        other: Some(SCAM),
        held: Some(SCAM),
        ..OWN
    },
    Own {
        hot: None,
        other: Some(SCAM),
        held: Some(SCAM),
        busy: true,
        ..OWN
    },
    Own {
        hot: Some(SCAM),
        other: Some(SCAM),
        ..OWN
    },
    // Without a payment back to a labelled address, one condition at a time.
    Own {
        hot: Some(MIXER),
        ..AWAY
    },
    Own {
        hot: Some(POOL),
        ..AWAY
    },
    Own {
        hot: Some(NAMELESS),
        ..AWAY
    },
    Own {
        held: Some(SCAM),
        ..AWAY
    },
    Own {
        held: Some(ALPHA_LOW),
        ..AWAY
    },
    Own {
        other: Some(SCAM),
        ..AWAY
    },
    Own { stop: High, ..AWAY },
    Own { stop: Low, ..AWAY },
    Own { open: true, ..AWAY },
    Own { parts: 4, ..AWAY },
    Own { parts: 5, ..AWAY },
    Own {
        other_back: true,
        ..AWAY
    },
    Own {
        other_back: true,
        small: true,
        ..AWAY
    },
    Own {
        open: true,
        other: Some(ALPHA_CASE),
        ..AWAY
    },
    Own {
        open: true,
        held: Some(ALPHA_LOW),
        ..AWAY
    },
    Own {
        start: true,
        ..AWAY
    },
];

/// A start address spent beside labelled ones (ADR-0162).
const START_PLANS: &[Own] = &[
    // Two more labelled ones, one fewer, two names; its own label.
    Own {
        start: true,
        more: &[ALPHA, ALPHA_CASE],
        ..AWAY
    },
    Own {
        start: true,
        more: &[ALPHA],
        ..AWAY
    },
    Own {
        start: true,
        more: &[ALPHA, ALPHA, BETA],
        ..AWAY
    },
    Own {
        start: true,
        other: Some(SCAM),
        more: &[ALPHA, ALPHA, ALPHA],
        ..AWAY
    },
    Own {
        start: true,
        more: &[ALPHA, ALPHA, POOL],
        ..AWAY
    },
    // The start's own coin.
    Own {
        direct: true,
        more: &[ALPHA, ALPHA],
        ..AWAY
    },
    Own {
        direct: true,
        more: &[ALPHA],
        ..AWAY
    },
    // The same, asked to go on past it.
    Own {
        direct: true,
        past: true,
        more: &[ALPHA, ALPHA],
        ..AWAY
    },
    Own {
        start: true,
        past: true,
        more: &[ALPHA, ALPHA, ALPHA],
        ..AWAY
    },
    Own {
        direct: true,
        held: Some(PERSON),
        more: &[ALPHA, ALPHA],
        ..AWAY
    },
    Own {
        direct: true,
        parts: 5,
        more: &[ALPHA, ALPHA],
        ..AWAY
    },
];

fn own_wallet(w: &mut World, turn: usize) -> Case {
    let k = turn % OWN_PLANS.len();
    own_planned(w, &OWN_PLANS[k], &format!("own-wallet-{k}"), None)
}

fn start_spent(w: &mut World, turn: usize) -> Case {
    let k = turn % START_PLANS.len();
    own_planned(w, &START_PLANS[k], &format!("start-spent-{k}"), None)
}

/// `forward`: which way the trace goes; without it, either.
fn own_planned(w: &mut World, p: &Own, name: &str, forward: Option<bool>) -> Case {
    let h = w.rng.range(1_000, 40_000);
    let mut coins = Vec::new();
    let mut first = String::new();
    let (mut start_tx, mut coins_of_start) = (None, None);
    // Two of a perpetrator's among four inputs: exactly half.
    let fourth = p.held.is_some() && w.rng.chance(50);
    for k in 0..3 + usize::from(fourth) + p.more.len() {
        let mut v = w.rng.range(1_000_000, 90_000_000);
        if p.small && k == 2 {
            v = 20_000;
        }
        let a = w.addr();
        let mut from = w.source(v + 9_000, h - 2, Src::Funded);
        if p.start && k == 2 {
            // The first coin's payer, spent again: the start.
            from = coins_of_start.clone().expect("made with the first coin");
        }
        let (id, c) = if p.start && k == 0 {
            let s = w.addr();
            let paid = vec![out(&s, v + 4_000)];
            let (seed, sc) = w.make(&[from], paid, Some(h - 2), |_| {});
            start_tx = Some(seed);
            let outs = vec![out(&a, v / 2), out(&s, v / 2)];
            let (id, c) = w.make(&[sc[0].clone()], outs, Some(h - 1), |_| {});
            coins_of_start = Some(c[1].clone());
            (id, c)
        } else if p.start && k == 2 {
            (String::new(), vec![from])
        } else {
            w.make(&[from], vec![out(&a, v)], Some(h - 1), |_| {})
        };
        if k == 0 {
            first = id;
        }
        coins.push(c[0].clone());
    }
    let at = |k: usize| coins[k].address.clone().expect("a paid address");
    let (held, hot, other) = (at(0), at(1), at(2));
    let more = (0..p.more.len())
        .map(|k| at(coins.len() - 1 - k))
        .collect::<Vec<_>>();
    let total: u64 = coins.iter().map(|c| c.value).sum();
    let (payee, away) = (w.addr(), w.addr());
    let pay = total / 3 + w.rng.below(total / 7);
    let mut outs = vec![out(&payee, pay / p.parts)];
    for _ in 1..p.parts {
        outs.push(out(&w.addr(), pay / p.parts));
    }
    if p.other_back {
        outs.push(out(&other, total / 9 + 1));
    }
    let rest = total - outs.iter().map(|o| o.value).sum::<u64>() - 5_000;
    outs.push(out(if p.back { &hot } else { &away }, rest));
    let (paid, pouts) = w.make(&coins, outs, Some(h), |t| {
        t.inputs[1].signed_alone = p.open.then_some(true);
    });
    if w.rng.chance(50) {
        w.payment(vec![pouts[0].clone()], Some(h + 1));
    }
    if p.busy {
        w.busy.push((hot.clone(), (20_000, 2_000)));
    }
    let forward = forward.unwrap_or_else(|| w.rng.chance(50));
    let (dir, seed) = if p.direct {
        let seed = Seed::Payment {
            txid: first,
            address: held.clone(),
        };
        (Direction::Forward, seed)
    } else if let Some(txid) = start_tx {
        (Direction::Forward, Seed::Output { txid, vout: 0 })
    } else if forward {
        (Direction::Forward, Seed::Tx { txid: first })
    } else {
        (
            Direction::Backward,
            Seed::Output {
                txid: paid,
                vout: 0,
            },
        )
    };
    let mut cfg = config(w, dir);
    cfg.check_addresses = p.checks;
    cfg.stop_confidence = p.stop;
    cfg.past_start = p.past;
    let mut put: Vec<(Address, Put)> = Vec::new();
    for (a, l) in [(held, p.held), (hot, p.hot), (other, p.other)] {
        put.extend(l.map(|l| (a, l)));
    }
    put.extend(more.into_iter().zip(p.more.iter().copied()));
    labelled(w, name, seed, cfg, &put)
}

// ---- §2, §3.3a sweeps and payouts ----

/// A sweep of `n` addresses: labels on the first inputs after the traced one, each so often, and
/// on the outputs; `back`: one more output to an input address.
struct Sweep {
    n: usize,
    ins: Many,
    held: Option<Put>,
    outs: &'static [Option<Put>],
    back: bool,
    stop: Confidence,
}

const SWEEP: Sweep = Sweep {
    n: 50,
    ins: &[],
    held: None,
    outs: &[None],
    back: false,
    stop: Medium,
};

const SWEEPS: &[Sweep] = &[
    Sweep {
        ins: &[(ALPHA, 1)],
        ..SWEEP
    },
    Sweep {
        ins: &[(BETA_MEDIUM, 1), (ALPHA, 1)],
        ..SWEEP
    },
    Sweep {
        ins: &[(BETA, 1), (ALPHA, 2)],
        ..SWEEP
    },
    Sweep {
        ins: &[(COMPANY, 1), (BETA_MEDIUM, 1)],
        ..SWEEP
    },
    Sweep {
        ins: &[(COMPANY, 1)],
        ..SWEEP
    },
    Sweep {
        ins: &[(ALPHA_LOW, 3)],
        ..SWEEP
    },
    Sweep {
        ins: &[(ALPHA_LOW, 3)],
        stop: Low,
        n: 30,
        ..SWEEP
    },
    // A perpetrator's own: half, one fewer, and a person's.
    Sweep {
        ins: &[(SCAM, 25)],
        ..SWEEP
    },
    Sweep {
        ins: &[(SCAM, 24)],
        ..SWEEP
    },
    Sweep {
        ins: &[(PERSON, 25)],
        ..SWEEP
    },
    Sweep {
        ins: &[(SCAM, 1), (ALPHA, 1)],
        ..SWEEP
    },
    Sweep {
        held: Some(SCAM),
        ..SWEEP
    },
    // Named by who received it.
    Sweep {
        outs: &[Some(ALPHA)],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(ALPHA), Some(ALPHA_CASE)],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(ALPHA), None],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(ALPHA), Some(BETA)],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(ALPHA)],
        back: true,
        ..SWEEP
    },
    Sweep {
        outs: &[Some(ALPHA_LOW)],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(NAMELESS)],
        ..SWEEP
    },
    Sweep {
        outs: &[Some(COMPANY)],
        ..SWEEP
    },
    Sweep {
        ins: &[(COMPANY, 1)],
        outs: &[Some(ALPHA)],
        ..SWEEP
    },
    // Paying several: a service spend.
    Sweep {
        outs: &[Some(ALPHA), Some(ALPHA), Some(ALPHA_CASE), Some(ALPHA)],
        ..SWEEP
    },
    Sweep {
        ins: &[(ALPHA, 2)],
        outs: &[None, None, None, Some(BETA)],
        ..SWEEP
    },
    // A sanctioned person's deposit in a sweep Low by its shape.
    Sweep {
        n: 21,
        ins: &[(PERSON, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(PERSON, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        held: Some(PERSON),
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(LISTED_DEPOSIT, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(LISTED_DEPOSIT, 16)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(PERSON, 1), (ALPHA, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(SCAM, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(ALPHA, 1)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(PERSON, 1)],
        outs: &[None, None, None, None],
        ..SWEEP
    },
    // An address named in a forfeiture case: the traced one, half, and one of a small sweep.
    Sweep {
        held: Some(FORFEITED),
        ..SWEEP
    },
    Sweep {
        ins: &[(FORFEITED, 25)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(FORFEITED, 1)],
        ..SWEEP
    },
    // The same with a person no sanctions list names.
    Sweep {
        held: Some(PRIVATE),
        ..SWEEP
    },
    Sweep {
        ins: &[(PRIVATE, 25)],
        ..SWEEP
    },
    Sweep {
        n: 30,
        ins: &[(PRIVATE, 1)],
        ..SWEEP
    },
];

fn sweep(w: &mut World, turn: usize) -> Case {
    let k = turn % (SWEEPS.len() + PAYOUTS.len());
    if k >= SWEEPS.len() {
        let k = k - SWEEPS.len();
        return payout(w, &PAYOUTS[k], &format!("payout-{k}"));
    }
    sweep_planned(w, &SWEEPS[k], &format!("sweep-{k}"), None)
}

/// `forward`: which way the trace goes; without it, either.
fn sweep_planned(w: &mut World, p: &Sweep, name: &str, forward: Option<bool>) -> Case {
    let h = w.rng.range(1_000, 40_000);
    let v = w.rng.range(1_000_000, 90_000_000);
    let (first, held) = boundaries::fed(w, v, h - 1);
    let mut put: Vec<(Address, Put)> = Vec::new();
    let held_at = held.address.clone().expect("a paid address");
    put.extend(p.held.map(|l| (held_at.clone(), l)));
    let ins = swept(w, held, p.n, h, p.ins, &mut put);
    let outs = swept_to(w, &ins, p.outs, p.back.then_some(&held_at), &mut put);
    let (_, souts) = w.make(&ins, outs, Some(h), |_| {});
    let forward = forward.unwrap_or_else(|| w.rng.chance(60));
    let (dir, seed) = if forward {
        (Direction::Forward, Seed::Tx { txid: first })
    } else {
        let d = boundaries::spend_alone(w, &souts[0], h + 1);
        (Direction::Backward, Seed::Tx { txid: d })
    };
    let mut cfg = config(w, dir);
    cfg.stop_confidence = p.stop;
    labelled(w, name, seed, cfg, &put)
}

/// `n` input coins at addresses of their own, `first` the first, the next ones labelled.
fn swept(
    w: &mut World,
    first: Coin,
    n: usize,
    h: u64,
    labels: &[(Put, usize)],
    put: &mut Vec<(Address, Put)>,
) -> Vec<Coin> {
    let mut ins = vec![first];
    let mut each = labels.iter().flat_map(|(l, k)| std::iter::repeat_n(*l, *k));
    while ins.len() < n {
        let v = w.rng.range(50_003, 900_000);
        let c = w.source(v, h - 1, Src::Funded);
        put.extend(each.next().map(|l| (c.address.clone().expect("paid"), l)));
        ins.push(c);
    }
    ins
}

/// The outputs of a sweep of `ins`, in unequal parts that are no chosen amount.
fn swept_to(
    w: &mut World,
    ins: &[Coin],
    labels: &[Option<Put>],
    back: Option<&Address>,
    put: &mut Vec<(Address, Put)>,
) -> Vec<OutSpec> {
    let total: u64 = ins.iter().map(|c| c.value).sum::<u64>() - 20_000;
    let n = (labels.len() + usize::from(back.is_some())) as u64;
    let mut outs = Vec::new();
    for (k, l) in labels.iter().enumerate() {
        let a = w.addr();
        put.extend(l.map(|l| (a.clone(), l)));
        outs.push(out(&a, (total / n - 1_001 * k as u64) | 1));
    }
    if let Some(a) = back {
        outs.push(out(a, (total / n - 7_001) | 1));
    }
    outs
}

/// A payout of so many inputs to so many addresses, the first inputs after the traced one labelled;
/// `true`: of newly mined coins, traced back.
type Payout = (usize, usize, Many, bool);

const PAYOUTS: &[Payout] = &[
    (3, 60, &[(ALPHA, 1)], false),
    (2, 120, &[(SCAM, 1)], false),
    (3, 120, &[(SCAM, 1)], false),
    (3, 60, &[(BETA_MEDIUM, 1), (COMPANY, 1)], false),
    (3, 60, &[(BETA_MEDIUM, 1)], true),
    (3, 60, &[(ALPHA_LOW, 1)], true),
];

/// A payout from one address or several to many.
fn payout(w: &mut World, p: &Payout, name: &str) -> Case {
    let &(inputs, to, labels, mined) = p;
    let h = w.rng.range(1_000, 40_000);
    let (first, held) = boundaries::fed(w, 90_000_000, h - 1);
    let mut put = Vec::new();
    let mut ins = swept(w, held, inputs, h, labels, &mut put);
    if mined {
        // The same addresses, each paid by a block.
        for c in &mut ins {
            let a = c.address.clone().expect("a paid address");
            let (_, made) = w.coinbase(vec![out(&a, 40_000_000)], h - 1);
            *c = made[0].clone();
        }
    }
    let outs: Vec<OutSpec> = (0..to)
        .map(|k| {
            let a = w.addr();
            out(&a, 500_001 + 2 * k as u64)
        })
        .collect();
    let (_, pouts) = w.make(&ins, outs, Some(h), |_| {});
    let (dir, seed) = if !mined && w.rng.chance(50) {
        (Direction::Forward, Seed::Tx { txid: first })
    } else {
        let d = boundaries::spend_alone(w, &pouts[0], h + 1);
        (Direction::Backward, Seed::Tx { txid: d })
    };
    let mut cfg = config(w, dir);
    cfg.max_hops = 2;
    labelled(w, name, seed, cfg, &put)
}

/// ADR-0105: the start address swept together with addresses a service's labels name.
fn start_sweep(w: &mut World, turn: usize) -> Case {
    let plans: &[(usize, Many, Option<Put>)] = &[
        (50, &[(ALPHA, 2)], None),
        (50, &[(ALPHA, 3)], None),
        (50, &[(ALPHA, 4)], None),
        (50, &[(ALPHA, 2)], Some(ALPHA)),
        (50, &[(ALPHA, 3)], Some(SCAM)),
        (50, &[(ALPHA, 2), (ALPHA_CASE, 1)], None),
        (50, &[(ALPHA, 3), (BETA, 1)], None),
        (50, &[(ALPHA, 3)], Some(BETA)),
        (50, &[(ALPHA, 2), (ALPHA_LOW, 1)], None),
        (30, &[(ALPHA, 3)], None),
        (50, &[(BETA_MEDIUM, 3)], Some(ALPHA_LOW)),
        (50, &[(SCAM, 25), (ALPHA, 3)], None),
        (30, &[(ALPHA, 3)], Some(LISTED_DEPOSIT)),
        (30, &[(ALPHA, 2)], Some(LISTED_DEPOSIT)),
    ];
    let k = turn % plans.len();
    let (n, labels, start) = plans[k];
    let h = w.rng.range(1_000, 40_000);
    let v = w.rng.range(1_000_000, 90_000_000);
    let (first, held) = boundaries::fed(w, v, h - 1);
    let mut put: Vec<(Address, Put)> = Vec::new();
    put.extend(start.map(|l| (held.address.clone().expect("paid"), l)));
    let ins = swept(w, held, n, h, labels, &mut put);
    let outs = swept_to(w, &ins, &[None], None, &mut put);
    w.make(&ins, outs, Some(h), |_| {});
    let cfg = config(w, Direction::Forward);
    let seed = Seed::Output {
        txid: first,
        vout: 0,
    };
    labelled(w, &format!("start-sweep-{k}"), seed, cfg, &put)
}

// ---- the smallest cases of DISAGREEMENTS.md D9 to D13 ----

/// One small case for each way an entry shows, with the entry.
pub fn entry_cases() -> Vec<(&'static str, Case)> {
    // The fewest input addresses a sweep has where the trace stops at Low.
    let small = Sweep {
        n: 20,
        stop: Low,
        ..SWEEP
    };
    let sweeps: [(&str, &str, bool, Sweep); 5] = [
        (
            "D9",
            "sweep-to-a-label-without-a-name",
            true,
            Sweep {
                outs: &[Some(NAMELESS)],
                ..small
            },
        ),
        (
            "D10",
            "sweep-of-two-names",
            true,
            Sweep {
                ins: &[(BETA, 1), (ALPHA, 1)],
                ..small
            },
        ),
        (
            "D11",
            "sweep-to-a-name-backward",
            false,
            Sweep {
                outs: &[Some(ALPHA)],
                ..small
            },
        ),
        (
            "D12",
            "sweep-of-a-forfeited-address",
            true,
            Sweep {
                held: Some(FORFEITED),
                ..small
            },
        ),
        (
            "D12",
            "sweep-of-forfeited-addresses",
            true,
            Sweep {
                ins: &[(FORFEITED_CERTAIN, 1), (FORFEITED, 9)],
                ..small
            },
        ),
    ];
    let owns: [(&str, &str, bool, Own); 3] = [
        (
            "D9",
            "own-wallet-without-a-name-beside-a-name",
            false,
            Own {
                hot: Some(NAMELESS),
                other: Some(ALPHA),
                ..OWN
            },
        ),
        (
            "D10",
            "own-wallet-of-two-perpetrators",
            true,
            Own {
                other: Some(SCAM),
                held: Some(SCAM),
                ..OWN
            },
        ),
        (
            "D12",
            "own-wallet-of-forfeited-addresses",
            false,
            Own {
                other: Some(FORFEITED),
                held: Some(FORFEITED_CERTAIN),
                ..OWN
            },
        ),
    ];
    let mut w = World::new(9);
    let mined: Payout = (2, 50, &[(ALPHA, 1)], true);
    let paid = payout(&mut w, &mined, "mining-payout-from-a-labelled-address");
    let mut all = vec![("D13", paid)];
    for (entry, name, forward, p) in &sweeps {
        let mut w = World::new(9);
        all.push((*entry, sweep_planned(&mut w, p, name, Some(*forward))));
    }
    for (entry, name, forward, p) in &owns {
        let mut w = World::new(9);
        all.push((*entry, own_planned(&mut w, p, name, Some(*forward))));
    }
    all
}

// ---- labelled addresses on the way ----

/// Forward: one payment to labelled and plain addresses, large and small parts, some followed on,
/// now and then not confirmed. The start address itself has a label often.
fn ends(w: &mut World) -> Case {
    let h = w.rng.range(1_000, 40_000);
    let v = 100_000_000;
    let (first, x) = boundaries::fed(w, v, h - 1);
    let mut put: Vec<(Address, Put)> = Vec::new();
    let all = [
        ALPHA,
        ALPHA,
        BETA,
        ALPHA_LOW,
        SCAM,
        COMPANY,
        PERSON,
        NAMELESS,
        BETA_MEDIUM,
        ("Case 1", EntityCategory::Forfeiture, High),
        ("Person", EntityCategory::Individual, High),
        ("Pretender", Scam, Low),
    ];
    if w.rng.chance(60) {
        let l = w.rng.pick(&all);
        put.push((x.address.clone().expect("paid"), l));
    }
    let n = w.rng.range(3, 7);
    let mut outs = Vec::new();
    let mut left = v - 10_000;
    for _ in 0..n {
        let a = w.addr();
        let part = if w.rng.chance(35) {
            w.rng.range(1_001, 90_001)
        } else {
            w.rng.range(2_000_001, left / 3)
        };
        left -= part;
        outs.push(out(&a, part));
        if w.rng.chance(75) {
            let l = w.rng.pick(&all);
            put.push((a.clone(), l));
        }
        if w.rng.chance(35) {
            w.busy.push((a, (20_000, 2_000)));
        }
    }
    let height = (!w.rng.chance(25)).then_some(h);
    let (_, pouts) = w.make(std::slice::from_ref(&x), outs, height, |_| {});
    for c in pouts {
        if w.rng.chance(60) {
            let (_, next) = w.payment(vec![c], height.map(|h| h + 1));
            for o in next.iter().filter_map(|o| o.address.clone()) {
                if w.rng.chance(40) && !put.iter().any(|(a, _)| *a == o) {
                    let l = w.rng.pick(&all);
                    put.push((o, l));
                }
            }
        }
    }
    let mut cfg = config(w, Direction::Forward);
    cfg.min_amount = None;
    cfg.check_addresses = w.rng.chance(80);
    let seed = if w.rng.chance(60) {
        Seed::Output {
            txid: first,
            vout: 0,
        }
    } else {
        Seed::Tx { txid: first }
    };
    labelled(w, "ends", seed, cfg, &put)
}

/// §3.3a deposit forwarding, the wallet every sweep pays labelled.
fn deposit(w: &mut World, turn: usize) -> Case {
    let mut c = boundaries::deposit(w, turn);
    let mut paid: BTreeMap<&Address, usize> = BTreeMap::new();
    for t in c.txs.values().filter(|t| t.inputs.len() > 1) {
        for a in t.outputs.iter().filter_map(|o| o.address.as_ref()) {
            *paid.entry(a).or_default() += 1;
        }
    }
    let e = paid.into_iter().max_by_key(|(_, n)| *n).expect("sweeps").0;
    let e = e.clone();
    c.name = "labels-deposit".into();
    let mode = (turn / 5) % 4;
    if mode == 0 {
        let l = [ALPHA, BETA_MEDIUM, ALPHA_LOW, PERSON, COMPANY, SCAM][(turn / 2) % 6];
        c.labels.insert(e.clone(), label(&e, l));
        return c;
    }
    let mut sweeps: Vec<String> = (c.txs.values())
        .filter(|t| t.inputs.len() > 1 && t.outputs.iter().any(|o| o.address.as_ref() == Some(&e)))
        .map(|t| t.txid.clone())
        .collect();
    sweeps.sort_by_key(|id| c.txs[id].block.as_ref().map(|b| b.height));
    if mode == 1 {
        // The service gathers into two wallets; now and then the second is another's, or nobody's. Every
        // second sweep goes there, or all but the last one (the first wallet's label names one sweep only).
        let plans: [(Put, Option<Put>, bool); 7] = [
            (ALPHA_CASE, None, false),
            (ALPHA, Some(BETA), false),
            (ALPHA, None, false),
            (ALPHA, None, true),
            (ALPHA, Some(ALPHA_CASE), false),
            (ALPHA, Some(BETA_LOW), false),
            (ALPHA, Some(ALPHA_LOW), false),
        ];
        let (of, other, all_but_one) = plans[(turn % 5 + turn / 20 * 5) % 7];
        let second = w.addr();
        let last = sweeps.len() - 1;
        for (_, id) in sweeps
            .iter()
            .enumerate()
            .filter(|(k, _)| if all_but_one { *k != last } else { k % 2 == 0 })
        {
            let t = c.txs.get_mut(id).expect("a sweep");
            for o in t
                .outputs
                .iter_mut()
                .filter(|o| o.address.as_ref() == Some(&e))
            {
                o.address = Some(second.clone());
            }
        }
        c.labels.insert(e.clone(), label(&e, of));
        if let Some(l) = other {
            c.labels.insert(second.clone(), label(&second, l));
        }
        c.name = "labels-deposit-wallets".into();
        return c;
    }
    // Nobody named the wallet; labelled deposits are swept with it, one in each of the first sweeps:
    // in as many as decide.
    let half = sweeps.len().div_ceil(2);
    // A long history's first sweep is off the page.
    let few = if sweeps.len() > 6 { 4 } else { 3 };
    let named = [half, 2, few, 3][(turn % 5 + turn / 20) % 4].min(sweeps.len());
    for (k, id) in sweeps.iter().take(named).enumerate() {
        let last = c.txs[id].inputs.last().and_then(|i| i.address.clone());
        let a = last.expect("an address");
        let l = if mode == 3 && k == 0 { BETA } else { ALPHA };
        c.labels.insert(a.clone(), label(&a, l));
    }
    c.name = "labels-deposit-beside".into();
    c
}

/// §3.3a "A busy address that hands everything on": five payments in and out again, whole and alone, at an
/// address said to be busy; who is paid, and how, differs in one thing each.
fn busy_hands_on(w: &mut World, turn: usize) -> Case {
    w.used.push("labels-busy-hands-on");
    let (d, one, two) = (w.addr(), w.addr(), w.addr());
    // Labels of the two wallets; which payments go to the second; a payment with change, or others' coins.
    let plans: [(Put, Option<Put>, &[usize], u8); 9] = [
        (ACCOUNT, None, &[], 0),
        (ACCOUNT, Some(ALPHA), &[1, 2, 3], 0),
        (ACCOUNT, Some(ALPHA), &[0, 1, 2, 3], 0),
        (ACCOUNT, Some(BETA), &[2], 0),
        (ACCOUNT, None, &[2], 0),
        (ACCOUNT, None, &[], 1),
        (ACCOUNT, None, &[], 2),
        (ALPHA, None, &[], 0),
        (ACCOUNT, Some(ALPHA_LOW), &[4], 0),
    ];
    let (of, other, second, odd) = plans[if turn % 13 < 9 { turn % 13 } else { 0 }];
    let (mut h, mut seed) = (100u64, String::new());
    for k in 0..5 {
        let s = w.addr();
        let c = boundaries::coin_at(w, &s, 90_000 + 10 * k as u64, h, true);
        let v = c.value - 1_000;
        let (r, rc) = w.make(&[c], vec![out(&d, v)], Some(h + 1), |_| {});
        let mut ins = vec![rc[0].clone()];
        if odd == 2 && k == 2 {
            let a = w.addr();
            ins.push(boundaries::coin_at(w, &a, 20_000, h + 1, true));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let to = if second.contains(&k) { &two } else { &one };
        let mut outs = vec![out(to, total - 2_000)];
        if odd == 1 && k == 2 {
            outs[0].value -= 10_000;
            let a = w.addr();
            outs.push(out(&a, 9_000));
        }
        w.make(&ins, outs, Some(h + 2), |_| {});
        (h, seed) = (h + 4, r);
    }
    // At the edges of the counts, and past them.
    let spent = [450, 550, 449, 551, 500][(turn % 13).checked_sub(9).unwrap_or(4)];
    w.busy.push((d.clone(), (1_000, spent)));
    let mut cfg = boundaries::config(Direction::Forward);
    cfg.check_addresses = true;
    let mut c = boundaries::fixed(w, "labels-busy-hands-on", Seed::Tx { txid: seed }, cfg);
    c.labels.insert(one.clone(), label(&one, of));
    if let Some(l) = other {
        c.labels.insert(two.clone(), label(&two, l));
    }
    c
}

/// §3.3a deposit forwarding, a history longer than a page: 17 payments in, each swept with two other
/// addresses before the next. The newest sweeps pay a wallet nobody named, some of the older ones, off the
/// first page, a wallet with a label.
fn deposit_two_pages(w: &mut World, turn: usize) -> Case {
    w.used.push("labels-deposit-two-pages");
    let (d, now, before) = (w.addr(), w.addr(), w.addr());
    // Which of the sweeps, counted from the oldest, paid the labelled wallet; what the other wallet is.
    let plans: [(&[usize], Put, Option<Put>); 5] = [
        (&[1, 2], ALPHA, None),
        (&[2], ALPHA, None),
        (&[1, 3], BETA_MEDIUM, None),
        (&[0, 2], ALPHA, Some(BETA_LOW)),
        (&[0, 3], ALPHA, Some(ALPHA_LOW)),
    ];
    let (older, of, other) = plans[turn % 5];
    let (mut h, mut time, mut seed) = (100u64, 1_700_000_000u64, String::new());
    for k in 0..17 {
        let s = w.addr();
        let c = boundaries::coin_at(w, &s, 90_000 + 10 * k as u64, h, true);
        let v = c.value - 1_000;
        let (r, rc) = w.make(&[c], vec![out(&d, v)], Some(h + 1), |_| {});
        boundaries::set_time(w, &r, time);
        let mut ins = vec![rc[0].clone()];
        for _ in 0..2 {
            let a = w.addr();
            ins.push(boundaries::coin_at(w, &a, 20_000, h + 1, true));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let to = if older.contains(&k) { &before } else { &now };
        let (x, _) = w.make(&ins, vec![out(to, total - 2_000)], Some(h + 2), |_| {});
        boundaries::set_time(w, &x, time + 86_400);
        (h, time, seed) = (h + 4, time + 2 * 86_400, r);
    }
    w.busy.push((d.clone(), (34, 17)));
    let mut cfg = boundaries::config(Direction::Forward);
    cfg.check_addresses = true;
    let mut c = boundaries::fixed(w, "labels-deposit-two-pages", Seed::Tx { txid: seed }, cfg);
    c.labels.insert(before.clone(), label(&before, of));
    if let Some(l) = other {
        c.labels.insert(now.clone(), label(&now, l));
    }
    c
}

/// §3.8: the seed pays an address that makes noted payments, its change back to it each time, with one
/// condition deciding per variant.
fn vault(w: &mut World, turn: usize) -> Case {
    const THOR: Put = ("THORChain", EntityCategory::Bridge, High);
    const MAYA: Put = ("Maya Protocol", EntityCategory::Bridge, High);
    let variant = turn % 12;
    let (d, next) = (w.addr(), w.addr());
    let noted = |text: &str| {
        let hex: String = text.bytes().map(|b| format!("{b:02x}")).collect();
        let script = format!("6a{:02x}{hex}", text.len());
        move |t: &mut UtxoTx| {
            t.outputs.push(ct_core::TxOutput {
                index: t.outputs.len() as u32,
                address: None,
                value: 0,
                script_type: ScriptType::OpReturn,
                script_pubkey: script,
            });
        }
    };
    let mut h = 100;
    let cb = w.source(5_004_000, h, Src::Coinbase);
    let (seed, coins) = w.make(&[cb], vec![out(&d, 5_000_000)], Some(h + 1), |_| {});
    let mut coin = coins[0].clone();
    let count = if variant == 1 { 9 } else { 10 };
    let texts = ["OUT:0A1B2C3D", "REFUND:0A1B2C3D", "OUT:0A1B2C3D|d5"];
    for i in 0..count {
        h += 2;
        let to = w.addr();
        let outs = vec![out(&to, 100_000), out(&d, coin.value - 101_000)];
        let (_, c) = w.make(&[coin], outs, Some(h), noted(texts[i % 3]));
        coin = c[1].clone();
    }
    let mut txs = 1 + count as u64;
    if variant == 2 {
        h += 2;
        let (a, to) = (w.addr(), w.addr());
        let beside = boundaries::pay_to(w, &a, 50_000, h);
        let total = coin.value + beside.value;
        let outs = vec![out(&to, 100_000), out(&d, total - 101_000)];
        w.make(&[coin.clone(), beside], outs, Some(h + 1), noted(texts[0]));
        txs += 1;
    }
    let orders: &[&str] = match variant {
        4 | 6 => &["=:r:thor1aa", "SWAP:r:thor1aa", "+:BTC.BTC:thor1aa"],
        5 => &["=:r:thor1aa", "SWAP:r:thor1aa", "hello:thor1aa"],
        7 => &["=:r:maya1aa", "=:c:MAYA1aa", "s:c:maya1aa", "=:r:thor1aa"],
        8 => &["=:r:sthor1aa", "=:r:sthor1ab", "=:r:sthor1ac:0:sthor1ad"],
        9 => &["=:r:thor1aa", "=:r:thor1ab", "=:r:thor1ac/maya1aa"],
        _ => &[],
    };
    for text in orders {
        h += 2;
        let a = w.addr();
        let c = boundaries::pay_to(w, &a, 60_000, h);
        let v = c.value - 1_000;
        w.make(&[c], vec![out(&d, v)], Some(h + 1), noted(text));
        txs += 1;
    }
    let mut put = Vec::new();
    if matches!(variant, 3 | 6 | 10 | 11) {
        h += 2;
        // The two networks' own counts in November 2023, when these blocks were made: 10 states Maya's, 11 a
        // number 500,000 past THORChain's.
        let text = match variant {
            10 => "MIGRATE:3712000",
            11 => "MIGRATE:13967000",
            _ => "MIGRATE:27000000",
        };
        let out_of_it = matches!(variant, 3 | 11);
        let (from, to) = if out_of_it { (&d, &next) } else { (&next, &d) };
        let c = if out_of_it {
            coin
        } else {
            boundaries::pay_to(w, from, 60_000, h)
        };
        let v = c.value - 1_000;
        w.make(&[c], vec![out(to, v)], Some(h + 1), noted(text));
        txs += 1;
        if matches!(variant, 3 | 6) {
            put.push((next.clone(), if variant == 3 { THOR } else { MAYA }));
        }
    }
    w.busy.push((d, (txs, count as u64)));
    let cfg = config(w, Direction::Forward);
    labelled(w, "vault", Seed::Tx { txid: seed }, cfg, &put)
}

/// §3.4b: the coin the seed pays is spent on a few people, the change of that on the next few, and
/// so on; one condition decides per variant.
fn batches(w: &mut World, turn: usize) -> Case {
    let variant = turn % 40;
    // Who each payment pays, the change beside them.
    let small: &[usize] = &[5; 11];
    let sizes: &[usize] = match variant {
        0 => &[20, 20, 9, 5],
        1 => &[20, 20, 9],
        2 => &[5, 5, 5, 5, 5, 5, 5, 5, 10],
        3 | 26 => small,
        27 | 28 => &[20; 6],
        29 => &[20; 5],
        4 => &[20, 3, 27, 10],
        30.. => &[20; 3],
        _ => &[20, 20, 20, 20],
    };
    let mut h = 100;
    let mut coin = {
        let (_, c) = boundaries::fed(w, 900_000_000, h);
        c
    };
    let seed = coin.txid.clone();
    let mut put = Vec::new();
    for (k, n) in sizes.iter().enumerate() {
        h += match (variant, k) {
            (5, 2) => 145,
            (6, 2) => 144,
            _ => 3,
        };
        let mut outs = Vec::new();
        let mut paid = 0;
        for i in 0..*n {
            let a = w.addr();
            // Under half of the amounts alike, half of them, or all different.
            let v = match variant {
                7 if i % 2 == 0 => 500_000,
                8 if i % 2 == 0 && i > 0 => 500_000,
                // More than a tenth of it, the change still the largest.
                31 if (k, i) == (2, 0) => 150_000_000,
                _ => 100_000 + 1_000 * (k as u64 * 40 + i as u64),
            };
            let script = match variant {
                9 => ScriptType::P2pkh,
                10 if (k, i) != (0, 0) && (k, i) != (1, 0) => ScriptType::P2pkh,
                _ if i % 3 == 0 => ScriptType::P2tr,
                _ => ScriptType::P2pkh,
            };
            paid += v;
            outs.push(OutSpec {
                script,
                ..out(&a, v)
            });
        }
        if variant == 11 {
            // Counted for nothing: it is no payment to anybody.
            outs.push(OutSpec {
                address: None,
                value: 0,
                script: ScriptType::OpReturn,
            });
        }
        let mut ins = vec![coin.clone()];
        let more = match (variant, k) {
            (12, 1) => 3,
            (13, 1) => 2,
            _ => 0,
        };
        for _ in 0..more {
            let a = w.addr();
            ins.push(boundaries::pay_to(w, &a, 40_000, h - 1));
        }
        let change = w.addr();
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let mut on = out(&change, total - paid - 2_000);
        if (variant, k) == (14, 1) {
            on.script = ScriptType::P2sh;
        }
        // The change stands anywhere among the outputs.
        let at = w.rng.below(outs.len() as u64 + 1) as usize;
        outs.insert(at, on);
        let odd = k == 1;
        let (id, coins) = w.make(&ins, outs, Some(h), |t| match variant {
            15 if odd => t.version = 1,
            16 if odd => t.locktime = 90,
            17 if odd => t.inputs[0].sequence = u32::MAX - 2,
            _ => {}
        });
        if (variant, k) == (18, 1) {
            w.missing.insert(id);
        }
        coin = coins[at].clone();
        let label = match (variant, k) {
            (19, 1) => Some(ALPHA),
            (20, 0) => Some(ALPHA),
            (20, 1) => Some(BETA),
            (21, 0) => Some(ALPHA_CASE),
            (21, 1) => Some(ALPHA),
            (22, 1) => Some(MIXER),
            (23, 1) => Some(SCAM),
            (24, 1) => Some(ALPHA_LOW),
            // Past the payment that reaches 50.
            (27, 3) => Some(ALPHA),
            (28, 3) => Some(SCAM),
            (28, 4) => Some(ALPHA),
            (29, 2) => Some(ALPHA_CASE),
            (29, 3) => Some(BETA),
            _ => None,
        };
        // The seed goes past the first change only where nothing stops it before.
        put.extend(label.map(|l| (change.clone(), l)));
    }
    // The payment that ends the run gathers the change with three other coins, too many for a batch.
    if variant >= 30 {
        h += match variant {
            32 => 433,
            33 => 432,
            _ => 3,
        };
        let mut ins = vec![coin.clone()];
        for l in match variant {
            38 => [Some(ALPHA_CASE), Some(BETA), None],
            39 => [Some(MIXER), None, None],
            _ => [Some(ALPHA), None, None],
        } {
            let a = w.addr();
            ins.push(boundaries::pay_to(w, &a, 700_000, h - 1));
            put.extend(l.map(|l| (a, l)));
        }
        let mut left = ins.iter().map(|c| c.value).sum::<u64>() - 3_000;
        let mut outs = Vec::new();
        for i in 0..match variant {
            35 => 0,
            36 => 5,
            _ => 4,
        } {
            let a = w.addr();
            let v = 90_000 + if variant == 36 { 0 } else { i };
            left -= v;
            outs.push(out(&a, v));
        }
        let a = w.addr();
        outs.push(out(&a, left));
        w.make(&ins, outs, Some(h), |t| match variant {
            34 => t.version = 1,
            37 => t.inputs[1].signed_alone = Some(true),
            _ => {}
        });
    }
    let mut cfg = config(w, Direction::Forward);
    cfg.batch_runs = variant != 25;
    cfg.max_txs = if variant == 26 { 6 } else { 50 };
    labelled(w, "batches", Seed::Tx { txid: seed }, cfg, &put)
}

/// §3.4c: the coin the seed pays is spent on two people, and its change is gathered with a company's
/// coins at once or some payments later; one condition decides per variant.
fn homes(w: &mut World, turn: usize) -> Case {
    use ScriptType::{P2pkh, P2sh, P2tr, P2wpkh};
    let v = turn % 88;
    if v >= 68 {
        // First those a planted mistake hangs on: the default run reaches twelve.
        const ORDER: [usize; 20] = [
            0, 3, 4, 5, 7, 17, 19, 2, 1, 12, 11, 8, 6, 9, 10, 13, 14, 15, 16, 18,
        ];
        return rounds(w, ORDER[v - 68]);
    }
    let old = if turn.is_multiple_of(3) { P2sh } else { P2pkh };
    let mut h = 1_000;
    let mut put: Vec<(Address, Put)> = Vec::new();
    // A coin at a given address type, made by a payment of `n` blocks before.
    fn coin(
        w: &mut World,
        kind: ScriptType,
        value: u64,
        h: u64,
        tweak: impl FnOnce(&mut UtxoTx),
    ) -> Coin {
        let from = w.addr();
        let paid = pay_from(w, &from, value + 90_000, h - 2);
        let (a, b) = (w.addr(), w.addr());
        let to = OutSpec {
            script: kind,
            ..out(&a, value)
        };
        w.make(&[paid], vec![out(&b, 80_000), to], Some(h), tweak).1[1].clone()
    }
    fn pay_from(w: &mut World, a: &Address, value: u64, h: u64) -> Coin {
        boundaries::pay_to(w, a, value, h)
    }
    let start = boundaries::fed(w, 900_010_000, h - 3).1;
    let d = w.addr();
    let kind = if v == 1 { P2wpkh } else { old.clone() };
    let (seed, coins) = w.make(
        &[start],
        vec![OutSpec {
            script: kind,
            ..out(&d, 900_000_000)
        }],
        Some(h),
        |_| {},
    );
    let mut ins = vec![coins[0].clone()];
    let extra = match v {
        2 => 2,
        3 => 3,
        _ => 0,
    };
    for _ in 0..extra {
        let a = w.addr();
        ins.push(boundaries::pay_to(w, &a, 400_000, h));
    }
    if v == 4 {
        // Many coins, all of the one address.
        for _ in 0..4 {
            ins.push(boundaries::pay_to(w, &d, 400_000, h));
        }
    }
    if v == 5 {
        put.push((d.clone(), ALPHA_LOW));
    }
    // 50 to 57: everything goes into one new address, and the payment that spends that pays people.
    if (50..58).contains(&v) {
        if v == 51 {
            for _ in 0..4 {
                let a = w.addr();
                ins.push(boundaries::pay_to(w, &a, 400_000, h));
            }
        }
        h += 2;
        let n = w.addr();
        let to = OutSpec {
            script: if v == 52 { P2sh } else { P2wpkh },
            ..out(&n, ins.iter().map(|c| c.value).sum::<u64>() - 3_000)
        };
        let made = w.make(&ins, vec![to], Some(h), |t| {
            if v == 57 {
                t.version = 1;
            }
        });
        ins = vec![made.1[0].clone()];
        match v {
            53 => w.busy.push((n, (2, 1))),
            54 => {
                let a = w.addr();
                ins.push(boundaries::pay_to(w, &a, 400_000, h));
            }
            56 => h += 287,
            _ => {}
        }
    }
    // 58 to 67: the payment that spends the deposit pays few, and spends the change of one that paid many.
    let gathers = (58..68).contains(&v);
    if gathers {
        let made = match v {
            62 => h - 431,
            63 => h - 430,
            _ => h,
        };
        let kind = if v == 61 { P2wpkh } else { old.clone() };
        let mut paid = vec![coin(w, kind, 3_000_000, made - 3, |_| {})];
        if v == 65 {
            paid.push(coin(w, old.clone(), 3_000_000, made - 3, |_| {}));
        }
        let mut outs: Vec<OutSpec> = Vec::new();
        for _ in 0..if v == 60 { 3 } else { 4 } {
            let x = w.addr();
            outs.push(out(&x, 50_000));
        }
        let c = w.addr();
        outs.push(OutSpec {
            script: P2wpkh,
            ..out(&c, paid.iter().map(|c| c.value).sum::<u64>() - 400_000)
        });
        let (id, coins) = w.make(&paid, outs, Some(made), |t| {
            if v == 59 {
                t.version = 1;
            }
        });
        ins.extend(coins.last().cloned());
        match v {
            64 => w.busy.push((c, (2, 1))),
            66 => {
                for _ in 0..2 {
                    let a = w.addr();
                    ins.push(boundaries::pay_to(w, &a, 400_000, h));
                }
            }
            67 => {
                w.missing.insert(id);
            }
            _ => {}
        }
    }
    let steps = match v {
        6 | 7 | 13 | 41 | 42 | 50 | 58 => 1,
        8 => 12,
        9 => 13,
        10 | 46 => 11,
        43 => 10,
        _ => 0,
    };
    let mut own: Vec<Address> = Vec::new();
    let mut run: Vec<String> = Vec::new();
    for k in 0..=steps {
        h += 2;
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let (a, b) = (w.addr(), w.addr());
        // Of an old type, so that only the change is looked at.
        let old_out = |a: &Address, value| OutSpec {
            script: P2pkh,
            ..out(a, value)
        };
        let mut outs = vec![old_out(&a, 100_000 + k)];
        let change = w.addr();
        let script = match v {
            11 => P2sh,
            12 => P2tr,
            41 if k == 1 => P2tr,
            _ => P2wpkh,
        };
        let mut left = total - 100_000 - k - 150_000 - 2_000;
        // 48: it pays its own address, which is where its change is then.
        outs.push(match v {
            48 => old_out(&d, 150_000),
            _ => old_out(&b, 150_000),
        });
        // Five addresses paid, change included: the least that is asked. 49 pays four.
        for _ in 0..if v == 49 || v == 55 {
            1
        } else if gathers {
            0
        } else {
            2
        } {
            let x = w.addr();
            outs.push(old_out(&x, 40_000));
            left -= 40_000;
        }
        if v == 13 && k == 1 {
            outs = Vec::new();
        }
        let at = outs.len();
        if v == 14 {
            left -= 9_000_000;
        }
        outs.push(OutSpec {
            script,
            ..out(&change, left)
        });
        if v == 14 {
            let two = w.addr();
            outs.push(out(&two, 9_000_000));
        }
        // Many outputs that go nowhere of use, each a reading of its own.
        let side = match v {
            44 => 118,
            45 => 117,
            46 => 6,
            _ => 0,
        };
        for _ in 0..side {
            let x = w.addr();
            outs.push(out(&x, 60_000));
        }
        outs[at].value -= side * 60_000;
        if v == 47 {
            // A second company gathers another output, spent later but lower.
            let x = w.addr();
            outs.insert(0, out(&x, 5_000_000));
            outs[at + 1].value -= 5_000_000;
        }
        let at = if v == 47 { at + 1 } else { at };
        let (id, coins) = w.make(&ins, outs, Some(h), |_| {});
        for c in coins.iter().skip(at + 1).take(side as usize) {
            let x = w.addr();
            w.make(
                std::slice::from_ref(c),
                vec![out(&x, 50_000)],
                Some(h + 1),
                |t| t.version = 1,
            );
        }
        run.push(id);
        own.push(change);
        ins = vec![coins[at].clone()];
        if v == 14 {
            ins.push(coins[at + 1].clone());
        }
        if v == 47 {
            let (x, y) = (
                coin(w, old.clone(), 700_000, h, |_| {}),
                coin(w, P2wpkh, 800_000, h, |_| {}),
            );
            put.push((x.address.clone().expect("has one"), BETA));
            let to = [w.addr(), w.addr()];
            w.make(
                &[coins[0].clone(), x, y],
                vec![out(&to[0], 6_000_000), out(&to[1], 400_000)],
                Some(h + 9),
                |_| {},
            );
        }
    }
    let gap = match v {
        15 => 288,
        16 => 289,
        _ => 3,
    };
    let before = h;
    h += gap;
    // The company's coin, and one another customer's deposit left.
    let on = match v {
        17 => P2wpkh,
        _ => old,
    };
    let theirs = coin(w, on, 700_000, before - 4, |_| {});
    put.extend(theirs.address.clone().map(|a| {
        let l = match v {
            18 => ALPHA_LOW,
            19 => MIXER,
            20 => SCAM,
            21 => ALPHA_CASE,
            _ => ALPHA,
        };
        (a, l)
    }));
    ins.push(theirs);
    let others = match v {
        22 => 0,
        23 => 8,
        24 => 9,
        _ => 1,
    };
    for k in 0..others {
        let made = match v {
            25 => h - 432,
            26 => h - 433,
            _ => before - 3,
        };
        let kind = match v {
            11 | 27 => P2sh,
            12 | 41 => P2tr,
            _ => P2wpkh,
        };
        let c = coin(w, kind, 500_000, made, |t| match v {
            28 => t.version = 1,
            29 => t.locktime = 90,
            30 => t.inputs[0].sequence = u32::MAX - 2,
            // The ninth is not looked at.
            24 if k == 8 => t.version = 1,
            _ => {}
        });
        let payer = w.txs[&c.txid].inputs[0].address.clone().expect("has one");
        put.extend(match v {
            31 => Some((payer, BETA)),
            32 => Some((payer, ALPHA_LOW)),
            33 => c.address.clone().map(|a| (a, BETA)),
            34 => c.address.clone().map(|a| (a, ALPHA_CASE)),
            _ => None,
        });
        if v == 35 {
            w.missing.insert(c.txid.clone());
        }
        ins.push(c);
    }
    match v {
        36 | 7 => w.busy.push((own[0].clone(), (2, 1))),
        37 => w.fail.push(own[0].clone()),
        38 => put.push((own[0].clone(), BETA)),
        _ => {}
    }
    let left = ins.iter().map(|c| c.value).sum::<u64>() - 3_000;
    let to = [w.addr(), w.addr()];
    w.make(
        &ins,
        vec![out(&to[0], left - 333_333), out(&to[1], 333_333)],
        Some(h),
        |t| match v {
            39 => t.version = 1,
            40 => t.inputs[1].signed_alone = Some(true),
            42 => t.inputs[0].sequence = 7,
            _ => {}
        },
    );
    let mut cfg = config(w, Direction::Forward);
    cfg.change_home = v != 0 || turn % 100 == 0;
    cfg.max_txs = match v {
        43 => 3,
        44..=46 => 200,
        _ => 100,
    };
    labelled(w, "homes", Seed::Tx { txid: seed }, cfg, &put)
}

/// §3.4c "A round payment": the deposit is spent on one customer, a round amount, and the uneven rest
/// is gathered with a company's coin at once or some such payments later.
fn rounds(w: &mut World, v: usize) -> Case {
    use ScriptType::{P2pkh, P2sh};
    let old = |a: &Address, value| OutSpec {
        script: P2pkh,
        ..out(a, value)
    };
    let mut h = 1_000;
    let mut put: Vec<(Address, Put)> = Vec::new();
    let start = boundaries::fed(w, 900_010_000, h - 3).1;
    let d = w.addr();
    let (seed, coins) = w.make(&[start], vec![old(&d, 900_000_000)], Some(h), |_| {});
    let mut last = coins[0].clone();
    let mut paid: Option<Coin> = None;
    let steps = match v {
        1 | 12 | 19 => 1,
        2 => 5,
        3 => 6,
        _ => 0,
    };
    let mut own: Vec<Address> = Vec::new();
    for k in 0..=steps {
        h += 2;
        let (a, c) = (w.addr(), w.addr());
        let first = k == 0;
        let round = match v {
            4 if first => 7_050_000,
            // The next payment is of an uneven amount.
            19 if !first => 7_100_050,
            _ => 7_100_000,
        };
        let mut left = last.value - round - 4_000;
        left -= left % 1_000;
        left += match v {
            5 if first => 100,
            6 => 10,
            _ => 34,
        };
        let mut outs = vec![old(&c, left), old(if v == 16 { &d } else { &a }, round)];
        if v == 7 && first {
            outs[0].script = P2sh;
        }
        let at = if v == 1 {
            outs.swap(0, 1);
            1
        } else {
            0
        };
        let (_, coins) = w.make(&[last], outs, Some(h), |_| {});
        last = coins[at].clone();
        paid = Some(coins[1 - at].clone());
        own.push(c);
    }
    h += match v {
        8 => 289,
        9 => 288,
        _ => 3,
    };
    let (x, from) = (w.addr(), boundaries::fed(w, 800_000, h - 5).1);
    let to = OutSpec {
        script: if v == 14 { P2sh } else { P2pkh },
        ..out(&x, 700_000)
    };
    let theirs = w.make(&[from], vec![to], Some(h - 4), |_| {}).1[0].clone();
    let company = match v {
        13 => ALPHA_LOW,
        15 => MIXER,
        _ => ALPHA,
    };
    put.extend(theirs.address.clone().map(|a| (a, company)));
    match v {
        10 | 12 => w.busy.push((own[0].clone(), (2, 1))),
        11 => put.push((own[0].clone(), BETA)),
        _ => {}
    }
    let mut ins = vec![last, theirs];
    if v == 17 {
        ins.extend(paid);
    }
    let to = [w.addr(), w.addr()];
    let sum: u64 = ins.iter().map(|c| c.value).sum();
    w.make(
        &ins,
        vec![out(&to[0], sum - 333_333 - 3_000), out(&to[1], 333_333)],
        Some(h),
        |t| {
            if v == 18 {
                t.version = 1;
            }
        },
    );
    let mut cfg = config(w, Direction::Forward);
    cfg.change_home = true;
    cfg.max_txs = 100;
    labelled(w, "rounds", Seed::Tx { txid: seed }, cfg, &put)
}

/// §3.4c "The same fee rate": the deposit is spent on two addresses in uneven amounts, and the payment
/// that gathers one of them with a company's coin pays the same rate; one condition decides per variant.
fn rates(w: &mut World, turn: usize) -> Case {
    w.used.push("labels-rates");
    let v = turn % 13;
    let old = |a: &Address, value| OutSpec {
        script: ScriptType::P2pkh,
        ..out(a, value)
    };
    // Every payment here is of 200 virtual bytes.
    let (fee, gathers) = match v {
        1 => (398, 398),
        2 => (10_000, 9_700),
        6 => (10_000, 10_100),
        8 => (400, 400),
        _ => (10_000, 10_000),
    };
    let steps = match v {
        5 => 1,
        9 => 6,
        _ => 0,
    };
    let mut h = 1_000;
    let start = boundaries::fed(w, 900_010_000, h - 3).1;
    let d = w.addr();
    let (seed, coins) = w.make(&[start], vec![old(&d, 900_000_000)], Some(h), |_| {});
    let mut last = coins[0].clone();
    let mut paid = Vec::new();
    let mut own = Vec::new();
    for _ in 0..=steps {
        h += 2;
        let (a, c) = (w.addr(), w.addr());
        // A round amount that goes on, beside an uneven one that does not: the amount tells nothing.
        let rest = if v == 7 {
            800_000_000
        } else {
            850_000_017 - 10_000_000 * own.len() as u64
        };
        let rest = rest.min(last.value - 5_000_017 - fee);
        let outs = vec![old(&c, rest), old(&a, last.value - rest - fee)];
        let (_, coins) = w.make(&[last], outs, Some(h), |_| {});
        last = coins[0].clone();
        paid.push(coins[1].clone());
        own.push(c);
    }
    let mut put: Vec<(Address, Put)> = Vec::new();
    h += if v == 10 { 289 } else { 3 };
    let many = match v {
        4 => 100,
        11 => 99,
        _ => 1,
    };
    let mut ins = vec![last];
    for _ in 0..many {
        let x = w.addr();
        let fed = boundaries::fed(w, 800_000, h - 5).1;
        let theirs = w
            .make(&[fed], vec![old(&x, 700_000)], Some(h - 4), |_| {})
            .1;
        ins.push(theirs[0].clone());
        put.push((x, ALPHA));
    }
    let to = [w.addr(), w.addr()];
    let sum: u64 = ins.iter().map(|c| c.value).sum();
    let outs = vec![out(&to[0], sum - 333_333 - gathers), out(&to[1], 333_333)];
    w.make(&ins, outs, Some(h), |_| {});
    if v == 3 {
        let (x, coin) = (w.addr(), paid.remove(0));
        let outs = vec![old(&x, coin.value - fee)];
        w.make(&[coin], outs, Some(h), |_| {});
    }
    if v == 12 {
        w.busy.push((own[0].clone(), (2, 1)));
    }
    let mut cfg = config(w, Direction::Forward);
    cfg.change_home = true;
    cfg.max_txs = 100;
    labelled(w, "rates", Seed::Tx { txid: seed }, cfg, &put)
}

/// §3.3a "A busy address swept with others": five payments in, each paid out with coins of other
/// addresses, at an address said to be busy; one condition decides per variant.
fn busy_swept(w: &mut World, turn: usize) -> Case {
    w.used.push("labels-busy-swept");
    let v = [0, 5, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11][turn % 12];
    let (d, one, two) = (w.addr(), w.addr(), w.addr());
    let mut put: Vec<(Address, Put)> = Vec::new();
    let (mut h, mut seed) = (100u64, String::new());
    let rounds = if v == 7 { 2 } else { 5 };
    for k in 0..rounds {
        let s = w.addr();
        let c = boundaries::coin_at(w, &s, 90_000 + 10 * k as u64, h, true);
        let value = c.value - 1_000;
        let (r, rc) = w.make(&[c], vec![out(&d, value)], Some(h + 1), |_| {});
        let mut ins = vec![rc[0].clone()];
        // How many of the payments out spend the coin with others.
        let with = match v {
            2 => k < 3,
            3 => k < 4,
            _ => true,
        };
        for n in 0..if with { 2 } else { 0 } {
            let a = w.addr();
            ins.push(boundaries::coin_at(w, &a, 20_000, h + 1, true));
            match v {
                0..=3 | 7 => put.push((a, ALPHA)),
                5 if k == 0 && n == 0 => put.push((a, ALPHA)),
                9 => put.push((a, if k == 4 { BETA } else { ALPHA })),
                _ => {}
            }
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let to = if k < 2 || v == 6 && k == 2 {
            &one
        } else {
            &two
        };
        let mut outs = vec![out(to, total - 2_000)];
        if v == 1 && k == 2 {
            outs[0].value -= 10_000;
            outs.push(out(&d, 9_000));
        }
        w.make(&ins, outs, Some(h + 2), |_| {});
        (h, seed) = (h + 4, r);
    }
    match v {
        4..=6 | 11 => put.push((one.clone(), ALPHA)),
        8 => put.push((one.clone(), BETA_MEDIUM)),
        10 => put.extend([(one.clone(), ALPHA), (two.clone(), BETA)]),
        _ => {}
    }
    let spent = if v % 2 == 0 { 500 } else { 100 };
    w.busy.push((d.clone(), (1_000, spent)));
    let mut cfg = boundaries::config(Direction::Forward);
    cfg.check_addresses = true;
    labelled(w, "busy-swept", Seed::Tx { txid: seed }, cfg, &put)
}

// ---- labels strewn over a random graph ----

fn random_put(r: &mut Rng) -> Put {
    let entity = r.pick(&["Alpha", "ALPHA", "Beta Pay", "Gamma", ""]);
    let level = r.pick(&[Low, Medium, High, High, Certain]);
    match r.below(12) {
        0..=5 => (entity, Exchange, level),
        // One without a name names no CoinJoin (`reference_findings.rs` has that case).
        6 => (
            if entity.is_empty() { "Delta" } else { entity },
            Mixer,
            level,
        ),
        7 => (entity, EntityCategory::Bridge, level),
        8 => ("Pretender", r.pick(&[Scam, EntityCategory::Hack]), level),
        9 => (COMPANY.0, Sanctioned, Certain),
        10 => PERSON,
        _ => (
            "Someone",
            r.pick(&[EntityCategory::Individual, EntityCategory::Forfeiture]),
            level,
        ),
    }
}

/// Of Alpha's addresses every fourth or so is its account at another company.
fn now_and_then(a: &Address, l: Put) -> Put {
    let account =
        l.0 == ALPHA.0 && l.1 == ALPHA.1 && a.as_str().bytes().last().is_some_and(|b| b % 4 == 0);
    if account { ACCOUNT } else { l }
}

fn strew(r: &mut Rng, c: &mut Case) {
    let pct = r.pick(&[2u64, 8, 20]);
    for t in c.txs.values() {
        let ins = t.inputs.iter().filter_map(|i| i.address.as_ref());
        let outs = t.outputs.iter().filter_map(|o| o.address.as_ref());
        // Some transactions with one wallet's label on several inputs.
        let one = (t.inputs.len() > 1 && r.chance(25)).then(|| random_put(r));
        let share = r.pick(&[5u64, 20, 55]);
        for a in ins {
            if let Some(l) = one
                && r.chance(share)
            {
                c.labels.insert(a.clone(), label(a, now_and_then(a, l)));
            }
        }
        for a in outs {
            if r.chance(pct) && !c.labels.contains_key(a) {
                let l = now_and_then(a, random_put(r));
                c.labels.insert(a.clone(), label(a, l));
            }
        }
    }
    if c.labels.is_empty()
        && let Some(a) = c
            .txs
            .values()
            .find_map(|t| t.outputs.iter().find_map(|o| o.address.clone()))
    {
        c.labels.insert(a.clone(), label(&a, ALPHA));
    }
}
