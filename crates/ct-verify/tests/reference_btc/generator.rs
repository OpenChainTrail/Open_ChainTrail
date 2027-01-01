//! Deterministic synthetic graphs (xorshift, fixed seeds) for the reference comparison: random
//! "worlds" of transactions grown forward from a seed or backward to it, built from templates
//! for every shape TRACING.md has a rule for (payments with each change signal, peel steps,
//! consolidations and service spends with the one-owner samples, batch payouts, mining
//! payouts, the four CoinJoin kinds with change and coordinator fees, Whirlpool Tx0, Lightning
//! closes, OP_RETURN outputs, inconsistent and unconfirmed transactions), with random
//! settings (hops, budgets, minimum, address checks, stop level, as of a block, peel-chain
//! allowance, continuations). Odd data (missing transactions or spends, a spend without its
//! transaction, failing address checks) is served the way a replay serves a recording. One case
//! in each turn of [`KINDS`] comes from each mode of `boundaries.rs`, which puts one rule's
//! boundary where it decides. A part of the run traces with the score card on ([`card_case`]).

use std::collections::{BTreeMap, HashMap, HashSet};

use ct_core::{
    Address, BlockRef, Chain, Confidence, Label, OutputSpend, ScriptType, SignatureKind, TxInput,
    TxOutput, UtxoTx,
};
use ct_trace::testing::Recording;
use ct_trace::{Direction, Seed, TraceConfig};

#[path = "boundaries.rs"]
pub mod boundaries;
#[path = "label_cases.rs"]
pub mod label_cases;

/// The first page of an address's history as the in-memory provider serves it: its
/// confirmed transactions (paying or spending it), newest block first, 25 of them.
pub fn history_page(txs: &BTreeMap<String, UtxoTx>, a: &Address) -> Vec<UtxoTx> {
    let mut v = history_all(txs, a);
    v.truncate(25);
    v
}

/// The next 25, after the transaction `after`.
pub fn history_next(txs: &BTreeMap<String, UtxoTx>, a: &Address, after: &str) -> Vec<UtxoTx> {
    let all = history_all(txs, a);
    let at = all.iter().position(|t| t.txid == after);
    let from = at.map_or(all.len(), |i| i + 1);
    all.into_iter().skip(from).take(25).collect()
}

fn history_all(txs: &BTreeMap<String, UtxoTx>, a: &Address) -> Vec<UtxoTx> {
    let mut v: Vec<&UtxoTx> = txs
        .values()
        .filter(|t| t.block.is_some())
        .filter(|t| {
            t.inputs.iter().any(|i| i.address.as_ref() == Some(a))
                || t.outputs.iter().any(|o| o.address.as_ref() == Some(a))
        })
        .collect();
    v.sort_by(|x, y| {
        let h = |t: &UtxoTx| t.block.as_ref().map(|b| b.height);
        h(y).cmp(&h(x)).then(x.txid.cmp(&y.txid))
    });
    v.into_iter().cloned().collect()
}

/// Puts the first page of `a`'s history into a recording, and the next one of a full page.
fn put_history(
    histories: &mut BTreeMap<String, Vec<UtxoTx>>,
    txs: &BTreeMap<String, UtxoTx>,
    a: &Address,
) {
    let page = history_page(txs, a);
    if let Some(last) = page.get(24).map(|t| t.txid.clone()) {
        let key = ct_trace::testing::history_key(a, Some(&last));
        histories.insert(key, history_next(txs, a, &last));
    }
    histories.insert(a.as_str().to_string(), page);
}

/// Spends as the in-memory provider derives them: the transaction whose input spends each
/// output, if any (the generator never spends an output twice).
pub fn derive_spends(txs: &BTreeMap<String, UtxoTx>, tx: &UtxoTx) -> Vec<OutputSpend> {
    tx.outputs
        .iter()
        .map(|o| {
            let spender = txs.values().find_map(|t| {
                t.inputs
                    .iter()
                    .position(|i| {
                        i.prev_txid.as_deref() == Some(&tx.txid) && i.prev_vout == o.index
                    })
                    .map(|vin| (t, vin as u32))
            });
            match spender {
                Some((t, vin)) => OutputSpend {
                    spent: true,
                    spending_txid: Some(t.txid.clone()),
                    spending_vin: Some(vin),
                    block: t.block.clone(),
                },
                None => OutputSpend {
                    spent: false,
                    spending_txid: None,
                    spending_vin: None,
                    block: None,
                },
            }
        })
        .collect()
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
        for _ in 0..4 {
            r.next();
        }
        r
    }

    pub fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }

    /// Inclusive.
    pub fn range(&mut self, lo: u64, hi: u64) -> u64 {
        if hi <= lo {
            lo
        } else {
            lo + self.below(hi - lo + 1)
        }
    }

    pub fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }

    pub fn pick<T: Clone>(&mut self, v: &[T]) -> T {
        v[self.below(v.len() as u64) as usize].clone()
    }

    pub fn weighted<T: Copy>(&mut self, v: &[(T, u64)]) -> T {
        let total: u64 = v.iter().map(|x| x.1).sum();
        let mut r = self.below(total);
        for &(t, w) in v {
            if r < w {
                return t;
            }
            r -= w;
        }
        v[0].0
    }
}

/// One synthetic case: a graph, a seed and settings, and how the data is served.
pub struct Case {
    pub name: String,
    pub seed: Seed,
    pub config: TraceConfig,
    pub txs: BTreeMap<String, UtxoTx>,
    pub summaries: HashMap<Address, (u64, u64)>,
    pub failing: Vec<Address>,
    /// `Some`: served exactly as this recording (odd data); `None`: by the in-memory provider.
    pub replay: Option<Recording>,
    /// Labels on: each labelled address's label. Empty: labels off.
    pub labels: BTreeMap<Address, Label>,
}

#[derive(Debug, Clone)]
pub struct Coin {
    pub txid: String,
    pub vout: u32,
    pub address: Option<Address>,
    pub value: u64,
    pub script: ScriptType,
    /// `None`: in an unconfirmed transaction.
    pub height: Option<u64>,
}

#[derive(Clone)]
struct OutSpec {
    address: Option<Address>,
    value: u64,
    script: ScriptType,
}

fn out(a: &Address, value: u64) -> OutSpec {
    OutSpec {
        address: Some(a.clone()),
        value,
        script: ScriptType::P2wpkh,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum T {
    Payment,
    Peel,
    Consolidation,
    ServiceSpend,
    Batch,
    Whirlpool,
    WabiSabi,
    Chip,
    Generic,
    Tx0,
    Close,
    Inconsistent,
}

/// How the fresh inputs a consolidation adds were funded: what its samples will find.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Src {
    Coinbase,
    Funded,
    Old,
    CoinJoin,
    Funder,
    Missing,
}

const MULTISIG: &str = "OP_PUSHNUM_2 OP_PUSHBYTES_33";

fn block_time(height: u64) -> u64 {
    1_700_000_000 + height * 600
}

pub struct World {
    pub rng: Rng,
    pub txs: BTreeMap<String, UtxoTx>,
    next_addr: u64,
    /// Transactions left out of the data (served as missing).
    missing: HashSet<String>,
    /// Outputs not spent yet, for joining routes (backward).
    spare: Vec<Coin>,
    funder: Option<Address>,
    /// Templates used, for the case's name.
    pub used: Vec<&'static str>,
    /// Activity set by a scenario (busy addresses, failing checks).
    busy: Vec<(Address, (u64, u64))>,
    fail: Vec<Address>,
    /// Addresses whose history page is left out of the data (its read fails).
    no_history: Vec<Address>,
}

impl World {
    pub fn new(seed: u64) -> World {
        World {
            rng: Rng::new(seed),
            txs: BTreeMap::new(),
            next_addr: 0,
            missing: HashSet::new(),
            spare: Vec::new(),
            funder: None,
            used: Vec::new(),
            busy: Vec::new(),
            fail: Vec::new(),
            no_history: Vec::new(),
        }
    }

    pub fn addr(&mut self) -> Address {
        self.next_addr += 1;
        let mut h = [0u8; 20];
        h[..8].copy_from_slice(&self.next_addr.to_be_bytes());
        let r = self.rng.next().to_be_bytes();
        h[8..16].copy_from_slice(&r);
        h[16] = 0xc7;
        Address::bitcoin_p2pkh(h)
    }

    fn txid(&mut self) -> String {
        loop {
            let id = format!(
                "{:016x}{:016x}{:016x}{:016x}",
                self.rng.next(),
                self.rng.next(),
                self.rng.next(),
                self.rng.next()
            );
            if !self.txs.contains_key(&id) {
                return id;
            }
        }
    }

    fn script(&mut self) -> ScriptType {
        let k = self.rng.weighted(&[(0u8, 50), (1, 25), (2, 15), (3, 10)]);
        [
            ScriptType::P2wpkh,
            ScriptType::P2pkh,
            ScriptType::P2sh,
            ScriptType::P2tr,
        ][k as usize]
            .clone()
    }

    /// Build and store a transaction; returns its outputs as coins.
    fn make(
        &mut self,
        ins: &[Coin],
        outs: Vec<OutSpec>,
        height: Option<u64>,
        tweak: impl FnOnce(&mut UtxoTx),
    ) -> (String, Vec<Coin>) {
        let id = self.txid();
        let total_in: u64 = ins.iter().map(|c| c.value).sum();
        let total_out: u64 = outs.iter().map(|o| o.value).sum();
        let mut t = UtxoTx {
            chain: Chain::Bitcoin,
            txid: id.clone(),
            block: height.map(|h| BlockRef {
                height: h,
                hash: format!("{h:064x}"),
                time: block_time(h),
            }),
            version: 2,
            locktime: 0,
            inputs: ins
                .iter()
                .map(|c| TxInput {
                    prev_txid: Some(c.txid.clone()),
                    prev_vout: c.vout,
                    address: c.address.clone(),
                    value: c.value,
                    script_type: Some(c.script.clone()),
                    is_coinbase: false,
                    sequence: u32::MAX,
                    witness_script: None,
                    signed_alone: None,
                    signature: None,
                    keys: None,
                })
                .collect(),
            outputs: outs
                .iter()
                .enumerate()
                .map(|(n, o)| TxOutput {
                    index: n as u32,
                    address: o.address.clone(),
                    value: o.value,
                    script_type: o.script.clone(),
                    script_pubkey: String::new(),
                })
                .collect(),
            fee: total_in.saturating_sub(total_out),
            vsize: 200,
        };
        tweak(&mut t);
        let coins = t
            .outputs
            .iter()
            .map(|o| Coin {
                txid: id.clone(),
                vout: o.index,
                address: o.address.clone(),
                value: o.value,
                script: o.script_type.clone(),
                height,
            })
            .collect();
        self.txs.insert(id.clone(), t);
        (id, coins)
    }

    fn coinbase(&mut self, outs: Vec<OutSpec>, height: u64) -> (String, Vec<Coin>) {
        self.make(&[], outs, Some(height), |t| {
            t.inputs.push(TxInput {
                prev_txid: None,
                prev_vout: u32::MAX,
                address: None,
                value: 0,
                script_type: None,
                is_coinbase: true,
                sequence: u32::MAX,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            });
            t.fee = 0;
        })
    }

    /// A coin of `value` from outside the traced graph, made at `height`.
    fn source(&mut self, value: u64, height: u64, kind: Src) -> Coin {
        let a = self.addr();
        let h = height.max(2);
        match kind {
            Src::Coinbase => {
                let (_, c) = self.coinbase(vec![out(&a, value)], h);
                c[0].clone()
            }
            Src::Funded | Src::Old | Src::Missing => {
                let h = if kind == Src::Old {
                    h.saturating_sub(13_000 + self.rng.below(20_000)).max(2)
                } else {
                    h
                };
                let cb = self.source(value + 5_000, h.saturating_sub(1).max(1), Src::Coinbase);
                let (id, c) = self.make(&[cb], vec![out(&a, value)], Some(h), |_| {});
                if kind == Src::Missing {
                    self.missing.insert(id);
                }
                c[0].clone()
            }
            Src::CoinJoin => {
                let e = value;
                let mut ins = Vec::new();
                for _ in 0..5 {
                    ins.push(self.source(e + 3_000, h.saturating_sub(2).max(1), Src::Coinbase));
                }
                let mut outs = vec![out(&a, e)];
                for _ in 0..4 {
                    let b = self.addr();
                    outs.push(out(&b, e));
                }
                let (_, c) = self.make(&ins, outs, Some(h), |_| {});
                c[0].clone()
            }
            Src::Funder => {
                let f = match &self.funder {
                    Some(f) => f.clone(),
                    None => {
                        let f = self.addr();
                        self.funder = Some(f.clone());
                        f
                    }
                };
                let (_, cb) =
                    self.coinbase(vec![out(&f, value + 7_000)], h.saturating_sub(1).max(1));
                let (_, c) = self.make(&cb, vec![out(&a, value)], Some(h), |_| {});
                c[0].clone()
            }
        }
    }

    fn src_kind(&mut self) -> Src {
        self.rng.weighted(&[
            (Src::Coinbase, 30),
            (Src::Funded, 40),
            (Src::Old, 10),
            (Src::CoinJoin, 5),
            (Src::Funder, 5),
            (Src::Missing, 2),
        ])
    }

    fn fresh(&mut self, value: u64, height: u64) -> Coin {
        let k = self.src_kind();
        let k = if k == Src::CoinJoin && value < 20_000 {
            Src::Funded
        } else {
            k
        };
        self.source(value, height, k)
    }

    /// Split `total` into `n` random parts (each at least 1 when `total` allows).
    fn split(&mut self, total: u64, n: usize) -> Vec<u64> {
        if n == 0 {
            return Vec::new();
        }
        let mut cuts: Vec<u64> = (0..n - 1).map(|_| self.rng.below(total + 1)).collect();
        cuts.sort();
        let mut parts = Vec::with_capacity(n);
        let mut prev = 0;
        for c in cuts {
            parts.push(c - prev);
            prev = c;
        }
        parts.push(total - prev);
        parts
    }

    /// A tx of template `t` spending `main` (plus any inputs the template adds), at `height`.
    pub fn spend(&mut self, t: T, main: Vec<Coin>, height: Option<u64>) -> (String, Vec<Coin>) {
        let h =
            height.unwrap_or_else(|| main.iter().filter_map(|c| c.height).max().unwrap_or(10) + 1);
        self.used.push(match t {
            T::Payment => "payment",
            T::Peel => "peel",
            T::Consolidation => "consolidation",
            T::ServiceSpend => "service-spend",
            T::Batch => "batch",
            T::Whirlpool => "whirlpool",
            T::WabiSabi => "wabisabi",
            T::Chip => "chip",
            T::Generic => "generic",
            T::Tx0 => "tx0",
            T::Close => "close",
            T::Inconsistent => "inconsistent",
        });
        match t {
            T::Payment => self.payment(main, height),
            T::Peel => self.peel(main, height),
            T::Consolidation | T::ServiceSpend => {
                self.consolidation(main, height, h, t == T::ServiceSpend)
            }
            T::Batch => self.batch(main, height, h),
            T::Whirlpool => self.whirlpool(main, height, h),
            T::WabiSabi => self.wabisabi(main, height, h),
            T::Chip => self.chip(main, height, h),
            T::Generic => self.generic(main, height, h),
            T::Tx0 => self.tx0(main, height, h),
            T::Close => self.close(main, height),
            T::Inconsistent => {
                let total: u64 = main.iter().map(|c| c.value).sum();
                let a = self.addr();
                let b = self.addr();
                let outs = vec![out(&a, total / 2 + 1_000), out(&b, total / 2 + 1_000)];
                self.make(&main, outs, height, |_| {})
            }
        }
    }

    fn fee(&mut self, total: u64) -> u64 {
        (total / 50).min(self.rng.range(0, 3_000))
    }

    fn payment(&mut self, main: Vec<Coin>, height: Option<u64>) -> (String, Vec<Coin>) {
        let total: u64 = main.iter().map(|c| c.value).sum();
        let fee = self.fee(total);
        let avail = total - fee;
        let n = self.rng.weighted(&[(1usize, 20), (2, 55), (3, 25)]);
        let mut values = self.split(avail, n);
        // Round payment: one output round, the rest of the value in the other.
        if n == 2 && self.rng.chance(30) && avail > 30_000 {
            let round = (self.rng.range(1, avail / 10_000 - 1)) * 10_000;
            values = vec![round, avail - round];
            if self.rng.chance(50) {
                values.swap(0, 1);
            }
        }
        let in_script = main[0].script.clone();
        let mut outs: Vec<OutSpec> = values
            .iter()
            .map(|&v| {
                let a = self.addr();
                let s = self.script();
                OutSpec {
                    address: Some(a),
                    value: v,
                    script: s,
                }
            })
            .collect();
        // Script type: exactly one output of the inputs' type.
        if self.rng.chance(30) {
            let k = self.rng.below(outs.len() as u64) as usize;
            for (i, o) in outs.iter_mut().enumerate() {
                o.script = if i == k {
                    in_script.clone()
                } else if in_script == ScriptType::P2pkh {
                    ScriptType::P2sh
                } else {
                    ScriptType::P2pkh
                };
            }
        }
        // Address reuse: change back to an input's address.
        if self.rng.chance(25) && main[0].address.is_some() {
            let k = self.rng.below(outs.len() as u64) as usize;
            outs[k].address = main[self.rng.below(main.len() as u64) as usize]
                .address
                .clone();
        }
        if self.rng.chance(4) {
            let k = self.rng.below(outs.len() as u64) as usize;
            outs[k].address = None;
            outs[k].script = ScriptType::P2pk;
        }
        if self.rng.chance(10) {
            let v = if self.rng.chance(20) && outs[0].value > 1_000 {
                outs[0].value -= 600;
                600
            } else {
                0
            };
            let k = self.rng.below(outs.len() as u64 + 1) as usize;
            outs.insert(
                k,
                OutSpec {
                    address: None,
                    value: v,
                    script: ScriptType::OpReturn,
                },
            );
        }
        self.make(&main, outs, height, |_| {})
    }

    fn peel(&mut self, main: Vec<Coin>, height: Option<u64>) -> (String, Vec<Coin>) {
        let main: Vec<Coin> = main.into_iter().take(2).collect();
        let total: u64 = main.iter().map(|c| c.value).sum();
        let fee = self.fee(total);
        let avail = total - fee;
        let pct = if self.rng.chance(85) {
            self.rng.range(2, 16)
        } else {
            self.rng.range(17, 45)
        };
        let mut pay = (avail * pct / 100).max(1);
        if self.rng.chance(40) && pay > 20_000 {
            pay = pay / 10_000 * 10_000;
        }
        let pay = pay.min(avail);
        let mut change = avail - pay;
        if change.is_multiple_of(10) && change > 0 {
            change -= 1;
        }
        let pa = self.addr();
        let in_script = main[0].script.clone();
        let other = if in_script == ScriptType::P2pkh {
            ScriptType::P2sh
        } else {
            ScriptType::P2pkh
        };
        let ca = if self.rng.chance(45) {
            main[0].address.clone().unwrap_or_else(|| self.addr())
        } else {
            self.addr()
        };
        let script_signal = self.rng.chance(50);
        let mut outs = vec![
            OutSpec {
                address: Some(pa),
                value: pay,
                script: if script_signal {
                    other.clone()
                } else {
                    in_script.clone()
                },
            },
            OutSpec {
                address: Some(ca),
                value: change,
                script: in_script,
            },
        ];
        if self.rng.chance(50) {
            outs.swap(0, 1);
        }
        if self.rng.chance(8) {
            outs.push(OutSpec {
                address: None,
                value: 0,
                script: ScriptType::OpReturn,
            });
        }
        self.make(&main, outs, height, |_| {})
    }

    fn consolidation(
        &mut self,
        main: Vec<Coin>,
        height: Option<u64>,
        h: u64,
        service: bool,
    ) -> (String, Vec<Coin>) {
        let n_addr = self.rng.weighted(&[
            (19usize, 5),
            (20, 10),
            (30, 15),
            (49, 10),
            (50, 25),
            (60, 20),
            (75, 15),
        ]);
        let postmix = self.rng.chance(25);
        let kind = if postmix && self.rng.chance(70) {
            Src::CoinJoin
        } else {
            self.rng.weighted(&[
                (Src::Funded, 30),
                (Src::Old, 25),
                (Src::CoinJoin, 15),
                (Src::Funder, 20),
                (Src::Missing, 5),
                (Src::Coinbase, 5),
            ])
        };
        let mut ins = main.clone();
        let mut addrs: HashSet<Address> = main.iter().filter_map(|c| c.address.clone()).collect();
        let big = main.iter().map(|c| c.value).max().unwrap_or(100_000);
        let mut k = 0;
        while addrs.len() < n_addr {
            // The five largest decide the samples: make them of the chosen kind.
            let v = match (postmix, k < 6) {
                (true, true) => std_at_least(big + 1_000 + 1_000 * k as u64),
                (true, false) => self
                    .rng
                    .pick(&[100_000u64, 1_000_000, 50_000, 200_000, 20_000])
                    .min(std_at_least(big)),
                (false, true) => big + 1_000 + self.rng.range(0, big),
                (false, false) => self.rng.range(10_000, big.max(20_000)),
            };
            let src = if k < 6 { kind } else { self.src_kind() };
            let src = if src == Src::Missing && k >= 6 {
                Src::Funded
            } else {
                src
            };
            let back = self.rng.range(1, 30);
            let c = self.source(v, h.saturating_sub(back), src);
            if let Some(a) = &c.address {
                addrs.insert(a.clone());
            }
            ins.push(c.clone());
            // Sometimes the same address twice.
            if self.rng.chance(10) {
                let v = if postmix {
                    100_000
                } else {
                    self.rng.range(10_000, 50_000)
                };
                let mut d = self.source(v, h.saturating_sub(5), Src::Coinbase);
                if let (Some(a), Some(t)) = (c.address.clone(), self.txs.get_mut(&d.txid)) {
                    t.outputs[0].address = Some(a.clone());
                    d.address = Some(a);
                }
                ins.push(d);
            }
            k += 1;
        }
        if self.rng.chance(10) {
            let mut d = self.source(
                if postmix { 50_000 } else { 30_000 },
                h.saturating_sub(3),
                Src::Coinbase,
            );
            if let Some(t) = self.txs.get_mut(&d.txid) {
                t.outputs[0].address = None;
                t.outputs[0].script_type = ScriptType::P2pk;
            }
            d.address = None;
            d.script = ScriptType::P2pk;
            ins.push(d);
        }
        // Shuffle a little so the main coin is not always first.
        let n = ins.len();
        for i in 0..n {
            let j = self.rng.below(n as u64) as usize;
            ins.swap(i, j);
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let fee = self.fee(total);
        let avail = total - fee;
        let outs = if service {
            let r = self.rng.range(3, (addrs.len() / 5).max(3) as u64 + 1) as usize;
            let values = self.split(avail, r);
            values
                .into_iter()
                .map(|v| {
                    let a = self.addr();
                    out(&a, v)
                })
                .collect()
        } else if self.rng.chance(40) {
            // Regathering shape: a chosen amount plus change.
            let chosen = (avail / 2 / 1_000_000).max(1) * 1_000_000;
            let chosen = if chosen >= avail { avail / 2 } else { chosen };
            let a = self.addr();
            let b = self.addr();
            let mut rest = avail - chosen;
            if rest.is_multiple_of(1_000_000) {
                rest -= 1;
            }
            vec![out(&a, chosen), out(&b, rest)]
        } else if self.rng.chance(50) {
            let a = self.addr();
            vec![out(&a, avail)]
        } else {
            let a = self.addr();
            let b = self.addr();
            let x = self.rng.range(1, avail - 1);
            vec![out(&a, x), out(&b, avail - x)]
        };
        self.make(&ins, outs, height, |_| {})
    }

    fn batch(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let n = self.rng.weighted(&[
            (19usize, 5),
            (20, 10),
            (35, 10),
            (50, 25),
            (70, 15),
            (100, 20),
            (120, 15),
        ]);
        let mut ins = main;
        let extra = self.rng.range(0, 3);
        for _ in 0..extra {
            let v = self.rng.range(50_000, 5_000_000);
            let k = if self.rng.chance(60) {
                Src::Coinbase
            } else {
                self.src_kind()
            };
            let back = self.rng.range(1, 50);
            ins.push(self.source(v, h.saturating_sub(back), k));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let fee = self.fee(total);
        let values = self.split(total - fee, n);
        let mut outs: Vec<OutSpec> = values
            .into_iter()
            .map(|v| {
                let a = self.addr();
                out(&a, v)
            })
            .collect();
        if self.rng.chance(10) {
            outs[0].address = None;
            outs[0].script = ScriptType::P2pk;
        }
        self.make(&ins, outs, height, |_| {})
    }

    fn whirlpool(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let n = self.rng.range(5, 8) as usize;
        let mut ins: Vec<Coin> = main.into_iter().take(n - 1).collect();
        let e = ins
            .iter()
            .map(|c| c.value)
            .min()
            .unwrap_or(100_000)
            .saturating_sub(500)
            .max(1_000);
        while ins.len() < n {
            let v = e + self.rng.range(0, 2_000);
            let c = self.source(v, h.saturating_sub(3), Src::Funded);
            ins.push(c);
        }
        let outs: Vec<OutSpec> = (0..n)
            .map(|_| {
                let a = self.addr();
                out(&a, e)
            })
            .collect();
        self.make(&ins, outs, height, |_| {})
    }

    fn wabisabi(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let n_in = self.rng.range(50, 56) as usize;
        let n_out = self.rng.range(50, 60) as usize;
        let mut ins = main;
        while ins.len() < n_in {
            let v = self.rng.range(200_000, 3_000_000);
            ins.push(self.source(v, h.saturating_sub(4), Src::Coinbase));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let avail = total - total / 100;
        let denoms = [
            5_000u64, 8_192, 10_000, 16_384, 19_683, 20_000, 50_000, 100_000, 131_072, 200_000,
            262_144, 500_000,
        ];
        let std_share = self.rng.range(45, 90);
        let mut outs = Vec::new();
        let mut used = 0;
        for i in 0..n_out - 1 {
            let v = if (i as u64 * 100) < std_share * n_out as u64 {
                self.rng.pick(&denoms)
            } else {
                self.rng.range(6_000, 400_000)
            };
            used += v;
            let a = self.addr();
            outs.push(out(&a, v));
        }
        let a = self.addr();
        outs.push(out(&a, avail.saturating_sub(used).max(1)));
        if self.rng.chance(15) {
            // A few outputs to repeated addresses.
            for i in 1..6 {
                outs[i].address = outs[0].address.clone();
            }
        }
        self.make(&ins, outs, height, |_| {})
    }

    fn chip(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let total_main: u64 = main.iter().map(|c| c.value).sum();
        let k = (0..14)
            .rev()
            .find(|&k| (100_000u64 << k) * 5 <= total_main)
            .unwrap_or(0);
        let k = if self.rng.chance(30) && k > 0 {
            k - 1
        } else {
            k
        };
        let e = 100_000u64 << k;
        let e = if self.rng.chance(8) { e + 1 } else { e };
        let n = self.rng.range(5, 9) as usize;
        let rem = if self.rng.chance(50) {
            self.rng.range(1, e / 10)
        } else {
            0
        };
        let need = e * n as u64 + rem + 2_000;
        let mut ins = main;
        let have: u64 = ins.iter().map(|c| c.value).sum();
        if have < need {
            ins.push(self.source(need - have, h.saturating_sub(2), Src::Funded));
        } else if ins
            .iter()
            .filter_map(|c| c.address.clone())
            .collect::<HashSet<_>>()
            .len()
            < 2
        {
            ins.push(self.source(20_000, h.saturating_sub(2), Src::Funded));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let mut outs: Vec<OutSpec> = (0..n)
            .map(|_| {
                let a = self.addr();
                out(&a, e)
            })
            .collect();
        let mut rest = total - e * n as u64 - 1_000;
        if rem > 0 {
            let a = self.addr();
            outs.push(out(&a, rem));
            rest -= rem;
        }
        // Whatever is left is the fee, unless the chips would not cover it.
        let _ = rest;
        self.make(&ins, outs, height, |_| {})
    }

    /// A generic (JoinMarket-style) round: `count` equal outputs, each participant's change,
    /// sometimes a coordinator's fee, sometimes a second level (Wasabi 1.x).
    fn generic(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let count = self
            .rng
            .weighted(&[(3usize, 35), (4, 25), (5, 20), (7, 10), (2, 5), (9, 5)]);
        let mut ins = main;
        let smallest = ins.iter().map(|c| c.value).min().unwrap_or(1_000_000);
        let e = (smallest * self.rng.range(30, 90) / 100).max(20_000);
        let e = if e >= smallest {
            smallest.saturating_sub(15_000).max(1)
        } else {
            e
        };
        while ins.len() < count {
            let v = e + self.rng.range(0, e) + 15_000;
            let c = self.source(v, h.saturating_sub(3), Src::Funded);
            ins.push(c);
        }
        if self.rng.chance(15) {
            // An ambiguous pair: two inputs whose changes would match the same output.
            let v = ins[0].value + 3;
            ins.push(self.source(v, h.saturating_sub(3), Src::Funded));
        }
        let mut outs: Vec<OutSpec> = (0..count)
            .map(|_| {
                let a = self.addr();
                out(&a, e)
            })
            .collect();
        let mut used: u64 = e * count as u64;
        if self.rng.chance(15) {
            // A second level (Wasabi 1.x): two outputs of about 2e, paid by their own input.
            let level = 2 * e + 7;
            ins.push(self.source(2 * level + 20_000, h.saturating_sub(3), Src::Funded));
            for _ in 0..2 {
                let a = self.addr();
                outs.push(out(&a, level));
            }
            used += 2 * level;
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        for input in &ins {
            let v = input.value;
            if v <= e + 2_000 || self.rng.chance(15) {
                continue;
            }
            let fee = self.rng.range(0, 9_000).min(v - e - 1);
            let c = v - e - fee;
            if used + c > total {
                continue;
            }
            used += c;
            let a = self.addr();
            outs.push(out(&a, c));
        }
        if self.rng.chance(35) && total > used + 10_000 {
            // The coordinator's fee.
            let a = self.addr();
            let fee = (total - used) / 2;
            outs.push(out(&a, fee));
        }
        if self.rng.chance(10) {
            // Equal outputs to one address: one owner, not a CoinJoin.
            outs[1].address = outs[0].address.clone();
            let k = 2 % outs.len();
            outs[k].address = outs[0].address.clone();
        }
        let n = outs.len();
        for i in 0..n {
            let j = self.rng.below(n as u64) as usize;
            outs.swap(i, j);
        }
        self.make(&ins, outs, height, |_| {})
    }

    fn tx0(&mut self, main: Vec<Coin>, height: Option<u64>, h: u64) -> (String, Vec<Coin>) {
        let pools = [100_000u64, 1_000_000, 5_000_000, 50_000_000];
        let have: u64 = main.iter().map(|c| c.value).sum();
        let pool = pools
            .iter()
            .rev()
            .copied()
            .find(|&p| p * 3 < have)
            .unwrap_or(100_000);
        let pool = if self.rng.chance(20) {
            self.rng.pick(&pools)
        } else {
            pool
        };
        let premix = match self.rng.below(10) {
            0 => pool,                      // exactly the pool: not a Tx0
            1 => pool + pool * 5 / 100,     // the upper bound
            2 => pool + pool * 5 / 100 + 1, // just past it
            _ => pool + self.rng.range(1, pool * 5 / 100),
        };
        let n = self
            .rng
            .weighted(&[(1usize, 5), (2, 20), (3, 25), (5, 25), (8, 15), (20, 10)]);
        let fee_value = self
            .rng
            .weighted(&[(pool / 20, 45), (pool / 40, 25), (pool / 30, 30)]);
        let mut ins = main;
        let need = premix * n as u64 + fee_value + 50_000;
        let have: u64 = ins.iter().map(|c| c.value).sum();
        if have < need {
            ins.push(self.source(need - have, h.saturating_sub(2), Src::Funded));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let mut outs: Vec<OutSpec> = (0..n)
            .map(|_| {
                let a = self.addr();
                out(&a, premix)
            })
            .collect();
        let a = self.addr();
        outs.push(out(&a, fee_value));
        let change = total - premix * n as u64 - fee_value - 1_500;
        let others = self.rng.range(1, 3);
        let parts = self.split(change, others as usize);
        for p in parts {
            let a = self.addr();
            outs.push(out(&a, p));
        }
        if n >= 3 && self.rng.chance(30) {
            // Enough inputs from enough addresses that the Tx0 also meets the generic
            // CoinJoin rule (§3.2: then no change guess).
            while ins.len() < n {
                let c = self.source(30_000, h.saturating_sub(2), Src::Funded);
                ins.push(c);
            }
            let total: u64 = ins.iter().map(|c| c.value).sum();
            let last = outs.len() - 1;
            outs[last].value += total - outs.iter().map(|o| o.value).sum::<u64>() - 1_500;
        }
        let op_returns = self.rng.weighted(&[(1usize, 88), (0, 6), (2, 6)]);
        for _ in 0..op_returns {
            let k = self.rng.below(outs.len() as u64 + 1) as usize;
            outs.insert(
                k,
                OutSpec {
                    address: None,
                    value: 0,
                    script: ScriptType::OpReturn,
                },
            );
        }
        if self.rng.chance(8) && n >= 2 {
            let i = outs.iter().position(|o| o.value == premix).unwrap();
            let j = outs.iter().rposition(|o| o.value == premix).unwrap();
            outs[j].address = outs[i].address.clone();
        } else if self.rng.chance(10) {
            // A premix output's address also on the change.
            let i = outs.iter().position(|o| o.value == premix).unwrap();
            if let Some(j) = outs
                .iter()
                .rposition(|o| o.value != premix && o.script != ScriptType::OpReturn)
            {
                outs[j].address = outs[i].address.clone();
            }
        }
        self.make(&ins, outs, height, |_| {})
    }

    fn close(&mut self, main: Vec<Coin>, height: Option<u64>) -> (String, Vec<Coin>) {
        let c = main[0].clone();
        let total = c.value;
        let fee = self.fee(total);
        let force = self.rng.chance(35);
        let n = if force {
            self.rng.range(1, 4) as usize
        } else {
            self.rng.weighted(&[(1usize, 40), (2, 50), (3, 10)])
        };
        let values = self.split(total - fee, n);
        let outs: Vec<OutSpec> = values
            .into_iter()
            .map(|v| {
                let a = self.addr();
                out(&a, v)
            })
            .collect();
        let k1 = format!(
            "02{:016x}{:016x}{:016x}{:016x}",
            self.rng.next(),
            self.rng.next(),
            self.rng.next(),
            self.rng.next()
        );
        let k2 = format!(
            "03{:016x}{:016x}{:016x}{:016x}",
            self.rng.next(),
            self.rng.next(),
            self.rng.next(),
            self.rng.next()
        );
        let bad = self.rng.chance(8);
        // §3.3: the two key items are not examined, whatever their length or characters.
        let k2 = if self.rng.chance(8) {
            k2[..64].to_string()
        } else if self.rng.chance(12) {
            format!("{k2}ab")
        } else {
            k2
        };
        let k1 = match self.rng.below(16) {
            0 => "OP_0".to_string(),
            1 => "zz".to_string(),
            _ => k1,
        };
        let ws = if bad {
            format!("{MULTISIG} {k1} OP_PUSHNUM_2 OP_CHECKMULTISIG")
        } else {
            format!("{MULTISIG} {k1} OP_PUSHBYTES_33 {k2} OP_PUSHNUM_2 OP_CHECKMULTISIG")
        };
        // "Separated by runs of whitespace": now and then two spaces, or a tab, a line break
        // or other Unicode whitespace, between two items.
        let ws = if self.rng.chance(16) {
            let sep = self.rng.pick(&["  ", "\t", "\n", " \u{a0}"]);
            ws.replacen(" OP_PUSHNUM_2", &format!("{sep}OP_PUSHNUM_2"), 1)
        } else {
            ws
        };
        let lock = 0x2000_0000 | (self.rng.below(1 << 24) as u32);
        let seq = 0x8000_0000 | (self.rng.below(1 << 24) as u32);
        let half_force = self.rng.chance(20);
        self.make(&[c], outs, height, move |t| {
            t.inputs[0].witness_script = Some(ws);
            t.inputs[0].script_type = Some(ScriptType::P2wsh);
            if force {
                t.locktime = lock;
                t.inputs[0].sequence = if half_force { 0x7000_0000 } else { seq };
            }
        })
    }
}

// ---- cases ----

/// The smallest of 10ⁿ, 2·10ⁿ, 5·10ⁿ (standard denominations) at least `x`.
fn std_at_least(x: u64) -> u64 {
    let mut p = 10_000u64;
    loop {
        for m in [1, 2, 5] {
            if p * m >= x {
                return p * m;
            }
        }
        p *= 10;
    }
}

/// A seed's input value: small, ordinary or large.
fn value(r: &mut Rng) -> u64 {
    match r.weighted(&[(0u8, 10), (1, 60), (2, 30)]) {
        0 => r.range(1_000, 99_999),
        1 => r.range(100_000, 5_000_000),
        _ => r.range(10_000_000, 900_000_000),
    }
}

/// Settings drawn for a case.
fn settings(w: &mut World, direction: Direction) -> TraceConfig {
    let r = &mut w.rng;
    TraceConfig {
        direction,
        max_hops: r.weighted(&[(0u32, 3), (1, 15), (2, 30), (3, 25), (4, 15), (8, 12)]),
        max_txs: r.weighted(&[
            (1u32, 8),
            (2, 10),
            (4, 15),
            (8, 20),
            (12, 20),
            (30, 12),
            (100, 15),
        ]),
        min_amount: None,
        check_addresses: r.chance(85),
        stop_confidence: r.weighted(&[
            (Confidence::Medium, 75),
            (Confidence::High, 15),
            (Confidence::Low, 10),
        ]),
        seed_share: None,
        mixed_in: None,
        continued_from: None,
        as_of_height: None,
        max_chain_steps: if r.chance(50) {
            None
        } else {
            Some(r.range(0, 5) as u32)
        },
        change_card: false,
        batch_runs: false,
        change_home: false,
        past_start: false,
    }
}

/// Busy, failing and plain addresses among those in the graph.
fn activity(w: &mut World, case: &mut Case) {
    let mut addrs: Vec<Address> = Vec::new();
    let mut seen = HashSet::new();
    for t in case.txs.values() {
        for a in t.outputs.iter().filter_map(|o| o.address.as_ref()) {
            if seen.insert(a.clone()) {
                addrs.push(a.clone());
            }
        }
    }
    let busy_pct = w.rng.pick(&[0u64, 5, 12, 25]);
    for a in &addrs {
        if w.rng.chance(busy_pct) {
            let counts = w.rng.weighted(&[
                ((1_000u64, 100u64), 20),
                ((5_000, 600), 20),
                ((10_000, 1_000), 15),
                ((40_000, 9_000), 15),
                ((999, 100), 10),
                ((1_000, 99), 10),
                ((10_000, 999), 10),
            ]);
            case.summaries.insert(a.clone(), counts);
        } else if w.rng.chance(2) {
            case.failing.push(a.clone());
        }
    }
}

/// The first transaction a seed names.
fn first_txid(seed: &Seed) -> Option<&String> {
    match seed {
        Seed::Output { txid, .. } | Seed::Payment { txid, .. } | Seed::Tx { txid } => Some(txid),
        Seed::Several { starts } => starts.first().and_then(first_txid),
    }
}

fn amount_of(case: &Case) -> Option<u64> {
    if let Seed::Several { starts } = &case.seed {
        // The sum of the starts' outputs (an output named twice counted twice: such a case is
        // refused anyway).
        return Some(
            starts
                .iter()
                .filter_map(|s| match s {
                    Seed::Output { txid, vout } => {
                        Some(case.txs.get(txid)?.outputs.get(*vout as usize)?.value)
                    }
                    Seed::Payment { txid, address } => Some(
                        case.txs
                            .get(txid)?
                            .outputs
                            .iter()
                            .filter(|o| o.address.as_ref() == Some(address))
                            .map(|o| o.value)
                            .sum(),
                    ),
                    _ => None,
                })
                .sum(),
        );
    }
    let tx = case.txs.get(first_txid(&case.seed)?)?;
    Some(match &case.seed {
        Seed::Output { vout, .. } => tx.outputs.get(*vout as usize)?.value,
        Seed::Payment { address, .. } => tx
            .outputs
            .iter()
            .filter(|o| o.address.as_ref() == Some(address))
            .map(|o| o.value)
            .sum(),
        Seed::Tx { .. } if case.config.direction == Direction::Backward => tx.total_out(),
        Seed::Tx { .. } => tx
            .outputs
            .iter()
            .filter(|o| o.script_type != ScriptType::OpReturn)
            .map(|o| o.value)
            .sum(),
        Seed::Several { .. } => unreachable!(),
    })
}

/// Settings that depend on the graph: the minimum, as of a block, continuations.
fn finish(w: &mut World, case: &mut Case) {
    let amount = amount_of(case).unwrap_or(0);
    let seed_txid = first_txid(&case.seed).cloned().unwrap_or_default();
    let r = &mut w.rng;
    if r.chance(6) && amount > 1 {
        case.config.seed_share = Some(match r.below(12) {
            0 => 0,
            1 => amount + 1,
            2 => amount,
            _ => r.range(1, amount - 1),
        });
    }
    if r.chance(5) {
        case.config.mixed_in = Some(format!("{:064x}", r.next()));
    }
    let traced = case.config.seed_share.unwrap_or(amount).max(1);
    match r.below(10) {
        0..=5 => {}
        6 => case.config.min_amount = Some(traced),
        7 => case.config.min_amount = Some(r.range(1, traced)),
        8 => {
            // Exactly a seed output's part, or an output's value somewhere in the graph.
            let values: Vec<u64> = case
                .txs
                .values()
                .flat_map(|t| t.outputs.iter().map(|o| o.value))
                .filter(|&v| v > 0 && v <= traced)
                .collect();
            if !values.is_empty() {
                case.config.min_amount = Some(r.pick(&values));
            }
        }
        _ => case.config.min_amount = Some(if r.chance(30) { traced + 1 } else { 1 }),
    }
    // As of a block: often exactly the block of some spend after the seed.
    let seed_height = case
        .txs
        .get(&seed_txid)
        .and_then(|t| t.block.as_ref().map(|b| b.height));
    if r.chance(55) {
        let heights: Vec<u64> = case
            .txs
            .values()
            .filter_map(|t| t.block.as_ref().map(|b| b.height))
            .filter(|&h| seed_height.is_none_or(|s| h >= s))
            .collect();
        case.config.as_of_height = match (r.below(10), seed_height) {
            (0, Some(s)) => Some(s.saturating_sub(1)),
            (1, Some(s)) => Some(s),
            (2, _) => Some(10_000_000),
            _ if !heights.is_empty() => Some(r.pick(&heights)),
            _ => None,
        };
    }
}

fn into_case(w: &mut World, name: String, seed: Seed, config: TraceConfig) -> Case {
    let mut case = Case {
        name,
        seed,
        config,
        txs: std::mem::take(&mut w.txs),
        summaries: HashMap::new(),
        failing: Vec::new(),
        replay: None,
        labels: BTreeMap::new(),
    };
    activity(w, &mut case);
    for (a, counts) in std::mem::take(&mut w.busy) {
        case.failing.retain(|f| *f != a);
        case.summaries.insert(a, counts);
    }
    for a in std::mem::take(&mut w.fail) {
        case.summaries.remove(&a);
        if !case.failing.contains(&a) {
            case.failing.push(a);
        }
    }
    finish(w, &mut case);
    if !w.missing.is_empty() {
        let all = case.txs.clone();
        let mut rec = recording(&all, &case.summaries, &case.failing);
        for m in &w.missing {
            rec.txs.remove(m);
        }
        case.replay = Some(rec);
    }
    case
}

/// The data as a recording: every transaction, its spends, and every address's activity
/// (a failing address is left out, so its check fails).
pub fn recording(
    txs: &BTreeMap<String, UtxoTx>,
    summaries: &HashMap<Address, (u64, u64)>,
    failing: &[Address],
) -> Recording {
    let mut rec = Recording::default();
    for t in txs.values() {
        rec.txs.insert(t.txid.clone(), t.clone());
        rec.outspends.insert(t.txid.clone(), derive_spends(txs, t));
        for a in t
            .outputs
            .iter()
            .filter_map(|o| o.address.as_ref())
            .chain(t.inputs.iter().filter_map(|i| i.address.as_ref()))
        {
            if failing.contains(a) {
                continue;
            }
            let (tx_count, spent) = summaries.get(a).copied().unwrap_or((2, 1));
            if tx_count >= 6 && !rec.histories.contains_key(a.as_str()) {
                put_history(&mut rec.histories, txs, a);
                rec.uses
                    .insert(a.as_str().to_string(), said_uses(txs, a, tx_count));
            }
            rec.summaries.insert(
                a.as_str().to_string(),
                ct_core::AddressSummary {
                    address: a.clone(),
                    tx_count,
                    received_outputs: tx_count,
                    received: 0,
                    spent_outputs: spent,
                    spent: 0,
                    // Unconfirmed activity that would make a count just under the threshold
                    // reach it (§3.3a counts transactions and spent outputs).
                    unconfirmed_tx_count: if tx_count == 999 || tx_count == 9_999 {
                        10
                    } else {
                        0
                    },
                    unconfirmed_delta: 0,
                },
            );
        }
    }
    rec
}

fn fwd_templates(focus: Option<T>) -> Vec<(T, u64)> {
    let mut v = vec![
        (T::Payment, 40),
        (T::Peel, 25),
        (T::Consolidation, 6),
        (T::ServiceSpend, 3),
        (T::Batch, 4),
        (T::Whirlpool, 2),
        (T::WabiSabi, 1),
        (T::Chip, 2),
        (T::Generic, 4),
        (T::Tx0, 3),
        (T::Close, 3),
        (T::Inconsistent, 1),
    ];
    if let Some(f) = focus {
        for x in &mut v {
            if x.0 == f {
                x.1 += 60;
            }
        }
    }
    v
}

/// A world grown forward from a seed transaction.
fn forward_world(w: &mut World, focus: Option<T>, seed_t: T) -> String {
    let h0 = w.rng.range(1_000, 40_000);
    let n_in = w.rng.range(1, 3);
    let mut ins = Vec::new();
    for _ in 0..n_in {
        let v = value(&mut w.rng);
        let c = w.fresh(v, h0 - 5);
        ins.push(c);
    }
    let unconfirmed_seed = w.rng.chance(6);
    let (seed, outs) = w.spend(seed_t, ins, if unconfirmed_seed { None } else { Some(h0) });
    let templates = fwd_templates(focus);
    let mut frontier: Vec<(Coin, u32)> = outs
        .into_iter()
        .filter(|c| c.script != ScriptType::OpReturn)
        .map(|c| (c, 0))
        .collect();
    let steps = w.rng.range(2, 18);
    let max_depth = w.rng.range(2, 9) as u32;
    let mut next: Option<usize> = None;
    for _ in 0..steps {
        if frontier.is_empty() {
            break;
        }
        let i = next
            .take()
            .unwrap_or_else(|| w.rng.below(frontier.len() as u64) as usize)
            .min(frontier.len() - 1);
        let (coin, depth) = frontier.remove(i);
        if depth >= max_depth || w.rng.chance(12) {
            continue;
        }
        let t = w.rng.weighted(&templates);
        let mut main = vec![coin];
        if w.rng.chance(15) && !frontier.is_empty() && t != T::Close {
            let j = w.rng.below(frontier.len() as u64) as usize;
            main.push(frontier.remove(j).0);
        }
        if t == T::Payment && w.rng.chance(20) {
            let v = w.rng.range(10_000, 3_000_000);
            let h = main[0].height.unwrap_or(h0);
            main.push(w.fresh(v, h));
        }
        let confirmed = main.iter().all(|c| c.height.is_some());
        let base = main.iter().filter_map(|c| c.height).max().unwrap_or(h0);
        let height = if !confirmed || w.rng.chance(7) {
            None
        } else {
            Some(base + w.rng.range(0, 40))
        };
        let (_, outs) = w.spend(t, main, height);
        let before = frontier.len();
        for o in outs {
            if o.script != ScriptType::OpReturn && o.value > 0 {
                frontier.push((o, depth + 1));
            }
        }
        // Follow a peel chain's change most of the time.
        if t == T::Peel && w.rng.chance(75) && frontier.len() > before {
            let new = &frontier[before..];
            let k = new
                .iter()
                .enumerate()
                .max_by_key(|(_, c)| c.0.value)
                .map(|(k, _)| k)
                .unwrap();
            next = Some(before + k);
        }
    }
    seed
}

fn bwd_templates(focus: Option<T>) -> Vec<(T, u64)> {
    let mut v = vec![
        (T::Payment, 40),
        (T::Peel, 25),
        (T::Consolidation, 6),
        (T::ServiceSpend, 3),
        (T::Batch, 6),
        (T::Whirlpool, 2),
        (T::WabiSabi, 1),
        (T::Chip, 2),
        (T::Generic, 5),
        (T::Tx0, 3),
        (T::Close, 3),
        (T::Inconsistent, 1),
    ];
    if let Some(f) = focus {
        for x in &mut v {
            if x.0 == f {
                x.1 += 60;
            }
        }
    }
    v
}

/// A coin made at or before `h`, with up to `depth` traced transactions behind it.
fn backward_coin(w: &mut World, depth: u32, h: u64, value: u64, templates: &[(T, u64)]) -> Coin {
    if depth == 0 || w.rng.chance(20) {
        let k = if w.rng.chance(50) {
            Src::Coinbase
        } else {
            w.src_kind()
        };
        return w.source(value, h, k);
    }
    if w.rng.chance(12)
        && let Some(i) = w
            .spare
            .iter()
            .position(|c| c.height.is_some_and(|x| x < h) && c.value > 0)
    {
        return w.spare.remove(i);
    }
    let t = w.rng.weighted(templates);
    let n_main = match t {
        T::Close => 1,
        T::Peel | T::Payment => w.rng.range(1, 2),
        _ => w.rng.range(1, 2),
    };
    let hh = h.saturating_sub(w.rng.range(1, 30)).max(50);
    let mut main = Vec::new();
    for _ in 0..n_main {
        let v = value + w.rng.range(10_000, value.max(20_000));
        main.push(backward_coin(w, depth - 1, hh - 1, v, templates));
    }
    let (_, outs) = w.spend(t, main, Some(hh));
    let mut outs: Vec<Coin> = outs
        .into_iter()
        .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
        .collect();
    if outs.is_empty() {
        return w.source(value, h, Src::Coinbase);
    }
    let i = match t {
        // The change of a peel step most of the time (a chain backward).
        T::Peel if w.rng.chance(70) => {
            let m = outs.iter().map(|c| c.value).max().unwrap();
            outs.iter().position(|c| c.value == m).unwrap()
        }
        _ => w.rng.below(outs.len() as u64) as usize,
    };
    let c = outs.remove(i);
    w.spare.extend(outs);
    c
}

/// A world grown backward from a seed transaction.
fn backward_world(w: &mut World, focus: Option<T>, seed_t: T) -> String {
    let templates = bwd_templates(focus);
    let h0 = w.rng.range(15_000, 60_000);
    let depth = w.rng.range(1, 5) as u32;
    let n_in = match seed_t {
        T::Close => 1,
        _ => w.rng.range(1, 3),
    };
    let mut ins = Vec::new();
    for _ in 0..n_in {
        let v = value(&mut w.rng);
        ins.push(backward_coin(w, depth, h0 - 1, v, &templates));
    }
    let unconfirmed = w.rng.chance(4);
    let (seed, _) = w.spend(seed_t, ins, if unconfirmed { None } else { Some(h0) });
    seed
}

/// A peel chain of `n` steps from a fresh coin; returns the transactions in order.
fn peel_chain(w: &mut World, n: usize) -> Vec<String> {
    let h0 = w.rng.range(1_000, 30_000);
    let v = w.rng.range(5_000_000, 900_000_000);
    let mut coin = w.fresh(v, h0);
    let mut ids = Vec::new();
    let mut h = h0;
    for _ in 0..n {
        h += w.rng.range(1, 6);
        let (id, outs) = w.peel(vec![coin.clone()], Some(h));
        w.used.push("peel");
        ids.push(id);
        let spend: Vec<Coin> = outs
            .into_iter()
            .filter(|c| c.script != ScriptType::OpReturn)
            .collect();
        let big = spend.iter().max_by_key(|c| c.value).unwrap().clone();
        // Spend the payment sometimes, so it is not always at rest.
        for c in &spend {
            if c.vout != big.vout && w.rng.chance(30) {
                let (_, _) = w.payment(vec![c.clone()], Some(h + 1));
            }
        }
        coin = big;
    }
    ids
}

/// The kinds of case, in turn: 20 of random worlds and scenarios, then the boundary modes.
const KINDS: usize = 20 + boundaries::MODES;

pub fn case(i: usize, base: u64) -> Case {
    let mut w = World::new(base.wrapping_mul(0x1000_0000_01b3).wrapping_add(i as u64));
    let kind = i % KINDS;
    let focus_f = [
        None,
        Some(T::Peel),
        Some(T::Consolidation),
        Some(T::ServiceSpend),
        Some(T::Batch),
        Some(T::Generic),
        Some(T::Whirlpool),
        Some(T::Chip),
        Some(T::Tx0),
        Some(T::Close),
        Some(T::WabiSabi),
    ];
    match kind {
        // The wallet that spent the coin (§3.3b): a coin spent with an address the payment
        // goes back to, busy or not; sometimes with one that is not paid back to, or in a sale,
        // a small CoinJoin or two traders' deposit.
        0 | 3 | 16 if w.rng.chance(90) => {
            // Most of them as several parties build a transaction (§3.5), or nearly so.
            let several = if w.rng.chance(80) {
                w.rng.pick(&[
                    1, 1, 1, 1, 2, 2, 2, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7,
                ])
            } else {
                0
            };
            let h0 = match several {
                // The first inscription's block, on both sides of it.
                2 | 3 => w.rng.range(767_426, 767_440),
                _ => w.rng.range(1_000, 40_000),
            };
            let v = match several {
                3 => w.rng.range(9_998, 10_003),
                _ => w.rng.range(1_000_000, 900_000_000),
            };
            let own = w.rng.range(1_000_000, 900_000_000);
            let start = w.fresh(v + 50_000, h0 - 1);
            let (held, hot, payee) = (w.addr(), w.addr(), w.addr());
            let (first, souts) = w.make(&[start], vec![out(&held, v)], Some(h0), |_| {});
            let mut coins = vec![souts[0].clone()];
            let funding = w.fresh(own + 50_000, h0 - 1);
            let (_, hots) = w.make(&[funding], vec![out(&hot, own)], Some(h0), |_| {});
            coins.push(hots[0].clone());
            let back = !w.rng.chance(25);
            let change = if back { hot.clone() } else { w.addr() };
            let pay = w.rng.range(10_000, v + own - 20_000);
            let rest = v + own - pay - 10_000;
            let mut outs = if w.rng.chance(50) {
                vec![out(&payee, pay), out(&change, rest)]
            } else {
                vec![out(&change, rest), out(&payee, pay)]
            };
            let small = v.min(own) / 2;
            match several {
                // The coin handed on at its own value: with two outputs, or with three.
                2 | 3 => {
                    outs = vec![out(&payee, v), out(&change, own / 2)];
                    if w.rng.chance(50) {
                        let price = w.addr();
                        outs.push(out(&price, own / 3));
                    }
                }
                // Two equal outputs and each side's change.
                4 => {
                    let (one, two) = (w.addr(), w.addr());
                    outs = vec![
                        out(&payee, small),
                        out(&one, small),
                        out(&two, v - small - 500),
                        out(&change, own - small - 500),
                    ];
                }
                // The same with a second coin on the traced side.
                5 => {
                    let more = w.source(300_000, h0 - 1, Src::Funded);
                    coins.push(more);
                    let (one, two) = (w.addr(), w.addr());
                    outs = vec![
                        out(&payee, small),
                        out(&one, small),
                        out(&two, v + 300_000 - small - 500),
                        out(&change, own - small - 500),
                    ];
                }
                6 => {
                    outs.sort_by_key(|o| o.address.as_ref() != Some(&payee));
                    outs[0].script = ScriptType::P2wsh;
                }
                _ => {}
            }
            let near = w.rng.chance(25);
            let (paid, pouts) = w.make(&coins, outs, Some(h0 + 1), |t| match several {
                1 => t.inputs[0].signed_alone = Some(!near),
                // An order-book trade's data, by each way to push it; or letters off by one.
                7 => {
                    let at = t.outputs.len() as u32;
                    let push = ["07", "4c07", "4d0700"][t.inputs.len() % 2 + usize::from(at > 2)];
                    let data = if near {
                        "0053484f5244"
                    } else {
                        "53484f52440104"
                    };
                    t.outputs.push(TxOutput {
                        index: at,
                        address: None,
                        value: 0,
                        script_type: ScriptType::OpReturn,
                        script_pubkey: format!("6a{push}{data}"),
                    });
                }
                6 => {
                    t.version = if near { 2 } else { 1 };
                    t.locktime = 0;
                    for i in &mut t.inputs {
                        i.sequence = u32::MAX;
                    }
                }
                _ => {}
            });
            let paid_to = u32::from(pouts[0].address.as_ref() != Some(&payee));
            for o in pouts {
                if w.rng.chance(50) {
                    w.payment(vec![o], Some(h0 + 2));
                }
            }
            if w.rng.chance(18) {
                w.fail.push(hot);
            } else if w.rng.chance(85) {
                let counts = w
                    .rng
                    .pick(&[(5_000u64, 600u64), (20_000, 2_000), (20_000, 2_000)]);
                w.busy.push((hot, counts));
            }
            let forward = w.rng.chance(60);
            let dir = if forward {
                Direction::Forward
            } else {
                Direction::Backward
            };
            let mut config = settings(&mut w, dir);
            config.max_hops = config.max_hops.max(3);
            config.max_txs = config.max_txs.max(20);
            if w.rng.chance(30) {
                config.stop_confidence = Confidence::High;
            }
            // Forward from the payment before it (`held` is then a start address), or from
            // the coin that paid it.
            let seed = if forward {
                let again = w.rng.chance(20);
                if again {
                    Seed::Output {
                        txid: first,
                        vout: 0,
                    }
                } else {
                    Seed::Tx { txid: first }
                }
            } else {
                // From the payment it made: the wallet is not a start address then.
                Seed::Output {
                    vout: paid_to,
                    txid: paid,
                }
            };
            into_case(&mut w, format!("own-wallet-{dir:?}"), seed, config)
        }
        // Forward from one output, a payment or a whole transaction.
        0..=4 => {
            let focus = w.rng.pick(&focus_f);
            let seed_t = w.rng.weighted(&[
                (T::Payment, 60),
                (T::Peel, 15),
                (T::Batch, 5),
                (T::Consolidation, 5),
                (T::Generic, 5),
                (T::Tx0, 3),
                (T::Close, 4),
                (T::Whirlpool, 3),
            ]);
            let seed = forward_world(&mut w, focus, seed_t);
            let tx = w.txs[&seed].clone();
            let config = settings(&mut w, Direction::Forward);
            let outs: Vec<&TxOutput> = tx
                .outputs
                .iter()
                .filter(|o| o.script_type != ScriptType::OpReturn)
                .collect();
            let s = match kind {
                0 | 1 => {
                    let o = w.rng.pick(&outs);
                    Seed::Output {
                        txid: seed.clone(),
                        vout: o.index,
                    }
                }
                2 => match outs.iter().find_map(|o| o.address.clone()) {
                    Some(a) => Seed::Payment {
                        txid: seed.clone(),
                        address: a,
                    },
                    None => Seed::Tx { txid: seed.clone() },
                },
                _ => Seed::Tx { txid: seed.clone() },
            };
            let name = format!("forward-{}-{}", kind, w.used.join(","));
            into_case(&mut w, name, s, config)
        }
        // Backward from a whole transaction, an output or a payment.
        5..=9 => {
            let focus = w.rng.pick(&focus_f);
            let seed_t = w.rng.weighted(&[
                (T::Payment, 55),
                (T::Peel, 15),
                (T::Batch, 8),
                (T::Consolidation, 8),
                (T::ServiceSpend, 3),
                (T::Generic, 5),
                (T::Tx0, 2),
                (T::Close, 2),
                (T::Whirlpool, 2),
            ]);
            let seed = backward_world(&mut w, focus, seed_t);
            let tx = w.txs[&seed].clone();
            let config = settings(&mut w, Direction::Backward);
            let outs: Vec<&TxOutput> = tx
                .outputs
                .iter()
                .filter(|o| o.script_type != ScriptType::OpReturn && o.value > 0)
                .collect();
            let s = if kind <= 6 || outs.is_empty() {
                Seed::Tx { txid: seed.clone() }
            } else if kind == 7 {
                match outs.iter().find_map(|o| o.address.clone()) {
                    Some(a) => Seed::Payment {
                        txid: seed.clone(),
                        address: a,
                    },
                    None => Seed::Tx { txid: seed.clone() },
                }
            } else {
                let o = w.rng.pick(&outs);
                Seed::Output {
                    txid: seed.clone(),
                    vout: o.index,
                }
            };
            let name = format!("backward-{}-{}", kind, w.used.join(","));
            into_case(&mut w, name, s, config)
        }
        // Peel chains, forward and back, with small allowances and budgets.
        10 | 11 => {
            let n = w.rng.range(3, 14) as usize;
            let ids = peel_chain(&mut w, n);
            let mut config = settings(
                &mut w,
                if kind == 10 {
                    Direction::Forward
                } else {
                    Direction::Backward
                },
            );
            config.max_chain_steps = Some(w.rng.range(0, n as u64) as u32);
            config.max_txs = w.rng.range(1, 6) as u32;
            config.max_hops = w.rng.range(1, 4) as u32;
            let s = if kind == 10 {
                let first = &w.txs[&ids[0]];
                let o = first
                    .outputs
                    .iter()
                    .filter(|o| o.script_type != ScriptType::OpReturn)
                    .max_by_key(|o| o.value)
                    .unwrap();
                if w.rng.chance(50) {
                    Seed::Output {
                        txid: ids[0].clone(),
                        vout: o.index,
                    }
                } else {
                    Seed::Tx {
                        txid: ids[0].clone(),
                    }
                }
            } else {
                let last = &w.txs[&ids[n - 1]];
                let o = last
                    .outputs
                    .iter()
                    .filter(|o| o.script_type != ScriptType::OpReturn)
                    .max_by_key(|o| o.value)
                    .unwrap();
                if w.rng.chance(70) {
                    Seed::Output {
                        txid: ids[n - 1].clone(),
                        vout: o.index,
                    }
                } else {
                    Seed::Tx {
                        txid: ids[n - 1].clone(),
                    }
                }
            };
            let name = format!(
                "peel-chain-{}",
                if kind == 10 { "forward" } else { "backward" }
            );
            into_case(&mut w, name, s, config)
        }
        // A large batch at the seed: past the address-check budget.
        12 => {
            let h0 = w.rng.range(1_000, 30_000);
            let v = w.rng.range(50_000_000, 900_000_000);
            let c = w.fresh(v, h0 - 1);
            let (seed, outs) = if w.rng.chance(40) {
                let n = w.rng.range(205, 260) as usize;
                let total = c.value - 10_000;
                let each = total / n as u64;
                let specs: Vec<OutSpec> = (0..n)
                    .map(|_| {
                        let a = w.addr();
                        out(&a, each)
                    })
                    .collect();
                w.make(&[c], specs, Some(h0), |_| {})
            } else {
                w.batch(vec![c], Some(h0), h0)
            };
            w.used.push("batch");
            for o in outs.iter().take(40) {
                if w.rng.chance(40) {
                    let t = w.rng.pick(&[T::Payment, T::Peel, T::Payment]);
                    let dh = w.rng.range(1, 20);
                    w.spend(t, vec![o.clone()], Some(h0 + dh));
                }
            }
            let mut config = settings(&mut w, Direction::Forward);
            config.check_addresses = true;
            config.max_txs = w.rng.pick(&[1u32, 1, 2, 5, 12, 20]);
            let name = "batch-at-the-seed".to_string();
            let wide = w.rng.chance(30);
            let mut case = into_case(&mut w, name, Seed::Tx { txid: seed }, config);
            if wide && case.config.seed_share.is_none() {
                // Every output under the minimum: more than 200 small branches.
                let amount = amount_of(&case).unwrap_or(0);
                case.config.min_amount = Some((amount / 50).max(1));
            }
            case
        }
        // Backward through a mining pool's payout.
        13 => {
            let h0 = w.rng.range(5_000, 40_000);
            let n_in = w
                .rng
                .weighted(&[(1u64, 15), (2, 15), (4, 20), (7, 25), (12, 25)]);
            let mut ins = Vec::new();
            for k in 0..n_in {
                let v = if n_in >= 7 {
                    w.rng.range(400_000_000, 420_000_000)
                } else {
                    w.rng.range(100_000_000, 700_000_000)
                };
                let src = if k == 0 || w.rng.chance(85) {
                    Src::Coinbase
                } else {
                    w.rng.pick(&[Src::Funded, Src::Missing, Src::Coinbase])
                };
                let back = w.rng.range(2, 200);
                ins.push(w.source(v, h0 - back, src));
            }
            if w.rng.chance(if n_in == 1 { 70 } else { 20 }) {
                // Two inputs from one coinbase.
                let c = ins[0].clone();
                if let Some(t) = w.txs.get_mut(&c.txid) {
                    let a = t.outputs[0].address.clone();
                    t.outputs.push(TxOutput {
                        index: 1,
                        address: a.clone(),
                        value: 5_000_000,
                        script_type: ScriptType::P2wpkh,
                        script_pubkey: String::new(),
                    });
                    ins.push(Coin {
                        txid: c.txid.clone(),
                        vout: 1,
                        address: a,
                        value: 5_000_000,
                        script: ScriptType::P2wpkh,
                        height: c.height,
                    });
                }
            }
            if w.rng.chance(25) {
                // A large input that is not newly mined.
                let v = w.rng.range(800_000_000, 3_000_000_000);
                ins.push(w.source(v, h0 - 3, Src::Funded));
            }
            let (payout, outs) = w.batch(ins, Some(h0), h0);
            w.used.push("payout");
            let o = w.rng.pick(&outs);
            let (seed, _) = w.payment(vec![o.clone()], Some(h0 + 3));
            let mut config = settings(&mut w, Direction::Backward);
            config.max_hops = config.max_hops.max(1);
            let s = if w.rng.chance(50) {
                Seed::Tx { txid: seed }
            } else {
                Seed::Tx { txid: payout }
            };
            into_case(&mut w, "mining-payout".into(), s, config)
        }
        // Into and out of a consolidation, at the start and away from it.
        14 => {
            let h0 = w.rng.range(20_000, 60_000);
            let dir = if w.rng.chance(50) {
                Direction::Forward
            } else {
                Direction::Backward
            };
            let v = w.rng.range(100_000, 50_000_000);
            let c = w.fresh(v, h0 - 3);
            let two = dir == Direction::Forward && w.rng.chance(30);
            let (pre, main, ins) = if two {
                // Two traced coins into one consolidation whose samples may not be readable:
                // its verdict is worked out for each coin (§2 forward step 10).
                let (p1, p2) = (w.addr(), w.addr());
                let small = w.rng.range(1, v / 3);
                let (pre, po) = w.make(
                    &[c],
                    vec![out(&p1, v - small - 5_000), out(&p2, small)],
                    Some(h0 - 1),
                    |_| {},
                );
                (pre, po[0].clone(), po)
            } else {
                let (pre, pouts) = w.payment(vec![c], Some(h0 - 1));
                let main = pouts
                    .into_iter()
                    .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
                    .max_by_key(|c| c.value)
                    .unwrap();
                (pre, main.clone(), vec![main])
            };
            let t = if w.rng.chance(75) {
                T::Consolidation
            } else {
                T::ServiceSpend
            };
            let (cons, couts) = w.spend(t, ins, Some(h0));
            if two && w.rng.chance(60) {
                let others: Vec<String> = w.txs[&cons]
                    .inputs
                    .iter()
                    .filter_map(|i| i.prev_txid.clone())
                    .filter(|id| *id != pre)
                    .collect();
                w.missing.extend(others);
            }
            for o in &couts {
                if w.rng.chance(50) {
                    w.payment(vec![o.clone()], Some(h0 + 2));
                }
            }
            let mut config = settings(&mut w, dir);
            config.max_hops = config.max_hops.max(1);
            let s = match (dir, w.rng.below(3)) {
                (Direction::Forward, _) if two => Seed::Tx { txid: pre },
                (Direction::Forward, 0) => Seed::Output {
                    txid: main.txid.clone(),
                    vout: main.vout,
                },
                (Direction::Forward, 1) => Seed::Tx { txid: pre },
                (Direction::Forward, _) => Seed::Tx {
                    txid: main.txid.clone(),
                },
                (_, 0) => Seed::Tx { txid: cons },
                (_, _) => {
                    let o = w.rng.pick(&couts);
                    let (s, _) = w.payment(vec![o], Some(h0 + 5));
                    Seed::Tx { txid: s }
                }
            };
            into_case(&mut w, format!("consolidation-{:?}", dir), s, config)
        }
        // Routes: a coin first reached by a long route, then by a short one; a small payment
        // to an address an earlier check found busy.
        16 if w.rng.chance(35) => {
            // Backward: the long route to X (through A and Y) is followed first, as it carries
            // more; X is held at the hop limit, then reached again through B by a shorter one.
            let h0 = w.rng.range(1_000, 40_000);
            let big = w.rng.range(20_000_000, 400_000_000);
            let small = w.rng.range(2_000_000, big / 10);
            let c = w.fresh(big + small + 1_000_000, h0 - 1);
            let (ya, ba) = (w.addr(), w.addr());
            let (_, x) = w.make(&[c], vec![out(&ya, big), out(&ba, small)], Some(h0), |_| {});
            let (aa, ta) = (w.addr(), w.addr());
            let (_, y) = w.make(
                &[x[0].clone()],
                vec![out(&aa, big - 2_000)],
                Some(h0 + 1),
                |_| {},
            );
            let (_, a) = w.make(
                &[y[0].clone()],
                vec![out(&ta, big - 4_000)],
                Some(h0 + 2),
                |_| {},
            );
            let (_, bt) = w.make(
                &[x[1].clone()],
                vec![out(&ta, small - 2_000)],
                Some(h0 + 2),
                |_| {},
            );
            let unconfirmed = w.rng.chance(30);
            let dest = w.addr();
            let (seed, _) = w.make(
                &[a[0].clone(), bt[0].clone()],
                vec![out(&dest, big + small - 10_000)],
                if unconfirmed { None } else { Some(h0 + 3) },
                |_| {},
            );
            let mut config = settings(&mut w, Direction::Backward);
            config.max_hops = 3;
            config.max_txs = 100;
            config.min_amount = Some(w.rng.range(1, 1_000_000));
            config.as_of_height = None;
            into_case(
                &mut w,
                "routes-back".into(),
                Seed::Tx { txid: seed },
                config,
            )
        }
        16 => {
            let h0 = w.rng.range(1_000, 40_000);
            let big = w.rng.range(20_000_000, 400_000_000);
            let small = w.rng.range(2_000_000, big / 10);
            let v1 = big + w.rng.range(1, big);
            let v2 = small / 2 + 1;
            let tiny = w.rng.range(1, 30_000);
            let c = w.fresh(big + small + v1 + v2 + tiny + 2_000_000, h0 - 1);
            let busy = w.addr();
            let a = w.addr();
            let b = w.addr();
            let outs = vec![
                out(&a, big),
                out(&b, small),
                out(&busy, v1),
                out(&busy, v2),
                out(&busy, tiny),
            ];
            let (seed, souts) = w.make(&[c], outs, Some(h0), |_| {});
            if w.rng.chance(30) {
                w.fail.push(busy);
            } else {
                let counts = w.rng.pick(&[(5_000u64, 600u64), (20_000, 2_000)]);
                w.busy.push((busy, counts));
            }
            let (_, t1) = w.payment(vec![souts[0].clone()], Some(h0 + 1));
            let c1 = t1
                .into_iter()
                .filter(|c| c.script != ScriptType::OpReturn)
                .max_by_key(|c| c.value)
                .unwrap();
            let (_, t2) = w.payment(vec![c1], Some(h0 + 2));
            let c2 = t2
                .into_iter()
                .filter(|c| c.script != ScriptType::OpReturn)
                .max_by_key(|c| c.value)
                .unwrap();
            let (_, x) = w.payment(vec![c2, souts[1].clone()], Some(h0 + 3));
            for y in x
                .into_iter()
                .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
            {
                if w.rng.chance(70) {
                    let t = w.rng.pick(&[T::Payment, T::Peel]);
                    let (_, z) = w.spend(t, vec![y], Some(h0 + 4));
                    if w.rng.chance(50)
                        && let Some(z0) = z
                            .into_iter()
                            .find(|c| c.script != ScriptType::OpReturn && c.value > 0)
                    {
                        w.payment(vec![z0], Some(h0 + 5));
                    }
                }
            }
            let mut config = settings(&mut w, Direction::Forward);
            config.max_hops = w.rng.range(2, 5) as u32;
            config.max_txs = w.rng.pick(&[2u32, 2, 3, 6, 100]);
            config.check_addresses = true;
            let s = if w.rng.chance(70) {
                Seed::Tx { txid: seed }
            } else {
                Seed::Payment {
                    txid: seed,
                    address: a,
                }
            };
            into_case(&mut w, "routes".into(), s, config)
        }
        // Into a Tx0 (forward) or out of one (backward).
        17 => {
            let h0 = w
                .rng
                .weighted(&[(w.rng.0 % 20_000 + 1_000, 75), (30_000, 25)]);
            let v = w.rng.range(2_000_000, 300_000_000);
            let c = w.fresh(v, h0 - 2);
            let (pre, pouts) = w.payment(vec![c], Some(h0 - 1));
            let main = pouts
                .into_iter()
                .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
                .max_by_key(|c| c.value)
                .unwrap();
            let (tx0, touts) = w.tx0(vec![main.clone()], Some(h0), h0);
            w.used.push("tx0");
            let mut spendable: Vec<Coin> = touts
                .into_iter()
                .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
                .collect();
            let premix = spendable.iter().map(|c| c.value).max().unwrap_or(0);
            let mut last = tx0.clone();
            for o in spendable.drain(..) {
                if w.rng.chance(40) {
                    let t = if o.value == premix && w.rng.chance(50) {
                        T::Whirlpool
                    } else {
                        T::Payment
                    };
                    last = w.spend(t, vec![o], Some(h0 + 2)).0;
                }
            }
            let dir = if w.rng.chance(70) {
                Direction::Forward
            } else {
                Direction::Backward
            };
            let config = settings(&mut w, dir);
            let s = match dir {
                Direction::Forward if w.rng.chance(50) => Seed::Output {
                    txid: main.txid.clone(),
                    vout: main.vout,
                },
                Direction::Forward => Seed::Tx { txid: pre },
                Direction::Backward => Seed::Tx { txid: last },
            };
            into_case(&mut w, "tx0".into(), s, config)
        }
        // A JoinMarket-style round with change, forward from a participant, back from its change.
        18 => {
            let h0 = w.rng.range(1_000, 40_000);
            let v = w.rng.range(500_000, 200_000_000);
            let c = w.fresh(v, h0 - 2);
            let two_parts = w.rng.chance(30);
            let (pre, main) = if two_parts {
                // Two coins of the seed transaction spent together: the coin entering the
                // CoinJoin gets its parts one after the other (the larger first).
                let (p1, p2) = (w.addr(), w.addr());
                let small = w.rng.range(1, v / 3);
                let (s, so) = w.make(
                    &[c],
                    vec![out(&p1, v - small - 5_000), out(&p2, small)],
                    Some(h0 - 2),
                    |_| {},
                );
                let m = w.addr();
                let (_, mo) = w.make(&so, vec![out(&m, v - 10_000)], Some(h0 - 1), |_| {});
                (s, mo[0].clone())
            } else {
                let (pre, pouts) = w.payment(vec![c], Some(h0 - 1));
                let main = pouts
                    .into_iter()
                    .filter(|c| c.script != ScriptType::OpReturn && c.value > 0)
                    .max_by_key(|c| c.value)
                    .unwrap();
                (pre, main)
            };
            let (cj, couts) = w.generic(vec![main.clone()], Some(h0), h0);
            w.used.push("generic");
            let mut next = cj.clone();
            for o in couts.iter().filter(|c| c.value > 0) {
                if w.rng.chance(45) {
                    next = w.payment(vec![o.clone()], Some(h0 + 1)).0;
                }
            }
            let dir = if w.rng.chance(55) {
                Direction::Forward
            } else {
                Direction::Backward
            };
            let config = settings(&mut w, dir);
            let tiny = dir == Direction::Forward && w.rng.chance(25);
            let s = match dir {
                Direction::Forward if two_parts => Seed::Tx { txid: pre },
                Direction::Forward if tiny || w.rng.chance(50) => Seed::Output {
                    txid: main.txid.clone(),
                    vout: main.vout,
                },
                Direction::Forward => Seed::Tx { txid: pre },
                Direction::Backward => Seed::Tx { txid: next },
            };
            let mut case = into_case(&mut w, "coinjoin-change".into(), s, config);
            if tiny {
                // A share so small the change's part is 0 sats (§2 flows: still recorded).
                case.config.seed_share = Some(w.rng.range(1, 9));
                case.config.min_amount = Some(1);
                case.config.max_hops = case.config.max_hops.max(2);
            }
            case
        }
        // A continuation whose remainder goes to a first seed output worth less than it.
        19 => {
            let h0 = w.rng.range(1_000, 40_000);
            let n = w.rng.range(3, 7) as usize;
            let large = w.rng.range(1_000_000, 50_000_000);
            let c = w.fresh(large + 100_000, h0 - 1);
            let payee = w.addr();
            let mut outs: Vec<OutSpec> = (0..n).map(|_| out(&payee, w.rng.range(1, 3))).collect();
            outs.push(out(&payee, large));
            let (seed, souts) = w.make(&[c], outs, Some(h0), |_| {});
            let amount: u64 = souts.iter().map(|c| c.value).sum();
            // The tiny first output, spent alone.
            let first = souts[0].clone();
            let x = w.addr();
            let (_, xo) = w.make(
                std::slice::from_ref(&first),
                vec![out(&x, first.value)],
                Some(h0 + 1),
                |_| {},
            );
            if w.rng.chance(50) {
                w.payment(vec![xo[0].clone()], Some(h0 + 2));
            }
            let mut config = settings(&mut w, Direction::Forward);
            config.max_hops = w.rng.range(1, 4) as u32;
            let s = if w.rng.chance(50) {
                Seed::Tx { txid: seed }
            } else {
                Seed::Payment {
                    txid: seed,
                    address: payee,
                }
            };
            let mut case = into_case(&mut w, "share-remainder".into(), s, config);
            case.config.seed_share = Some(amount - w.rng.range(1, 3));
            case.config.min_amount = Some(1);
            case.config.mixed_in = None;
            case
        }
        // A rule's boundary where it decides (`boundaries.rs`).
        k if k >= 20 => boundaries::case(k - 20, i / KINDS, &mut w),
        // Odd data: spends missing, short, or spent without the spending transaction.
        _ => {
            let fwd = w.rng.chance(60);
            let seed = if fwd {
                forward_world(&mut w, None, T::Payment)
            } else {
                backward_world(&mut w, None, T::Payment)
            };
            let config = settings(
                &mut w,
                if fwd {
                    Direction::Forward
                } else {
                    Direction::Backward
                },
            );
            let s = if fwd {
                let tx = &w.txs[&seed];
                let o = tx
                    .outputs
                    .iter()
                    .find(|o| o.script_type != ScriptType::OpReturn)
                    .unwrap();
                Seed::Output {
                    txid: seed.clone(),
                    vout: o.index,
                }
            } else {
                Seed::Tx { txid: seed.clone() }
            };
            let mut case = into_case(&mut w, "odd-data".into(), s, config);
            let mut rec = case
                .replay
                .take()
                .unwrap_or_else(|| recording(&case.txs, &case.summaries, &case.failing));
            if fwd {
                // The seed coin's own spend record, sometimes.
                let vout = match &case.seed {
                    Seed::Output { vout, .. } => *vout as usize,
                    _ => 0,
                };
                let spent_at = rec
                    .outspends
                    .get(&seed)
                    .and_then(|s| s.get(vout))
                    .and_then(|x| x.block.as_ref().map(|b| b.height));
                match w.rng.below(6) {
                    0 => {
                        rec.outspends.remove(&seed);
                    }
                    1 => {
                        if let Some(s) = rec.outspends.get_mut(&seed) {
                            s.truncate(vout);
                        }
                    }
                    2 | 3 => {
                        if let Some(x) = rec.outspends.get_mut(&seed).and_then(|s| s.get_mut(vout))
                            && x.spent
                        {
                            x.spending_txid = None;
                            // As of a block before the spend, or at or after it.
                            if let Some(h) = spent_at {
                                case.config.as_of_height =
                                    Some(if w.rng.chance(50) { h - 1 } else { h });
                                let seed_h =
                                    rec.txs[&seed].block.as_ref().map(|b| b.height).unwrap_or(0);
                                if h - 1 < seed_h {
                                    case.config.as_of_height = Some(h);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            let ids: Vec<String> = rec.txs.keys().filter(|id| **id != seed).cloned().collect();
            for id in ids {
                match w.rng.below(14) {
                    0 => {
                        rec.txs.remove(&id);
                    }
                    1 => {
                        rec.outspends.remove(&id);
                    }
                    2 => {
                        if let Some(s) = rec.outspends.get_mut(&id) {
                            s.pop();
                        }
                    }
                    3 => {
                        if let Some(s) = rec.outspends.get_mut(&id)
                            && let Some(x) = s.iter_mut().find(|x| x.spent)
                        {
                            x.spending_txid = None;
                        }
                    }
                    _ => {}
                }
            }
            case.replay = Some(rec);
            case
        }
    }
}

/// DISAGREEMENTS.md D1 (RESOLVED), smallest case: S pays one output; C spends it alone with a
/// 2-of-2 witness script whose second key is `key_hex` hex characters, and has one output,
/// unspent. Forward from S:0, every check off.
pub fn d1_case(key_hex: usize) -> Case {
    let mut w = World::new(1);
    let src = w.source(10_000_000, 99, Src::Funded);
    let (a, b) = (w.addr(), w.addr());
    let (s, so) = w.make(&[src], vec![out(&a, 9_990_000)], Some(100), |_| {});
    let k1 = format!("02{}", "11".repeat(32));
    let k2 = format!("03{}", "22".repeat(32))[..key_hex].to_string();
    let ws = format!("{MULTISIG} {k1} OP_PUSHBYTES_33 {k2} OP_PUSHNUM_2 OP_CHECKMULTISIG");
    w.make(
        &[so[0].clone()],
        vec![out(&b, 9_980_000)],
        Some(101),
        move |t| {
            t.inputs[0].witness_script = Some(ws);
            t.inputs[0].script_type = Some(ScriptType::P2wsh);
        },
    );
    let config = TraceConfig {
        direction: Direction::Forward,
        max_hops: 3,
        max_txs: 10,
        min_amount: None,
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
    };
    Case {
        name: format!("d1-key-{key_hex}-hex"),
        seed: Seed::Output { txid: s, vout: 0 },
        config,
        txs: std::mem::take(&mut w.txs),
        summaries: HashMap::new(),
        failing: Vec::new(),
        replay: None,
        labels: BTreeMap::new(),
    }
}

// ---- several starts (ADR-0095) ----

/// DISAGREEMENTS.md D5, smallest case: S pays A; D spends that coin alone and pays B. Forward
/// from the two starts S:0 and D:0, every check off: S:0's funds reach D:0, a seed output.
pub fn d5_case() -> Case {
    let mut w = World::new(5);
    let src = w.source(10_000_000, 99, Src::Funded);
    let (a, b) = (w.addr(), w.addr());
    let (s, so) = w.make(&[src], vec![out(&a, 9_990_000)], Some(100), |_| {});
    let (d, _) = w.make(
        &[so[0].clone()],
        vec![out(&b, 9_980_000)],
        Some(101),
        |_| {},
    );
    let config = TraceConfig {
        direction: Direction::Forward,
        max_hops: 3,
        max_txs: 10,
        min_amount: None,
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
    };
    Case {
        name: "d5-start-paid-on-into-a-start".into(),
        seed: Seed::Several {
            starts: vec![
                Seed::Output { txid: s, vout: 0 },
                Seed::Output { txid: d, vout: 0 },
            ],
        },
        config,
        txs: std::mem::take(&mut w.txs),
        summaries: HashMap::new(),
        failing: Vec::new(),
        replay: None,
        labels: BTreeMap::new(),
    }
}

/// Outputs no transaction of the world spends (OP_RETURNs and 0-sat outputs left out).
fn unspent(w: &World) -> Vec<Coin> {
    let spent: HashSet<(String, u32)> = w
        .txs
        .values()
        .flat_map(|t| t.inputs.iter())
        .filter_map(|i| i.prev_txid.clone().map(|p| (p, i.prev_vout)))
        .collect();
    let mut v = Vec::new();
    for t in w.txs.values() {
        for o in &t.outputs {
            if o.script_type != ScriptType::OpReturn
                && o.value > 0
                && !spent.contains(&(t.txid.clone(), o.index))
            {
                v.push(Coin {
                    txid: t.txid.clone(),
                    vout: o.index,
                    address: o.address.clone(),
                    value: o.value,
                    script: o.script_type.clone(),
                    height: t.block.as_ref().map(|b| b.height),
                });
            }
        }
    }
    v
}

/// The outputs a start names.
fn start_outputs(txs: &BTreeMap<String, UtxoTx>, s: &Seed) -> Vec<(String, u32)> {
    match s {
        Seed::Output { txid, vout } => vec![(txid.clone(), *vout)],
        Seed::Payment { txid, address } => txs
            .get(txid)
            .map(|t| {
                t.outputs
                    .iter()
                    .filter(|o| o.address.as_ref() == Some(address))
                    .map(|o| (txid.clone(), o.index))
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// A start at a random output of `txid`: the output, or the payment to its address. `None`
/// when it has no output to start from or the start would name an output already named.
fn start_at(w: &mut World, txid: &str, named: &mut HashSet<(String, u32)>) -> Option<Seed> {
    let tx = w.txs.get(txid)?.clone();
    let outs: Vec<&TxOutput> = tx
        .outputs
        .iter()
        .filter(|o| o.script_type != ScriptType::OpReturn && o.value > 0)
        .collect();
    if outs.is_empty() {
        return None;
    }
    let o = w.rng.pick(&outs);
    let s = match &o.address {
        Some(a) if w.rng.chance(45) => Seed::Payment {
            txid: txid.to_string(),
            address: a.clone(),
        },
        _ => Seed::Output {
            txid: txid.to_string(),
            vout: o.index,
        },
    };
    let names = start_outputs(&w.txs, &s);
    if names.iter().any(|n| named.contains(n)) {
        return None;
    }
    named.extend(names);
    Some(s)
}

/// Random starts among the world's transactions: `first` (the worlds' seed transactions) most
/// of the time, then any others, so a start is often paid on in a transaction another start
/// is an output of (overlapping starts), in either order.
fn random_starts(w: &mut World, first: &[String], n: usize) -> Vec<Seed> {
    let mut named = HashSet::new();
    let mut starts = Vec::new();
    for f in first {
        if w.rng.chance(85)
            && let Some(s) = start_at(w, f, &mut named)
        {
            starts.push(s);
        }
    }
    let ids: Vec<String> = w.txs.keys().cloned().collect();
    let mut tries = 0;
    while starts.len() < n && tries < 40 {
        tries += 1;
        let id = w.rng.pick(&ids);
        if let Some(s) = start_at(w, &id, &mut named) {
            starts.push(s);
        }
    }
    // Any order: the largest need not come first.
    for i in (1..starts.len()).rev() {
        let j = w.rng.below(i as u64 + 1) as usize;
        starts.swap(i, j);
    }
    starts
}

/// One case from several starts (forward): random worlds with starts anywhere in them,
/// two worlds apart or joined, a chain of starts each paid on into the next, starts paying
/// one address, and what §2 "Several starts" refuses.
pub fn several_case(i: usize, base: u64) -> Case {
    let mut w = World::new(
        base.wrapping_mul(0x1000_0000_01b3)
            .wrapping_add(i as u64)
            .wrapping_add(0x5e7e_4a15_0000_0000),
    );
    let kind = i % 10;
    let mut config;
    let name;
    let mut starts;
    match kind {
        // One world, starts anywhere in it.
        0..=3 => {
            let seed_t = w
                .rng
                .weighted(&[(T::Payment, 60), (T::Peel, 25), (T::Batch, 15)]);
            let focus = w.rng.pick(&[None, Some(T::Payment), Some(T::Peel)]);
            let seed = forward_world(&mut w, focus, seed_t);
            config = settings(&mut w, Direction::Forward);
            let n = w.rng.range(2, 6) as usize;
            starts = random_starts(&mut w, &[seed], n);
            name = format!("several-world-{}", w.used.join(","));
        }
        // Two worlds, apart or joined by a transaction spending a coin of each.
        4 | 5 => {
            let a = forward_world(&mut w, None, T::Payment);
            let seen: HashSet<String> = w.txs.keys().cloned().collect();
            let b = forward_world(&mut w, Some(T::Payment), T::Payment);
            if w.rng.chance(70) {
                let free = unspent(&w);
                let of_a: Vec<Coin> = free
                    .iter()
                    .filter(|c| seen.contains(&c.txid))
                    .cloned()
                    .collect();
                let of_b: Vec<Coin> = free
                    .iter()
                    .filter(|c| !seen.contains(&c.txid))
                    .cloned()
                    .collect();
                if !of_a.is_empty() && !of_b.is_empty() {
                    let (ca, cb) = (w.rng.pick(&of_a), w.rng.pick(&of_b));
                    let height = match (ca.height, cb.height) {
                        (Some(x), Some(y)) => Some(x.max(y) + 1),
                        _ => None,
                    };
                    let (_, outs) = w.payment(vec![ca, cb], height);
                    if w.rng.chance(50)
                        && let Some(c) = outs.into_iter().find(|c| c.value > 0)
                    {
                        let h = c.height.map(|h| h + 2);
                        w.payment(vec![c], h);
                    }
                    w.used.push("joined");
                }
            }
            config = settings(&mut w, Direction::Forward);
            let n = w.rng.range(2, 5) as usize;
            starts = random_starts(&mut w, &[a, b], n);
            name = format!("several-two-worlds-{}", w.used.join(","));
        }
        // A chain: each start's coin is spent by a transaction whose output is the next
        // start, with other funds beside it now and then, and a second traced coin.
        6 | 7 => {
            let n = w.rng.range(2, 5) as usize;
            let mut h = w.rng.range(1_000, 30_000);
            let v = w.rng.range(200_000, 50_000_000);
            let src = w.fresh(v, h);
            let (a0, b0) = (w.addr(), w.addr());
            let keep = v / w.rng.range(2, 5);
            let (first, mut coins) = w.make(
                &[src],
                vec![out(&a0, v - keep - 500), out(&b0, keep)],
                Some(h),
                |_| {},
            );
            let mut named = HashSet::new();
            starts = Vec::new();
            starts.extend(start_at(&mut w, &first, &mut named));
            for _ in 1..n {
                h += w.rng.range(0, 3);
                // The coin paid on: the first output, with the second or other funds at times.
                let mut ins = vec![coins[0].clone()];
                if w.rng.chance(35) {
                    ins.push(coins[1].clone());
                }
                if w.rng.chance(35) {
                    let extra = w.rng.range(10_000, 5_000_000);
                    ins.push(w.fresh(extra, h));
                }
                let total: u64 = ins.iter().map(|c| c.value).sum();
                let (x, y) = (w.addr(), w.addr());
                // The same address again at times: two seed outputs at one address.
                let x = if w.rng.chance(20) { a0.clone() } else { x };
                let part = total / w.rng.range(2, 6);
                let fee = w.rng.range(0, 400).min(total - part - 1);
                let (id, outs) = w.make(
                    &ins,
                    vec![out(&x, total - part - fee), out(&y, part)],
                    Some(h),
                    |_| {},
                );
                if w.rng.chance(85) {
                    starts.extend(start_at(&mut w, &id, &mut named));
                }
                coins = outs;
            }
            // What the last one paid goes on.
            if w.rng.chance(70) {
                let c = coins[0].clone();
                let (_, outs) = w.payment(vec![c], Some(h + 3));
                if w.rng.chance(50)
                    && let Some(c) = outs.into_iter().find(|c| c.value > 0)
                {
                    w.payment(vec![c], Some(h + 9));
                }
            }
            if starts.len() < 2 {
                let ids: Vec<String> = w.txs.keys().cloned().collect();
                for id in ids {
                    if starts.len() < 2 {
                        starts.extend(start_at(&mut w, &id, &mut named));
                    }
                }
            }
            if w.rng.chance(50) {
                starts.reverse();
            }
            config = settings(&mut w, Direction::Forward);
            if w.rng.chance(70) {
                config.max_hops = 8;
                config.max_txs = 100;
            }
            name = "several-chain".to_string();
        }
        // Several payments to one address, in different transactions, some spent together.
        8 => {
            let n = w.rng.range(2, 5) as usize;
            let h = w.rng.range(1_000, 30_000);
            let to = w.addr();
            let mut paid = Vec::new();
            starts = Vec::new();
            for k in 0..n {
                let v = w.rng.range(100_000, 20_000_000);
                let src = w.fresh(v, h + k as u64);
                let other = w.addr();
                let mut outs = vec![out(&to, v / 2), out(&other, v / 3)];
                // Two outputs of one transaction to the address: a payment's "in output order".
                if w.rng.chance(25) {
                    outs.push(out(&to, v / 8));
                }
                let (id, coins) = w.make(&[src], outs, Some(h + k as u64), |_| {});
                starts.push(if w.rng.chance(70) {
                    Seed::Payment {
                        txid: id,
                        address: to.clone(),
                    }
                } else {
                    Seed::Output { txid: id, vout: 0 }
                });
                paid.extend(
                    coins
                        .into_iter()
                        .filter(|c| c.address.as_ref() == Some(&to)),
                );
            }
            // Spent together, or one by one.
            let hs = h + n as u64 + 1;
            if w.rng.chance(60) {
                let k = w.rng.range(2, paid.len() as u64) as usize;
                let together: Vec<Coin> = paid.drain(..k).collect();
                let (_, outs) = w.payment(together, Some(hs));
                if let Some(c) = outs.into_iter().find(|c| c.value > 0) {
                    w.payment(vec![c], Some(hs + 4));
                }
            }
            for c in paid {
                if w.rng.chance(60) {
                    w.spend(T::Payment, vec![c], Some(hs + 1));
                }
            }
            config = settings(&mut w, Direction::Forward);
            name = "several-one-address".to_string();
        }
        // What the rules refuse.
        _ => {
            let seed = forward_world(&mut w, None, T::Payment);
            config = settings(&mut w, Direction::Forward);
            starts = random_starts(&mut w, std::slice::from_ref(&seed), 3);
            let how = w.rng.below(11);
            match how {
                0 => starts.truncate(1),
                1 => {
                    starts = (0..201)
                        .map(|vout| Seed::Output {
                            txid: seed.clone(),
                            vout,
                        })
                        .collect()
                }
                2 => starts.push(Seed::Tx { txid: seed.clone() }),
                3 => config.direction = Direction::Backward,
                4 | 5 => {}
                6 => {
                    let again = w.rng.pick(&starts);
                    // The same start again, or the output a payment already covers.
                    let again = match (&again, start_outputs(&w.txs, &again).first()) {
                        (Seed::Payment { .. }, Some((txid, vout))) if w.rng.chance(60) => {
                            Seed::Output {
                                txid: txid.clone(),
                                vout: *vout,
                            }
                        }
                        _ => again,
                    };
                    starts.push(again);
                }
                7 => {
                    let inner = starts.split_off(1);
                    starts.push(Seed::Several { starts: inner });
                    starts.push(Seed::Output {
                        txid: seed.clone(),
                        vout: 0,
                    });
                }
                8 => starts.push(if w.rng.chance(50) {
                    Seed::Output {
                        txid: seed.clone(),
                        vout: 99,
                    }
                } else {
                    Seed::Payment {
                        txid: seed.clone(),
                        address: w.addr(),
                    }
                }),
                9 => starts.push(Seed::Output {
                    txid: format!("{:064x}", w.rng.next()),
                    vout: 0,
                }),
                // Exactly 200 starts are allowed (these refuse for another reason: outputs
                // that are not there).
                _ => {
                    starts = (0..200)
                        .map(|vout| Seed::Output {
                            txid: seed.clone(),
                            vout,
                        })
                        .collect()
                }
            }
            let mut case = into_case(
                &mut w,
                format!("several-refused-{how}"),
                Seed::Several { starts },
                config,
            );
            match how {
                4 => {
                    let amount = amount_of(&case).unwrap_or(2);
                    case.config.seed_share = Some(amount.max(2) - 1);
                }
                5 => case.config.mixed_in = Some(format!("{:064x}", w.rng.next())),
                _ => {}
            }
            return case;
        }
    }
    let mut case = into_case(&mut w, name, Seed::Several { starts }, config);
    // A continuation is refused, and so is a start after the as-of block: keep most cases
    // traced (the refusals have a kind of their own, and some stay here).
    if w.rng.chance(90) {
        case.config.seed_share = None;
        case.config.mixed_in = None;
    }
    if let (Some(h), Seed::Several { starts }) = (case.config.as_of_height, &case.seed) {
        let heights: Vec<Option<u64>> = starts
            .iter()
            .filter_map(first_txid)
            .filter_map(|t| case.txs.get(t))
            .map(|t| t.block.as_ref().map(|b| b.height))
            .collect();
        let late = heights.iter().any(|x| x.is_none_or(|x| x > h));
        if late && w.rng.chance(85) {
            case.config.as_of_height = heights
                .iter()
                .copied()
                .collect::<Option<Vec<u64>>>()
                .and_then(|v| v.into_iter().max())
                .map(|m| m + w.rng.below(3));
        }
    }
    case
}

// ---- the score card (§3.2, ADR-0123) ----

/// A lock time by how it stands to the transaction's block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LockAs {
    Zero,
    Below(u64),
    Above(u64),
    Fixed(u32),
}

/// What a wallet leaves in every transaction it makes (§3.5, the card's last four rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Habit {
    version: u32,
    lock: LockAs,
    sequence: u32,
    /// The last input's sequence is another one.
    mixed: bool,
    /// Inputs with a DER signature of the usual length, from the first on.
    der: usize,
    /// The last input holds a DER signature with a 33-byte R.
    long: bool,
}

const PLAIN: Habit = Habit {
    version: 2,
    lock: LockAs::Zero,
    sequence: u32::MAX,
    mixed: false,
    der: 0,
    long: false,
};

impl Habit {
    fn apply(self, t: &mut UtxoTx) {
        let h = t.block.as_ref().map_or(500, |b| b.height);
        t.version = self.version;
        t.locktime = match self.lock {
            LockAs::Zero => 0,
            LockAs::Below(n) => h.saturating_sub(n) as u32,
            LockAs::Above(n) => (h + n) as u32,
            LockAs::Fixed(n) => n,
        };
        let n = t.inputs.len();
        for (k, i) in t.inputs.iter_mut().enumerate() {
            i.sequence = self.sequence;
            if self.mixed && k + 1 == n && n > 1 {
                i.sequence = self.sequence.wrapping_sub(1);
            }
            i.signature = if self.long && k + 1 == n {
                Some(SignatureKind::DerLong)
            } else if k < self.der {
                Some(SignatureKind::Der)
            } else {
                Some(SignatureKind::Other)
            };
        }
    }
}

/// A wallet's habits, drawn.
fn habit(r: &mut Rng) -> Habit {
    Habit {
        version: r.weighted(&[(2, 70), (1, 30)]),
        lock: r.weighted(&[
            (LockAs::Zero, 45),
            (LockAs::Below(0), 20),
            (LockAs::Below(1), 10),
            (LockAs::Below(100), 4),
            (LockAs::Below(101), 6),
            (LockAs::Below(102), 6),
            (LockAs::Above(1), 4),
            (LockAs::Fixed(3), 5),
        ]),
        sequence: r.weighted(&[
            (0xffff_ffff, 40),
            (0xffff_fffe, 15),
            (0xffff_fffd, 30),
            (0, 7),
            (1, 4),
            (2, 4),
        ]),
        mixed: r.chance(8),
        der: r.weighted(&[(0usize, 25), (3, 15), (4, 25), (100, 35)]),
        long: r.chance(25),
    }
}

/// `h` with some of its rows changed now and then, as another wallet's.
fn habit_like(r: &mut Rng, h: Habit) -> Habit {
    let other = habit(r);
    Habit {
        version: if r.chance(25) {
            3 - h.version
        } else {
            h.version
        },
        lock: if r.chance(25) { other.lock } else { h.lock },
        sequence: if r.chance(20) {
            other.sequence
        } else {
            h.sequence
        },
        mixed: if r.chance(10) { other.mixed } else { h.mixed },
        der: other.der,
        long: other.long,
    }
}

/// Every transaction of the case with a wallet's habits, most of them one wallet's (channel
/// closes keep theirs, which §3.3 reads).
fn dress(r: &mut Rng, case: &mut Case) {
    let own = habit(r);
    for t in case.txs.values_mut() {
        if t.is_coinbase() || t.inputs.iter().any(|i| i.witness_script.is_some()) {
            continue;
        }
        if r.chance(65) {
            own.apply(t);
        } else {
            habit_like(r, own).apply(t);
        }
        if r.chance(2)
            && let Some(i) = t.inputs.first_mut()
        {
            i.signed_alone = Some(true);
        }
    }
    if let Some(rec) = &mut case.replay {
        for (id, t) in &mut rec.txs {
            if let Some(d) = case.txs.get(id) {
                *t = d.clone();
            }
        }
    }
}

/// How often the graph's confirmed transactions pay an address, spend from it, and how many
/// of them there are.
fn counted(txs: &BTreeMap<String, UtxoTx>) -> HashMap<Address, (u64, u64, u64)> {
    let mut n: HashMap<Address, (u64, u64, u64)> = HashMap::new();
    for t in txs.values().filter(|t| t.block.is_some()) {
        let mut here: HashSet<&Address> = HashSet::new();
        for a in t.outputs.iter().filter_map(|o| o.address.as_ref()) {
            n.entry(a.clone()).or_default().0 += 1;
            here.insert(a);
        }
        for a in t.inputs.iter().filter_map(|i| i.address.as_ref()) {
            n.entry(a.clone()).or_default().1 += 1;
            here.insert(a);
        }
        for a in here {
            n.entry(a.clone()).or_default().2 += 1;
        }
    }
    n
}

/// When `a` was used, for an address said to have `said` transactions: those it has beyond the
/// graph's lie in later blocks, so that its page never contradicts its counts.
fn said_uses(txs: &BTreeMap<String, UtxoTx>, a: &Address, said: u64) -> Vec<(String, u64)> {
    let mut page = ct_providers::bitcoin::uses(&history_page(txs, a));
    while page.len() < 25 && (page.len() as u64) < said {
        page.insert(0, (format!("later {}", page.len()), u64::MAX));
    }
    page
}

/// Serves the case as a recording in which every address's counts are those of the graph
/// (but where the case set them) and every address has its history page. What the case's
/// recording already lacked stays left out.
fn honest(case: &mut Case) {
    let mut rec = case
        .replay
        .take()
        .unwrap_or_else(|| recording(&case.txs, &case.summaries, &case.failing));
    let counts = counted(&case.txs);
    for (a, (paid, spent, all)) in &counts {
        put_history(&mut rec.histories, &case.txs, a);
        if let Some((said, _)) = case.summaries.get(a) {
            rec.uses
                .insert(a.as_str().to_string(), said_uses(&case.txs, a, *said));
            if let Some(s) = rec.summaries.get_mut(a.as_str()) {
                s.received_outputs = s.received_outputs.max(*paid);
            }
            continue;
        }
        if let Some(s) = rec.summaries.get_mut(a.as_str()) {
            s.tx_count = *all;
            s.received_outputs = *paid;
            s.spent_outputs = *spent;
        }
    }
    case.replay = Some(rec);
}

/// One reading of a card fails now and then: an address's counts, a history page, a
/// transaction's spends.
fn unreadable(r: &mut Rng, case: &mut Case) {
    let Some(rec) = &mut case.replay else {
        return;
    };
    let seed = first_txid(&case.seed).cloned().unwrap_or_default();
    let pct = r.pick(&[0u64, 0, 4, 12]);
    rec.summaries.retain(|_, _| !r.chance(pct));
    rec.histories.retain(|_, _| !r.chance(pct));
    rec.outspends
        .retain(|t, _| *t == seed || !r.chance(pct / 3));
    rec.txs.retain(|t, _| *t == seed || !r.chance(pct / 3));
}

/// A payment with two outputs to two addresses that are not its inputs', and what the card
/// reads about it: what spent the outputs, and earlier, same-block and later use of the two
/// addresses. Returns the transaction and the larger output, to be spent on by the caller.
fn card_payment(w: &mut World, main: Coin, h: u64, own: Habit) -> (String, Coin) {
    let mut ins = vec![main.clone()];
    let more = w.rng.weighted(&[(0u64, 60), (1, 25), (3, 10), (4, 5)]);
    for _ in 0..more {
        let v = main.value / 100 * w.rng.range(20, 250);
        ins.push(w.fresh(v.max(2_000), h - 1));
    }
    if w.rng.chance(4) {
        ins.push(w.fresh(w.rng.0 % 9_000 + 1_000, h - 1));
    }
    let total: u64 = ins.iter().map(|c| c.value).sum();
    let avail = total - w.fee(total);
    let pct = w.rng.weighted(&[(5u64, 30), (12, 30), (30, 25), (48, 15)]);
    let mut pay = (avail / 100 * pct).max(1);
    let unit = w
        .rng
        .weighted(&[(1u64, 30), (100, 10), (1_000, 25), (10_000, 35)]);
    if pay > unit {
        pay = pay / unit * unit;
    }
    let mut change = avail - pay;
    if w.rng.chance(12) && change > 20_000 {
        change = change / 1_000 * 1_000;
    } else if change.is_multiple_of(10) && change > 0 {
        change -= 1;
    }
    let (pa, ca) = (w.addr(), w.addr());
    let mine = main.script.clone();
    let mut outs = vec![
        OutSpec {
            address: Some(pa.clone()),
            value: pay,
            script: if w.rng.chance(35) {
                mine.clone()
            } else {
                w.script()
            },
        },
        OutSpec {
            address: Some(ca.clone()),
            value: change,
            script: if w.rng.chance(80) { mine } else { w.script() },
        },
    ];
    if w.rng.chance(45) {
        outs.swap(0, 1);
    }
    if w.rng.chance(5) {
        outs.push(OutSpec {
            address: None,
            value: 0,
            script: ScriptType::OpReturn,
        });
    }
    if w.rng.chance(3) {
        outs[0] = OutSpec {
            address: None,
            value: 0,
            script: ScriptType::OpReturn,
        };
    }
    let unconfirmed = w.rng.chance(2);
    let (id, coins) = w.make(&ins, outs, (!unconfirmed).then_some(h), |t| own.apply(t));
    // The two addresses' other use.
    for a in [pa, ca] {
        let v = w.rng.range(5_000, 90_000);
        match w.rng.weighted(&[(0u8, 70), (1, 12), (2, 6), (3, 12)]) {
            0 => {}
            1 => {
                boundaries::pay_to(w, &a, v, h - w.rng.0 % 20 - 1);
            }
            2 => {
                boundaries::pay_to(w, &a, v, h);
            }
            _ => {
                for k in 0..w
                    .rng
                    .weighted(&[(1u64, 60), (3, 25), (22, 5), (24, 5), (25, 5)])
                {
                    boundaries::pay_to(w, &a, v, h + 1 + k);
                }
            }
        }
    }
    let mut spend: Vec<Coin> = coins.into_iter().filter(|c| c.value > 0).collect();
    spend.sort_by_key(|c| c.value);
    let big = spend.pop().unwrap();
    // The payment spent on, by another wallet or the same.
    if let Some(c) = spend.pop()
        && c.value > 500
        && w.rng.chance(65)
    {
        let by = habit_like(&mut w.rng, own);
        let at = if w.rng.chance(8) {
            None
        } else {
            Some(h + w.rng.range(0, 3))
        };
        let mut ins = vec![c];
        for _ in 0..w.rng.weighted(&[(0u64, 60), (3, 25), (4, 15)]) {
            ins.push(w.fresh(30_000, h));
        }
        let total: u64 = ins.iter().map(|c| c.value).sum();
        let to = w.addr();
        w.make(&ins, vec![out(&to, total - total / 100)], at, |t| {
            by.apply(t)
        });
    }
    (id, big)
}

/// A wallet paying from its change again and again (§3.4), each payment one the card is asked
/// about: traced forward from its first coin, or back from its last change.
fn card_chain(w: &mut World, direction: Direction) -> Case {
    let own = habit(&mut w.rng);
    let mut h = w.rng.range(1_000, 30_000);
    if w.rng.chance(6) {
        // Around the block from which a small coin handed on is a purchase (§3.5).
        h = 767_428;
    }
    let value = w.rng.range(5_000_000, 900_000_000);
    let a = w.addr();
    let src = w.fresh(value + 2_000, h - 1);
    let script = w.script();
    let (first, coins) = w.make(
        &[src],
        vec![OutSpec {
            address: Some(a),
            value,
            script,
        }],
        Some(h),
        |t| own.apply(t),
    );
    let mut coin = coins[0].clone();
    let mut last = first.clone();
    let steps = w.rng.range(1, 7);
    for _ in 0..steps {
        h += w.rng.range(1, 4);
        let by = if w.rng.chance(80) {
            own
        } else {
            habit_like(&mut w.rng, own)
        };
        let (id, big) = card_payment(w, coin.clone(), h, by);
        last = id;
        if big.height.is_none() || big.address.is_none() {
            coin = big;
            break;
        }
        coin = big;
    }
    w.used.push("card-chain");
    let mut config = settings(w, direction);
    if w.rng.chance(60) {
        config.max_hops = w.rng.range(1, 4) as u32;
        config.max_txs = w.rng.pick(&[2, 4, 8, 30, 100]);
    }
    let seed = match direction {
        Direction::Forward if w.rng.chance(50) => Seed::Tx { txid: first },
        Direction::Forward => Seed::Output {
            txid: first,
            vout: 0,
        },
        Direction::Backward if w.rng.chance(80) => Seed::Output {
            txid: last,
            vout: coin.vout,
        },
        Direction::Backward => Seed::Tx { txid: last },
    };
    let name = if direction == Direction::Forward {
        "card-chain-forward"
    } else {
        "card-chain-backward"
    };
    into_case(w, name.into(), seed, config)
}

/// One case with the score card on: a random world, scenario or boundary of [`case`] and
/// [`several_case`] with wallets' habits, chains of payments the card is asked about, and the
/// card's own boundaries. Half of them are served as a recording whose counts are the
/// graph's, the rest as the case would be without the card.
pub fn card_case(i: usize, base: u64) -> Case {
    let base = base ^ 0x0ca4_d000;
    let mut w = World::new(
        base.wrapping_mul(0x1000_0000_01b3)
            .wrapping_add(i as u64)
            .wrapping_add(0x3c3c_0000_0000_0000),
    );
    let turn = i / 8;
    let mut case = match i % 8 {
        0 | 1 => {
            let mut c = case(turn * 2 + i % 8, base);
            dress(&mut w.rng, &mut c);
            c
        }
        2 => {
            let mut c = several_case(turn, base);
            dress(&mut w.rng, &mut c);
            c
        }
        3 | 4 => card_chain(&mut w, Direction::Forward),
        5 => card_chain(&mut w, Direction::Backward),
        _ => return boundaries::card(turn * 2 + i % 8 - 6, &mut w),
    };
    case.config.change_card = true;
    case.name = format!("card-{}", case.name);
    if w.rng.chance(60) {
        honest(&mut case);
        unreadable(&mut w.rng, &mut case);
    }
    case
}

/// One case with the score card on for this many others.
pub const CARD_EVERY: usize = 2;

/// One case with labels on for this many others.
pub const LABELS_EVERY: usize = 3;

/// One case from several starts for this many others.
pub const SEVERAL_EVERY: usize = 5;

/// The cases of a run: `n` from `base`, then one from several starts for every
/// [`SEVERAL_EVERY`] of them, one with the score card on for every [`CARD_EVERY`] and one with
/// labels on for every [`LABELS_EVERY`] (beside the others, whose random streams are unchanged).
pub fn cases(n: usize, base: u64) -> impl Iterator<Item = Case> {
    (0..n)
        .map(move |i| case(i, base))
        .chain((0..n / SEVERAL_EVERY).map(move |i| several_case(i, base)))
        .chain((0..n / CARD_EVERY).map(move |i| card_case(i, base)))
        .chain((0..n / LABELS_EVERY).map(move |i| label_cases::case(i, base)))
}
