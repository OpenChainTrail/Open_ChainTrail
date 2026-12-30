//! The order a payment into Bridgers' contract on Tron writes into the ledger (ADR-0177, TRACING.md §4.12).
//!
//! Every swap paid in there leaves an event: `Swap` for a token, `SwapEth` for TRX. It holds what was paid
//! in, by whom, which coin is wanted (`USDT(ERC20)|…`), the address to pay it to, and the least amount the
//! service promised for it. The event is a fact of the ledger; what it asks for is its writer's word.

use super::{BridgersCoin, coin, named};
use crate::{Address, Chain};

/// The contract on Tron swaps are paid into. It also pays out USDT on Tron itself.
pub const BRIDGERS_TRON: &str = "TPwezUWpEGmFBENNWJHwXHRG1D2NCEEt5s";

/// `Swap(address,string,address,string,uint256,uint256)`, a token paid in.
const SWAP: &str = "45f377f845e1cc76ae2c08f990e15d58bcb732db46f92a4852b956580c3a162f";
/// `SwapEth(string,address,string,uint256,uint256)`, the chain's own coin paid in.
const SWAP_ETH: &str = "4e96fb90a89341a56db7ad2bbf04c715bbf20be6a9a9e764671f718c4697649a";
/// The longest text read from an event.
const TEXT_LONGEST: usize = 256;

/// What the event of one swap says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgersOrder {
    /// The coin paid in: a token's contract, `None` for TRX.
    pub token: Option<Address>,
    /// How much of it, in base units.
    pub paid: u128,
    pub coin: BridgersCoin,
    /// The coin as the event writes it, with what the app that made the order added.
    pub asked: String,
    pub address: String,
    /// The least that is to be paid out, in base units of the coin wanted.
    pub least: u128,
}

/// The 32-byte word `i` of an event's data, as hex.
fn word(data: &str, i: usize) -> Option<&str> {
    let from = i.checked_mul(64)?;
    data.get(from..from.checked_add(64)?)
}

fn number(word: &str) -> Option<u128> {
    let (high, low) = word.split_at_checked(32)?;
    if high.bytes().any(|b| b != b'0') {
        return None;
    }
    u128::from_str_radix(low, 16).ok()
}

/// The text whose place in the data word `i` gives.
fn text(data: &str, i: usize) -> Option<String> {
    let at = usize::try_from(number(word(data, i)?)?).ok()?;
    if at % 32 != 0 {
        return None;
    }
    let long = usize::try_from(number(word(data, at / 32)?)?).ok()?;
    if long > TEXT_LONGEST {
        return None;
    }
    let from = at.checked_add(32)?.checked_mul(2)?;
    let hex = data.get(from..from.checked_add(long * 2)?)?;
    let bytes = (0..long).map(|n| u8::from_str_radix(hex.get(2 * n..2 * n + 2)?, 16).ok());
    String::from_utf8(bytes.collect::<Option<_>>()?).ok()
}

/// An event of the contract taken apart (hex without `0x`); `None` for any other event, or one whose words
/// name no coin and address.
pub fn bridgers_order(topic: &str, data: &str) -> Option<BridgersOrder> {
    let first = match topic {
        SWAP => 1,
        SWAP_ETH => 0,
        _ => return None,
    };
    let token = match first {
        0 => None,
        _ => {
            let hex = word(data, 0)?.get(24..)?;
            Some(Address::tron_from_hex(&format!("41{hex}")).ok()?)
        }
    };
    let asked = text(data, first)?;
    let coin = coin(asked.split('|').next()?)?;
    Some(BridgersOrder {
        token,
        paid: number(word(data, first + 3)?)?,
        address: named(&text(data, first + 2)?, &coin)?,
        least: number(word(data, first + 4)?)?,
        coin,
        asked,
    })
}

/// The wallets that pay out what those orders ask for, on a chain where that was tested: on Ethereum one
/// until August 2026 and another since, on Tron the contract itself and the service's wallet there.
pub fn bridgers_order_payers(chain: Chain) -> &'static [&'static str] {
    match chain {
        Chain::Ethereum => &[
            "0xb685760ebd368a891f27ae547391f4e2a289895b",
            "0xc1d13492285eb664951e201bf7c80c7c6318a1b5",
        ],
        Chain::Tron => &[BRIDGERS_TRON, "TJ4KeiGTvTX4wRUgLARiwr8rGLaurmVkdZ"],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVM: &str = "0x00000000000000000000000000000000000000aa";

    fn w(n: u128) -> String {
        format!("{n:064x}")
    }

    fn padded(s: &str) -> String {
        let hex: String = s.bytes().map(|b| format!("{b:02x}")).collect();
        let long = hex.len().div_ceil(64) * 64;
        format!("{}{hex:0<long$}", w(s.len() as u128))
    }

    /// `SwapEth` with made-up words, laid out as the contract does.
    fn event(coin: &str, to: &str) -> String {
        let coin = padded(coin);
        let second = 160 + coin.len() as u128 / 2;
        [
            w(160),
            w(7),
            w(second),
            w(5_000_000),
            w(990),
            coin,
            padded(to),
        ]
        .concat()
    }

    #[test]
    fn an_order_names_the_coin_the_address_and_both_amounts() {
        let o = bridgers_order(SWAP_ETH, &event("USDC|app|0.01", EVM)).unwrap();
        assert_eq!((o.token, o.paid, o.least), (None, 5_000_000, 990));
        assert_eq!(
            (o.address.as_str(), o.asked.as_str()),
            (EVM, "USDC|app|0.01")
        );
        assert_eq!(o.coin.chain, Some(Chain::Ethereum));
    }

    #[test]
    fn a_damaged_or_foreign_event_is_no_order() {
        let good = event("USDC|app", EVM);
        assert!(bridgers_order(SWAP, &good).is_none());
        assert!(bridgers_order(&"0".repeat(64), &good).is_none());
        for cut in 0..good.len() - 64 {
            assert!(bridgers_order(SWAP_ETH, &good[..cut]).is_none(), "{cut}");
        }
        // An address of another chain, and places far outside the data.
        assert!(bridgers_order(SWAP_ETH, &event("USDT(TRON)", EVM)).is_none());
        let far = format!("{}{}", "f".repeat(64), &good[64..]);
        assert!(bridgers_order(SWAP_ETH, &far).is_none());
        let long = format!("{}{}", w(u64::MAX.into()), &good[64..]);
        assert!(bridgers_order(SWAP_ETH, &long).is_none());
        assert!(bridgers_order(SWAP_ETH, &"é".repeat(400)).is_none());
    }
}
