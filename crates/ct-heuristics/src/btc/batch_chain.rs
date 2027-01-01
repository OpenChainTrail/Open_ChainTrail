//! A wallet that pays many people, batch after batch (TRACING.md §3.4b, ADR-0156).
//!
//! Some exchanges never gather their customers' deposits. They spend one deposit alone on a
//! few customers, the change of that on the next few, and so on, so no single payment has the
//! receivers of a batch payout ([`super::shape`]). The rule links such payments into one run
//! and counts their receivers together.

use std::collections::{HashMap, HashSet};

use ct_core::{Address, ScriptType, TxOutput, UtxoTx};

use super::connect::joint_but_for_price;
use super::shape::{BATCH_SERVICE_OUTPUTS, TxShape, classify};
use super::spendable_outputs;

/// A payment of a run pays at least this many different addresses, its change among them.
pub const BATCH_RUN_MIN_OUTPUTS: usize = 5;
/// A payment of a run spends at most this many coins.
pub const BATCH_RUN_MAX_INPUTS: usize = 3;
/// The next payment of a run comes within this many seconds (24 hours).
pub const BATCH_RUN_WITHIN: u64 = 24 * 3_600;
/// Payments read past the first one, at most.
pub const BATCH_RUN_STEPS: usize = 8;
/// The guard: with this share of the amounts equal (in percent) it may be one holder
/// dividing their own money, and the run says nothing.
pub const BATCH_RUN_EQUAL_PCT: usize = 50;
/// The guard: the same with this share of the receivers' addresses of one type (in percent).
pub const BATCH_RUN_ONE_TYPE_PCT: usize = 98;
/// The payment that ends a run can name its wallet only where the largest output before it held
/// this much of what that payment paid out (in percent): less is often a customer's withdrawal.
pub const BATCH_END_CHANGE_PCT: u64 = 90;
/// And only where it comes within this many seconds (3 days), as far as was measured.
pub const BATCH_END_WITHIN: u64 = 3 * 24 * 3_600;
/// This many equal outputs in it are a sign of several people.
pub const BATCH_END_EQUAL_OUTPUTS: usize = 5;

/// Payments of one wallet, each out of the largest output of the one before.
#[derive(Debug, Clone, Default)]
pub struct BatchRun {
    /// Their transaction ids, in order.
    pub payments: Vec<String>,
    /// The most receivers of a single one.
    pub largest: usize,
    receivers: HashSet<Address>,
    amounts: HashMap<u64, usize>,
    types: HashMap<ScriptType, usize>,
    outputs: usize,
}

/// Whether `tx` alone can be part of a run.
fn is_batch(tx: &UtxoTx) -> bool {
    let to: HashSet<&Address> = spendable_outputs(tx)
        .filter_map(|o| o.address.as_ref())
        .collect();
    tx.block.is_some()
        && tx.inputs.len() <= BATCH_RUN_MAX_INPUTS
        && to.len() >= BATCH_RUN_MIN_OUTPUTS
        && matches!(classify(tx), TxShape::Simple | TxShape::BatchPayout { .. })
}

/// Seconds from `a` to `b`; `None` where one is in no block.
pub(crate) fn seconds(a: &UtxoTx, b: &UtxoTx) -> Option<u64> {
    let time = |t: &UtxoTx| t.block.as_ref().map(|b| b.time);
    Some(time(b)?.saturating_sub(time(a)?))
}

/// Whether two payments have the same version, use of the lock time and first sequence number.
pub(crate) fn alike(a: &UtxoTx, b: &UtxoTx) -> bool {
    let first = |t: &UtxoTx| t.inputs.first().map(|i| i.sequence);
    a.version == b.version && (a.locktime == 0) == (b.locktime == 0) && first(a) == first(b)
}

/// The largest output, the first of equal ones: what the next payment of a run spends.
fn largest(tx: &UtxoTx) -> Option<&TxOutput> {
    spendable_outputs(tx).max_by(|a, b| a.value.cmp(&b.value).then(b.index.cmp(&a.index)))
}

impl BatchRun {
    /// The run that `tx` may begin; `None` where it cannot, or is a batch payout by itself.
    pub fn start(tx: &UtxoTx) -> Option<BatchRun> {
        let mut run = BatchRun::default();
        if !is_batch(tx) {
            return None;
        }
        run.add(tx);
        (run.receivers.len() < BATCH_SERVICE_OUTPUTS).then_some(run)
    }

    /// `next`, which spent [`Self::goes_on_at`] of `last`, joins the run; false where the two
    /// are not one wallet's by the rule.
    pub fn join(&mut self, last: &UtxoTx, next: &UtxoTx) -> bool {
        let one_wallet = is_batch(next)
            && seconds(last, next).is_some_and(|s| s <= BATCH_RUN_WITHIN)
            && alike(last, next)
            && !self.payments.contains(&next.txid);
        if one_wallet {
            self.add(next);
        }
        one_wallet
    }

    /// Whether `next`, which spent [`Self::goes_on_at`] of `last` and did not join the run, is
    /// the same wallet's all the same: it gathers coins where the run paid people. Measured for
    /// the wallet's name alone.
    pub fn ends_in(last: &UtxoTx, next: &UtxoTx) -> bool {
        let out: u64 = last.outputs.iter().map(|o| o.value).sum();
        let mut equal: HashMap<u64, usize> = HashMap::new();
        for o in spendable_outputs(next) {
            *equal.entry(o.value).or_default() += 1;
        }
        largest(last).is_some_and(|o| {
            u128::from(o.value) * 100 >= u128::from(out) * u128::from(BATCH_END_CHANGE_PCT)
        }) && seconds(last, next).is_some_and(|s| s <= BATCH_END_WITHIN)
            && alike(last, next)
            && equal.values().sum::<usize>() >= 2
            && equal.values().all(|n| *n < BATCH_END_EQUAL_OUTPUTS)
            && !matches!(classify(next), TxShape::WhirlpoolTx0(_))
            && joint_but_for_price(next).is_none()
    }

    fn add(&mut self, tx: &UtxoTx) {
        let Some(on) = largest(tx) else {
            return;
        };
        let paid = spendable_outputs(tx).filter(|o| o.index != on.index);
        let mut here = HashSet::new();
        for o in paid {
            if let Some(a) = o
                .address
                .as_ref()
                .filter(|a| on.address.as_ref() != Some(*a))
            {
                here.insert(a.clone());
            }
            *self.amounts.entry(o.value).or_default() += 1;
            *self.types.entry(o.script_type.clone()).or_default() += 1;
            self.outputs += 1;
        }
        self.largest = self.largest.max(here.len());
        self.receivers.extend(here);
        self.payments.push(tx.txid.clone());
    }

    /// The output of `last` a next payment has to spend; `None` where the run ends: that
    /// output is of a type none of the coins spent had.
    pub fn goes_on_at(last: &UtxoTx) -> Option<u32> {
        let on = largest(last)?;
        last.inputs
            .iter()
            .any(|i| i.script_type.as_ref() == Some(&on.script_type))
            .then_some(on.index)
    }

    /// Different addresses paid, the change that carried the run left out.
    pub fn receivers(&self) -> usize {
        self.receivers.len()
    }

    /// Whether the payments together have the receivers of a batch payout.
    pub fn reached(&self) -> bool {
        self.receivers.len() >= BATCH_SERVICE_OUTPUTS
    }

    /// The guard: equal amounts, or receivers of one address type, are what one holder
    /// dividing their own money makes too.
    pub fn may_be_one_holder(&self) -> bool {
        let most = |n: Option<&usize>| n.copied().unwrap_or(0) * 100;
        most(self.amounts.values().max()) >= BATCH_RUN_EQUAL_PCT * self.outputs
            || most(self.types.values().max()) >= BATCH_RUN_ONE_TYPE_PCT * self.outputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{BlockRef, Chain, TxInput};

    fn address(n: u32) -> Address {
        let mut h = [7; 20];
        h[..4].copy_from_slice(&n.to_be_bytes());
        Address::bitcoin_p2pkh(h)
    }

    /// Payment `k` of a wallet to `people`, each `(who, value, type)`, its change last.
    fn payment(k: u32, people: &[(u32, u64, ScriptType)]) -> UtxoTx {
        let output = |index, who, value, script_type| TxOutput {
            index,
            address: Some(address(who)),
            value,
            script_type,
            script_pubkey: String::new(),
        };
        let mut outputs: Vec<TxOutput> = (0..)
            .zip(people)
            .map(|(i, (who, value, kind))| output(i, *who, *value, kind.clone()))
            .collect();
        let change = 900_000_000 - u64::from(k) * 1_000_000;
        outputs.push(output(
            people.len() as u32,
            10_001 + k,
            change,
            ScriptType::P2wpkh,
        ));
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: format!("{k:064x}"),
            block: Some(BlockRef {
                height: 100 + u64::from(k),
                hash: String::new(),
                time: 1_700_000_000 + u64::from(k) * 600,
            }),
            version: 2,
            locktime: 0,
            inputs: vec![TxInput {
                prev_txid: Some(format!("{:064x}", k + 5_000)),
                prev_vout: 0,
                address: Some(address(10_000 + k)),
                value: outputs.iter().map(|o| o.value).sum::<u64>() + 500,
                script_type: Some(ScriptType::P2wpkh),
                is_coinbase: false,
                sequence: u32::MAX,
                witness_script: None,
                signed_alone: None,
                signature: None,
                keys: None,
            }],
            outputs,
            fee: 500,
            vsize: 200,
        }
    }

    /// `n` people from `from` on, each paid another amount, every fourth at another address type.
    fn people(from: u32, n: u32) -> Vec<(u32, u64, ScriptType)> {
        (from..from + n)
            .map(|i| {
                let kind = if i % 4 == 0 {
                    ScriptType::P2sh
                } else {
                    ScriptType::P2wpkh
                };
                (i, 50_000 + u64::from(i), kind)
            })
            .collect()
    }

    #[test]
    fn receivers_add_up_over_a_run_and_each_counts_once() {
        let (a, b) = (payment(1, &people(0, 30)), payment(2, &people(10, 30)));
        let mut run = BatchRun::start(&a).unwrap();
        assert_eq!((run.receivers(), run.reached()), (30, false));
        assert_eq!(BatchRun::goes_on_at(&a), Some(30));
        assert!(run.join(&a, &b));
        assert_eq!((run.receivers(), run.reached()), (40, false));
        let c = payment(3, &people(40, 10));
        assert!(run.join(&b, &c));
        assert_eq!((run.receivers(), run.reached()), (50, true));
        assert_eq!(run.largest, 30);
        assert_eq!(run.payments.len(), 3);
        assert!(!run.may_be_one_holder());
        // The same payment never joins twice.
        assert!(!run.join(&c, &c));
    }

    #[test]
    fn a_payment_needs_few_coins_and_five_addresses() {
        assert!(BatchRun::start(&payment(1, &people(0, 4))).is_some());
        assert!(BatchRun::start(&payment(1, &people(0, 3))).is_none());
        let mut t = payment(1, &people(0, 10));
        for coins in [1, 2, 3, 4] {
            assert_eq!(BatchRun::start(&t).is_some(), coins <= 3, "{coins}");
            let mut more = t.inputs[0].clone();
            more.prev_vout = coins;
            t.inputs.push(more);
        }
        // Not yet in a block; and a batch payout by itself, which has a rule of its own.
        let mut t = payment(1, &people(0, 10));
        t.block = None;
        assert!(BatchRun::start(&t).is_none());
        assert!(BatchRun::start(&payment(1, &people(0, 50))).is_none());
    }

    #[test]
    fn the_next_payment_has_the_same_habits_within_a_day() {
        let a = payment(1, &people(0, 10));
        let joins = |change: &dyn Fn(&mut UtxoTx)| {
            let mut b = payment(2, &people(10, 10));
            change(&mut b);
            BatchRun::start(&a).unwrap().join(&a, &b)
        };
        let after =
            |s: u64| move |t: &mut UtxoTx| t.block.as_mut().unwrap().time = 1_700_000_600 + s;
        assert!(joins(&|_| ()));
        assert!(joins(&after(BATCH_RUN_WITHIN)));
        assert!(!joins(&after(BATCH_RUN_WITHIN + 1)));
        assert!(!joins(&|t| t.version = 1));
        assert!(!joins(&|t| t.locktime = 800_000));
        assert!(!joins(&|t| t.inputs[0].sequence = 5));
    }

    #[test]
    fn it_goes_on_at_the_largest_output_of_a_type_spent() {
        let mut a = payment(1, &people(0, 10));
        // The first of equal ones.
        a.outputs[4].value = a.outputs[10].value;
        a.outputs[4].script_type = ScriptType::P2wpkh;
        assert_eq!(BatchRun::goes_on_at(&a), Some(4));
        a.outputs[4].script_type = ScriptType::P2tr;
        assert_eq!(BatchRun::goes_on_at(&a), None);
    }

    /// Exactly half the amounts equal, or 98 in 100 addresses of one type, says nothing.
    #[test]
    fn the_guard_holds_at_its_limits() {
        let guarded = |equal: u32, one_type: u32| {
            let mut run = BatchRun::default();
            for k in 0..4 {
                let to: Vec<_> = (k * 25..k * 25 + 25)
                    .map(|i| {
                        let value = if i < equal {
                            70_000
                        } else {
                            80_000 + u64::from(i)
                        };
                        let kind = if i < one_type {
                            ScriptType::P2wpkh
                        } else {
                            ScriptType::P2tr
                        };
                        (i, value, kind)
                    })
                    .collect();
                run.add(&payment(k, &to));
            }
            assert_eq!(run.outputs, 100);
            run.may_be_one_holder()
        };
        assert!(!guarded(49, 60));
        assert!(guarded(50, 60));
        assert!(!guarded(0, 97));
        assert!(guarded(0, 98));
    }
}
