//! The payments an address made or received between two times (ADR-0125, ADR-0134): what a
//! service that moves money across chains paid out while a payment into it was waiting, or
//! what reached an address in the minutes after.
//!
//! A history is read from an address's first movement on, which a service's wallet with
//! thousands of payments a day does not allow; here only the time asked for is read. Nothing
//! of it is part of a trace, and it is never cached: a caller that states a payment as a fact
//! reads its transaction. The readers are in `alchemy/between.rs` and `trongrid/between.rs`.

use ct_core::{Address, Amount, Asset, Chain, Transfer};

use crate::account::require_chain;
use crate::error::{ProviderError, Result};

/// Which of an address's payments are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// Those to the address.
    In,
    /// Those from the address.
    Out,
}

/// What [`crate::AccountProvider::payments_between`] is asked.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PaymentsAsked {
    pub address: Address,
    pub side: Side,
    /// Only payments with this address on the other side.
    pub other: Option<Address>,
    /// The coins asked for: `None` is the chain's own, else a token's contract.
    pub coins: Vec<Option<Address>>,
    /// The first and the last second, unix time.
    pub from: u64,
    pub to: u64,
}

/// One payment of a [`Payments`] list. Failed transactions paid nothing and are not in it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Payment {
    pub tx_hash: String,
    /// `None` where the source's list does not say it (TRC-20 on Tron).
    pub block_height: Option<u64>,
    /// Unix seconds of its block.
    pub time: u64,
    pub from: Address,
    pub to: Address,
    pub asset: Asset,
    pub amount: Amount,
}

/// The payments asked for, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Payments {
    pub payments: Vec<Payment>,
    /// Whether everything the source lists for that time was read: `false` when it was more than
    /// is read for one question (the newest are then missing). What a source does not list at
    /// all is not said here: ether a contract paid on Arbitrum, OP Mainnet and Base, and the TRX
    /// a contract itself paid out on Tron ([`Side::Out`]).
    pub complete: bool,
}

impl PaymentsAsked {
    /// Fails for a question that is none, or that is about another chain than `chain`.
    pub(crate) fn check(&self, chain: Chain) -> Result<()> {
        let named = [Some(&self.address), self.other.as_ref()];
        for a in named
            .into_iter()
            .chain(self.coins.iter().map(Option::as_ref))
            .flatten()
        {
            require_chain(chain, a)?;
        }
        if self.coins.is_empty() || self.from > self.to {
            return Err(ProviderError::InvalidInput(
                "payments asked for without a coin, or for no time".into(),
            ));
        }
        Ok(())
    }

    /// Whether a payment of `coin` from `from` to `to` at `time` is one of those asked for: no
    /// source's own filter is trusted alone.
    pub fn holds(&self, from: &Address, to: &Address, coin: Option<&Address>, time: u64) -> bool {
        let (me, other) = match self.side {
            Side::In => (to, from),
            Side::Out => (from, to),
        };
        me == &self.address
            && self.other.as_ref().is_none_or(|o| o == other)
            && self.coins.iter().any(|c| c.as_ref() == coin)
            && (self.from..=self.to).contains(&time)
    }
}

impl Payment {
    /// The payment a transfer is; `height`: whether its source said its block.
    pub fn of(t: Transfer, height: bool) -> Self {
        Payment {
            block_height: height.then_some(t.block_height),
            tx_hash: t.tx_hash,
            time: t.time,
            from: t.from,
            to: t.to,
            asset: t.asset,
            amount: t.amount,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(n: u8) -> Address {
        Address::parse(Chain::Ethereum, &format!("0x{:040x}", u64::from(n))).unwrap()
    }

    #[test]
    fn only_what_was_asked_for_is_kept() {
        let (me, them, else_, token) = (addr(1), addr(2), addr(3), addr(9));
        let mut asked = PaymentsAsked {
            address: me.clone(),
            side: Side::Out,
            other: None,
            coins: vec![None],
            from: 100,
            to: 200,
        };
        asked.check(Chain::Ethereum).unwrap();
        assert!(asked.holds(&me, &them, None, 100) && asked.holds(&me, &them, None, 200));
        assert!(!asked.holds(&me, &them, None, 99) && !asked.holds(&me, &them, None, 201));
        assert!(!asked.holds(&them, &me, None, 150), "the other way");
        assert!(!asked.holds(&me, &them, Some(&token), 150), "another coin");
        asked.coins.push(Some(token.clone()));
        assert!(asked.holds(&me, &them, Some(&token), 150));
        asked.other = Some(them.clone());
        assert!(asked.holds(&me, &them, None, 150) && !asked.holds(&me, &else_, None, 150));
        asked.side = Side::In;
        assert!(asked.holds(&them, &me, None, 150) && !asked.holds(&else_, &me, None, 150));
    }

    #[test]
    fn a_question_that_is_none_is_refused() {
        let asked = PaymentsAsked {
            address: addr(1),
            side: Side::In,
            other: None,
            coins: vec![None],
            from: 200,
            to: 200,
        };
        asked.check(Chain::Ethereum).unwrap();
        assert!(asked.check(Chain::Base).is_err(), "another chain");
        let backwards = PaymentsAsked {
            to: 199,
            ..asked.clone()
        };
        assert!(backwards.check(Chain::Ethereum).is_err());
        let nothing = PaymentsAsked {
            coins: vec![],
            ..asked
        };
        assert!(nothing.check(Chain::Ethereum).is_err());
    }
}
