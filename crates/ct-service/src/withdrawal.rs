//! "My own exchange withdrawal" (ADR-0050): the wallet that paid a withdrawal the user made from
//! an exchange is that exchange's wallet, so the user's own records can name exchanges no
//! public list covers. The user states the exchange; the ledger states who paid.
//!
//! What is read is a fact (which address paid the user's address in that transaction). That the
//! paying address belongs to the exchange is the user's statement plus an inference, so the
//! result is one of the user's own labels ("Your label"), never a built-in one.

use ct_core::{AccountTx, Address, UtxoTx};
use ct_heuristics::btc::{TxShape, classify};

use crate::error::{Result, ServiceError};

/// More input addresses than this are not labelled from one withdrawal: a payment that large
/// is a sweep of many customers' deposit addresses, and one mistaken hash would label them all.
pub const MAX_BITCOIN_PAYERS: usize = 60;

/// The address of twenty zero bytes on the EVM chains and on Tron: what a token contract
/// names as the sender of newly created tokens (a mint). Nobody's wallet.
const EVM_ZERO_ADDRESS: &str = "0x0000000000000000000000000000000000000000";
const TRON_ZERO_ADDRESS: &str = "T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb";

fn is_zero_address(a: &Address) -> bool {
    a.as_str().eq_ignore_ascii_case(EVM_ZERO_ADDRESS) || a.as_str() == TRON_ZERO_ADDRESS
}

/// The addresses that paid `to` in an account-chain transaction: the sender of every transfer
/// of the transaction that arrives at `to`. An exchange that pays out in batches through a
/// contract shows here as the contract, which is where the money left from. Newly created
/// tokens (a transfer "from" the zero address) have no payer: the zero address is never one.
pub fn account_payers(tx: &AccountTx, to: &Address) -> Result<Vec<Address>> {
    if !tx.success {
        return Err(ServiceError::invalid(
            "this transaction failed, so it paid nothing",
        ));
    }
    let mut payers: Vec<Address> = Vec::new();
    let mut minted = false;
    for t in tx.transfers.iter().filter(|t| &t.to == to) {
        if is_zero_address(&t.from) {
            minted = true;
        } else if &t.from != to && !payers.contains(&t.from) {
            payers.push(t.from.clone());
        }
    }
    if payers.is_empty() && minted {
        return Err(ServiceError::invalid(
            "this transfer was newly created tokens (a mint), not a payment from a wallet; it cannot name an exchange",
        ));
    }
    if payers.is_empty() {
        return Err(ServiceError::invalid(
            "this transaction pays nothing to that address; give the address your withdrawal arrived at",
        ));
    }
    Ok(payers)
}

/// The addresses whose coins a Bitcoin transaction spends, when it pays `to`: by the
/// common-input rule they are one wallet's, here the exchange's. Refused for a CoinJoin (its
/// inputs belong to many people) and when `to` is itself among the inputs (then the
/// transaction is the user's own spend, not a withdrawal to them).
pub fn bitcoin_payers(tx: &UtxoTx, to: &Address) -> Result<Vec<Address>> {
    if !tx.outputs.iter().any(|o| o.address.as_ref() == Some(to)) {
        return Err(ServiceError::invalid(
            "this transaction pays nothing to that address; give the address your withdrawal arrived at",
        ));
    }
    if tx.inputs.iter().any(|i| i.is_coinbase) {
        return Err(ServiceError::invalid(
            "this transaction pays out newly mined coins; it is not an exchange withdrawal",
        ));
    }
    if matches!(
        classify(tx),
        TxShape::CoinJoin(_) | TxShape::WhirlpoolTx0(_)
    ) {
        return Err(ServiceError::invalid(
            "this transaction mixes many people's coins, so its inputs are not one wallet's",
        ));
    }
    let mut payers: Vec<Address> = Vec::new();
    for a in tx.inputs.iter().filter_map(|i| i.address.as_ref()) {
        if a == to {
            return Err(ServiceError::invalid(
                "that address is one of the transaction's own inputs: this is a payment from it, not a withdrawal to it",
            ));
        }
        if !payers.contains(a) {
            payers.push(a.clone());
        }
    }
    if payers.is_empty() {
        return Err(ServiceError::invalid(
            "the inputs of this transaction have no addresses that can be labelled",
        ));
    }
    if payers.len() > MAX_BITCOIN_PAYERS {
        return Err(ServiceError::invalid(format!(
            "this transaction spends from {} addresses; more than {MAX_BITCOIN_PAYERS} are not labelled from one withdrawal",
            payers.len()
        )));
    }
    Ok(payers)
}

/// The note a label made this way carries: what was read and what is the user's statement.
pub fn seed_note(
    exchange: &str,
    hash: &str,
    to: &Address,
    day: Option<&str>,
    bitcoin: bool,
) -> String {
    let when = day.map(|d| format!(" of {d}")).unwrap_or_default();
    let how = if bitcoin {
        "its coins were spent by the transaction that paid"
    } else {
        "it paid"
    };
    format!(
        "From your own withdrawal{when}, transaction {hash}: {how} {to}. That the withdrawal came from {exchange} is your statement; the exchange has not confirmed the address."
    )
}

/// Where a paying wallet stands against the labels it already has: `new` without any, `known`
/// when every one names the same exchange, `conflict` when one names someone else. A wallet in
/// conflict is never written: the user's statement does not override a source's.
pub fn status<'a>(entities: impl IntoIterator<Item = &'a str>, exchange: &str) -> &'static str {
    let mut any = false;
    for e in entities {
        any = true;
        if !e.trim().eq_ignore_ascii_case(exchange.trim()) {
            return "conflict";
        }
    }
    if any { "known" } else { "new" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_trace::testing::{addr, tx, txid};

    #[test]
    fn bitcoin_payers_are_the_input_addresses_of_a_payment_to_the_user() {
        let t = tx(
            &txid(1),
            100,
            &[
                (&txid(900), 0, &addr(1), 60_000_000),
                (&txid(901), 0, &addr(2), 50_000_000),
                (&txid(902), 1, &addr(1), 1_000_000),
            ],
            &[(&addr(9), 100_000_000), (&addr(3), 10_990_000)],
        );
        assert_eq!(
            bitcoin_payers(&t, &addr(9)).unwrap(),
            vec![addr(1), addr(2)]
        );
        // Not paid by this transaction: refused.
        let e = bitcoin_payers(&t, &addr(7)).unwrap_err();
        assert!(
            e.to_string().contains("pays nothing to that address"),
            "{e}"
        );
    }

    #[test]
    fn a_spend_from_the_users_own_address_is_not_a_withdrawal() {
        let t = tx(
            &txid(2),
            100,
            &[(&txid(900), 0, &addr(9), 60_000_000)],
            &[(&addr(4), 50_000_000), (&addr(9), 9_990_000)],
        );
        let e = bitcoin_payers(&t, &addr(9)).unwrap_err();
        assert!(e.to_string().contains("not a withdrawal to it"), "{e}");
    }

    #[test]
    fn too_many_input_addresses_are_refused() {
        let ids: Vec<String> = (0..=MAX_BITCOIN_PAYERS as u32)
            .map(|n| txid(1000 + n))
            .collect();
        let addrs: Vec<Address> = (0..=MAX_BITCOIN_PAYERS as u8)
            .map(|n| addr(100 + n))
            .collect();
        let inputs: Vec<(&str, u32, &Address, u64)> = ids
            .iter()
            .zip(&addrs)
            .map(|(id, a)| (id.as_str(), 0, a, 1_000_000))
            .collect();
        let t = tx(&txid(3), 100, &inputs, &[(&addr(9), 60_000_000)]);
        let e = bitcoin_payers(&t, &addr(9)).unwrap_err();
        assert!(
            e.to_string()
                .contains("are not labelled from one withdrawal"),
            "{e}"
        );
    }

    #[test]
    fn account_payers_are_the_senders_of_what_arrives_at_the_user() {
        use ct_trace::account::testing::{atx, eth, token};
        // A batch payout: the submitting address eth(1) calls a paying contract eth(2), which
        // pays three customers; the user is eth(9).
        let t = atx(
            1,
            100,
            0,
            &eth(1),
            1_000,
            &[
                (eth(2), eth(7), token(50), 5_000_000),
                (eth(2), eth(9), token(50), 60_364_000_000),
                (eth(2), eth(8), token(50), 1_000_000),
            ],
        );
        assert_eq!(account_payers(&t, &eth(9)).unwrap(), vec![eth(2)]);
        let e = account_payers(&t, &eth(5)).unwrap_err();
        assert!(
            e.to_string().contains("pays nothing to that address"),
            "{e}"
        );
        let mut failed = t.clone();
        failed.success = false;
        assert!(account_payers(&failed, &eth(9)).is_err());
    }

    /// Newly created tokens come "from" the zero address: it is never labelled an exchange.
    #[test]
    fn the_zero_address_is_never_a_payer() {
        use ct_core::Chain;
        use ct_trace::account::testing::{atx, eth, token};
        let zero = Address::parse(Chain::Ethereum, EVM_ZERO_ADDRESS).unwrap();
        let mint = atx(
            1,
            100,
            0,
            &eth(1),
            1_000,
            &[(zero.clone(), eth(9), token(50), 5_000_000)],
        );
        let e = account_payers(&mint, &eth(9)).unwrap_err();
        assert!(e.to_string().contains("newly created tokens"), "{e}");
        // A mint beside a real payment: only the real payer.
        let both = atx(
            1,
            100,
            0,
            &eth(1),
            1_000,
            &[
                (zero, eth(9), token(50), 5_000_000),
                (eth(2), eth(9), token(50), 7_000_000),
            ],
        );
        assert_eq!(account_payers(&both, &eth(9)).unwrap(), vec![eth(2)]);
        // On a rollup and on Tron alike.
        assert!(is_zero_address(
            &Address::parse(Chain::Base, EVM_ZERO_ADDRESS).unwrap()
        ));
        assert!(is_zero_address(
            &Address::parse(Chain::Tron, TRON_ZERO_ADDRESS).unwrap()
        ));
        assert!(!is_zero_address(&eth(2)));
    }

    #[test]
    fn the_note_says_what_was_read_and_what_is_the_users_statement() {
        let n = seed_note("Kraken", "abc", &addr(9), Some("2024-10-29"), false);
        assert!(n.starts_with("From your own withdrawal of 2024-10-29, transaction abc: it paid "));
        assert!(n.contains("is your statement; the exchange has not confirmed the address."));
    }

    #[test]
    fn a_wallet_another_label_names_is_in_conflict() {
        assert_eq!(status([], "Kraken"), "new");
        assert_eq!(status(["kraken ", "Kraken"], "Kraken"), "known");
        assert_eq!(status(["Kraken", "Gemini"], "Kraken"), "conflict");
    }
}
