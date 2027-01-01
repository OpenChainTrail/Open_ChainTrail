//! Synthetic graphs built so that one rule's boundary decides (ADR-0035 A.8): each mode puts the deciding value exactly at a boundary, just below it and just
//! above it, where the trace reaches it with nothing else deciding first. A mutation of the
//! reference at each boundary (`rules.rs`) must then be caught by a comparison difference, and
//! the reference counts the cases where the boundary decided (`reference.rs`).
//!
//! The settings are fixed per mode (no activity, as-of or continuation drawn), so the case
//! reaches the transaction under test. `turn` (how many times the mode came before) picks the
//! variant where every variant must come often, so each boundary is decisive in a set number
//! of cases rather than by chance.

use super::*;

/// How many modes [`case`] has.
pub const MODES: usize = 14;

pub fn case(mode: usize, turn: usize, w: &mut World) -> Case {
    match mode {
        0 => dormancy(w),
        1 => postmix(w, turn),
        2 => regather(w, turn),
        3 => wabisabi(w),
        4 => whirlpool_or_chip(w),
        5 => generic(w),
        6 => change(w, turn),
        7 => close(w, turn),
        8 => batch_or_mining(w),
        9 => start(w, turn),
        10 => samourai(w),
        11 => repeats(w, turn),
        12 => deposit(w, turn),
        _ => one_address(w, turn),
    }
}

const DAY: u64 = 86_400;

pub(super) fn config(direction: Direction) -> TraceConfig {
    TraceConfig {
        direction,
        max_hops: 4,
        max_txs: 50,
        min_amount: Some(1),
        check_addresses: false,
        stop_confidence: Confidence::Medium,
        seed_share: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
        max_chain_steps: None,
        change_card: false,
        batch_runs: false,
        change_home: false,
        past_start: false,
    }
}

/// Settings varied a little where the mode does not depend on them.
fn config_varied(w: &mut World, direction: Direction) -> TraceConfig {
    let mut c = config(direction);
    c.max_hops = w.rng.pick(&[2, 3, 4, 8]);
    c.min_amount = if w.rng.chance(50) { Some(1) } else { None };
    c.check_addresses = w.rng.chance(30);
    c
}

/// A case with exactly these settings (no activity, as-of or continuation drawn).
pub(super) fn fixed(w: &mut World, name: &str, seed: Seed, config: TraceConfig) -> Case {
    let mut case = Case {
        name: format!("boundary-{name}-{}", w.used.join(",")),
        seed,
        config,
        txs: std::mem::take(&mut w.txs),
        summaries: HashMap::new(),
        failing: Vec::new(),
        replay: None,
        labels: BTreeMap::new(),
    };
    for (a, counts) in std::mem::take(&mut w.busy) {
        case.summaries.insert(a, counts);
    }
    case.failing = std::mem::take(&mut w.fail);
    let no_history = std::mem::take(&mut w.no_history);
    if !w.missing.is_empty() || !no_history.is_empty() {
        let mut rec = recording(&case.txs, &case.summaries, &case.failing);
        for m in &w.missing {
            rec.txs.remove(m);
        }
        for a in &no_history {
            rec.histories.remove(a.as_str());
        }
        case.replay = Some(rec);
    }
    case
}

pub(super) fn set_time(w: &mut World, txid: &str, time: u64) {
    if let Some(t) = w.txs.get_mut(txid)
        && let Some(b) = &mut t.block
    {
        b.time = time;
    }
}

/// A coin of `value` at `a`: newly mined, or paid by a transaction spending a newly mined coin
/// at another address.
pub(super) fn coin_at(w: &mut World, a: &Address, value: u64, h: u64, mined: bool) -> Coin {
    if mined {
        let (_, c) = w.coinbase(vec![out(a, value)], h.max(2));
        return c[0].clone();
    }
    let cb = w.source(value + 3_000, h.saturating_sub(1).max(2), Src::Coinbase);
    let (_, c) = w.make(&[cb], vec![out(a, value)], Some(h.max(3)), |_| {});
    c[0].clone()
}

/// The seed S of a forward trace and the coin X it pays (at a fresh address): S spends a coin
/// at another address, so from the whole S the coin X is not exempt.
pub(super) fn fed(w: &mut World, value: u64, h: u64) -> (String, Coin) {
    let cb = w.source(value + 4_000, h.saturating_sub(2).max(2), Src::Coinbase);
    let a = w.addr();
    let (s, c) = w.make(
        &[cb],
        vec![out(&a, value)],
        Some(h.saturating_sub(1).max(3)),
        |_| {},
    );
    (s, c[0].clone())
}

/// A transaction D spending `c` alone, one output: the seed of a backward trace that reaches
/// `c`'s transaction at hop 1.
pub(super) fn spend_alone(w: &mut World, c: &Coin, h: u64) -> String {
    let a = w.addr();
    let v = c.value - c.value / 100;
    w.make(std::slice::from_ref(c), vec![out(&a, v)], Some(h), |_| {})
        .0
}

/// Forward from the whole `seed`, or backward from a transaction spending `c` (whole, or its
/// output).
fn either_way(w: &mut World, name: &str, seed: String, c: &Coin, h: u64, cfg: TraceConfig) -> Case {
    let mut cfg = cfg;
    if w.rng.chance(50) {
        cfg.direction = Direction::Forward;
        fixed(w, name, Seed::Tx { txid: seed }, cfg)
    } else {
        cfg.direction = Direction::Backward;
        let d = spend_alone(w, c, h + 1);
        let s = if w.rng.chance(50) {
            Seed::Tx { txid: d }
        } else {
            Seed::Output { txid: d, vout: 0 }
        };
        fixed(w, name, s, cfg)
    }
}

/// `n` values that are no standard denomination (§3.3), distinct, around `around`.
fn odd_values(w: &mut World, n: usize, around: u64) -> Vec<u64> {
    (0..n)
        .map(|k| around + 3 + 2 * w.rng.below(around / 4) + 7 * k as u64)
        .map(|v| {
            if crate::rules::standard_denomination(v) {
                v + 2
            } else {
                v
            }
        })
        .collect()
}

/// A generic CoinJoin (§3.3, kind 4) paying `values.len()` equal outputs of `e` to fresh
/// addresses, from as many inputs at fresh addresses: no change, no fee output.
fn coinjoin_of(w: &mut World, e: u64, n: usize, h: u64) -> (String, Vec<Coin>) {
    let ins: Vec<Coin> = (0..n)
        .map(|_| w.source(e + 2_000, h.saturating_sub(1).max(2), Src::Funded))
        .collect();
    let outs: Vec<OutSpec> = (0..n)
        .map(|_| {
            let a = w.addr();
            out(&a, e)
        })
        .collect();
    w.make(&ins, outs, Some(h), |_| {})
}

/// A Whirlpool Tx0 (pool 0.01 BTC, premix 1,048,576 sats, a standard denomination) that also
/// meets the generic CoinJoin rule: `n` premix outputs (at least 3) from `n` inputs at fresh
/// addresses, a coordinator fee, change, one OP_RETURN.
fn tx0_coinjoin(w: &mut World, n: usize, h: u64) -> (String, Vec<Coin>) {
    let premix = 1_048_576u64;
    let ins: Vec<Coin> = (0..n)
        .map(|_| w.source(premix + 20_000, h.saturating_sub(1).max(2), Src::Funded))
        .collect();
    let mut outs: Vec<OutSpec> = (0..n)
        .map(|_| {
            let a = w.addr();
            out(&a, premix)
        })
        .collect();
    let (fa, ca) = (w.addr(), w.addr());
    outs.push(out(&fa, 50_000));
    outs.push(out(&ca, n as u64 * 20_000 - 50_000 - 1_500));
    outs.push(OutSpec {
        address: None,
        value: 0,
        script: ScriptType::OpReturn,
    });
    w.make(&ins, outs, Some(h), |_| {})
}

// ---- §3.3a one-owner rules ----

/// A consolidation of the outputs of `samples` (and `extra` coins), one output, at `hc`.
fn consolidate(w: &mut World, coins: Vec<Coin>, hc: u64, outs: Vec<OutSpec>) -> (String, Coin) {
    let mut ins = coins;
    let n = ins.len();
    for i in 0..n {
        let j = w.rng.below(n as u64) as usize;
        ins.swap(i, j);
    }
    let (id, c) = w.make(&ins, outs, Some(hc), |_| {});
    (id, c[0].clone())
}

fn one_output(w: &mut World, coins: &[Coin]) -> Vec<OutSpec> {
    let total: u64 = coins.iter().map(|c| c.value).sum();
    let a = w.addr();
    vec![out(&a, total - total / 200)]
}

/// Dormancy (§3.3a): samples of mixed age (exactly 90 days, a second or a block either side,
/// 91 days, fresh, old, unconfirmed) and mixed origin (paid, newly mined, out of a CoinJoin),
/// so the 90-day boundary and "more than half" decide.
fn dormancy(w: &mut World) -> Case {
    w.used.push("dormancy");
    let hc = w.rng.range(30_000, 60_000);
    let tc = block_time(hc);
    let n = w.rng.weighted(&[(2usize, 15), (3, 15), (4, 30), (5, 40)]);
    let per = 52usize.div_ceil(n) + w.rng.below(3) as usize;
    let mut coins = Vec::new();
    let mut seeds = Vec::new();
    for _ in 0..n {
        // The age in seconds, or none for an unconfirmed sample.
        let age: Option<u64> = match w.rng.weighted(&[
            (0u8, 22),
            (1, 10),
            (2, 6),
            (3, 6),
            (4, 14),
            (5, 22),
            (6, 10),
            (7, 10),
        ]) {
            0 => Some(90 * DAY),
            1 => Some(90 * DAY + 600),
            2 => Some(91 * DAY - 1),
            3 => Some(90 * DAY - 1),
            4 => Some(91 * DAY),
            5 => Some(w.rng.range(1, 40) * DAY),
            6 => Some(w.rng.range(200, 900) * DAY),
            _ => None,
        };
        let h = age.map(|a| hc.saturating_sub(a / 600 + 1).max(5));
        let origin = w.rng.weighted(&[(0u8, 60), (1, 25), (2, 15)]);
        let (id, outs) = match origin {
            // Out of a CoinJoin (equal outputs, a value no standard denomination).
            2 => {
                let e = odd_values(w, 1, 900_000)[0];
                let ins: Vec<Coin> = (0..per)
                    .map(|_| w.source(e + 2_000, h.unwrap_or(hc).saturating_sub(1), Src::Funded))
                    .collect();
                let outs: Vec<OutSpec> = (0..per)
                    .map(|_| {
                        let a = w.addr();
                        out(&a, e)
                    })
                    .collect();
                w.make(&ins, outs, h, |_| {})
            }
            _ => {
                let values = odd_values(w, per, 1_000_000);
                let outs: Vec<OutSpec> = values
                    .iter()
                    .map(|&v| {
                        let a = w.addr();
                        out(&a, v)
                    })
                    .collect();
                match (origin, h) {
                    (1, Some(h)) => w.coinbase(outs, h),
                    _ => {
                        let total: u64 = values.iter().sum();
                        let hs = h.unwrap_or(hc).saturating_sub(1);
                        let src = w.source(total + 5_000, hs, Src::Coinbase);
                        w.make(&[src], outs, h, |_| {})
                    }
                }
            }
        };
        if let Some(a) = age {
            set_time(w, &id, tc - a);
        }
        seeds.push(id);
        coins.extend(outs);
    }
    let outs = one_output(w, &coins);
    let (_, c) = consolidate(w, coins, hc, outs);
    let mut cfg = config(Direction::Forward);
    cfg.min_amount = if w.rng.chance(50) { Some(1) } else { None };
    let seed = seeds[0].clone();
    either_way(w, "dormancy", seed, &c, hc, cfg)
}

/// Post-mix (§3.3a): every input at a standard denomination; the samples are CoinJoins, Tx0s
/// that meet a CoinJoin rule, paid or newly mined coins in proportions around 60%, or one
/// CoinJoin alone (one sample read).
fn postmix(w: &mut World, turn: usize) -> Case {
    w.used.push("post-mix");
    let hc = w.rng.range(30_000, 60_000);
    let medium = w.rng.chance(30);
    let target = if medium { 52 } else { 22 };
    let mut coins = Vec::new();
    let mut seeds = Vec::new();
    if turn % 4 == 1 {
        // One sample: a CoinJoin whose equal outputs are all the inputs.
        let e = w
            .rng
            .pick(&[100_000u64, 200_000, 500_000, 1_000_000, 2_000_000]);
        let n = target + w.rng.below(6) as usize;
        let hj = hc - w.rng.range(1, 20);
        let (id, outs) = coinjoin_of(w, e, n, hj);
        seeds.push(id);
        coins.extend(outs);
    } else {
        // In turn: exactly 60% (3 CoinJoins of 5 samples); under 60% unless the Tx0s count;
        // drawn.
        let (k, cj, tx0) = match turn % 4 {
            0 => (5, 3, w.rng.range(0, 2) as usize),
            2 => w.rng.pick(&[
                (5usize, 2usize, 1usize),
                (5, 2, 2),
                (4, 2, 1),
                (3, 1, 1),
                (2, 1, 1),
            ]),
            _ => {
                let k = w.rng.weighted(&[(2usize, 15), (3, 20), (4, 25), (5, 40)]);
                let cj = w.rng.range(0, k as u64) as usize;
                (k, cj, (w.rng.range(0, (k - cj) as u64) as usize).min(2))
            }
        };
        let per = target.div_ceil(k).max(3);
        for j in 0..k {
            let h = hc - w.rng.range(1, 30);
            let (id, outs) = if j < cj {
                let e = w.rng.pick(&[100_000u64, 200_000, 500_000, 1_000_000]);
                coinjoin_of(w, e, per, h)
            } else if j < cj + tx0 {
                let (id, outs) = tx0_coinjoin(w, per, h);
                let premix: Vec<Coin> = outs.into_iter().filter(|c| c.value == 1_048_576).collect();
                (id, premix)
            } else {
                let values: Vec<u64> = (0..per)
                    .map(|_| w.rng.pick(&[100_000u64, 200_000, 500_000, 1_000_000]))
                    .collect();
                let outs: Vec<OutSpec> = values
                    .iter()
                    .map(|&v| {
                        let a = w.addr();
                        out(&a, v)
                    })
                    .collect();
                if w.rng.chance(30) {
                    w.coinbase(outs, h)
                } else {
                    let total: u64 = values.iter().sum();
                    let src = w.source(total + 5_000, h - 1, Src::Coinbase);
                    w.make(&[src], outs, Some(h), |_| {})
                }
            };
            seeds.push(id);
            coins.extend(outs);
        }
    }
    let outs = one_output(w, &coins);
    let (_, c) = consolidate(w, coins, hc, outs);
    let mut cfg = config(Direction::Forward);
    cfg.stop_confidence = if medium {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    let i = w.rng.below(seeds.len() as u64) as usize;
    let seed = seeds[i].clone();
    either_way(w, "post-mix", seed, &c, hc, cfg)
}

/// Regathering (§3.3a): a chosen amount plus change; 3 to 5 sampled transactions of which 2,
/// 3, 4 or all are funded by one address, which is sometimes also one of the consolidation's
/// own input addresses.
fn regather(w: &mut World, turn: usize) -> Case {
    w.used.push("regathering");
    let hc = w.rng.range(30_000, 60_000);
    // In turn: 2 funded of 3 (at least 3 decides), 3 funded of 3 to 5 (at least 3 against 4
    // decides), then drawn (the consolidation's own address now and then).
    let (own, k, funded) = match turn % 3 {
        0 => (false, 3, 2),
        1 => (false, w.rng.range(3, 5) as usize, 3),
        _ => {
            let own = w.rng.chance(40);
            let k = if own {
                5
            } else {
                w.rng.weighted(&[(3usize, 30), (4, 30), (5, 40)])
            };
            let f = w.rng.weighted(&[(2usize, 30), (3, 40), (4, 20), (5, 10)]);
            (own, k, f.min(k))
        }
    };
    let medium = w.rng.chance(30);
    let per = (if medium { 52usize } else { 22 }).div_ceil(k);
    let f = w.addr();
    let mut coins = Vec::new();
    let mut seeds = Vec::new();
    for j in 0..k {
        let h = hc - w.rng.range(2, 40);
        let mut ins = Vec::new();
        let values = odd_values(w, per, 1_500_000);
        let total: u64 = values.iter().sum();
        if j < funded {
            let mined = w.rng.chance(50);
            ins.push(coin_at(w, &f, total + 6_000, h - 1, mined));
        } else {
            let g = w.addr();
            ins.push(coin_at(w, &g, total + 6_000, h - 1, true));
        }
        if w.rng.chance(20) {
            // A second funder of this transaction.
            let g = w.addr();
            ins.push(coin_at(w, &g, 10_000, h - 1, true));
        }
        let outs: Vec<OutSpec> = values
            .iter()
            .map(|&v| {
                let a = w.addr();
                out(&a, v)
            })
            .collect();
        let (id, c) = w.make(&ins, outs, Some(h), |_| {});
        seeds.push(id);
        coins.extend(c);
    }
    if own {
        // The funder spends a coin of its own in the consolidation: not a funder then.
        coins.push(coin_at(w, &f, 20_000, hc - 3, true));
    }
    let total: u64 = coins.iter().map(|c| c.value).sum();
    let avail = total - total / 300;
    let chosen = (avail / 2 / 1_000_000).max(1) * 1_000_000;
    let mut rest = avail - chosen;
    if rest.is_multiple_of(1_000_000) {
        rest -= 1;
    }
    let (a, b) = (w.addr(), w.addr());
    let outs = if w.rng.chance(50) {
        vec![out(&a, chosen), out(&b, rest)]
    } else {
        vec![out(&b, rest), out(&a, chosen)]
    };
    let (cons, c) = consolidate(w, coins, hc, outs);
    let c = if w.rng.chance(50) {
        c
    } else {
        let t = &w.txs[&cons];
        let o = &t.outputs[1];
        Coin {
            txid: cons.clone(),
            vout: 1,
            address: o.address.clone(),
            value: o.value,
            script: o.script_type.clone(),
            height: Some(hc),
        }
    };
    let mut cfg = config(Direction::Forward);
    cfg.stop_confidence = if medium {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    if own {
        // Forward from a sample, the funder is a start address and the consolidation is at
        // the start: backward only.
        cfg.direction = Direction::Backward;
        let d = spend_alone(w, &c, hc + 1);
        return fixed(w, "regathering", Seed::Tx { txid: d }, cfg);
    }
    let seed = seeds[0].clone();
    either_way(w, "regathering", seed, &c, hc, cfg)
}

// ---- §3.3 CoinJoin kinds ----

/// Forward into `tx` from `seed` (whole), or backward from its output `k` (that output as the
/// seed, or a transaction spending it).
fn into_or_out_of(
    w: &mut World,
    name: &str,
    seed: String,
    tx: &str,
    h: u64,
    cfg: TraceConfig,
) -> Case {
    let mut cfg = cfg;
    if w.rng.chance(50) {
        cfg.direction = Direction::Forward;
        return fixed(w, name, Seed::Tx { txid: seed }, cfg);
    }
    cfg.direction = Direction::Backward;
    let t = w.txs[tx].clone();
    let outs: Vec<&TxOutput> = t
        .outputs
        .iter()
        .filter(|o| o.script_type != ScriptType::OpReturn && o.value > 0)
        .collect();
    let o = outs[w.rng.below(outs.len() as u64) as usize];
    if w.rng.chance(50) {
        let s = Seed::Output {
            txid: tx.to_string(),
            vout: o.index,
        };
        return fixed(w, name, s, cfg);
    }
    let c = Coin {
        txid: tx.to_string(),
        vout: o.index,
        address: o.address.clone(),
        value: o.value,
        script: o.script_type.clone(),
        height: Some(h),
    };
    let d = spend_alone(w, &c, h + 1);
    fixed(w, name, Seed::Tx { txid: d }, cfg)
}

/// WabiSabi (§3.3): 24, 25 or 26 distinct input addresses; outputs to distinct places at
/// exactly 90%, just under or all.
fn wabisabi(w: &mut World) -> Case {
    w.used.push("wabisabi");
    let h = w.rng.range(20_000, 60_000);
    let n_in = w.rng.range(50, 56) as usize;
    let n_out = w.rng.pick(&[50usize, 60, 70, 53]);
    let din = w
        .rng
        .weighted(&[(24usize, 25), (25, 35), (26, 20), (40, 20)]);
    let places = match w.rng.below(4) {
        0 | 1 => n_out * 9 / 10,
        2 => n_out * 9 / 10 - 1,
        _ => n_out,
    };
    let addrs: Vec<Address> = (0..din).map(|_| w.addr()).collect();
    let (seed, x) = {
        let cb = w.source(3_000_000, h - 3, Src::Coinbase);
        w.make(&[cb], vec![out(&addrs[0], 2_990_000)], Some(h - 2), |_| {})
    };
    let mut ins = vec![x[0].clone()];
    for i in 1..n_in {
        let a = addrs[if i < din {
            i
        } else {
            w.rng.below(din as u64) as usize
        }]
        .clone();
        let v = w.rng.range(300_000, 3_000_000);
        ins.push(coin_at(w, &a, v, h - 1, true));
    }
    let total: u64 = ins.iter().map(|c| c.value).sum();
    let denoms = [
        5_000u64, 8_192, 10_000, 16_384, 19_683, 20_000, 50_000, 100_000, 131_072, 200_000,
        262_144, 500_000,
    ];
    let std_share = w.rng.range(55, 90);
    let mut values: Vec<u64> = (0..n_out - 1)
        .map(|i| {
            if (i as u64 * 100) < std_share * n_out as u64 {
                w.rng.pick(&denoms)
            } else {
                w.rng.range(6_000, 400_000) | 1
            }
        })
        .collect();
    let used: u64 = values.iter().sum();
    values.push((total - total / 100).saturating_sub(used).max(1));
    let out_addrs: Vec<Address> = (0..places).map(|_| w.addr()).collect();
    let outs: Vec<OutSpec> = values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let a = if i < places {
                out_addrs[i].clone()
            } else {
                out_addrs[w.rng.below(places as u64) as usize].clone()
            };
            out(&a, v)
        })
        .collect();
    let (ws, _) = w.make(&ins, outs, Some(h), |_| {});
    let mut cfg = config(Direction::Forward);
    cfg.max_hops = 2;
    into_or_out_of(w, "wabisabi", seed, &ws, h, cfg)
}

/// Whirlpool-style rounds with every output at its own place, one place repeated, or an
/// output without an address; chip splits with no, one or two other outputs, at, under or
/// over a tenth of the chip.
fn whirlpool_or_chip(w: &mut World) -> Case {
    let h = w.rng.range(20_000, 60_000);
    if w.rng.chance(50) {
        w.used.push("whirlpool");
        let n = w.rng.range(5, 8) as usize;
        let e = 1_000_000 + 2 * w.rng.below(200_000) + 1;
        let (seed, x) = fed(w, e + 1_500, h - 1);
        let mut ins = vec![x];
        for _ in 1..n {
            let v = e + w.rng.range(500, 2_000);
            ins.push(w.source(v, h - 2, Src::Funded));
        }
        let mut outs: Vec<OutSpec> = (0..n)
            .map(|_| {
                let a = w.addr();
                out(&a, e)
            })
            .collect();
        match w.rng.below(10) {
            0..=3 => {
                let i = w.rng.range(1, n as u64 - 1) as usize;
                outs[i].address = outs[0].address.clone();
            }
            4 | 5 => {
                outs[n - 1].address = None;
                outs[n - 1].script = ScriptType::P2pk;
            }
            _ => {}
        }
        let (t, _) = w.make(&ins, outs, Some(h), |_| {});
        let cfg = config_varied(w, Direction::Forward);
        return into_or_out_of(w, "whirlpool", seed, &t, h, cfg);
    }
    w.used.push("chip");
    let k = w.rng.range(0, 6);
    let e = 100_000u64 << k;
    let n_e = w.rng.range(5, 9) as usize;
    let tenth = e / 10;
    let others: Vec<u64> = match w.rng.below(8) {
        0 => vec![],
        1 => vec![w.rng.range(1, tenth - 1)],
        2 | 3 => vec![w.rng.range(1, tenth - 1), w.rng.range(1, tenth - 1)],
        4 | 5 => vec![tenth],
        6 => vec![tenth - 1],
        _ => vec![tenth + 1],
    };
    let need = e * n_e as u64 + others.iter().sum::<u64>() + 3_000;
    let (seed, x) = fed(w, need - 20_000, h - 1);
    let y = w.source(20_000, h - 2, Src::Funded);
    let mut outs: Vec<OutSpec> = (0..n_e)
        .map(|_| {
            let a = w.addr();
            out(&a, e)
        })
        .collect();
    for v in others {
        let a = w.addr();
        outs.push(out(&a, v));
    }
    let (t, _) = w.make(&[x, y], outs, Some(h), |_| {});
    let cfg = config_varied(w, Direction::Forward);
    into_or_out_of(w, "chip", seed, &t, h, cfg)
}

/// Generic rounds with 6 × equal outputs inputs, one fewer or one more; and change matching
/// where an input with two matches also matches another input's only one.
fn generic(w: &mut World) -> Case {
    let h = w.rng.range(20_000, 60_000);
    if w.rng.chance(50) {
        w.used.push("generic-inputs");
        let q = w.rng.pick(&[3usize, 3, 4]);
        let n_in = (6 * q as i64 + w.rng.pick(&[-1i64, 0, 0, 1])) as usize;
        let e = 3_000_000 + 2 * w.rng.below(100_000) + 1;
        let each = q as u64 * e * 12 / 10 / n_in as u64;
        let (seed, x) = fed(w, each, h - 1);
        let addrs: Vec<Address> = (0..w.rng.range(2, 4)).map(|_| w.addr()).collect();
        let mut ins = vec![x];
        for _ in 1..n_in {
            let a = addrs[w.rng.below(addrs.len() as u64) as usize].clone();
            let v = each + w.rng.below(1_000);
            ins.push(coin_at(w, &a, v, h - 2, false));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let mut outs: Vec<OutSpec> = (0..q)
            .map(|_| {
                let a = w.addr();
                out(&a, e)
            })
            .collect();
        let ca = w.addr();
        outs.push(out(&ca, total - q as u64 * e - 2_500));
        let (t, _) = w.make(&ins, outs, Some(h), |_| {});
        let cfg = config_varied(w, Direction::Forward);
        return into_or_out_of(w, "generic-inputs", seed, &t, h, cfg);
    }
    if w.rng.chance(40) {
        return change_over_input(w, h);
    }
    w.used.push("coinjoin-change-shared");
    // e = 1,000,000: tolerance 10,000. A's only match is O1; B's matches are O1 and O2 when
    // its offset is at most the tolerance; C is paired with O3.
    let e = 1_000_000u64;
    let tol = 10_000u64;
    // O2 is B's other match (exactly the tolerance away), out of A's reach; D (under e)
    // matches nothing and pays the fee.
    let c_a = 400_000 + 2 * w.rng.below(50_000) + 1;
    let off = w.rng.pick(&[tol / 2, tol, tol + 1, 7_500, 1]);
    let c_c = 800_000 + 2 * w.rng.below(50_000) + 1;
    let (seed, x) = fed(w, e + c_a, h - 1);
    let b = w.source(e + c_a + off, h - 2, Src::Funded);
    let c = w.source(e + c_c, h - 2, Src::Funded);
    let d = w.source(50_000, h - 2, Src::Funded);
    let mut outs: Vec<OutSpec> = (0..3)
        .map(|_| {
            let a = w.addr();
            out(&a, e)
        })
        .collect();
    let (o1, o2, o3) = (w.addr(), w.addr(), w.addr());
    outs.push(out(&o1, c_a));
    outs.push(out(&o2, c_a + off + tol));
    outs.push(out(&o3, c_c - tol / 2));
    let n = outs.len();
    for i in 0..n {
        let j = w.rng.below(n as u64) as usize;
        outs.swap(i, j);
    }
    let (t, _) = w.make(&[x, b, c, d], outs, Some(h), |_| {});
    let mut cfg = config_varied(w, Direction::Forward);
    cfg.min_amount = Some(1);
    if w.rng.chance(50) {
        cfg.direction = Direction::Backward;
        let tx = w.txs[&t].clone();
        let o = tx.outputs.iter().find(|o| o.value == c_a).unwrap();
        return fixed(
            w,
            "coinjoin-change-shared",
            Seed::Output {
                txid: t,
                vout: o.index,
            },
            cfg,
        );
    }
    into_or_out_of(w, "coinjoin-change-shared", seed, &t, h, cfg)
}

/// Whose coins a round's inputs are (§3.3: the Whirlpool-style, chip-split and generic kinds
/// need "inputs from 2+ addresses").
#[derive(Clone, Copy, PartialEq)]
enum Owners {
    /// Every input at the seed coin's address: one wallet paying equal amounts, no mix.
    One,
    /// Every input there but the last, which is at another address: 2, the fewest a mix has.
    Two,
    /// Every input at an address of its own.
    Each,
}

/// The address of the `k`-th input (counted from 1, after the seed coin's at `first`).
fn owner(w: &mut World, owners: Owners, first: &Address, k: usize, n: usize) -> Address {
    match owners {
        Owners::One => first.clone(),
        Owners::Two if k + 1 < n => first.clone(),
        _ => w.addr(),
    }
}

/// Equal-output rounds of each kind that needs 2 input addresses (Whirlpool-style, chip
/// split, generic; `turn` picks the kind), with every other rule of the kind met, the inputs
/// from one address, from two, or each from its own: with one, the 2-address condition alone
/// decides that the round is no CoinJoin. Ordinary payments the generator's templates make
/// never have equal outputs from one address, so without this mode deleting the condition
/// from the engine and the reference alike was caught by no comparison.
fn one_address(w: &mut World, turn: usize) -> Case {
    let h = w.rng.range(20_000, 60_000);
    let owners = w
        .rng
        .weighted(&[(Owners::One, 50), (Owners::Two, 25), (Owners::Each, 25)]);
    let (name, seed, t) = match turn % 3 {
        0 => {
            // Whirlpool-style: n inputs, n outputs of one odd value at their own addresses.
            let n = w.rng.range(5, 8) as usize;
            let e = 1_000_000 + 2 * w.rng.below(200_000) + 1;
            let (seed, x) = fed(w, e + 1_500, h - 1);
            let first = x.address.clone().expect("a fed coin has an address");
            let mut ins = vec![x];
            for k in 1..n {
                let a = owner(w, owners, &first, k, n);
                let v = e + w.rng.range(500, 2_000);
                ins.push(coin_at(w, &a, v, h - 2, false));
            }
            let outs: Vec<OutSpec> = (0..n)
                .map(|_| {
                    let a = w.addr();
                    out(&a, e)
                })
                .collect();
            let (t, _) = w.make(&ins, outs, Some(h), |_| {});
            ("one-address-whirlpool", seed, t)
        }
        1 => {
            // Chip split: 5 to 8 chips of 2^k × 0.001 BTC, no other output or one under a
            // tenth of a chip.
            let e = 100_000u64 << w.rng.range(0, 6);
            let n_e = w.rng.range(5, 9) as usize;
            let others: Vec<u64> = if w.rng.chance(50) {
                vec![]
            } else {
                vec![w.rng.range(1, e / 10 - 1)]
            };
            let extra = w.rng.range(1, 4) as usize;
            let need = e * n_e as u64 + others.iter().sum::<u64>() + 3_000;
            let (seed, x) = fed(w, need - 20_000 * extra as u64, h - 1);
            let first = x.address.clone().expect("a fed coin has an address");
            let mut ins = vec![x];
            for k in 1..=extra {
                let a = owner(w, owners, &first, k, extra + 1);
                ins.push(coin_at(w, &a, 20_000, h - 2, false));
            }
            let mut outs: Vec<OutSpec> = (0..n_e)
                .map(|_| {
                    let a = w.addr();
                    out(&a, e)
                })
                .collect();
            for v in others {
                let a = w.addr();
                outs.push(out(&a, v));
            }
            let (t, _) = w.make(&ins, outs, Some(h), |_| {});
            ("one-address-chip", seed, t)
        }
        _ => {
            // Generic: q equal outputs (3 to 5: Medium and High), q to q + 2 inputs, the first
            // q inputs' change, the rest to one more output (a coordinator's fee).
            let q = w.rng.range(3, 6) as usize;
            let n_in = q + w.rng.below(3) as usize;
            let e = 3_000_000 + 2 * w.rng.below(100_000) + 1;
            let v0 = e + w.rng.range(100_000, 900_000);
            let (seed, x) = fed(w, v0, h - 1);
            let first = x.address.clone().expect("a fed coin has an address");
            let mut ins = vec![x];
            for k in 1..n_in {
                let a = owner(w, owners, &first, k, n_in);
                let v = e + w.rng.range(100_000, 900_000);
                ins.push(coin_at(w, &a, v, h - 2, false));
            }
            let mut outs: Vec<OutSpec> = (0..q)
                .map(|_| {
                    let a = w.addr();
                    out(&a, e)
                })
                .collect();
            for c in &ins[..q] {
                let a = w.addr();
                outs.push(out(&a, c.value - e - 1_000));
            }
            let rest: u64 = ins[q..].iter().map(|c| c.value).sum();
            if rest > 0 {
                let a = w.addr();
                outs.push(out(&a, rest - 1_000));
            }
            let n = outs.len();
            for i in 0..n {
                let j = w.rng.below(n as u64) as usize;
                outs.swap(i, j);
            }
            let (t, _) = w.make(&ins, outs, Some(h), |_| {});
            ("one-address-generic", seed, t)
        }
    };
    w.used.push(name);
    let cfg = config_varied(w, Direction::Forward);
    into_or_out_of(w, name, seed, &t, h, cfg)
}

/// §3.3 "Change in a CoinJoin" with an equal amount under the tolerance of 10,000 sats: the
/// output within the tolerance of the traced input's v − e is one sat under its own value,
/// exactly it, one over, or as far over as the tolerance reaches. Only the first is a match
/// ("smaller than v"); from v up the coin enters the mix whole.
fn change_over_input(w: &mut World, h: u64) -> Case {
    w.used.push("coinjoin-change-over-input");
    let tol = 10_000u64;
    let e = w.rng.pick(&[2_500u64, 5_000, 9_999]);
    // The match is `off` over v − e: larger than the input from e + 1.
    let off = w.rng.pick(&[e - 1, e, e + 1, tol, tol]);
    let v = 50_001 + 2 * w.rng.below(5_000);
    let (seed, x) = fed(w, v, h - 1);
    // Neither other input reaches the match (their own lie under 41,500 sats); what they
    // match among themselves is not traced.
    let b_v = 30_001 + 2 * w.rng.below(2_000);
    let c_v = e + 1_001 + w.rng.below(500);
    let b = w.source(b_v, h - 2, Src::Funded);
    let c = w.source(c_v, h - 2, Src::Funded);
    let mut outs: Vec<OutSpec> = (0..3)
        .map(|_| {
            let a = w.addr();
            out(&a, e)
        })
        .collect();
    let (o1, o2) = (w.addr(), w.addr());
    let matched = v - e + off;
    outs.push(out(&o1, matched));
    // The rest less a fee of 1,000 sats: under the traced input's reach, never e.
    outs.push(out(&o2, b_v + c_v - 2 * e - off - 1_000));
    let n = outs.len();
    for i in 0..n {
        let j = w.rng.below(n as u64) as usize;
        outs.swap(i, j);
    }
    let (t, _) = w.make(&[x, b, c], outs, Some(h), |_| {});
    let mut cfg = config_varied(w, Direction::Forward);
    cfg.min_amount = Some(1);
    if w.rng.chance(25) {
        cfg.direction = Direction::Backward;
        let tx = w.txs[&t].clone();
        let o = tx.outputs.iter().find(|o| o.value == matched).unwrap();
        return fixed(
            w,
            "coinjoin-change-over-input",
            Seed::Output {
                txid: t,
                vout: o.index,
            },
            cfg,
        );
    }
    fixed(
        w,
        "coinjoin-change-over-input",
        Seed::Tx { txid: seed },
        cfg,
    )
}

// ---- §3.2 change, §3.4 peel steps ----

/// Peel steps with the change at exactly 5 × the payment, one under or one over; a Tx0 that
/// meets a CoinJoin rule with change back to an input; the script-type signal with an input of
/// unknown type; round payments with 2, 3 or 4 trailing zeros; optimal change with an output
/// one under, at or one over the smallest input.
fn change(w: &mut World, turn: usize) -> Case {
    let h = w.rng.range(20_000, 60_000);
    let cfg = config_varied(w, Direction::Forward);
    match turn % 5 {
        0 => {
            w.used.push("peel-five");
            let v = 6_000_000 + w.rng.below(3_000_000);
            let (seed, x) = fed(w, v, h - 1);
            // In turn: exactly 5 times, one under, exactly, one over.
            let delta = [0i64, -1, 0, 1][(turn / 5) % 4];
            let fee = 1_000 + w.rng.below(500);
            let mut pay = (v - fee) / 6;
            if pay.is_multiple_of(10) {
                pay -= 1;
            }
            let change = (5 * pay as i64 + delta) as u64;
            let reuse = w.rng.chance(50);
            let ca = if reuse {
                x.address.clone().unwrap()
            } else {
                w.addr()
            };
            let pa = w.addr();
            let mut outs = vec![
                OutSpec {
                    address: Some(pa),
                    value: pay,
                    script: if reuse {
                        ScriptType::P2wpkh
                    } else {
                        ScriptType::P2pkh
                    },
                },
                out(&ca, change),
            ];
            if w.rng.chance(50) {
                outs.swap(0, 1);
            }
            let (p, pouts) = w.make(&[x], outs, Some(h), |_| {});
            let cv = pouts.iter().find(|c| c.value == change).unwrap().clone();
            if w.rng.chance(50) {
                w.payment(vec![cv.clone()], Some(h + 1));
            }
            let mut cfg = cfg;
            if w.rng.chance(40) {
                cfg.direction = Direction::Backward;
                let s = Seed::Output {
                    txid: p,
                    vout: cv.vout,
                };
                return fixed(w, "peel-five", s, cfg);
            }
            fixed(w, "peel-five", Seed::Tx { txid: seed }, cfg)
        }
        1 => {
            w.used.push("tx0-change");
            let n = w.rng.range(3, 5) as usize;
            let premix = 1_048_576u64;
            let (seed, x) = fed(w, premix + 40_000, h - 1);
            let mut ins = vec![x.clone()];
            for _ in 1..n {
                ins.push(w.source(premix + 20_000, h - 2, Src::Funded));
            }
            let total: u64 = ins.iter().map(|c| c.value).sum();
            let mut outs: Vec<OutSpec> = (0..n)
                .map(|_| {
                    let a = w.addr();
                    out(&a, premix)
                })
                .collect();
            let fa = w.addr();
            let fee_out = w.rng.pick(&[50_000u64, 25_000, 33_333]);
            outs.push(out(&fa, fee_out));
            let change = total - premix * n as u64 - fee_out - 1_500;
            outs.push(out(x.address.as_ref().unwrap(), change));
            outs.push(OutSpec {
                address: None,
                value: 0,
                script: ScriptType::OpReturn,
            });
            // Before or after the Samourai shutdown (High or Medium Tx0).
            let hh = w.rng.pick(&[h, 10_000]);
            w.make(&ins, outs, Some(hh), |_| {});
            fixed(w, "tx0-change", Seed::Tx { txid: seed }, cfg)
        }
        2 => {
            w.used.push("script-unknown");
            let a_v = 900_007 + 2 * w.rng.below(50_000);
            let b_v = a_v + 100_001 + 2 * w.rng.below(50_000);
            let (seed, x) = fed(w, a_v, h - 1);
            let y = w.source(b_v, h - 2, Src::Funded);
            let total = a_v + b_v;
            let o1 = a_v + 31 + 2 * w.rng.below(1_000);
            let o2 = total - o1 - 9_987;
            let (p1, p2) = (w.addr(), w.addr());
            let mut outs = vec![
                out(&p1, o1),
                OutSpec {
                    address: Some(p2),
                    value: o2,
                    script: ScriptType::P2pkh,
                },
            ];
            if w.rng.chance(50) {
                outs.swap(0, 1);
            }
            let unknown = w.rng.chance(75);
            let mut ins = vec![x, y];
            if w.rng.chance(50) {
                ins.swap(0, 1);
            }
            // The other input's script type is not known.
            let yi = ins.iter().position(|c| c.value == b_v).unwrap();
            w.make(&ins, outs, Some(h), move |t| {
                if unknown {
                    t.inputs[yi].script_type = None;
                }
            });
            fixed(w, "script-unknown", Seed::Tx { txid: seed }, cfg)
        }
        3 => {
            w.used.push("round");
            let v = 8_000_000 + w.rng.below(2_000_000);
            let (seed, x) = fed(w, v, h - 1);
            // Exactly `z` trailing zeros.
            let zeros = |w: &mut World, upto: u64, z: u32| loop {
                let unit = 10u64.pow(z);
                let k = w.rng.range(1, upto / unit);
                if !k.is_multiple_of(10) {
                    return k * unit;
                }
            };
            // In turn: 3 trailing zeros by 4 (round only if 3 are not round), 2 by 3 (round
            // only if 3 are round), then drawn.
            let (z1, z2) = match (turn / 5) % 5 {
                0 | 2 => (3u32, 4u32),
                1 | 3 => (2, 3),
                _ => w.rng.pick(&[(2u32, 4u32), (3, 3), (1, 5)]),
            };
            let r = zeros(w, v / 3, z2);
            let rest = v - r - 2_000;
            let unit = 10u64.pow(z1);
            let mut o1 = rest / unit * unit;
            if (o1 / unit).is_multiple_of(10) {
                o1 -= unit;
            }
            let (p1, p2) = (w.addr(), w.addr());
            let mut outs = vec![out(&p1, o1), out(&p2, r)];
            if w.rng.chance(50) {
                outs.swap(0, 1);
            }
            w.make(&[x], outs, Some(h), |_| {});
            fixed(w, "round", Seed::Tx { txid: seed }, cfg)
        }
        _ => {
            w.used.push("optimal");
            let a_v = 700_013 + 2 * w.rng.below(100_000);
            let b_v = a_v + 800_001 + 2 * w.rng.below(100_000);
            let (seed, x) = fed(w, a_v, h - 1);
            let y = w.source(b_v, h - 2, Src::Funded);
            let delta = w.rng.pick(&[-1i64, 0, 0, 1]);
            let o1 = (a_v as i64 + delta) as u64;
            let mut fee = 2_001;
            if (a_v + b_v - o1 - fee).is_multiple_of(10) {
                fee += 1;
            }
            let o2 = a_v + b_v - o1 - fee;
            let (p1, p2) = (w.addr(), w.addr());
            let mut outs = vec![
                out(&p1, o1),
                OutSpec {
                    address: Some(p2),
                    value: o2,
                    script: ScriptType::P2pkh,
                },
            ];
            if w.rng.chance(50) {
                outs.swap(0, 1);
            }
            w.make(&[x, y], outs, Some(h), |_| {});
            fixed(w, "optimal", Seed::Tx { txid: seed }, cfg)
        }
    }
}

// ---- §3.3 channel closes ----

/// Channel closes whose witness script has each of the five fixed words changed in turn, force
/// closes with only the locktime or only the sequence marked, and items separated by other
/// whitespace than single spaces.
fn close(w: &mut World, turn: usize) -> Case {
    w.used.push("close");
    let h = w.rng.range(20_000, 60_000);
    let v = w.rng.range(1_000_000, 50_000_000);
    let (seed, x) = fed(w, v, h - 1);
    let k1 = format!("02{:064x}", w.rng.next() as u128 * 7);
    let k2 = format!("03{:064x}", w.rng.next() as u128 * 11);
    let mut items = [
        "OP_PUSHNUM_2".to_string(),
        "OP_PUSHBYTES_33".to_string(),
        k1,
        "OP_PUSHBYTES_33".to_string(),
        k2,
        "OP_PUSHNUM_2".to_string(),
        "OP_CHECKMULTISIG".to_string(),
    ];
    let variant = (turn % 10) as u64;
    let (mut lock, mut seq) = (0u32, u32::MAX);
    let mut n = w.rng.range(1, 2) as usize;
    let mut sep: Vec<String> = vec![" ".to_string(); 6];
    let (mut lead, mut trail) = (String::new(), String::new());
    match variant {
        0..=4 => {
            let (i, word) = [
                (0usize, "OP_PUSHNUM_3"),
                (1, "OP_PUSHBYTES_32"),
                (3, "OP_PUSHBYTES_32"),
                (5, "OP_PUSHNUM_1"),
                (6, "OP_CHECKSIG"),
            ][variant as usize];
            items[i] = word.to_string();
        }
        5..=7 => {
            // Three outputs: a close only when forced.
            n = 3;
            let l = 0x2000_0000 | w.rng.below(1 << 24) as u32;
            let s = 0x8000_0000 | w.rng.below(1 << 24) as u32;
            match variant {
                5 => (lock, seq) = (l, 0x7000_0000 | (s & 0xff_ffff)),
                6 => (lock, seq) = (0x1f00_0000 | (l & 0xff_ffff), s),
                _ => (lock, seq) = (l, s),
            }
        }
        _ => {
            let ws = [
                "\t", "\n", "\r\n", " \t ", "  ", "\u{a0}", "\u{2003}", "\u{3000}", "\u{85}",
                "\u{2028}",
            ];
            for s in sep.iter_mut() {
                if w.rng.chance(40) {
                    *s = w.rng.pick(&ws).to_string();
                }
            }
            if w.rng.chance(50) {
                lead = w.rng.pick(&ws).to_string();
            }
            if w.rng.chance(50) {
                trail = w.rng.pick(&ws).to_string();
            }
            if lead.is_empty() && trail.is_empty() && sep.iter().all(|s| s == " ") {
                sep[2] = "\t".to_string();
            }
        }
    }
    let mut script = lead;
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            script.push_str(&sep[i - 1]);
        }
        script.push_str(it);
    }
    script.push_str(&trail);
    let fee = 1_000;
    let values = w.split(v - fee, n);
    let outs: Vec<OutSpec> = values
        .into_iter()
        .map(|v| {
            let a = w.addr();
            out(&a, v)
        })
        .collect();
    let (c, _) = w.make(std::slice::from_ref(&x), outs, Some(h), move |t| {
        t.inputs[0].witness_script = Some(script);
        t.inputs[0].script_type = Some(ScriptType::P2wsh);
        t.locktime = lock;
        t.inputs[0].sequence = seq;
    });
    let mut cfg = config_varied(w, Direction::Forward);
    match w.rng.below(4) {
        0 => fixed(
            w,
            "close",
            Seed::Output {
                txid: x.txid.clone(),
                vout: x.vout,
            },
            cfg,
        ),
        1 => fixed(w, "close", Seed::Tx { txid: seed }, cfg),
        2 => {
            cfg.direction = Direction::Backward;
            fixed(w, "close", Seed::Tx { txid: c }, cfg)
        }
        _ => {
            cfg.direction = Direction::Backward;
            fixed(w, "close", Seed::Output { txid: c, vout: 0 }, cfg)
        }
    }
}

// ---- §3.3a batch payouts, §3.3 mining payouts ----

/// Batch payouts with one input fewer than output addresses, as many or one more; mining
/// payouts whose sampled inputs hold exactly 50% of the input value, a little more or less.
fn batch_or_mining(w: &mut World) -> Case {
    let h = w.rng.range(20_000, 60_000);
    if w.rng.chance(50) {
        w.used.push("batch-inputs");
        let n = w.rng.range(50, 60) as usize;
        let n_in = (n as i64 + w.rng.pick(&[-1i64, 0, 0, 1])) as usize;
        let each = 300_000 + w.rng.below(100_000);
        let (seed, x) = fed(w, each, h - 1);
        let mut ins = vec![x];
        for _ in 1..n_in {
            let v = each + w.rng.below(10_000);
            ins.push(w.source(v, h - 2, Src::Funded));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let values = w.split(total - 5_000, n);
        let outs: Vec<OutSpec> = values
            .into_iter()
            .map(|v| {
                let a = w.addr();
                out(&a, v.max(1))
            })
            .collect();
        let (b, _) = w.make(&ins, outs, Some(h), |_| {});
        let cfg = config_varied(w, Direction::Forward);
        if w.rng.chance(25) {
            let mut cfg = cfg;
            cfg.direction = Direction::Backward;
            return fixed(w, "batch-inputs", Seed::Tx { txid: b }, cfg);
        }
        return into_or_out_of(w, "batch-inputs", seed, &b, h, cfg);
    }
    w.used.push("mining-half");
    let v = 100_000_000 + w.rng.below(10_000_000);
    let mut ins: Vec<Coin> = Vec::new();
    for _ in 0..5 {
        let a = w.addr();
        let hh = h - w.rng.range(2, 100);
        ins.push(coin_at(w, &a, v, hh, true));
    }
    let covered = 5 * v;
    // The rest: exactly as much (50%), one sat less (still 50%), one more (49%), or clearly
    // more or less.
    let rest = match w.rng.below(6) {
        0 | 1 => covered,
        2 => covered - 1,
        3 => covered + 1,
        4 => covered * 46 / 50,
        _ => covered * 54 / 50,
    };
    let r = 6u64;
    for i in 0..r {
        let part = if i == r - 1 {
            rest - rest / r * (r - 1)
        } else {
            rest / r
        };
        ins.push(w.source(part, h - 2, Src::Funded));
    }
    let n = w.rng.pick(&[50usize, 60, 100, 120]);
    let total: u64 = ins.iter().map(|c| c.value).sum();
    let values = w.split(total - 10_000, n);
    let outs: Vec<OutSpec> = values
        .into_iter()
        .map(|v| {
            let a = w.addr();
            out(&a, v.max(1))
        })
        .collect();
    let (b, bouts) = w.make(&ins, outs, Some(h), |_| {});
    let mut cfg = config_varied(w, Direction::Backward);
    cfg.max_hops = cfg.max_hops.max(2);
    if w.rng.chance(50) {
        return fixed(w, "mining-half", Seed::Tx { txid: b }, cfg);
    }
    let o = bouts[w.rng.below(bouts.len() as u64) as usize].clone();
    let d = spend_alone(w, &o, h + 1);
    fixed(w, "mining-half", Seed::Tx { txid: d }, cfg)
}

// ---- §2 the start ----

/// The start: a traced amount of exactly 100,000,000 sats (default minimum 100,000) with parts
/// at, just under and just over it; a whole transaction with a 0-sat output; burns (all value
/// to OP_RETURN, every output 0, a coinbase with nothing outside OP_RETURN) both ways under the
/// default minimum and a minimum of 0; seeds naming an output that does not exist or an
/// address the transaction does not pay.
fn start(w: &mut World, turn: usize) -> Case {
    let h = w.rng.range(20_000, 60_000);
    match turn % 4 {
        0 => {
            w.used.push("default-minimum");
            let parts = [100_000u64, 99_999, 100_001, 100_000];
            let mut cfg = config_varied(w, Direction::Forward);
            cfg.min_amount = None;
            cfg.check_addresses = w.rng.chance(50);
            if w.rng.chance(50) {
                let (_, x) = fed(w, 100_000_000, h - 1);
                let used: u64 = parts.iter().sum();
                let mut values = parts.to_vec();
                values.push(100_000_000 - used);
                let outs: Vec<OutSpec> = values
                    .iter()
                    .map(|&v| {
                        let a = w.addr();
                        out(&a, v)
                    })
                    .collect();
                let (_, touts) = w.make(std::slice::from_ref(&x), outs, Some(h), |_| {});
                for c in touts.iter().take(3) {
                    if w.rng.chance(50) {
                        w.payment(vec![c.clone()], Some(h + 1));
                    }
                }
                let s = Seed::Output {
                    txid: x.txid.clone(),
                    vout: x.vout,
                };
                return fixed(w, "default-minimum", s, cfg);
            }
            // Backward: the seed output holds all the inputs' value (no fee), so each input's
            // share is its value.
            cfg.direction = Direction::Backward;
            let used: u64 = parts.iter().sum();
            let mut ins: Vec<Coin> = parts
                .iter()
                .map(|&v| w.source(v, h - 2, Src::Funded))
                .collect();
            ins.push(w.source(100_000_000 - used, h - 2, Src::Funded));
            let a = w.addr();
            let (d, _) = w.make(&ins, vec![out(&a, 100_000_000)], Some(h), |_| {});
            fixed(w, "default-minimum", Seed::Output { txid: d, vout: 0 }, cfg)
        }
        1 => {
            w.used.push("zero-output");
            let v = w.rng.range(1_000_000, 50_000_000);
            let (_, x) = fed(w, v, h - 1);
            let (a, b, z) = (w.addr(), w.addr(), w.addr());
            let mut outs = vec![out(&a, v / 3), out(&z, 0), out(&b, v / 2)];
            if w.rng.chance(50) {
                outs.swap(0, 1);
            }
            let (s, _) = w.make(&[x], outs, Some(h), |_| {});
            let mut cfg = config_varied(w, Direction::Forward);
            if w.rng.chance(50) {
                cfg.direction = Direction::Backward;
            }
            fixed(w, "zero-output", Seed::Tx { txid: s }, cfg)
        }
        2 => {
            w.used.push("burn");
            let mined = w.rng.chance(60);
            let a = w.addr();
            let x = coin_at(w, &a, 1_000_000, h - 2, mined);
            // In turn (with the direction and minimum below): every variant both ways, the
            // two that hold value more often.
            let j = turn / 4;
            let variant = [0, 1, 2, 0, 1, 3][(j / 2) % 6];
            let ret = |v: u64| OutSpec {
                address: None,
                value: v,
                script: ScriptType::OpReturn,
            };
            let t = match variant {
                // All the value to an OP_RETURN, the rest fees.
                0 => w.make(&[x], vec![ret(990_000)], Some(h), |_| {}).0,
                // Two OP_RETURNs and an output of 0 sats.
                1 => {
                    let z = w.addr();
                    w.make(
                        &[x],
                        vec![ret(400_000), out(&z, 0), ret(590_000)],
                        Some(h),
                        |_| {},
                    )
                    .0
                }
                // Every output 0 sats.
                2 => w.make(&[x], vec![ret(0)], Some(h), |_| {}).0,
                // A coinbase with nothing outside OP_RETURN.
                _ => w.coinbase(vec![ret(0)], h).0,
            };
            // Forward and backward in turn, each under minimums of 0, none (the default), 0
            // and 1.
            let dir = if j.is_multiple_of(2) {
                Direction::Forward
            } else {
                Direction::Backward
            };
            let mut cfg = config(dir);
            cfg.min_amount = [Some(0), None, Some(0), Some(1)][(j / 2) % 4];
            fixed(w, "burn", Seed::Tx { txid: t }, cfg)
        }
        _ => {
            w.used.push("no-seed-output");
            let v = w.rng.range(1_000_000, 50_000_000);
            let (_, x) = fed(w, v, h - 1);
            let (a, b) = (w.addr(), w.addr());
            let (s, _) = w.make(&[x], vec![out(&a, v / 3), out(&b, v / 2)], Some(h), |_| {});
            let mut cfg = config_varied(w, Direction::Forward);
            if w.rng.chance(50) {
                cfg.direction = Direction::Backward;
            }
            cfg.min_amount = w.rng.pick(&[None, Some(0), Some(1)]);
            let seed = if w.rng.chance(50) {
                Seed::Output {
                    txid: s,
                    vout: 2 + w.rng.below(3) as u32,
                }
            } else {
                let stranger = w.addr();
                Seed::Payment {
                    txid: s,
                    address: stranger,
                }
            };
            fixed(w, "no-seed-output", seed, cfg)
        }
    }
}

// ---- §3.3 Whirlpool Tx0 ----

/// A Tx0 with the coordinator's fee, its block time a second, a block or a day either side of
/// the Samourai shutdown, or exactly at it.
fn samourai(w: &mut World) -> Case {
    w.used.push("samourai");
    let h = w.rng.range(20_000, 30_000);
    let pool = w.rng.pick(&[100_000u64, 1_000_000, 5_000_000, 50_000_000]);
    let premix = pool + w.rng.range(1, pool * 5 / 100);
    let n = w.rng.range(2, 5) as usize;
    let fee_out = if w.rng.chance(60) {
        pool / 20
    } else {
        pool / 40
    };
    let need = premix * n as u64 + fee_out + 60_000;
    let (seed, x) = fed(w, need, h - 1);
    let mut outs: Vec<OutSpec> = (0..n)
        .map(|_| {
            let a = w.addr();
            out(&a, premix)
        })
        .collect();
    let fa = w.addr();
    outs.push(out(&fa, fee_out));
    let ca = w.addr();
    outs.push(out(&ca, need - premix * n as u64 - fee_out - 1_500));
    let k = w.rng.below(outs.len() as u64 + 1) as usize;
    outs.insert(
        k,
        OutSpec {
            address: None,
            value: 0,
            script: ScriptType::OpReturn,
        },
    );
    let shut = crate::rules::SAMOURAI_SHUT;
    let time = shut + w.rng.pick(&[0u64, 0, 1, 600, DAY]) - w.rng.pick(&[0u64, 0, 1, 600]);
    let (t, touts) = w.make(&[x], outs, Some(h), |_| {});
    set_time(w, &t, time);
    for c in touts.iter().filter(|c| c.value == premix) {
        if w.rng.chance(30) {
            w.payment(vec![c.clone()], Some(h + 2));
        }
    }
    let cfg = config_varied(w, Direction::Forward);
    fixed(w, "samourai", Seed::Tx { txid: seed }, cfg)
}

// ---- rules a single graph used to reach ----

/// A CoinJoin change of 0 sats (a tiny share), a later part of a coin entering a CoinJoin with
/// change, a Tx0 whose premix address is also paid by its change, and a known busy wallet
/// reached once the budget is used up.
fn repeats(w: &mut World, turn: usize) -> Case {
    let h = w.rng.range(20_000, 60_000);
    match turn % 5 {
        0 | 1 => {
            let tiny = w.rng.below(4) == 0;
            w.used.push(if tiny {
                "coinjoin-change-zero"
            } else {
                "coinjoin-change-later"
            });
            let e = 1_000_000 + 2 * w.rng.below(100_000);
            let c_x = 300_000 + 2 * w.rng.below(100_000) + 1;
            let v = e + c_x + 3_000;
            // Two coins of S0 spent together by M, whose one output X enters the CoinJoin:
            // X gets its parts one after the other, the larger first.
            let (s0, x) = if tiny {
                let (s, x) = fed(w, v, h - 2);
                (s, x)
            } else {
                let cb = w.source(v + 20_000, h - 4, Src::Coinbase);
                let (p1, p2) = (w.addr(), w.addr());
                let small = w.rng.range(1_000, v / 4);
                let (s0, so) = w.make(
                    &[cb],
                    vec![out(&p1, v + 10_000 - small), out(&p2, small)],
                    Some(h - 3),
                    |_| {},
                );
                let m = w.addr();
                let (_, mo) = w.make(&so, vec![out(&m, v)], Some(h - 2), |_| {});
                (s0, mo[0].clone())
            };
            let others: Vec<Coin> = (0..2)
                .map(|_| w.source(e + 1_000, h - 2, Src::Funded))
                .collect();
            let mut ins = vec![x.clone()];
            ins.extend(others);
            let mut outs: Vec<OutSpec> = (0..3)
                .map(|_| {
                    let a = w.addr();
                    out(&a, e)
                })
                .collect();
            let ca = w.addr();
            outs.push(out(&ca, c_x));
            let (_, couts) = w.make(&ins, outs, Some(h), |_| {});
            let change = couts.iter().find(|c| c.value == c_x).unwrap().clone();
            if w.rng.chance(50) {
                w.payment(vec![change], Some(h + 1));
            }
            let mut cfg = config(Direction::Forward);
            if tiny {
                cfg.seed_share = Some(w.rng.range(1, 2));
                cfg.min_amount = Some(1);
                fixed(
                    w,
                    "coinjoin-change-zero",
                    Seed::Output {
                        txid: x.txid.clone(),
                        vout: x.vout,
                    },
                    cfg,
                )
            } else {
                fixed(w, "coinjoin-change-later", Seed::Tx { txid: s0 }, cfg)
            }
        }
        2 => {
            w.used.push("tx0-shared");
            let (seed, x) = fed(w, 3_000_000, h - 1);
            let premix = 102_000 + w.rng.below(3_000);
            let n = w.rng.range(2, 6) as usize;
            let mut outs: Vec<OutSpec> = (0..n)
                .map(|_| {
                    let a = w.addr();
                    out(&a, premix)
                })
                .collect();
            let fa = w.addr();
            outs.push(out(&fa, 5_000));
            let change = 3_000_000 - premix * n as u64 - 5_000 - 1_500;
            outs.push(out(outs[0].address.as_ref().unwrap(), change));
            outs.push(OutSpec {
                address: None,
                value: 0,
                script: ScriptType::OpReturn,
            });
            w.make(&[x], outs, Some(h), |_| {});
            let cfg = config_varied(w, Direction::Forward);
            fixed(w, "tx0-shared", Seed::Tx { txid: seed }, cfg)
        }
        3 => {
            w.used.push("budget-known-endpoint");
            // S pays A (spent: its fetch uses the budget up), Z1 to the busy address z
            // (unspent: checked, an endpoint) and Z2 to z (spent, its transaction not
            // fetched): Z2 then ends at the known endpoint.
            let z = w.addr();
            let (big, z1, z2) = (
                40_000_000 + w.rng.below(1_000_000),
                20_000_000 + w.rng.below(1_000_000),
                5_000_000 + w.rng.below(1_000_000),
            );
            let cb = w.source(big + z1 + z2 + 10_000, h - 2, Src::Coinbase);
            let a = w.addr();
            let (s, souts) = w.make(
                &[cb],
                vec![out(&a, big), out(&z, z1), out(&z, z2)],
                Some(h - 1),
                |_| {},
            );
            let small = w.rng.range(10_000, 1_000_000);
            let (p, q) = (w.addr(), w.addr());
            w.make(
                &[souts[0].clone()],
                vec![out(&p, small), out(&q, small + 7)],
                Some(h),
                |_| {},
            );
            w.payment(vec![souts[2].clone()], Some(h + 1));
            w.busy
                .push((z, w.rng.pick(&[(5_000u64, 600u64), (20_000, 2_000)])));
            let mut cfg = config(Direction::Forward);
            cfg.check_addresses = true;
            cfg.max_txs = 2;
            cfg.max_hops = 3;
            fixed(w, "budget-known-endpoint", Seed::Tx { txid: s }, cfg)
        }
        _ => {
            // §2 "Order of work": S pays A (large) and B (small). A reaches M through T1 and
            // T2, so its part of M's output Z arrives at the hop limit and is held; B's part
            // reaches Z later (a smaller amount) through M alone, so when the queue is empty
            // the held part is queued again by B's shorter route.
            w.used.push("held-again");
            let (a_v, b_v) = (
                8_000_000 + w.rng.below(1_000_000),
                1_000_000 + w.rng.below(500_000),
            );
            let cb = w.source(a_v + b_v + 10_000, h - 5, Src::Coinbase);
            let (pa, pb) = (w.addr(), w.addr());
            let (s, souts) = w.make(
                &[cb],
                vec![out(&pa, a_v), out(&pb, b_v)],
                Some(h - 4),
                |_| {},
            );
            let mut a = souts[0].clone();
            let extra = w.rng.range(1, 2);
            for k in 0..extra + 1 {
                let to = w.addr();
                let (_, o) = w.make(
                    &[a],
                    vec![out(&to, souts[0].value - 2_000 * (k + 1))],
                    Some(h - 3 + k),
                    |_| {},
                );
                a = o[0].clone();
            }
            let z = w.addr();
            let total = a.value + souts[1].value - 3_000;
            let (_, zo) = w.make(
                &[a, souts[1].clone()],
                vec![out(&z, total)],
                Some(h + 1),
                |_| {},
            );
            if w.rng.chance(50) {
                w.payment(zo, Some(h + 2));
            }
            let mut cfg = config(Direction::Forward);
            cfg.max_hops = 2 + extra as u32 + w.rng.range(0, 1) as u32;
            fixed(w, "held-again", Seed::Tx { txid: s }, cfg)
        }
    }
}

/// DISAGREEMENTS.md D2 (§2 "The start"): a coinbase at block 98 pays 1,000,000 sats to A;
/// T (block 100) spends it and pays 990,000 sats to an OP_RETURN, 10,000 in fees. `zero`: T
/// pays 0 sats to the OP_RETURN (every output 0 sats). From the whole T.
pub fn d2_case(direction: Direction, min_amount: Option<u64>, zero: bool) -> Case {
    let mut w = World::new(2);
    let a = w.addr();
    let (_, cb) = w.coinbase(vec![out(&a, 1_000_000)], 98);
    let value = if zero { 0 } else { 990_000 };
    let (t, _) = w.make(
        &cb,
        vec![OutSpec {
            address: None,
            value,
            script: ScriptType::OpReturn,
        }],
        Some(100),
        |_| {},
    );
    let mut cfg = config(direction);
    cfg.min_amount = min_amount;
    cfg.max_hops = 3;
    cfg.max_txs = 10;
    let mut case = fixed(&mut w, "d2", Seed::Tx { txid: t }, cfg);
    case.name = format!("d2-{direction:?}-min-{min_amount:?}-zero-{zero}");
    case
}

/// DISAGREEMENTS.md D3: S (confirmed, block 199) pays X; U1 (not confirmed) spends X and pays
/// Y; U2 (not confirmed) spends Y and pays Z, unspent. Forward from S:0: Z is "Funds at rest
/// (unconfirmed)" on the path S, U1, U2, and its evidence names U1 and U2 (§2 "Two passes at
/// the end"). `u1_confirmed`: U1 is in block 200, so U2, the coin's own transaction, is the
/// first not confirmed and is named once.
pub fn d3_case(u1_confirmed: bool) -> Case {
    let mut w = World::new(3);
    let (_, x) = fed(&mut w, 5_000_000, 200);
    let (y, z) = (w.addr(), w.addr());
    let (_, yo) = w.make(
        std::slice::from_ref(&x),
        vec![out(&y, 4_990_000)],
        u1_confirmed.then_some(200),
        |_| {},
    );
    w.make(&yo, vec![out(&z, 4_980_000)], None, |_| {});
    let s = Seed::Output {
        txid: x.txid.clone(),
        vout: x.vout,
    };
    let mut case = fixed(&mut w, "d3", s, config(Direction::Forward));
    case.name = if u1_confirmed {
        "d3-at-rest-unconfirmed-first".into()
    } else {
        "d3-at-rest-behind-two-unconfirmed".into()
    };
    case
}

/// §3.3a deposit forwarding: a forward trace whose seed pays an address D whose history is a
/// deposit address's (receipts from different senders, each swept with coins of two other
/// addresses to one wallet), with one boundary deciding per variant: a sweep at exactly 14
/// days, exactly 3 receipts, a full page whose oldest block holds a spend with change back,
/// exactly 80% of the spends co-spent; and a history that cannot be read.
pub(super) fn deposit(w: &mut World, turn: usize) -> Case {
    w.used.push("deposit");
    let variant = turn % 5;
    let d = w.addr();
    let e = w.addr();
    let t0 = 1_700_000_000u64;
    let mut h = 100u64;
    let mut txs_at_d = 0u64;
    // The receipts before the seed; delays in seconds of the sweep of each.
    let (before, delays, lone): (usize, Vec<u64>, usize) = match variant {
        0 => (4, vec![DAY, DAY, 14 * DAY, 20 * DAY, DAY], 0),
        1 | 4 => (2, vec![DAY, 2 * DAY, DAY], 0),
        2 => (11, vec![DAY; 12], 0),
        _ => (4, vec![DAY, 2 * DAY, DAY, 3 * DAY, DAY], 1),
    };
    let mut time = t0;
    if variant == 2 {
        // The oldest block of the page: a spend of an earlier receipt with change back.
        let s0 = w.addr();
        let c = coin_at(w, &s0, 60_000, h, true);
        let (r0, rc) = w.make(&[c], vec![out(&d, 50_000)], Some(h + 1), |_| {});
        set_time(w, &r0, time);
        let a = w.addr();
        let o = coin_at(w, &a, 30_000, h + 1, true);
        let (x, _) = w.make(
            &[rc[0].clone(), o],
            vec![out(&e, 40_000), out(&d, 39_000)],
            Some(h + 2),
            |_| {},
        );
        set_time(w, &x, time + DAY);
        txs_at_d += 2;
        h += 3;
        time += 2 * DAY;
    }
    // Receipts, then the seed (the last receipt), each at a block of its own.
    let mut deposits: Vec<(Coin, u64)> = Vec::new();
    for _ in 0..before {
        let s = w.addr();
        let v = 80_000 + w.rng.below(10_000);
        let c = coin_at(w, &s, v, h, true);
        let v = c.value - 1_000;
        let (r, rc) = w.make(&[c], vec![out(&d, v)], Some(h + 1), |_| {});
        set_time(w, &r, time);
        deposits.push((rc[0].clone(), time));
        txs_at_d += 1;
        h += 2;
        time += DAY / 2;
    }
    let cb = w.source(104_000, h, Src::Coinbase);
    let (seed, sc) = w.make(&[cb], vec![out(&d, 100_000)], Some(h + 1), |_| {});
    set_time(w, &seed, time);
    deposits.push((sc[0].clone(), time));
    txs_at_d += 1;
    h += 2;
    // Each deposit swept on its own, with coins of two other addresses (one, for `lone`).
    let mut sweeps: Vec<(String, u64)> = Vec::new();
    for (i, (coin, at)) in deposits.iter().enumerate() {
        let mut ins = vec![coin.clone()];
        let others = if i < lone { 1 } else { 2 };
        for _ in 0..others {
            let a = w.addr();
            ins.push(coin_at(w, &a, 20_000, h, true));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let (sw, _) = w.make(&ins, vec![out(&e, total - 2_000)], Some(h + 1), |_| {});
        sweeps.push((sw, at + delays[i]));
        txs_at_d += 1;
        h += 2;
    }
    // Block times rise with the heights: the sweeps come after every receipt.
    for (sw, at) in &sweeps {
        set_time(w, sw, *at);
    }
    w.busy.push((d.clone(), (txs_at_d, sweeps.len() as u64)));
    if variant == 4 {
        w.no_history.push(d.clone());
    }
    let mut cfg = config(Direction::Forward);
    cfg.check_addresses = true;
    fixed(w, "deposit", Seed::Tx { txid: seed }, cfg)
}

// ---- §3.2 the score card (ADR-0123) ----

/// A transaction from outside the traced graph paying `value` to `a` at block `h`.
pub(super) fn pay_to(w: &mut World, a: &Address, value: u64, h: u64) -> Coin {
    coin_at(w, a, value, h, true)
}

/// What else happened at an output's address, beside the payment under test at block *h*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Paid once: by this payment.
    Once,
    /// Paid by another transaction one block earlier.
    Earlier,
    /// Paid by another transaction of the same block.
    SameBlock,
    /// Paid again later, until the address has this many transactions.
    Later(u64),
}

/// How an output was spent on.
#[derive(Debug, Clone, Copy)]
struct By {
    habit: Habit,
    /// Blocks after the payment; `None`: not confirmed.
    after: Option<u64>,
    /// Inputs of the spending transaction in all.
    inputs: usize,
}

/// What a reading of the card meets that is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gap {
    None,
    Counts(usize),
    History(usize),
    Spends,
    ShortSpends,
    Spender(usize),
    SpenderUnnamed(usize),
}

/// One payment P with the outputs *a* (0) and *b* (1), set so that a chosen lead decides.
#[derive(Clone)]
struct Plan {
    name: &'static str,
    /// *a* is the last output.
    a_last: bool,
    /// The output has the inputs' script type.
    same: [bool; 2],
    /// Exactly this many trailing zeros.
    zeros: [u32; 2],
    /// Two inputs, and *a* is under the smaller one (its value, for `Some(true)`).
    below: Option<bool>,
    used: [Use; 2],
    by: [Option<By>; 2],
    pay: Habit,
    /// P's inputs, beside the second one `below` adds.
    inputs: usize,
    /// As of this many blocks after P.
    as_of: Option<u64>,
    gap: Gap,
    /// One transaction spends both outputs.
    together: bool,
}

/// In [`Plan::zeros`]: an output of 0 sats.
const NOTHING: u32 = 99;

const SAME: By = By {
    habit: PLAIN,
    after: Some(2),
    inputs: 1,
};

/// A spend with other habits than [`PLAIN`]'s: `v` version, `l` lock time, `s` sequence.
fn by(rows: &str) -> Option<By> {
    let mut b = SAME;
    if rows.contains('v') {
        b.habit.version = 1;
    }
    if rows.contains('l') {
        b.habit.lock = LockAs::Below(0);
    }
    if rows.contains('s') {
        b.habit.sequence = 0xffff_fffd;
    }
    Some(b)
}

/// A spend like [`SAME`] but for what `f` sets.
fn by_with(f: impl FnOnce(&mut By)) -> Option<By> {
    let mut b = SAME;
    f(&mut b);
    Some(b)
}

/// The plans of [`card`]: the leads of 24, 25, 45 and 46, each row's own boundary, the
/// addresses' use, spends that do not count, and readings that fail.
fn card_plans() -> Vec<Plan> {
    let mut v = plans_of_leads();
    v.extend(plans_of_rows());
    v.extend(plans_of_use());
    v.extend(plans_of_gaps());
    v.extend(plans_of_locks_and_signatures());
    let p = Plan {
        same: [true, false],
        used: [Use::Once, Use::Earlier],
        ..card_plan()
    };
    // Sequences: another value in both (whichever it is), and mixed in both. The signals name
    // a at Medium; b's spend decides whether the card leans to it.
    let sequence = |sequence, mixed| Habit {
        sequence,
        mixed,
        ..PLAIN
    };
    for (name, pay, spend) in [
        (
            "another-value-twice",
            sequence(1, false),
            sequence(2, false),
        ),
        (
            "another-value-and-0",
            sequence(1, false),
            sequence(0, false),
        ),
        ("mixed-twice", sequence(9, true), sequence(77, true)),
        ("mixed-and-final", sequence(9, true), PLAIN),
    ] {
        let spent = By {
            habit: spend,
            inputs: 2,
            ..SAME
        };
        v.push(Plan {
            name,
            pay,
            inputs: 2,
            by: [None, Some(spent)],
            ..p.clone()
        });
    }
    v
}

/// Two outputs of other types than the inputs', one input, no zeros, unspent, at new addresses.
fn card_plan() -> Plan {
    use Use::Once;
    Plan {
        name: "",
        a_last: false,
        same: [false, false],
        zeros: [0, 0],
        below: None,
        used: [Once, Once],
        by: [None, None],
        pay: PLAIN,
        inputs: 1,
        as_of: None,
        gap: Gap::None,
        together: false,
    }
}

/// The leads of 24, 25, 45 and 46, and the card naming the output the signals do not.
fn plans_of_leads() -> Vec<Plan> {
    use Use::{Earlier, Once};
    let p = card_plan();
    // `lead24-high`: +6 +46 +8 -36 = 24 for a, whose address and b's are both new.
    vec![
        Plan {
            name: "lead24-high",
            a_last: true,
            same: [true, false],
            zeros: [0, 4],
            by: [by("l"), None],
            ..p.clone()
        },
        Plan {
            name: "lead24-medium",
            a_last: true,
            zeros: [0, 4],
            used: [Once, Earlier],
            by: [by("vl"), by("s")],
            ..p.clone()
        },
        Plan {
            name: "lead37-medium",
            same: [true, false],
            used: [Once, Earlier],
            by: [None, by("s")],
            ..p.clone()
        },
        Plan {
            name: "lead25-medium",
            same: [true, false],
            zeros: [4, 3],
            used: [Once, Earlier],
            by: [None, by("s")],
            ..p.clone()
        },
        Plan {
            name: "lead25-high",
            same: [true, false],
            zeros: [3, 4],
            below: Some(false),
            used: [Once, Earlier],
            by: [by("l"), None],
            ..p.clone()
        },
        Plan {
            name: "lead25-low",
            below: Some(false),
            ..p.clone()
        },
        Plan {
            name: "lead45-high",
            a_last: true,
            same: [true, false],
            zeros: [0, 4],
            used: [Once, Earlier],
            by: [by("v"), None],
            ..p.clone()
        },
        Plan {
            name: "lead45-none",
            a_last: true,
            zeros: [0, 3],
            used: [Once, Earlier],
            by: [by("l"), by("s")],
            ..p.clone()
        },
        Plan {
            name: "lead45-conflict",
            a_last: true,
            same: [false, true],
            zeros: [0, 4],
            used: [Once, Earlier],
            by: [by("s"), None],
            ..p.clone()
        },
        Plan {
            name: "lead46-none",
            used: [Once, Earlier],
            by: [None, by("l")],
            ..p.clone()
        },
        Plan {
            name: "lead46-high",
            same: [true, false],
            below: Some(false),
            by: [by("s"), by("l")],
            ..p.clone()
        },
        Plan {
            name: "lead46-none-both-new",
            by: [None, by("vs")],
            ..p.clone()
        },
        Plan {
            name: "lead46-low",
            below: Some(false),
            by: [None, by("s")],
            ..p.clone()
        },
        Plan {
            name: "lead46-high-a-last",
            a_last: true,
            same: [true, false],
            zeros: [3, 0],
            below: Some(false),
            by: [None, by("v")],
            ..p.clone()
        },
        // Names the output the signals do not: b has the inputs' type.
        Plan {
            name: "other-named",
            a_last: true,
            same: [false, true],
            used: [Once, Earlier],
            by: [None, by("vl")],
            ..p.clone()
        },
    ]
}

/// The boundaries of the rows about the payment, and the spends that do not count.
fn plans_of_rows() -> Vec<Plan> {
    use Use::{Earlier, Once};
    let p = card_plan();
    vec![
        // The rows' own boundaries.
        Plan {
            name: "zeros2",
            a_last: true,
            zeros: [0, 2],
            used: [Once, Earlier],
            ..p.clone()
        },
        Plan {
            name: "zeros3",
            a_last: true,
            zeros: [0, 3],
            used: [Once, Earlier],
            ..p.clone()
        },
        Plan {
            name: "zeros3-by-4",
            a_last: true,
            zeros: [0, 3],
            ..p.clone()
        },
        Plan {
            name: "zeros4-by-3",
            a_last: true,
            zeros: [0, 4],
            ..p.clone()
        },
        Plan {
            name: "zero-sats",
            a_last: true,
            zeros: [0, NOTHING],
            used: [Once, Earlier],
            ..p.clone()
        },
        Plan {
            name: "at-smallest",
            a_last: true,
            below: Some(true),
            used: [Once, Earlier],
            ..p.clone()
        },
        Plan {
            name: "below-smallest",
            a_last: true,
            below: Some(false),
            used: [Once, Earlier],
            ..p.clone()
        },
        // What spends do not count, and one that spends both.
        Plan {
            name: "spent-after-as-of",
            used: [Once, Earlier],
            by: [None, by("l")],
            as_of: Some(1),
            ..p.clone()
        },
        Plan {
            name: "spent-at-as-of",
            used: [Once, Earlier],
            by: [None, by("l")],
            as_of: Some(2),
            ..p.clone()
        },
        Plan {
            name: "spent-unconfirmed",
            used: [Once, Earlier],
            by: [
                None,
                by_with(|b| {
                    b.after = None;
                    b.habit.lock = LockAs::Fixed(3);
                }),
            ],
            ..p.clone()
        },
        Plan {
            name: "spent-together",
            used: [Once, Earlier],
            by: [by("vl"), None],
            together: true,
            ..p.clone()
        },
    ]
}

/// The addresses' other use.
fn plans_of_use() -> Vec<Plan> {
    use Use::{Earlier, Later, Once, SameBlock};
    let p = card_plan();
    vec![
        // The address's other use (a lead of 54 with b's spend, both addresses new).
        Plan {
            name: "a-used-earlier",
            used: [Earlier, Once],
            by: [None, by("vls")],
            ..p.clone()
        },
        Plan {
            name: "a-used-same-block",
            used: [SameBlock, Once],
            by: [None, by("vls")],
            ..p.clone()
        },
        Plan {
            name: "a-paid-later",
            used: [Later(3), Once],
            by: [None, by("vls")],
            ..p.clone()
        },
        Plan {
            name: "a-24-transactions",
            used: [Later(24), Once],
            by: [None, by("vls")],
            ..p.clone()
        },
        Plan {
            name: "a-25-transactions",
            used: [Later(25), Once],
            by: [None, by("vls")],
            ..p.clone()
        },
        Plan {
            name: "a-spent-same-block",
            used: [Later(4), Once],
            by: [by_with(|b| b.after = Some(0)), by("vls")],
            ..p.clone()
        },
    ]
}

/// Readings that fail, where the guess depends on them and where it does not.
fn plans_of_gaps() -> Vec<Plan> {
    use Use::{Earlier, Later, Once};
    let p = card_plan();
    vec![
        // Readings that fail, where the guess depends on them and where it does not.
        Plan {
            name: "gap-a-counts",
            by: [None, by("vls")],
            gap: Gap::Counts(0),
            ..p.clone()
        },
        Plan {
            name: "gap-a-history",
            used: [Later(3), Once],
            by: [None, by("vls")],
            gap: Gap::History(0),
            ..p.clone()
        },
        Plan {
            name: "gap-b-counts-needed",
            used: [Once, Earlier],
            by: [None, by("l")],
            gap: Gap::Counts(1),
            ..p.clone()
        },
        Plan {
            name: "gap-b-counts-not-needed",
            by: [None, by("vls")],
            gap: Gap::Counts(1),
            ..p.clone()
        },
        Plan {
            name: "gap-b-counts-medium-either-way",
            a_last: true,
            same: [true, false],
            used: [Once, Once],
            by: [None, by("s")],
            gap: Gap::Counts(1),
            ..p.clone()
        },
        Plan {
            name: "gap-spends",
            same: [true, false],
            by: [None, by("vls")],
            gap: Gap::Spends,
            ..p.clone()
        },
        Plan {
            name: "gap-short-spends",
            same: [true, false],
            by: [None, by("vls")],
            gap: Gap::ShortSpends,
            ..p.clone()
        },
        Plan {
            name: "gap-b-spender",
            by: [None, by("vls")],
            gap: Gap::Spender(1),
            ..p.clone()
        },
        Plan {
            name: "gap-a-spender",
            by: [by(""), by("vls")],
            gap: Gap::Spender(0),
            ..p.clone()
        },
        Plan {
            name: "gap-b-spender-unnamed",
            by: [None, by("vls")],
            gap: Gap::SpenderUnnamed(1),
            ..p.clone()
        },
        // b's spend cannot matter once a's is known: a leads by 34 + 33 + 6 - 8 without it.
        Plan {
            name: "gap-b-spender-not-needed",
            same: [true, false],
            zeros: [0, 3],
            below: Some(false),
            by: [by(""), by("vls")],
            gap: Gap::Spender(1),
            ..p.clone()
        },
        Plan {
            name: "gap-b-spender-not-needed-a-last",
            a_last: true,
            same: [true, false],
            zeros: [0, 3],
            below: Some(false),
            by: [by(""), by("vls")],
            gap: Gap::Spender(1),
            ..p.clone()
        },
    ]
}

/// Lock times 100 to 102 below the block, and 3 or 4 signatures.
fn plans_of_locks_and_signatures() -> Vec<Plan> {
    use Use::{Earlier, Once};
    let p = card_plan();
    let mut v = Vec::new();
    // Lock times 100, 101 and 102 below the block, in b's spend and in the payment.
    for (n, name) in [(100, "lock100"), (101, "lock101"), (102, "lock102")] {
        let near = Habit {
            lock: LockAs::Below(3),
            ..PLAIN
        };
        let deep = Habit {
            lock: LockAs::Below(n),
            ..PLAIN
        };
        let spent = |habit| By { habit, ..SAME };
        v.push(Plan {
            name,
            used: [Once, Earlier],
            pay: near,
            by: [None, Some(spent(deep))],
            ..p.clone()
        });
        v.push(Plan {
            name,
            used: [Once, Earlier],
            pay: deep,
            by: [None, Some(spent(near))],
            ..p.clone()
        });
    }
    // Signatures: a 33-byte R in one, 3 or 4 DER signatures (and none such) in the other.
    let long = Habit {
        long: true,
        ..PLAIN
    };
    let der = |n| Habit { der: n, ..PLAIN };
    // -6 +34 +8 +18 -36 +28 = 46 for a, where the signals name b.
    v.push(Plan {
        name: "lead46-signatures",
        a_last: true,
        same: [false, true],
        zeros: [0, 3],
        used: [Once, Earlier],
        pay: long,
        by: [
            by("l"),
            Some(By {
                habit: der(4),
                inputs: 5,
                ..SAME
            }),
        ],
        ..p.clone()
    });
    for (n, name) in [(3, "der3"), (4, "der4")] {
        let four = By {
            habit: der(n),
            inputs: 5,
            ..SAME
        };
        v.push(Plan {
            name,
            a_last: true,
            used: [Once, Earlier],
            pay: long,
            by: [None, Some(four)],
            ..p.clone()
        });
        let one = By {
            habit: long,
            ..SAME
        };
        v.push(Plan {
            name,
            a_last: true,
            used: [Once, Earlier],
            pay: der(n),
            inputs: 5,
            by: [None, Some(one)],
            ..p.clone()
        });
        let both = By {
            habit: Habit {
                long: true,
                ..der(n)
            },
            inputs: 5,
            ..SAME
        };
        v.push(Plan {
            name,
            a_last: true,
            used: [Once, Earlier],
            pay: long,
            by: [None, Some(both)],
            ..p.clone()
        });
    }
    v
}

/// A number near `around` with exactly `zeros` trailing zeros.
fn with_zeros(around: u64, zeros: u32) -> u64 {
    if zeros == NOTHING {
        return 0;
    }
    let unit = 10u64.pow(zeros);
    let k = (around / unit).max(1);
    if k.is_multiple_of(10) {
        (k + 1) * unit
    } else {
        k * unit
    }
}

/// The smallest case of DISAGREEMENTS.md D6, D7 or D8 (0 to 2), forward from S.
pub fn settled_case(n: usize) -> Case {
    let mut w = World::new(6 + n as u64);
    let mut case = match n {
        0 => {
            let p = card_plans()
                .into_iter()
                .find(|p| p.name == "gap-b-spender-not-needed")
                .unwrap();
            card_planned(&mut w, &p)
        }
        1 => card_parties(&mut w, 0),
        _ => card_parties(&mut w, 2),
    };
    case.config.change_card = true;
    case
}

/// The score card's boundaries (§3.2, §3.5): the plans of [`card_plans`], then what several
/// parties built and what the card is not asked about ([`card_parties`]), in turn.
pub fn card(turn: usize, w: &mut World) -> Case {
    let plans = card_plans();
    let n = turn % (plans.len() + PARTIES.len());
    let mut case = match plans.get(n) {
        Some(p) => card_planned(w, p),
        None => card_parties(w, n - plans.len()),
    };
    case.config.change_card = true;
    case
}

/// Forward from S, which pays the coin P spends, or back from P's output `a`.
fn card_seed(w: &mut World, seed: String, p: &str, a: u32, back: bool) -> (Seed, TraceConfig) {
    let mut cfg = config_varied(w, Direction::Forward);
    if back {
        cfg.direction = Direction::Backward;
        let s = Seed::Output {
            txid: p.to_string(),
            vout: a,
        };
        return (s, cfg);
    }
    (Seed::Tx { txid: seed }, cfg)
}

fn card_planned(w: &mut World, p: &Plan) -> Case {
    w.used.push(p.name);
    let h = w.rng.range(20_000, 60_000);
    let v = 8_000_001 + 10 * w.rng.below(100_000);
    let (seed, x) = fed(w, v, h - 1);
    let mut ins = vec![x];
    // a and b by the plan: a more than 5 times b (a peel step where a is the change), or under
    // the smallest of two inputs.
    let a_value = match p.below {
        None => with_zeros(v / 100 * 87, p.zeros[0]),
        Some(false) => with_zeros(v / 2, p.zeros[0]),
        Some(true) => v,
    };
    if p.below.is_some() {
        let y = w.source(v * 2 + 14, h - 2, Src::Funded);
        ins.push(y);
    }
    for _ in 1..p.inputs {
        let c = w.source(30_001, h - 2, Src::Funded);
        ins.push(c);
    }
    let total: u64 = ins.iter().map(|c| c.value).sum();
    let b_value = with_zeros(total - a_value - 25_000, p.zeros[1]);
    let addrs = [w.addr(), w.addr()];
    let other = [ScriptType::P2pkh, ScriptType::P2sh];
    let mut outs: Vec<OutSpec> = (0..2)
        .map(|k| OutSpec {
            address: Some(addrs[k].clone()),
            value: [a_value, b_value][k],
            script: if p.same[k] {
                ScriptType::P2wpkh
            } else {
                other[k].clone()
            },
        })
        .collect();
    if p.a_last {
        outs.swap(0, 1);
    }
    let pay = p.pay;
    let (id, coins) = w.make(&ins, outs, Some(h), |t| pay.apply(t));
    let coin = |k: usize| coins[if p.a_last { 1 - k } else { k }].clone();
    // The spends.
    let mut spenders: [Option<String>; 2] = [None, None];
    for (k, spender) in spenders.iter_mut().enumerate() {
        let Some(by) = p.by[k] else { continue };
        let mut ins = vec![coin(k)];
        if p.together {
            ins.push(coin(1 - k));
        }
        while ins.len() < by.inputs {
            let c = w.source(30_001, h - 2, Src::Funded);
            ins.push(c);
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let to = w.addr();
        let (s, _) = w.make(
            &ins,
            vec![out(&to, total - 3_000)],
            by.after.map(|n| h + n),
            |t| by.habit.apply(t),
        );
        *spender = Some(s);
    }
    // The addresses' other use.
    for (k, a) in addrs.iter().enumerate() {
        let mut all = 1 + u64::from(p.by[k].is_some_and(|b| b.after.is_some()));
        match p.used[k] {
            Use::Once => continue,
            Use::Earlier => {
                pay_to(w, a, 40_001, h - 1);
                all += 1;
            }
            Use::SameBlock => {
                pay_to(w, a, 40_001, h);
                all += 1;
            }
            Use::Later(n) => {
                while all < n {
                    pay_to(w, a, 40_001, h + 1 + all);
                    all += 1;
                }
            }
        }
        w.busy.push((a.clone(), (all, 1)));
    }
    let back = p.below.is_none() && w.rng.chance(35);
    let (s, mut cfg) = card_seed(w, seed, &id, coin(0).vout, back);
    cfg.as_of_height = p.as_of.map(|n| h + n);
    let mut case = fixed(w, "card", s, cfg);
    if p.gap != Gap::None || w.rng.chance(60) {
        case.summaries.clear();
        honest(&mut case);
    }
    if let Some(rec) = &mut case.replay {
        let vout = |k: usize| coin(k).vout as usize;
        match p.gap {
            Gap::None => {}
            Gap::Counts(k) => {
                rec.summaries.remove(addrs[k].as_str());
            }
            Gap::History(k) => {
                rec.histories.remove(addrs[k].as_str());
            }
            Gap::Spends => {
                rec.outspends.remove(&id);
            }
            Gap::ShortSpends => {
                rec.outspends.get_mut(&id).unwrap().pop();
            }
            Gap::Spender(k) => {
                rec.txs.remove(spenders[k].as_ref().unwrap());
            }
            Gap::SpenderUnnamed(k) => {
                rec.outspends.get_mut(&id).unwrap()[vout(k)].spending_txid = None;
            }
        }
    }
    case
}

/// The cases [`card_parties`] has, by number.
const PARTIES: [&str; 23] = [
    "signed-alone",
    "not-signed-alone",
    "two-equal-outputs",
    "equal-outputs-over-an-input",
    "handed-on",
    "handed-on-a-block-early",
    "handed-on-10001-sats",
    "handed-on-by-one-address",
    "traders",
    "traders-version-2",
    "traders-a-sequence-not-final",
    "traders-with-a-lock-time",
    "traders-three-addresses",
    "traders-script-second",
    "op-return-of-two",
    "op-return-of-three",
    "paid-to-an-input",
    "both-to-one-address",
    "unconfirmed",
    "input-without-an-address",
    "emptied-like-a-deposit",
    "signed-alone-of-two-addresses",
    "signed-alone-of-one-address-twice",
];

/// Payments whose script type names output *a* at Medium and where the card, asked, would be
/// silent: what several parties built (§3.5), each rule's own boundary beside it, and what
/// §3.2 leaves out for another reason. One ("emptied-like-a-deposit") is a payment the card names, to an address
/// that is later emptied as a service's deposit address is (§3.3a).
fn card_parties(w: &mut World, k: usize) -> Case {
    w.used.push(PARTIES[k]);
    let mut h = w.rng.range(20_000, 60_000);
    if (4..=7).contains(&k) {
        h = if k == 5 { 767_429 } else { 767_430 };
    }
    let v = 8_000_001 + 10 * w.rng.below(100_000);
    let (seed, x) = fed(w, v, h - 1);
    let mut ins = vec![x.clone()];
    let second = match k {
        2 => Some(v + 2_000),
        3 => Some(v + 13_000),
        4 | 5 => Some(9_999),
        6 => Some(10_001),
        7 => Some(9_998),
        8..=13 | 21 | 22 => Some(30_001),
        _ => None,
    };
    if let Some(y) = second {
        let c = if k == 7 || k == 22 {
            // Another coin of the same address.
            coin_at(w, x.address.as_ref().unwrap(), y, h - 2, true)
        } else {
            w.source(y, h - 2, Src::Funded)
        };
        ins.push(c);
    }
    if k == 12 {
        let c = w.source(30_003, h - 2, Src::Funded);
        ins.push(c);
    }
    let total: u64 = ins.iter().map(|c| c.value).sum();
    let (pa, pb) = (w.addr(), w.addr());
    let b_value = match k {
        2 => v - 3_000,
        // More than one of the two input addresses put in.
        3 => v + 5_000,
        4..=7 => ins[1].value,
        _ => total / 100 * 13 + 1,
    };
    let a_value = match k {
        2 | 3 => b_value,
        _ => with_zeros(total - b_value - 3_000, 0),
    };
    let mut outs = vec![
        out(&pa, a_value),
        OutSpec {
            address: Some(pb),
            value: b_value,
            script: ScriptType::P2wsh,
        },
    ];
    let nothing = OutSpec {
        address: None,
        value: 0,
        script: ScriptType::OpReturn,
    };
    match k {
        // The first output the traders' script, but for the last of them.
        8..=12 => outs.swap(0, 1),
        14 => outs[1] = nothing,
        15 => outs.push(nothing),
        16 => outs[0].address = x.address.clone(),
        17 => outs[1].address = Some(pa.clone()),
        _ => {}
    }
    let height = (k != 18).then_some(h);
    let (id, coins) = w.make(&ins, outs, height, |t| {
        if (8..=13).contains(&k) {
            t.version = if k == 9 { 2 } else { 1 };
            t.locktime = if k == 11 { h as u32 } else { 0 };
            if k == 10 {
                t.inputs[1].sequence = 0xffff_fffe;
            }
        }
        match k {
            0 | 21 | 22 => t.inputs[0].signed_alone = Some(true),
            1 => t.inputs[0].signed_alone = Some(false),
            // An input of no known address.
            19 => t.inputs[0].address = None,
            _ => {}
        }
    });
    let a = coins
        .iter()
        .find(|c| c.address.as_ref() == Some(&pa) || c.address == x.address)
        .unwrap()
        .clone();
    if k == 20 {
        emptied_like_a_deposit(w, &pa, &a, &coins[1], h);
    }
    let back = k > 7 && k != 14 && w.rng.chance(35);
    let (s, cfg) = card_seed(w, seed, &id, a.vout, back);
    let mut case = fixed(w, "card", s, cfg);
    if k == 20 || w.rng.chance(50) {
        honest(&mut case);
    }
    case
}

/// `a`, paid at `h`, is paid by three others later, and each payment is swept on by itself with
/// coins of two more addresses to one wallet (§3.3a "Deposit forwarding"); `b`, the payment's
/// other output, is spent by a wallet of other habits, so the card's lead names `a`.
fn emptied_like_a_deposit(w: &mut World, a: &Address, first: &Coin, b: &Coin, h: u64) {
    let to = w.addr();
    let hub = w.addr();
    let other = by("vls").unwrap().habit;
    w.make(
        std::slice::from_ref(b),
        vec![out(&to, b.value - 2_000)],
        Some(h + 1),
        |t| other.apply(t),
    );
    let mut paid = vec![first.clone()];
    for k in 0..3 {
        let from = w.addr();
        let c = coin_at(w, &from, 90_001, h + 1 + k, true);
        let (_, r) = w.make(&[c], vec![out(a, 88_001)], Some(h + 2 + k), |_| {});
        paid.push(r[0].clone());
    }
    for (k, c) in paid.into_iter().enumerate() {
        let mut ins = vec![c];
        for _ in 0..2 {
            let c = w.source(20_001, h, Src::Coinbase);
            ins.push(c);
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        w.make(
            &ins,
            vec![out(&hub, total - 2_000)],
            Some(h + 10 + k as u64),
            |_| {},
        );
    }
}
