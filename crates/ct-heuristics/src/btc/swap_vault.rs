//! A Bitcoin vault of THORChain, or of a network built like it, by the notes in its own payments (ADR-0148,
//! TRACING.md §3.8).
//!
//! Such a network keeps its bitcoin at a few addresses, its vaults, which change every few days. Every payment
//! it makes from one carries `OUT:<id>` or `REFUND:<id>` in an `OP_RETURN` output, the payment in it answers.
//! When a vault is given up, its coins move to the next in payments noted `MIGRATE:<height>`. Read from one
//! page of the address's confirmed history. Measured: test 34 of the linking study.

use std::collections::BTreeSet;

use ct_core::{Address, UtxoTx, op_return_text};

use super::deposit::page_used;

/// Payments out noted `OUT:` or `REFUND:` on the page, at least.
pub const VAULT_MIN_NOTED: usize = 10;
/// Swap orders received that name an account of one network, at least, and none of the other.
pub const VAULT_MIN_ORDERS: usize = 3;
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

    /// How the network's own account addresses start.
    fn account(self) -> &'static str {
        match self {
            VaultNetwork::ThorChain => "thor1",
            VaultNetwork::Maya => "maya1",
        }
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
        } else if note.starts_with("MIGRATE:") {
            if spent {
                beside.extend(pays().filter_map(|o| o.address.as_ref()));
            } else if pays().any(|o| o.address.as_ref() == Some(address)) {
                beside.extend(t.inputs.iter().filter_map(|i| i.address.as_ref()));
            }
        } else if !spent && is_order(&note) {
            let paid = t.outputs.iter().find_map(|o| o.address.as_ref());
            if paid == Some(address) {
                let lower = note.to_ascii_lowercase();
                orders.0 += usize::from(lower.contains(VaultNetwork::ThorChain.account()));
                orders.1 += usize::from(lower.contains(VaultNetwork::Maya.account()));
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
    match orders {
        (t, 0) if t >= VAULT_MIN_ORDERS => signs.insert(VaultNetwork::ThorChain),
        (0, m) if m >= VAULT_MIN_ORDERS => signs.insert(VaultNetwork::Maya),
        _ => false,
    };
    Some(SwapVault {
        page: txs.len(),
        noted,
        network: signs.first().copied().filter(|_| signs.len() == 1),
        migrated,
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
        let mut page = paid(10);
        page.push(order(0, &[1], "=:BTC.BTC:thor1aaaa"));
        page.push(order(1, &[1], "SWAP:r:THOR1bbbb"));
        assert_eq!(found(&page).unwrap().network, None);
        // Paid to another address first: not an order this one received.
        page.push(order(2, &[8, 1], "=:r:thor1cccc"));
        assert_eq!(found(&page).unwrap().network, None);
        page.push(order(3, &[1], "+:BTC.BTC:thor1dddd"));
        assert_eq!(found(&page).unwrap().network, Some(VaultNetwork::ThorChain));
        // An account of the other network among them: no name.
        page.push(order(4, &[1], "=:c:maya1eeee"));
        assert_eq!(found(&page).unwrap().network, None);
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
