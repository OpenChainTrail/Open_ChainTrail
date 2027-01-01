//! Exchange deposit addresses by how their payments are swept (`docs/TRACING.md` §3.3a,
//! ADR-0045).
//!
//! An exchange gives each customer an address of their own to pay into. Each payment there
//! is swept on, soon and whole, together with other customers' deposits, into the
//! exchange's wallet. So such an address receives from many unrelated senders, every
//! payment leaves in a spend of its own (never with change back), and those spends also
//! spend other addresses. An owner's own address mostly gathers several payments and
//! spends them together, or is used once.
//!
//! Read from one page of the address's confirmed history (its newest transactions to date).
//! Tuned on the deposit addresses of 1:20-cv-00606 (ADR-0045 says what was held out).

use std::collections::{BTreeMap, BTreeSet};

use ct_core::{Address, AddressSummary, UtxoTx};
use serde::{Deserialize, Serialize};

/// An address is read only when its activity shows at least this many transactions (the
/// fewest a page can hold that meets the rule: 3 receipts and 3 spends).
pub const DEPOSIT_MIN_TXS: u64 = 6;
/// A page this long is full: it can end inside a block, and sources order one block's
/// transactions differently, so a full page's oldest block is left out.
pub const DEPOSIT_PAGE_FULL: usize = 25;
/// Receipts on the page, at least.
pub const DEPOSIT_MIN_RECEIPTS: usize = 3;
/// Distinct sets of sending addresses among those receipts, at least.
pub const DEPOSIT_MIN_SENDER_SETS: usize = 3;
/// Spends per receipt on the page, at least, as a fraction: 3 spends for 4 receipts.
pub const DEPOSIT_SPENDS_PER_RECEIPTS: (usize, usize) = (3, 4);
/// The address's coins one spend takes, at most.
pub const DEPOSIT_MAX_COINS_PER_SPEND: usize = 3;
/// A spend is "with other deposits" when it also spends at least this many other addresses.
pub const DEPOSIT_OTHER_INPUTS: usize = 2;
/// Spends with other deposits, at least, in percent of the spends.
pub const DEPOSIT_CO_SPENT_PERCENT: usize = 80;
/// A receipt counts as swept soon when it is spent within this many days.
pub const DEPOSIT_SWEPT_WITHIN_DAYS: u64 = 14;
/// Receipts swept soon, at least, in percent of the receipts whose spend is on the page.
pub const DEPOSIT_SWEPT_PERCENT: usize = 80;

/// What one page of history showed, when the rule holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepositForwarding {
    /// Confirmed transactions on the page.
    pub page: usize,
    /// Block time of the oldest of them.
    pub oldest_time: u64,
    pub receipts: usize,
    pub sender_sets: usize,
    pub spends: usize,
    /// Spends that also spent at least [`DEPOSIT_OTHER_INPUTS`] other addresses.
    pub co_spent: usize,
    /// Most of the address's coins one spend took.
    pub max_coins: usize,
    /// Receipts whose spend is on the page.
    pub timed: usize,
    /// Of those, spent within [`DEPOSIT_SWEPT_WITHIN_DAYS`] days.
    pub swept_soon: usize,
}

impl DepositForwarding {
    pub fn describe(&self) -> String {
        format!(
            "{} payments from {} different sets of senders, each swept on in a spend of its own \
             ({} of {} spends also spent 2 or more other addresses, never with change back; {} \
             of {} swept within {DEPOSIT_SWEPT_WITHIN_DAYS} days), as an exchange sweeps \
             customers' deposit addresses",
            self.receipts,
            self.sender_sets,
            self.co_spent,
            self.spends,
            self.swept_soon,
            self.timed
        )
    }
}

/// A busy address hands everything on when it spends each coin it got on its own, so about half of
/// its transactions are spends: its spent outputs, in percent of its transactions, from this …
pub const HANDED_ON_SPENT_FROM: u64 = 45;
/// … to this. Counts that do not fit are not looked at further.
pub const HANDED_ON_SPENT_TO: u64 = 55;
/// Payments out on the page, at least.
pub const HANDED_ON_MIN_SPENDS: usize = 3;
/// Of them, into the company's own account at another exchange, at least.
pub const HANDED_ON_TO_ACCOUNT: usize = 2;

/// Whether an address with these counts can be one that hands every coin on alone.
pub fn could_hand_on(s: &AddressSummary) -> bool {
    let spent = s.spent_outputs.saturating_mul(100);
    spent >= s.tx_count.saturating_mul(HANDED_ON_SPENT_FROM)
        && spent <= s.tx_count.saturating_mul(HANDED_ON_SPENT_TO)
}

/// Where the payments out of `address` on a page of its history went, one address each, when every one
/// spends from it alone into one single output elsewhere; `None` where one does not, or too few are there.
pub fn handed_on(address: &Address, page: &[UtxoTx]) -> Option<Vec<Address>> {
    let mut paid = Vec::new();
    for t in page_used(page) {
        let from = t.input_addresses();
        if !from.contains(&address) {
            continue;
        }
        let [only] = t.outputs.as_slice() else {
            return None;
        };
        let to = only.address.as_ref().filter(|a| *a != address)?;
        let alone = (t.inputs.iter()).all(|i| i.address.as_ref() == Some(address));
        if !alone {
            return None;
        }
        paid.push(to.clone());
    }
    (paid.len() >= HANDED_ON_MIN_SPENDS).then_some(paid)
}

/// A busy address is named by what its payments out show only when its page has this many, at least.
pub const BUSY_SWEPT_MIN_SPENDS: usize = 3;

/// The payments out of `address` on a page of its history, when they look like sweeps of a deposit
/// address: [`BUSY_SWEPT_MIN_SPENDS`] or more, none with change back to it, and most of them
/// ([`DEPOSIT_CO_SPENT_PERCENT`]) with [`DEPOSIT_OTHER_INPUTS`] or more other addresses (ADR-0199).
pub fn swept_with_others<'a>(address: &Address, page: &'a [UtxoTx]) -> Option<Vec<&'a UtxoTx>> {
    let spends: Vec<&UtxoTx> = (page_used(page).into_iter())
        .filter(|t| t.input_addresses().contains(&address))
        .collect();
    let back =
        (spends.iter()).any(|t| (t.outputs.iter()).any(|o| o.address.as_ref() == Some(address)));
    let with_others = (spends.iter())
        .filter(|t| t.input_addresses().len() > DEPOSIT_OTHER_INPUTS)
        .count();
    (spends.len() >= BUSY_SWEPT_MIN_SPENDS
        && !back
        && with_others * 100 >= DEPOSIT_CO_SPENT_PERCENT * spends.len())
    .then_some(spends)
}

/// The transactions of a page the rule reads: confirmed, each once, and, on a full page,
/// not those of its oldest block.
pub fn page_used(page: &[UtxoTx]) -> Vec<&UtxoTx> {
    let mut seen = BTreeSet::new();
    let mut txs: Vec<&UtxoTx> = page
        .iter()
        .filter(|t| t.block.is_some() && seen.insert(t.txid.as_str()))
        .collect();
    if page.len() >= DEPOSIT_PAGE_FULL {
        let height = |t: &UtxoTx| t.block.as_ref().map_or(0, |b| b.height);
        if let Some(oldest) = txs.iter().map(|t| height(t)).min() {
            txs.retain(|t| height(t) > oldest);
        }
    }
    txs
}

/// The rule, on one page of `address`'s history. `None` when it does not hold.
pub fn deposit_forwarding(address: &Address, page: &[UtxoTx]) -> Option<DepositForwarding> {
    let txs = page_used(page);
    let at = |a: &Option<Address>| a.as_ref() == Some(address);
    // Receipts: pay the address without spending from it, by txid, with their block time.
    let mut receipts: BTreeMap<&str, u64> = BTreeMap::new();
    let mut sender_sets: BTreeSet<BTreeSet<Option<&str>>> = BTreeSet::new();
    let mut spends = 0;
    let mut co_spent = 0;
    let mut max_coins = 0;
    let mut spent_coins: Vec<(&str, u64)> = Vec::new();
    for t in &txs {
        let time = t.block.as_ref().map_or(0, |b| b.time);
        let coins = t.inputs.iter().filter(|i| at(&i.address)).count();
        if coins > 0 {
            if t.outputs.iter().any(|o| at(&o.address)) {
                return None; // change back: an owner's wallet, not a deposit sweep
            }
            spends += 1;
            max_coins = max_coins.max(coins);
            let others: BTreeSet<&str> = t
                .inputs
                .iter()
                .filter_map(|i| i.address.as_ref())
                .filter(|a| *a != address)
                .map(|a| a.as_str())
                .collect();
            if others.len() >= DEPOSIT_OTHER_INPUTS {
                co_spent += 1;
            }
            for i in t.inputs.iter().filter(|i| at(&i.address)) {
                if let Some(p) = &i.prev_txid {
                    spent_coins.push((p.as_str(), time));
                }
            }
        } else if t.outputs.iter().any(|o| at(&o.address)) {
            receipts.insert(t.txid.as_str(), time);
            sender_sets.insert(
                t.inputs
                    .iter()
                    .map(|i| i.address.as_ref().map(|a| a.as_str()))
                    .collect(),
            );
        }
    }
    let (num, den) = DEPOSIT_SPENDS_PER_RECEIPTS;
    let delays: Vec<u64> = spent_coins
        .iter()
        .filter_map(|(p, t)| receipts.get(p).map(|r| t.saturating_sub(*r)))
        .collect();
    let swept_soon = delays
        .iter()
        .filter(|d| **d <= DEPOSIT_SWEPT_WITHIN_DAYS * 86_400)
        .count();
    let holds = receipts.len() >= DEPOSIT_MIN_RECEIPTS
        && sender_sets.len() >= DEPOSIT_MIN_SENDER_SETS
        && spends > 0
        && spends * den >= receipts.len() * num
        && max_coins <= DEPOSIT_MAX_COINS_PER_SPEND
        && co_spent * 100 >= DEPOSIT_CO_SPENT_PERCENT * spends
        && !delays.is_empty()
        && swept_soon * 100 >= DEPOSIT_SWEPT_PERCENT * delays.len();
    holds.then(|| DepositForwarding {
        page: txs.len(),
        oldest_time: txs
            .iter()
            .filter_map(|t| t.block.as_ref().map(|b| b.time))
            .min()
            .unwrap_or(0),
        receipts: receipts.len(),
        sender_sets: sender_sets.len(),
        spends,
        co_spent,
        max_coins,
        timed: delays.len(),
        swept_soon,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{BlockRef, Chain, ScriptType, TxInput, TxOutput};

    const DAY: u64 = 86_400;
    const A: &str = "16Jswqk47s9PUcyCc88MMVwzgvHPvtEpf";
    // Distinct valid addresses (P2PKH of 20 equal bytes, 2 to 9).
    const OTHER: [&str; 8] = [
        "1BcktgV7EjHmxEwQDFFhhztzNqZkd5gdm",
        "1GvdqXEAMbSARrubpNP44Vqz4kr6TDPgC",
        "1NEWnMyDUTaYuUsoRVWQQznykg8Yc2Ynn",
        "1TYPjCiGbKiwP6r12cdkmVjySbQryonEV",
        "1YrGg3TKiBsKripCdjm77zgy8WhDYmUH5",
        "1eA9ctCNq41iLLnQErtTUVdxpRyZ9hZmW",
        "1jU2ZiwRwvA6oxkbqz1opzaxWMFyovCBf",
        "1pmuWZgV4nJVHaioT79ABVXxCGYLpCfri",
    ];

    fn addr(s: &str) -> Address {
        Address::parse(Chain::Bitcoin, s).unwrap()
    }

    fn input(prev: &str, a: &str) -> TxInput {
        TxInput {
            prev_txid: Some(prev.into()),
            prev_vout: 0,
            address: Some(addr(a)),
            value: 1_000,
            script_type: Some(ScriptType::P2pkh),
            is_coinbase: false,
            sequence: 0,
            witness_script: None,
            signed_alone: None,
            signature: None,
            keys: None,
        }
    }

    fn output(a: &str) -> TxOutput {
        TxOutput {
            index: 0,
            address: Some(addr(a)),
            value: 1_000,
            script_type: ScriptType::P2pkh,
            script_pubkey: String::new(),
        }
    }

    fn tx(id: &str, time: u64, inputs: Vec<TxInput>, outputs: Vec<TxOutput>) -> UtxoTx {
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: id.into(),
            block: Some(BlockRef {
                height: time / 600,
                hash: String::new(),
                time,
            }),
            version: 1,
            locktime: 0,
            inputs,
            outputs,
            fee: 0,
            vsize: 0,
        }
    }

    /// `n` deposits from different senders, each swept `after` seconds later with two other
    /// addresses' coins.
    fn deposits(n: usize, after: u64) -> Vec<UtxoTx> {
        let mut page = Vec::new();
        for k in 0..n {
            let t = (k as u64 + 1) * 30 * DAY;
            let r = format!("r{k}");
            page.push(tx(&r, t, vec![input("x", OTHER[k % 4])], vec![output(A)]));
            page.push(tx(
                &format!("s{k}"),
                t + after,
                vec![
                    input(&r, A),
                    input("y", OTHER[4 + k % 2]),
                    input("z", OTHER[6 + k % 2]),
                ],
                vec![output(OTHER[3])],
            ));
        }
        page
    }

    #[test]
    fn swept_deposits_hold() {
        let d = deposit_forwarding(&addr(A), &deposits(4, 3_600)).unwrap();
        assert_eq!(
            (d.receipts, d.sender_sets, d.spends, d.co_spent),
            (4, 4, 4, 4)
        );
        assert_eq!((d.timed, d.swept_soon, d.max_coins, d.page), (4, 4, 1, 8));
        assert!(
            d.describe()
                .contains("4 payments from 4 different sets of senders")
        );
    }

    #[test]
    fn too_few_receipts_or_senders_do_not() {
        assert!(deposit_forwarding(&addr(A), &deposits(2, 3_600)).is_none());
        // One sender paying three times: one set of senders.
        let mut page = deposits(3, 3_600);
        for t in page.iter_mut().filter(|t| t.txid.starts_with('r')) {
            t.inputs = vec![input("x", OTHER[0])];
        }
        assert!(deposit_forwarding(&addr(A), &page).is_none());
    }

    #[test]
    fn change_back_or_gathering_does_not() {
        let mut page = deposits(4, 3_600);
        page[1].outputs.push(output(A));
        assert!(deposit_forwarding(&addr(A), &page).is_none());
        // One spend gathering all four payments: an owner's spend.
        let mut page: Vec<UtxoTx> = deposits(4, 3_600)
            .into_iter()
            .filter(|t| t.txid.starts_with('r'))
            .collect();
        let ins = (0..4).map(|k| input(&format!("r{k}"), A)).collect();
        page.push(tx("s", 200 * DAY, ins, vec![output(OTHER[3])]));
        assert!(deposit_forwarding(&addr(A), &page).is_none());
    }

    #[test]
    fn slow_or_lone_spends_do_not() {
        assert!(deposit_forwarding(&addr(A), &deposits(4, 15 * DAY)).is_none());
        assert!(deposit_forwarding(&addr(A), &deposits(4, 14 * DAY)).is_some());
        // Spent alone, with no other addresses.
        let mut page = deposits(4, 3_600);
        for t in page.iter_mut().filter(|t| t.txid.starts_with('s')) {
            t.inputs.truncate(1);
        }
        assert!(deposit_forwarding(&addr(A), &page).is_none());
        // Most receipts never spent on the page.
        let page: Vec<UtxoTx> = deposits(4, 3_600)
            .into_iter()
            .filter(|t| t.txid != "s0" && t.txid != "s1")
            .collect();
        assert!(deposit_forwarding(&addr(A), &page).is_none());
    }

    #[test]
    fn a_sweep_at_exactly_the_limit_is_swept_soon() {
        let limit = DEPOSIT_SWEPT_WITHIN_DAYS * DAY;
        let at = deposits(4, limit);
        let d = deposit_forwarding(&addr(A), &at).unwrap();
        assert_eq!((d.timed, d.swept_soon), (4, 4));
        // One second more, for every receipt: none is swept soon.
        assert!(deposit_forwarding(&addr(A), &deposits(4, limit + 1)).is_none());
        // Five receipts, one a second late: 4 of 5 is the least that holds; two late do not.
        let late = |page: &mut Vec<UtxoTx>, n: usize| {
            for t in page.iter_mut().filter(|t| t.txid == format!("s{n}")) {
                t.block.as_mut().unwrap().time += 1;
            }
        };
        let mut page = deposits(5, limit);
        late(&mut page, 0);
        let d = deposit_forwarding(&addr(A), &page).unwrap();
        assert_eq!((d.timed, d.swept_soon), (5, 4));
        late(&mut page, 1);
        assert!(deposit_forwarding(&addr(A), &page).is_none());
    }

    /// Both shares are 80 in 100: 4 of 5 is the least that holds, 3 of 4 does not. (With 5 in every
    /// page a limit of 75 in 100 gave the same answers.)
    #[test]
    fn three_of_four_is_too_few_swept_soon_or_with_others() {
        let alone = |page: &mut Vec<UtxoTx>| {
            for t in page.iter_mut().filter(|t| t.txid == "s0") {
                t.inputs.truncate(1);
            }
        };
        let late = |page: &mut Vec<UtxoTx>| {
            for t in page.iter_mut().filter(|t| t.txid == "s0") {
                t.block.as_mut().unwrap().time += 15 * DAY;
            }
        };
        for spoil in [&alone as &dyn Fn(&mut Vec<UtxoTx>), &late] {
            let (mut four, mut five) = (deposits(4, 3_600), deposits(5, 3_600));
            spoil(&mut four);
            spoil(&mut five);
            assert!(deposit_forwarding(&addr(A), &four).is_none());
            assert!(deposit_forwarding(&addr(A), &five).is_some());
        }
    }

    /// Three spends for four receipts is the least; a spend takes three of its coins at most.
    #[test]
    fn spends_per_receipt_and_coins_per_spend_hold_at_their_limits() {
        // Of five receipts one is never spent (4 of 5), then two (3 of 5, under 3 of 4).
        let without = |n: usize| -> Vec<UtxoTx> {
            deposits(5, 3_600)
                .into_iter()
                .filter(|t| (0..n).all(|k| t.txid != format!("s{k}")))
                .collect()
        };
        assert!(deposit_forwarding(&addr(A), &without(1)).is_some());
        assert!(deposit_forwarding(&addr(A), &without(2)).is_none());
        let four: Vec<UtxoTx> = deposits(4, 3_600)
            .into_iter()
            .filter(|t| t.txid != "s0")
            .collect();
        assert!(deposit_forwarding(&addr(A), &four).is_some());
        // The last sweep takes `coins` coins of the address in all.
        let taking = |coins: usize| {
            let mut page = deposits(4, 3_600);
            let last = page.last_mut().unwrap();
            last.inputs
                .extend((1..coins).map(|k| input(&format!("older{k}"), A)));
            page
        };
        let d = deposit_forwarding(&addr(A), &taking(DEPOSIT_MAX_COINS_PER_SPEND)).unwrap();
        assert_eq!(d.max_coins, DEPOSIT_MAX_COINS_PER_SPEND);
        assert!(deposit_forwarding(&addr(A), &taking(DEPOSIT_MAX_COINS_PER_SPEND + 1)).is_none());
    }

    #[test]
    fn a_full_pages_oldest_block_is_left_out() {
        // 12 deposits and sweeps, then a 25th transaction: the oldest block (the first
        // deposit's) is dropped, and 11 deposits are left, each with its sweep.
        let mut page = deposits(12, 3_600);
        page.push(tx(
            "extra",
            400 * DAY,
            vec![input("q", OTHER[0])],
            vec![output(A)],
        ));
        let d = deposit_forwarding(&addr(A), &page).unwrap();
        assert_eq!((d.page, d.receipts, d.spends, d.timed), (24, 12, 12, 11));
    }

    #[test]
    fn unconfirmed_and_repeated_transactions_are_left_out() {
        let mut page = deposits(3, 3_600);
        page.push(page[0].clone());
        assert!(deposit_forwarding(&addr(A), &page).is_some());
        page[0].block = None;
        assert!(deposit_forwarding(&addr(A), &page[..6]).is_none());
    }
}
