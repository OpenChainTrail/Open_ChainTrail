//! A run of quick single-coin payments at one fee rate, entered by a payment made at another
//! (TRACING.md §3.4a, ADR-0098).
//!
//! A wallet that pays out by machine spends one coin, pays one receiver, takes the change, and
//! spends that change in its next payment minutes later at the same fee rate. A swap service's
//! or an exchange's hot wallet looks like this; so does one holder's own script cashing out in
//! parts (the 2018 Lazarus peel chain in the golden cases shows the shape many times). The
//! chain alone cannot tell the two apart, so this is a note of a possibility, always Low: it
//! stops nothing and changes no amount. What it is good for is the question it raises: if the
//! chain is a service's, the payments after its first transaction are other customers', and
//! the address to ask about is the one paid just before it.

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{TxInput, UtxoTx};

use super::spendable_outputs;

/// The run is at least this many transactions.
pub const PAYOUT_CHAIN_MIN_STEPS: usize = 4;
/// Each transaction of the run is confirmed at most this long after the one before it.
pub const PAYOUT_CHAIN_MAX_GAP_SECS: u64 = 3600;
/// Two fee rates are one when they differ by at most this many percent of the earlier one.
pub const PAYOUT_CHAIN_FEE_RATE_PERCENT: u64 = 2;

/// A payment before the run that gathers the coin with others counts as the same hand's when it
/// spends coins of at least this many addresses.
pub const PAYOUT_CHAIN_JOINED_ADDRESSES: usize = 3;

/// One such run among the transactions a trace read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayoutChain {
    /// The transaction that paid the coin the run starts from: at another fee rate, or, before a
    /// gathering, too long before it.
    pub paid_in: String,
    /// `paid_in` has the run's own fee rate: its time alone told it apart.
    pub paid_in_same_rate: bool,
    /// The address that coin was paid to: the run's first transaction spends it.
    pub entry: Option<String>,
    /// The coin's value (sats).
    pub entry_value: u64,
    /// Transactions of the same hand between the payment in and the run, in order: at the run's fee
    /// rate, the last of them gathering the coin with those of
    /// `joined` addresses, so that every way on from there is that hand's. Empty: none seen.
    pub before: Vec<String>,
    /// The addresses whose coins it gathered (0 when `before` is empty).
    pub joined: usize,
    /// The run's transactions, in order.
    pub txids: Vec<String>,
    /// The longest time between two of them (seconds).
    pub longest_gap: u64,
}

/// One input, two outputs that can carry value, confirmed: the only shape a link has.
fn is_link(tx: &UtxoTx) -> bool {
    tx.block.is_some() && tx.inputs.len() == 1 && spendable_outputs(tx).count() == 2
}

/// Whether `later`'s fee rate is `earlier`'s, to within the tolerance (no division: the
/// rates are compared as fee × the other's size).
fn same_fee_rate(earlier: &UtxoTx, later: &UtxoTx) -> bool {
    let a = u128::from(earlier.fee) * u128::from(later.vsize);
    let b = u128::from(later.fee) * u128::from(earlier.vsize);
    a.abs_diff(b) * 100 <= u128::from(PAYOUT_CHAIN_FEE_RATE_PERCENT) * a
}

/// `later` spends an output of `earlier`, soon after it and at its fee rate.
fn follows(earlier: &UtxoTx, later: &UtxoTx) -> Option<u64> {
    let (a, b) = (earlier.block.as_ref()?.time, later.block.as_ref()?.time);
    let gap = b.checked_sub(a)?;
    (later.inputs[0].prev_txid.as_deref() == Some(earlier.txid.as_str())
        && gap <= PAYOUT_CHAIN_MAX_GAP_SECS
        && same_fee_rate(earlier, later))
    .then_some(gap)
}

/// The time from `earlier` to `later`, where it is at most a run's longest gap.
fn soon_after(earlier: &UtxoTx, later: &UtxoTx) -> bool {
    let time = |t: &UtxoTx| t.block.as_ref().map(|b| b.time);
    let gap = time(earlier).and_then(|a| time(later)?.checked_sub(a));
    gap.is_some_and(|g| g <= PAYOUT_CHAIN_MAX_GAP_SECS)
}

/// The transaction among `txs` that paid a coin `tx` spends, with that coin, where it is one
/// transaction alone.
fn only_payer<'t>(
    tx: &'t UtxoTx,
    txs: &'t BTreeMap<String, UtxoTx>,
) -> Option<(&'t UtxoTx, &'t TxInput)> {
    let mut known = (tx.inputs.iter())
        .filter_map(|i| Some((txs.get(i.prev_txid.as_ref()?)?, i)))
        .collect::<Vec<_>>();
    known.sort_by(|a, b| a.0.txid.cmp(&b.0.txid));
    match known[..] {
        [one] => Some(one),
        [first, .., last] if first.0.txid == last.0.txid => Some(first),
        _ => None,
    }
}

/// How many addresses `tx` spends coins of.
fn addresses(tx: &UtxoTx) -> usize {
    let from: BTreeSet<_> = tx
        .inputs
        .iter()
        .filter_map(|i| i.address.as_ref())
        .collect();
    from.len()
}

/// What the hand behind a run that starts at `first`, paid by `paid_in`, did with the coin before
/// it: from the transaction at the run's fee rate, `paid_in`'s own payer, that gathered it with
/// the coins of other addresses, back to the first one at that rate; and the payment into that
/// one, with the coin paid. Each soon after the one before. `None`: nothing of the kind.
fn before_the_run<'t>(
    first: &UtxoTx,
    paid_in: &'t UtxoTx,
    txs: &'t BTreeMap<String, UtxoTx>,
) -> Option<(Vec<&'t UtxoTx>, &'t UtxoTx, &'t TxInput)> {
    let (gathered, _) = only_payer(paid_in, txs)?;
    let ours = |earlier: &UtxoTx, later: &UtxoTx| {
        soon_after(earlier, later) && same_fee_rate(earlier, first)
    };
    if !soon_after(paid_in, first)
        || !ours(gathered, paid_in)
        || addresses(gathered) < PAYOUT_CHAIN_JOINED_ADDRESSES
    {
        return None;
    }
    let mut before = vec![gathered];
    loop {
        let (payer, coin) = only_payer(before[before.len() - 1], txs)?;
        if !ours(payer, before[before.len() - 1]) {
            before.reverse();
            return Some((before, payer, coin));
        }
        before.push(payer);
    }
}

/// Every payout chain among `txs` (by transaction id), ordered by its first transaction's id.
///
/// A run is a sequence of links, each spending an output of the one before within
/// [`PAYOUT_CHAIN_MAX_GAP_SECS`] at the same fee rate, and it is taken whole: it starts at a
/// link whose input no link before it in the set leads to, and ends where no link, or more
/// than one, goes on. It counts with [`PAYOUT_CHAIN_MIN_STEPS`] transactions or more, and only
/// when the transaction that paid its first coin is among `txs` and has another fee rate (the
/// hand that paid in is not the hand that pays out). A run whose paying transaction is not
/// known says nothing.
///
/// Where the coin was gathered with the coins of [`PAYOUT_CHAIN_JOINED_ADDRESSES`] addresses or
/// more two payments before the run, at the run's own fee rate, the hand that pays out had it
/// already then ([`before_the_run`]): the payment in is the last one before that at another
/// rate, and every way on from the gathering is behind it, not only the run's.
pub fn payout_chains(txs: &BTreeMap<String, UtxoTx>) -> Vec<PayoutChain> {
    let mut next: BTreeMap<&str, Vec<&UtxoTx>> = BTreeMap::new();
    for tx in txs.values().filter(|t| is_link(t)) {
        if let Some(prev) = tx.inputs[0].prev_txid.as_deref() {
            next.entry(prev).or_default().push(tx);
        }
    }
    let mut found = Vec::new();
    let mut used: BTreeSet<&str> = BTreeSet::new();
    for first in txs.values().filter(|t| is_link(t)) {
        let paid_in = first.inputs[0].prev_txid.as_ref().and_then(|p| txs.get(p));
        if paid_in.is_some_and(|p| is_link(p) && follows(p, first).is_some()) {
            continue; // inside a run, not its start
        }
        let mut run = vec![first];
        let mut longest_gap = 0;
        loop {
            let last = run[run.len() - 1];
            let mut on = next
                .get(last.txid.as_str())
                .into_iter()
                .flatten()
                .filter_map(|n| follows(last, n).map(|gap| (*n, gap)));
            match (on.next(), on.next()) {
                (Some((n, gap)), None) if !used.contains(n.txid.as_str()) => {
                    longest_gap = longest_gap.max(gap);
                    used.insert(n.txid.as_str());
                    run.push(n);
                }
                _ => break,
            }
        }
        let Some(paid_in) = paid_in else { continue };
        if run.len() < PAYOUT_CHAIN_MIN_STEPS || same_fee_rate(paid_in, first) {
            continue;
        }
        let (before, paid_in, coin) =
            before_the_run(first, paid_in, txs).unwrap_or((Vec::new(), paid_in, &first.inputs[0]));
        found.push(PayoutChain {
            joined: before.last().map_or(0, |t| addresses(t)),
            before: before.iter().map(|t| t.txid.clone()).collect(),
            paid_in: paid_in.txid.clone(),
            paid_in_same_rate: same_fee_rate(paid_in, first),
            entry: coin.address.as_ref().map(|a| a.to_string()),
            entry_value: coin.value,
            txids: run.iter().map(|t| t.txid.clone()).collect(),
            longest_gap,
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{Address, BlockRef, Chain, ScriptType, TxInput, TxOutput};

    fn addr(n: u8) -> Address {
        // Any valid address will do; the rule reads none of them.
        let _ = n;
        Address::parse(Chain::Bitcoin, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap()
    }

    /// A transaction `id` spending `prevs` (txid, value) with `outs` values, at `time`.
    fn tx(
        id: &str,
        prevs: &[(&str, u64)],
        outs: &[u64],
        time: u64,
        fee: u64,
        vsize: u32,
    ) -> UtxoTx {
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: id.into(),
            block: Some(BlockRef {
                height: 1,
                hash: "00".into(),
                time,
            }),
            version: 2,
            locktime: 0,
            inputs: prevs
                .iter()
                .map(|(p, v)| TxInput {
                    prev_txid: Some((*p).into()),
                    prev_vout: 0,
                    address: Some(addr(1)),
                    value: *v,
                    script_type: Some(ScriptType::P2pkh),
                    is_coinbase: false,
                    sequence: 0xffff_ffff,
                    witness_script: None,
                    signed_alone: None,
                    signature: None,
                    keys: None,
                })
                .collect(),
            outputs: outs
                .iter()
                .enumerate()
                .map(|(i, v)| TxOutput {
                    index: i as u32,
                    address: Some(addr(2)),
                    value: *v,
                    script_type: ScriptType::P2pkh,
                    script_pubkey: String::new(),
                })
                .collect(),
            fee,
            vsize,
        }
    }

    fn set(txs: Vec<UtxoTx>) -> BTreeMap<String, UtxoTx> {
        txs.into_iter().map(|t| (t.txid.clone(), t)).collect()
    }

    /// `prevs` spent from as many different addresses.
    fn from_addresses(mut t: UtxoTx) -> UtxoTx {
        const OWN: [&str; 3] = [
            "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
            "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
            "12c6DSiU4Rq3P4ZxziKxzrL5LmMBrzjrJX",
        ];
        for (i, a) in t.inputs.iter_mut().zip(OWN) {
            i.address = Some(Address::parse(Chain::Bitcoin, a).unwrap());
        }
        t
    }

    /// A payment at another rate, `moves` payments of the paying hand, the coin gathered with
    /// two others at the run's rate, one more payment, then the run.
    fn gathered() -> Vec<UtxoTx> {
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[0] = tx("pay", &[("join", 900)], &[500, 380], 4900, 22_600, 226);
        let join = tx(
            "join",
            &[("move", 700), ("y", 100), ("z", 100)],
            &[900],
            4000,
            27_346,
            226,
        );
        txs.push(from_addresses(join));
        txs.push(tx("move", &[("in", 710)], &[700], 3000, 27_346, 226));
        txs.push(tx("in", &[("x", 1000)], &[710, 250], 2900, 22_600, 226));
        txs
    }

    #[test]
    fn a_coin_gathered_before_the_run_at_its_rate_was_the_paying_hand_s_already() {
        let found = payout_chains(&set(gathered()));
        assert_eq!(found.len(), 1);
        let c = &found[0];
        assert_eq!((c.paid_in.as_str(), c.entry_value), ("in", 710));
        assert_eq!(c.before, ["move", "join"]);
        assert_eq!(c.joined, PAYOUT_CHAIN_JOINED_ADDRESSES);
        assert_eq!(c.txids, ["c0", "c1", "c2", "c3"]);
    }

    /// Anything missing, and the reading is the run's own: the payment right before it.
    #[test]
    fn without_every_sign_the_payment_in_is_the_one_before_the_run() {
        let own = |txs: Vec<UtxoTx>| {
            let found = payout_chains(&set(txs));
            assert_eq!(found.len(), 1);
            let c = &found[0];
            assert_eq!((c.paid_in.as_str(), c.joined), ("pay", 0));
            assert!(c.before.is_empty());
        };
        let of = |txs: &mut Vec<UtxoTx>, id: &str| txs.iter().position(|t| t.txid == id).unwrap();
        let mut few = gathered();
        let i = of(&mut few, "join");
        few[i].inputs[2].address = few[i].inputs[1].address.clone();
        own(few);
        let mut late = gathered();
        let i = of(&mut late, "join");
        late[i].block.as_mut().unwrap().time = 4900 - PAYOUT_CHAIN_MAX_GAP_SECS - 1;
        own(late);
        let mut rate = gathered();
        let i = of(&mut rate, "join");
        rate[i].fee = 25_000;
        own(rate);
        // Two known payers of the gathering: whose payment it was cannot be said.
        let mut two = gathered();
        two.push(tx("y", &[("x", 200)], &[100], 2900, 22_600, 226));
        own(two);
        // The payment in was not read.
        let mut unread = gathered();
        let i = of(&mut unread, "in");
        unread.remove(i);
        own(unread);
    }

    /// A payment at 100 sat/vB into a run of `steps` links at 121 sat/vB, `gap` apart.
    fn chain(steps: usize, gap: u64, fee: u64) -> Vec<UtxoTx> {
        let mut txs = vec![tx("pay", &[("x", 1000)], &[500, 400], 1000, 22_600, 226)];
        let mut prev = "pay".to_string();
        for i in 0..steps {
            let id = format!("c{i}");
            let time = 5000 + i as u64 * gap;
            txs.push(tx(&id, &[(&prev, 500)], &[10, 480], time, fee, 226));
            prev = id;
        }
        txs
    }

    #[test]
    fn a_run_of_the_least_length_is_found_and_one_shorter_is_not() {
        let found = payout_chains(&set(chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346)));
        assert_eq!(found.len(), 1);
        let c = &found[0];
        assert_eq!(c.paid_in, "pay");
        assert_eq!(c.txids, ["c0", "c1", "c2", "c3"]);
        assert_eq!(c.entry_value, 500);
        assert_eq!(c.longest_gap, 600);
        assert!(c.entry.is_some());
        assert!(payout_chains(&set(chain(PAYOUT_CHAIN_MIN_STEPS - 1, 600, 27_346))).is_empty());
    }

    #[test]
    fn the_gap_counts_to_the_second() {
        let at = PAYOUT_CHAIN_MAX_GAP_SECS;
        let found = payout_chains(&set(chain(PAYOUT_CHAIN_MIN_STEPS, at, 27_346)));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].longest_gap, at);
        assert!(payout_chains(&set(chain(PAYOUT_CHAIN_MIN_STEPS, at + 1, 27_346))).is_empty());
    }

    #[test]
    fn a_later_transaction_in_an_earlier_block_is_no_link() {
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[2].block.as_mut().unwrap().time = 4000; // before the link it spends
        assert!(payout_chains(&set(txs)).is_empty());
    }

    #[test]
    fn the_fee_rate_holds_within_the_tolerance_only() {
        // 27,346 on 226 vB; two percent of it is 546.92.
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[2].fee = 27_346 + 546;
        txs[3].fee = 27_346;
        txs[4].fee = 27_346;
        assert_eq!(payout_chains(&set(txs.clone())).len(), 1);
        txs[2].fee = 27_346 + 547;
        assert!(payout_chains(&set(txs.clone())).is_empty());
        txs[2].fee = 27_346 - 547;
        assert!(payout_chains(&set(txs.clone())).is_empty());
        // The same rate on another size is the same rate.
        txs[2].fee = 27_104;
        txs[2].vsize = 224;
        assert_eq!(payout_chains(&set(txs)).len(), 1);
    }

    #[test]
    fn a_run_paid_in_at_its_own_fee_rate_or_by_an_unknown_transaction_says_nothing() {
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[0].fee = 27_346; // the payment in has the run's rate: one hand
        txs[0].block.as_mut().unwrap().time = 0; // too early to be a link itself
        assert!(payout_chains(&set(txs.clone())).is_empty());
        txs.remove(0);
        assert!(payout_chains(&set(txs)).is_empty());
    }

    #[test]
    fn a_link_has_one_input_and_two_outputs() {
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        let again = txs[3].inputs[0].clone();
        txs[3].inputs.push(again);
        assert!(payout_chains(&set(txs)).is_empty());
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[3].outputs.pop();
        assert!(payout_chains(&set(txs)).is_empty());
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[3].block = None;
        assert!(payout_chains(&set(txs)).is_empty());
        // A data output is not an output that carries value.
        let mut txs = chain(PAYOUT_CHAIN_MIN_STEPS, 600, 27_346);
        txs[3].outputs.push(TxOutput {
            index: 2,
            address: None,
            value: 0,
            script_type: ScriptType::OpReturn,
            script_pubkey: String::new(),
        });
        assert_eq!(payout_chains(&set(txs)).len(), 1);
    }

    #[test]
    fn a_run_ends_where_two_transactions_go_on() {
        // Five links, and the third's two outputs are each spent by a link: the run is three.
        let mut txs = chain(5, 600, 27_346);
        txs.push(tx(
            "side",
            &[("c2", 10)],
            &[4, 5],
            5000 + 3 * 600,
            27_346,
            226,
        ));
        assert!(payout_chains(&set(txs.clone())).is_empty());
        // One more link before the fork makes it long enough, and it stops at the fork.
        let mut txs = chain(6, 600, 27_346);
        txs.push(tx(
            "side",
            &[("c3", 10)],
            &[4, 5],
            5000 + 4 * 600,
            27_346,
            226,
        ));
        let found = payout_chains(&set(txs));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].txids, ["c0", "c1", "c2", "c3"]);
    }

    #[test]
    fn a_run_inside_a_longer_one_is_not_found_twice() {
        let found = payout_chains(&set(chain(9, 600, 27_346)));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].txids.len(), 9);
    }
}

#[cfg(test)]
mod golden {
    use super::*;

    /// Why the reading is never above Low: the 2018 Lazarus peel chain, a thief's own script
    /// and no service, gives the shape too, several times over.
    #[test]
    fn one_holders_own_peel_chain_gives_the_shape_too() {
        #[derive(serde::Deserialize)]
        struct Recording {
            txs: BTreeMap<String, UtxoTx>,
        }
        let path = format!(
            "{}/../ct-trace/tests/golden/lazarus-2018-peel-chain.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let r: Recording = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let found = payout_chains(&r.txs);
        assert!(found.len() >= 2, "{}", found.len());
        assert!(
            found
                .iter()
                .all(|c| c.txids.len() >= PAYOUT_CHAIN_MIN_STEPS)
        );
    }
}
