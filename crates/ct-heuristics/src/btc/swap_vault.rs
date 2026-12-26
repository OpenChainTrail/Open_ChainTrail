//! A Bitcoin vault of THORChain, or of a network built like it, by the notes in its own payments (ADR-0148,
//! TRACING.md §3.8).
//!
//! Such a network keeps its bitcoin at a few addresses, its vaults, which change every few days. Every payment
//! it makes from one carries `OUT:<id>` or `REFUND:<id>` in an `OP_RETURN` output, the payment in it answers.
//! When a vault is given up, its coins move to the next in payments noted `MIGRATE:<n>`, where `n` is the
//! network's own block number that moment. Read from one page of the address's confirmed history. Measured:
//! tests 34, 39 and 40 of the linking study.

use std::collections::BTreeSet;

use ct_core::{Address, UtxoTx, op_return_text};

use super::deposit::page_used;

/// Payments out noted `OUT:` or `REFUND:` on the page, at least.
pub const VAULT_MIN_NOTED: usize = 10;
/// Swap orders received that name an account of one network, at least.
pub const VAULT_MIN_ORDERS: usize = 3;
/// Maya's vaults take orders that name THORChain accounts too: of the orders that name an account of either
/// network, this share names Maya's, at least.
pub const VAULT_MAYA_ORDERS_PERCENT: usize = 5;
/// A `MIGRATE:` number is a network's own when it lies within this many blocks of that network's count.
pub const VAULT_CLOCK_WITHIN: u64 = 150_000;
/// The shortest text read as a swap order.
const ORDER_SHORTEST: usize = 8;

/// The networks whose vaults the rule was tested on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VaultNetwork {
    ThorChain,
    Maya,
}

impl VaultNetwork {
    /// The name the label packs give the network.
    pub fn name(self) -> &'static str {
        match self {
            VaultNetwork::ThorChain => "THORChain",
            VaultNetwork::Maya => "Maya Protocol",
        }
    }

    pub fn of_label(entity: &str) -> Option<Self> {
        [VaultNetwork::ThorChain, VaultNetwork::Maya]
            .into_iter()
            .find(|n| n.name() == entity)
    }

    /// The network's own block number at moments its vaults stated it (unix time, number), and the blocks it
    /// adds a day after the last of them. Between two the count runs evenly, to within 60,000 blocks.
    fn clock(self) -> (&'static [(i64, i64)], i64) {
        match self {
            VaultNetwork::ThorChain => (
                &[
                    (1_618_401_600, 67_401),     // 2021-04-14
                    (1_626_350_400, 1_475_802),  // 2021-07-15
                    (1_637_668_800, 3_018_254),  // 2021-11-23
                    (1_695_297_600, 12_694_848), // 2023-09-21
                    (1_759_579_200, 23_116_966), // 2025-10-04
                    (1_797_508_800, 29_129_192), // 2026-12-17
                ],
                13_700,
            ),
            VaultNetwork::Maya => (
                &[
                    (1_681_560_000, 528_100),    // 2023-04-15
                    (1_696_680_000, 3_183_803),  // 2023-10-07
                    (1_740_830_400, 10_069_361), // 2025-03-01
                    (1_794_744_000, 19_283_612), // 2026-11-15
                ],
                14_800,
            ),
        }
    }

    /// The network's block number at `time`; `None` before the first moment known.
    fn block_at(self, time: i64) -> Option<i64> {
        let (known, a_day) = self.clock();
        let next = known.partition_point(|k| k.0 <= time);
        let (t, n) = known[next.checked_sub(1)?];
        Some(match known.get(next) {
            Some((t2, n2)) => n + (n2 - n) * (time - t) / (t2 - t),
            None => n + (time - t) / 86_400 * a_day,
        })
    }

    /// The network whose count `number` was at `time`. The two counts are about ten million apart.
    fn of_block(number: i64, time: i64) -> Option<Self> {
        [VaultNetwork::ThorChain, VaultNetwork::Maya]
            .into_iter()
            .find(|n| {
                n.block_at(time)
                    .is_some_and(|b| (b - number).unsigned_abs() <= VAULT_CLOCK_WITHIN)
            })
    }

    /// How the network's own account addresses start.
    fn account(self) -> &'static str {
        match self {
            VaultNetwork::ThorChain => "thor1",
            VaultNetwork::Maya => "maya1",
        }
    }

    /// Whether an order (in lower case) names an account of this network. An account stands after a colon, a
    /// slash or a comma: a test network's `sthor1…` holds `thor1` and is none.
    fn named_in(self, order: &str) -> bool {
        order
            .split([':', '/', ','])
            .any(|part| part.starts_with(self.account()))
    }
}

/// What the page showed, when the rule holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwapVault {
    /// Confirmed transactions read.
    pub page: usize,
    /// Payments out noted `OUT:` or `REFUND:`, each spending from this address alone.
    pub noted: usize,
    /// Whose vault it is; `None` where nothing on the page says so, or two signs disagree.
    pub network: Option<VaultNetwork>,
    /// The listed vaults it moved coins to or from in `MIGRATE:` payments, by address.
    pub migrated: Vec<(Address, VaultNetwork)>,
    /// The block numbers its `MIGRATE:` payments state that were a network's own count that moment.
    pub clock: Vec<(i64, VaultNetwork)>,
    /// Swap orders received that name an account of THORChain and of Maya.
    pub orders: (usize, usize),
}

impl SwapVault {
    pub fn title(&self) -> String {
        match self.network {
            Some(n) => format!("Likely {} (bridge): vault", n.name()),
            None => "Likely a swap network's vault, built like THORChain".into(),
        }
    }

    pub fn evidence(&self) -> Vec<String> {
        let mut out = vec![format!(
            "{} payments this address made carry the note OUT: or REFUND: with the payment they answer, as \
             THORChain and the networks built like it write, and each of them spent from this address alone",
            self.noted
        )];
        for (a, n) in &self.migrated {
            out.push(format!(
                "a payment noted MIGRATE:, as a vault passes its coins on to the next, links it to {a}, which a \
                 label names as {}'s",
                n.name()
            ));
        }
        for (number, n) in &self.clock {
            out.push(format!(
                "a payment noted MIGRATE: states the block number {number}, which was {}'s own at that time",
                n.name()
            ));
        }
        let (thor, maya) = self.orders;
        if thor + maya > 0 {
            out.push(format!(
                "the swap orders it received name accounts of THORChain {thor} times and of Maya {maya} times"
            ));
        }
        if self.network.is_none() {
            out.push("which network's vault it is, its payments do not settle".into());
        }
        out.push(format!(
            "read from the address's newest {} confirmed transactions to date",
            self.page
        ));
        out.push(
            "anyone can write such notes: this is their pattern, not a statement by the network"
                .into(),
        );
        out
    }
}

/// The text of a transaction's first `OP_RETURN` output.
fn note(tx: &UtxoTx) -> Option<String> {
    tx.outputs
        .iter()
        .find_map(|o| op_return_text(&o.script_pubkey))
}

fn answers_a_payment(note: &str) -> bool {
    ["OUT:", "REFUND:"].iter().any(|p| {
        note.strip_prefix(p)
            .is_some_and(|id| id.starts_with(|c: char| c.is_ascii_hexdigit()))
    })
}

/// The number after `MIGRATE:`, digits and nothing else.
fn block_number(text: &str) -> Option<i64> {
    text.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| text.parse().ok())?
}

/// Whether a note received is an order to such a network (a swap, a deposit into a pool, a loan …).
fn is_order(note: &str) -> bool {
    const VERBS: [&str; 24] = [
        "=", "s", "swap", "+", "add", "a", "-", "wd", "withdraw", "$+", "$-", "loan+", "loan-",
        "donate", "d", "bond", "~", "trade+", "trade-", "secure+", "secure-", "r", "=<", "m=<",
    ];
    note.len() >= ORDER_SHORTEST
        && note
            .split_once(':')
            .is_some_and(|(verb, _)| VERBS.contains(&verb.to_ascii_lowercase().as_str()))
}

/// The rule, on one page of `address`'s history. `listed`: the network whose vault an address is, by a label.
pub fn swap_vault(
    address: &Address,
    page: &[UtxoTx],
    listed: &dyn Fn(&Address) -> Option<VaultNetwork>,
) -> Option<SwapVault> {
    let txs = page_used(page);
    let mut noted = 0;
    let mut beside: BTreeSet<&Address> = BTreeSet::new();
    let mut clock: BTreeSet<(i64, VaultNetwork)> = BTreeSet::new();
    let mut orders = (0, 0);
    for t in &txs {
        let Some(note) = note(t) else { continue };
        let spent = t.inputs.iter().any(|i| i.address.as_ref() == Some(address));
        let pays = || t.outputs.iter().filter(|o| o.value > 0);
        if spent && answers_a_payment(&note) {
            if t.inputs.iter().any(|i| i.address.as_ref() != Some(address)) {
                return None;
            }
            noted += 1;
        } else if let Some(number) = note.strip_prefix("MIGRATE:") {
            if spent {
                beside.extend(pays().filter_map(|o| o.address.as_ref()));
            } else if pays().any(|o| o.address.as_ref() == Some(address)) {
                beside.extend(t.inputs.iter().filter_map(|i| i.address.as_ref()));
            } else {
                continue;
            }
            let time = t.block.as_ref().and_then(|b| i64::try_from(b.time).ok());
            if let (Some(n), Some(time)) = (block_number(number), time)
                && let Some(network) = VaultNetwork::of_block(n, time)
            {
                clock.insert((n, network));
            }
        } else if !spent && is_order(&note) {
            let paid = t.outputs.iter().find_map(|o| o.address.as_ref());
            if paid == Some(address) {
                let lower = note.to_ascii_lowercase();
                orders.0 += usize::from(VaultNetwork::ThorChain.named_in(&lower));
                orders.1 += usize::from(VaultNetwork::Maya.named_in(&lower));
            }
        }
    }
    if noted < VAULT_MIN_NOTED {
        return None;
    }
    let migrated: Vec<(Address, VaultNetwork)> = beside
        .into_iter()
        .filter(|a| *a != address)
        .filter_map(|a| listed(a).map(|n| (a.clone(), n)))
        .collect();
    let mut signs: BTreeSet<VaultNetwork> = migrated.iter().map(|m| m.1).collect();
    signs.extend(clock.iter().map(|c| c.1));
    match orders {
        (t, 0) if t >= VAULT_MIN_ORDERS => signs.insert(VaultNetwork::ThorChain),
        (t, m) if m >= VAULT_MIN_ORDERS && m * 100 >= VAULT_MAYA_ORDERS_PERCENT * (t + m) => {
            signs.insert(VaultNetwork::Maya)
        }
        _ => false,
    };
    Some(SwapVault {
        page: txs.len(),
        noted,
        network: signs.first().copied().filter(|_| signs.len() == 1),
        migrated,
        clock: clock.into_iter().collect(),
        orders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::{BlockRef, Chain, ScriptType, TxInput, TxOutput};

    fn a(n: u8) -> Address {
        Address::bitcoin_p2pkh([n; 20])
    }

    fn tx(n: u64, from: &[u8], to: &[u8], note: &str) -> UtxoTx {
        let hex: String = note.bytes().map(|b| format!("{b:02x}")).collect();
        let output = |index: usize, address: Option<Address>, value, script: String| TxOutput {
            index: index as u32,
            script_type: if address.is_some() {
                ScriptType::P2pkh
            } else {
                ScriptType::OpReturn
            },
            address,
            value,
            script_pubkey: script,
        };
        let mut outputs: Vec<TxOutput> = to
            .iter()
            .enumerate()
            .map(|(i, x)| output(i, Some(a(*x)), 1_000, String::new()))
            .collect();
        outputs.push(output(
            to.len(),
            None,
            0,
            format!("6a{:02x}{hex}", note.len()),
        ));
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: format!("{n:064x}"),
            block: Some(BlockRef {
                height: 900_000 + n,
                hash: String::new(),
                time: 1_797_000_000 + n * 600,
            }),
            version: 2,
            locktime: 0,
            inputs: from
                .iter()
                .map(|x| TxInput {
                    prev_txid: Some(format!("{:064x}", 1_000 + n)),
                    prev_vout: 0,
                    address: Some(a(*x)),
                    value: 5_000,
                    script_type: None,
                    is_coinbase: false,
                    sequence: 0,
                    witness_script: None,
                    signed_alone: None,
                    signature: None,
                    keys: None,
                })
                .collect(),
            outputs,
            fee: 0,
            vsize: 200,
        }
    }

    /// `n` noted payments out of address 1, its change back to it.
    fn paid(n: u64) -> Vec<UtxoTx> {
        let forms = ["OUT:0A1B2C", "REFUND:0A1B2C", "OUT:0A1B2C|d5"];
        (0..n)
            .map(|i| tx(i, &[1], &[9, 1], forms[i as usize % 3]))
            .collect()
    }

    fn found(page: &[UtxoTx]) -> Option<SwapVault> {
        swap_vault(&a(1), page, &|x| {
            (*x == a(2))
                .then_some(VaultNetwork::ThorChain)
                .or((*x == a(3)).then_some(VaultNetwork::Maya))
        })
    }

    #[test]
    fn ten_noted_payments_out_make_a_vault_and_nine_do_not() {
        assert_eq!(found(&paid(9)), None);
        let v = found(&paid(10)).unwrap();
        assert_eq!((v.noted, v.network), (10, None));
        assert_eq!(
            v.title(),
            "Likely a swap network's vault, built like THORChain"
        );
        // Other notes, and notes without an id, do not count.
        let mut other = paid(9);
        other.push(tx(20, &[1], &[9], "OUT:"));
        other.push(tx(21, &[1], &[9], "out:0A1B2C"));
        other.push(tx(22, &[1], &[9], "hello"));
        assert_eq!(found(&other), None);
    }

    #[test]
    fn a_noted_payment_that_spends_another_address_too_is_no_vaults() {
        let mut page = paid(12);
        page.push(tx(30, &[1, 7], &[9], "OUT:0A1B2C"));
        assert_eq!(found(&page), None);
    }

    #[test]
    fn a_payment_to_or_from_a_listed_vault_names_the_network() {
        for (from, to, network) in [(1, 2, VaultNetwork::ThorChain), (3, 1, VaultNetwork::Maya)] {
            let mut page = paid(10);
            page.push(tx(30, &[from], &[to], "MIGRATE:27000000"));
            let v = found(&page).unwrap();
            assert_eq!(v.network, Some(network));
            assert_eq!(
                v.title(),
                format!("Likely {} (bridge): vault", network.name())
            );
            assert!(v.evidence().iter().any(|e| e.contains("MIGRATE:")));
        }
        // To an address no label names: still no name.
        let mut page = paid(10);
        page.push(tx(30, &[1], &[8], "MIGRATE:27000000"));
        assert_eq!(found(&page).unwrap().network, None);
    }

    #[test]
    fn the_orders_it_receives_name_the_network() {
        let order = |i: u64, to: &[u8], note: &str| tx(40 + i, &[7], to, note);
        let mut page = paid(11);
        page.push(order(0, &[1], "=:BTC.BTC:thor1aaaa"));
        page.push(order(1, &[1], "SWAP:r:THOR1bbbb"));
        assert_eq!(found(&page).unwrap().network, None);
        // Paid to another address first: not an order this one received.
        page.push(order(2, &[8, 1], "=:r:thor1cccc"));
        assert_eq!(found(&page).unwrap().network, None);
        page.push(order(3, &[1], "+:BTC.BTC:thor1dddd"));
        assert_eq!(found(&page).unwrap().network, Some(VaultNetwork::ThorChain));
        // Accounts of Maya among them: no name from fewer than three orders, then Maya's, whose vaults take
        // orders for THORChain accounts too.
        page.push(order(4, &[1], "=:c:maya1eeee"));
        page.push(order(5, &[1], "=:c:maya1ffff/thor1cccc"));
        assert_eq!(found(&page).unwrap().network, None);
        page.push(order(6, &[1], "=:c:MAYA1gggg"));
        let v = found(&page).unwrap();
        assert_eq!((v.network, v.orders), (Some(VaultNetwork::Maya), (4, 3)));
        // Under one in twenty of the orders that name either: no name.
        for i in 0..54 {
            page.push(order(10 + i, &[1], "=:r:thor1aaaa"));
        }
        assert_eq!(found(&page).unwrap().orders, (58, 3));
        assert_eq!(found(&page).unwrap().network, None);
    }

    #[test]
    fn an_account_of_a_test_network_names_nothing() {
        let mut page = paid(10);
        for i in 0..4 {
            page.push(tx(40 + i, &[7], &[1], "=:r:sthor1aaaa:0/1/0:smaya1bb"));
        }
        let v = found(&page).unwrap();
        assert_eq!((v.network, v.orders), (None, (0, 0)));
        // Its own count, far from both networks', says nothing either.
        page.push(tx(50, &[1], &[8], "MIGRATE:9700000"));
        assert_eq!(found(&page).unwrap().network, None);
    }

    #[test]
    fn the_block_number_a_vault_states_names_the_network() {
        let at = |note: &str, from, to| {
            let mut page = paid(10);
            page.push(tx(30, &[from], &[to], note));
            found(&page).unwrap()
        };
        // The page's time is 11 December 2026: THORChain stood near 29,050,000 and Maya near 19,680,000.
        let v = at("MIGRATE:29050000", 1, 8);
        assert_eq!(v.network, Some(VaultNetwork::ThorChain));
        assert!(v.evidence().iter().any(|e| e.contains("29050000")));
        assert_eq!(
            at("MIGRATE:19680000", 8, 1).network,
            Some(VaultNetwork::Maya)
        );
        for none in ["MIGRATE:29300000", "MIGRATE:19680000x", "MIGRATE:"] {
            assert_eq!(at(none, 1, 8).network, None, "{none}");
        }
        // Between two strangers' addresses it says nothing of this one.
        assert_eq!(at("MIGRATE:29050000", 7, 8).network, None);
        // Against a label it names neither.
        assert_eq!(at("MIGRATE:29050000", 1, 3).network, None);
    }

    #[test]
    fn the_networks_counts_run_from_one_known_moment_to_the_next() {
        let day = 86_400;
        for n in [VaultNetwork::ThorChain, VaultNetwork::Maya] {
            let (known, a_day) = n.clock();
            assert!(known.is_sorted());
            assert_eq!(n.block_at(known[0].0 - 1), None);
            for k in known {
                assert_eq!(n.block_at(k.0), Some(k.1));
            }
            let last = known[known.len() - 1];
            assert_eq!(n.block_at(last.0 + 10 * day), Some(last.1 + 10 * a_day));
        }
        // Stated by vaults of 18 November and 21 October 2026.
        let of = VaultNetwork::of_block;
        assert_eq!(of(28_730_079, 1_795_003_200), Some(VaultNetwork::ThorChain));
        assert_eq!(of(18_918_658, 1_792_584_000), Some(VaultNetwork::Maya));
        // The same number years apart is another network's.
        assert_eq!(of(12_694_848, 1_792_584_000), None);
        // The edge of the line.
        let t = 1_797_508_800;
        assert!(of(29_129_192 + VAULT_CLOCK_WITHIN as i64, t).is_some());
        assert!(of(29_129_192 + VAULT_CLOCK_WITHIN as i64 + 1, t).is_none());
    }

    #[test]
    fn two_signs_that_disagree_give_no_name() {
        let mut page = paid(10);
        for i in 0..3 {
            page.push(tx(40 + i, &[7], &[1], "=:r:thor1aaaa"));
        }
        page.push(tx(50, &[1], &[3], "MIGRATE:1"));
        let v = found(&page).unwrap();
        assert_eq!(v.network, None);
        assert!(v.evidence().iter().any(|e| e.contains("do not settle")));
    }
}
