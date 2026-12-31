//! What Relay, a service that moves and swaps coins across chains, writes into the ledgers (ADR-0180,
//! TRACING.md §4.14): each payment into its depository carries a 32-byte number of its own, and the
//! transaction that pays out for it, on any chain, ends its call data with the same number.

use serde::{Deserialize, Serialize};

use crate::{Address, Chain};

/// The service's name.
pub const RELAY: &str = "Relay";
/// The contract payments are made into: the same address on every chain.
pub const RELAY_DEPOSITORY: &str = "0x4cd00e387622c35bddb9b4c962c136462338bc31";
/// The depository's event for the chain's own coin: who, how much, the number.
const PAID_COIN: &str = "0x8032066556caf3967d8fec4ad22a2d9e1e9576556b2903a0fcd5b1fd201e3477";
/// Its event for a token: who, which token, how much, the number.
const PAID_TOKEN: &str = "0x49fed1d0b752ce30eee63c7a81133f3363b532fec5d4d7dd1ccfd005de4555e1";
/// The fewest different hex digits a number has that is no filler: a random one of 64 digits
/// practically always has more than 12.
const DIGITS_LEAST: usize = 9;
/// Zeros in a row a number never has: call data is full of small numbers padded with them.
const ZEROS: &str = "00000000";

/// One payment into the depository, as its event states it: facts of the ledger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayOrder {
    /// Whom the payment is credited to.
    pub from: Address,
    /// The coin paid in: a token's contract, `None` for the chain's own.
    pub token: Option<Address>,
    /// How much of it, in base units.
    pub paid: u128,
    /// 64 lowercase hex digits, no `0x`.
    pub number: String,
}

/// Where the transaction that answers a payment is looked for on one chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayAsked {
    pub number: String,
    /// The first and the last second, unix time.
    pub from: u64,
    pub to: u64,
    /// Only among the transactions that paid this address; `None`: among all.
    pub reached: Option<Address>,
}

/// A payment into the depository and the transaction that answers it by its number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayLink {
    pub number: String,
    pub paid_on: Chain,
    pub paid_tx: String,
    pub answered_on: Chain,
    pub answer_tx: String,
}

fn number_of(word: &str) -> Option<String> {
    let word = word.to_ascii_lowercase();
    let mut digits: Vec<u8> = word.bytes().collect();
    digits.sort_unstable();
    digits.dedup();
    let real = word.len() == 64
        && digits.iter().all(u8::is_ascii_hexdigit)
        && digits.len() >= DIGITS_LEAST
        && !word.contains(ZEROS);
    real.then_some(word)
}

/// An event of the depository on `chain` taken apart; `None` for any other event, or one whose
/// number could stand in call data by chance.
pub fn relay_order(chain: Chain, contract: &str, topic: &str, data: &str) -> Option<RelayOrder> {
    if !chain.is_evm() || !contract.eq_ignore_ascii_case(RELAY_DEPOSITORY) {
        return None;
    }
    let token_paid = match topic.to_ascii_lowercase().as_str() {
        PAID_COIN => false,
        PAID_TOKEN => true,
        _ => return None,
    };
    let data = data.strip_prefix("0x")?;
    let words = if token_paid { 4 } else { 3 };
    if data.len() != words * 64 || !data.is_ascii() {
        return None;
    }
    let word = |i: usize| &data[i * 64..(i + 1) * 64];
    let address = |i: usize| {
        let (pad, rest) = word(i).split_at(24);
        let clean = pad.bytes().all(|b| b == b'0');
        clean
            .then(|| Address::parse(chain, &format!("0x{rest}")).ok())
            .flatten()
    };
    let (high, low) = word(words - 2).split_at(32);
    if high.bytes().any(|b| b != b'0') {
        return None;
    }
    Some(RelayOrder {
        from: address(0)?,
        token: if token_paid { Some(address(1)?) } else { None },
        paid: u128::from_str_radix(low, 16).ok()?,
        number: number_of(word(words - 1))?,
    })
}

/// Whether a transaction with this call data answers the payment of `number`: it ends with it.
pub fn relay_answers(input: &str, number: &str) -> bool {
    let from = input.len().checked_sub(64);
    let end = from.and_then(|at| input.get(at..));
    number_of(number).is_some() && end.is_some_and(|e| e.eq_ignore_ascii_case(number))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NUMBER: &str = "054d913fea49c2e848db1b508e097f8a338773a1a6c301836ec1f811826c234a";

    fn padded(hex: &str) -> String {
        format!("{hex:0>64}")
    }

    #[test]
    fn both_events_are_taken_apart() {
        let who = "a1".repeat(20);
        let token = "b2".repeat(20);
        let read = |topic: &str, words: &[&str]| {
            let data: String = words.iter().map(|w| padded(w)).collect();
            relay_order(Chain::Base, RELAY_DEPOSITORY, topic, &format!("0x{data}"))
        };
        let coin = read(PAID_COIN, &[&who, "ff", NUMBER]).unwrap();
        assert_eq!((coin.token, coin.paid), (None, 255));
        assert_eq!(coin.from.as_str().to_ascii_lowercase(), format!("0x{who}"));
        assert_eq!(coin.number, NUMBER);
        let paid = read(PAID_TOKEN, &[&who, &token, "10", NUMBER]).unwrap();
        let contract = paid.token.unwrap().as_str().to_ascii_lowercase();
        assert_eq!((contract, paid.paid), (format!("0x{token}"), 16));
        // The wrong number of words, a filler for a number, an amount past 128 bits.
        assert_eq!(read(PAID_COIN, &[&who, &token, "10", NUMBER]), None);
        assert_eq!(read(PAID_COIN, &[&who, "ff", "1"]), None);
        assert_eq!(read(PAID_COIN, &[&who, &"f".repeat(33), NUMBER]), None);
        assert_eq!(read(NUMBER, &[&who, "ff", NUMBER]), None);
        // The same event of another contract is not the service's.
        let data = format!("0x{}{}{NUMBER}", padded(&who), padded("ff"));
        let other = format!("0x{who}");
        assert_eq!(relay_order(Chain::Base, &other, PAID_COIN, &data), None);
        assert!(relay_order(Chain::Base, RELAY_DEPOSITORY, PAID_COIN, &data).is_some());
    }

    #[test]
    fn a_payout_ends_with_the_number() {
        let transfer = format!("0xa9059cbb{}{}", padded("a1"), padded("ff"));
        assert!(relay_answers(&format!("{transfer}{NUMBER}"), NUMBER));
        assert!(relay_answers(&format!("0x{NUMBER}"), NUMBER));
        assert!(relay_answers(
            &format!("0x{}", NUMBER.to_uppercase()),
            NUMBER
        ));
        assert!(!relay_answers(&format!("{transfer}{NUMBER}00"), NUMBER));
        assert!(!relay_answers("0x", NUMBER));
        // A filler answers nothing, whatever ends with it.
        assert!(!relay_answers(&transfer, &padded("ff")));
        assert!(!relay_answers("0x", ""));
    }
}
