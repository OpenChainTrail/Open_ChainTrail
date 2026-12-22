//! A payment into a cross-chain swap network and what the network paid out for it
//! (ADR-0104): the network's own record of one payment, and the notes such payments carry on
//! their own chains.
//!
//! THORChain takes a coin on one chain into a vault its nodes hold together and pays another
//! coin out of a vault on another chain. The payer writes what is wanted into the payment
//! itself (a "memo": on Bitcoin an `OP_RETURN` output), and the transaction that pays out
//! carries a memo naming the payment it answers (`OUT:<id>`, or `REFUND:<id>` when the swap
//! was not made). Both memos are data of their own chains; the record that joins them is the
//! network's.

use serde::{Deserialize, Serialize};

use crate::Chain;

/// What the network recorded for one payment into it. Amounts are in the network's own
/// units, a hundred-millionth of a coin whatever the coin (`THOR_DECIMALS`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapRecord {
    pub deposit: SwapLeg,
    /// The instruction the payment carried, as the network read it.
    pub memo: String,
    /// What the network paid out for it, as far as it has signed.
    pub outs: Vec<SwapOut>,
    /// The record says something is still to be done (the swap or a payment out).
    pub pending: bool,
}

/// The payment in, as the network observed it on its chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapLeg {
    /// The network's code of the chain (`BTC`, `ETH`, …).
    pub chain: String,
    /// The transaction's id as the network writes it: upper-case hex, no `0x`.
    pub tx: String,
    pub from: String,
    /// The vault address or router contract paid.
    pub to: String,
    /// The network's name of the coin (`BTC.BTC`, `ETH.USDC-0XA0B8…`).
    pub asset: String,
    pub amount: u128,
}

/// One payment out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwapOut {
    pub chain: String,
    /// The paying transaction on that chain; `None` for a payment on the network's own
    /// ledger (RUNE, or a coin kept in an account there).
    pub tx: Option<String>,
    pub to: String,
    pub asset: String,
    pub amount: u128,
    /// The network gave the payment back instead of swapping it.
    pub refund: bool,
}

/// Decimals of every amount in the network's record.
pub const THOR_DECIMALS: u8 = 8;

/// The chain of this app a network code stands for; `None` for a chain the app does not
/// read.
pub fn swap_chain(code: &str) -> Option<Chain> {
    match code {
        "BTC" => Some(Chain::Bitcoin),
        "ETH" => Some(Chain::Ethereum),
        "TRON" => Some(Chain::Tron),
        "BASE" => Some(Chain::Base),
        _ => None,
    }
}

/// A chain code in words, for a chain the app reads or not.
pub fn swap_chain_name(code: &str) -> String {
    if let Some(c) = swap_chain(code) {
        return c.display_name().to_string();
    }
    match code {
        "THOR" => "THORChain's own ledger",
        "LTC" => "Litecoin",
        "BCH" => "Bitcoin Cash",
        "DOGE" => "Dogecoin",
        "ZEC" => "Zcash",
        "AVAX" => "Avalanche",
        "BSC" => "BNB Smart Chain",
        "GAIA" => "Cosmos Hub",
        "XRP" => "the XRP Ledger",
        "SOL" => "Solana",
        other => return other.to_string(),
    }
    .to_string()
}

/// A coin's name in the network's record, taken apart: `ETH.USDC-0XA0B8…` is chain `ETH`,
/// symbol `USDC`, contract `0XA0B8…` (upper case as written there); `BTC.BTC` has no contract.
/// The separator may be `.`, `~` or `-` (coins held on the network's own ledger).
pub fn swap_asset(name: &str) -> Option<(&str, &str, Option<&str>)> {
    let split = name.find(['.', '~', '/'])?;
    let (chain, rest) = (&name[..split], &name[split + 1..]);
    if chain.is_empty() || rest.is_empty() {
        return None;
    }
    Some(match rest.split_once('-') {
        Some((symbol, contract)) if !symbol.is_empty() && !contract.is_empty() => {
            (chain, symbol, Some(contract))
        }
        _ => (chain, rest, None),
    })
}

/// The text an `OP_RETURN` output holds, from its script in hex; `None` when the script is
/// not an `OP_RETURN`, is malformed, or holds anything but printable ASCII. Several pushes
/// are read as one text.
pub fn op_return_text(script_hex: &str) -> Option<String> {
    let bytes = decode_hex(script_hex)?;
    let (&first, mut rest) = bytes.split_first()?;
    if first != 0x6a {
        return None;
    }
    let mut data = Vec::new();
    while let Some((&op, tail)) = rest.split_first() {
        let (len, tail) = match op {
            1..=75 => (usize::from(op), tail),
            0x4c => (usize::from(*tail.first()?), &tail[1..]),
            0x4d => {
                let n = tail.get(..2)?;
                (usize::from(u16::from_le_bytes([n[0], n[1]])), &tail[2..])
            }
            _ => return None,
        };
        data.extend_from_slice(tail.get(..len)?);
        rest = &tail[len..];
    }
    if data.is_empty() || !data.iter().all(|b| (0x20..0x7f).contains(b)) {
        return None;
    }
    String::from_utf8(data).ok()
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Whether a memo asks the network for a swap: `=:`, `s:` or `swap:` and then the coin
/// wanted. Anyone can write such a text into a payment, so this only says the payment is
/// worth asking the network about; it never says the network took it.
pub fn is_swap_memo(memo: &str) -> bool {
    let Some((verb, rest)) = memo.split_once(':') else {
        return false;
    };
    matches!(verb.to_ascii_lowercase().as_str(), "=" | "s" | "swap")
        && rest
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
}

/// What a paying transaction's memo says it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoAnswer {
    pub refund: bool,
    /// The id of the payment answered, upper-case hex.
    pub deposit: String,
}

/// A paying transaction's memo taken apart: `OUT:<id>` or `REFUND:<id>`.
pub fn memo_answer(memo: &str) -> Option<MemoAnswer> {
    let (verb, id) = memo.split_once(':')?;
    let refund = match verb.to_ascii_uppercase().as_str() {
        "OUT" => false,
        "REFUND" => true,
        _ => return None,
    };
    let id = swap_tx_id(id)?;
    Some(MemoAnswer {
        refund,
        deposit: id,
    })
}

/// A transaction id as the network writes it: 64 hex digits, upper case, no `0x`. `None`
/// for anything else.
pub fn swap_tx_id(id: &str) -> Option<String> {
    let id = id
        .strip_prefix("0x")
        .or_else(|| id.strip_prefix("0X"))
        .unwrap_or(id);
    (id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The scripts are those of real transactions (block 981,172 and the payment out of
    // 3a2047bf…2402), saved under crates/ct-providers/tests/fixtures/thornode.
    const SWAP: &str = "6a443d3a653a3078343435654544314163313663303636396331383266463231373445333763656137413036396536353a353833303333363534302f302f32393a73746f3a30";
    const OUT: &str = "6a444f55543a43463644393435323344424537383346334444383545464535333539333141323739323136344235323045444331344433323941314138344634314645443042";

    #[test]
    fn op_return_texts() {
        assert_eq!(
            op_return_text(SWAP).as_deref(),
            Some("=:e:0x445eED1Ac16c0669c182fF2174E37cea7A069e65:5830336540/0/29:sto:0")
        );
        assert_eq!(
            op_return_text(OUT).as_deref(),
            Some("OUT:CF6D94523DBE783F3DD85EFE535931A2792164B520EDC14D329A1A84F41FED0B")
        );
        // Not an OP_RETURN, cut short, odd length, binary data, nothing pushed.
        assert_eq!(
            op_return_text("0014d2a4db39ae35f861ada23d32a42578a3d30bcd31"),
            None
        );
        assert_eq!(op_return_text("6a44414243"), None);
        assert_eq!(op_return_text("6a0"), None);
        assert_eq!(op_return_text("6a0200ff"), None);
        assert_eq!(op_return_text("6a"), None);
        // OP_PUSHDATA1 and two pushes read as one text.
        assert_eq!(op_return_text("6a4c033d3a62").as_deref(), Some("=:b"));
        assert_eq!(op_return_text("6a023d3a0162").as_deref(), Some("=:b"));
    }

    #[test]
    fn swap_memos() {
        for m in [
            "=:e:0x445eED1Ac16c0669c182fF2174E37cea7A069e65:5830336540/0/29:sto:0",
            "=:TRON.USDT:TEjCXUqZbTugaf94aRwwDRRa7wETfCWzxk:13161279705745/0/227:w1:18",
            "SWAP:ETH.ETH:0x445eED1Ac16c0669c182fF2174E37cea7A069e65",
            "s:b:bc1qdxdmm5cv8pjs2rt8qh9v7arwu9etef466fss8p",
        ] {
            assert!(is_swap_memo(m), "{m}");
        }
        for m in [
            "",
            "=",
            "=::",
            "OUT:AB",
            "+:BTC.BTC",
            "hello: world",
            "omni",
        ] {
            assert!(!is_swap_memo(m), "{m}");
        }
    }

    #[test]
    fn answers() {
        let id = "CF6D94523DBE783F3DD85EFE535931A2792164B520EDC14D329A1A84F41FED0B";
        assert_eq!(
            memo_answer(&format!("OUT:{id}")),
            Some(MemoAnswer {
                refund: false,
                deposit: id.into()
            })
        );
        assert_eq!(
            memo_answer(&format!("refund:0x{}", id.to_lowercase())),
            Some(MemoAnswer {
                refund: true,
                deposit: id.into()
            })
        );
        assert_eq!(memo_answer("OUT:1234"), None);
        assert_eq!(memo_answer(&format!("MIGRATE:{id}")), None);
        assert_eq!(swap_tx_id(&format!("{id}0")), None);
    }

    #[test]
    fn assets_and_chains() {
        assert_eq!(swap_asset("BTC.BTC"), Some(("BTC", "BTC", None)));
        assert_eq!(
            swap_asset("ETH.USDC-0XA0B86991C6218B36C1D19D4A2E9EB0CE3606EB48"),
            Some((
                "ETH",
                "USDC",
                Some("0XA0B86991C6218B36C1D19D4A2E9EB0CE3606EB48")
            ))
        );
        assert_eq!(swap_asset("BTC~BTC"), Some(("BTC", "BTC", None)));
        assert_eq!(swap_asset("RUNE"), None);
        assert_eq!(swap_asset(".BTC"), None);
        assert_eq!(swap_chain("TRON"), Some(Chain::Tron));
        assert_eq!(swap_chain("LTC"), None);
        assert_eq!(swap_chain_name("BTC"), "Bitcoin");
        assert_eq!(swap_chain_name("ZEC"), "Zcash");
        assert_eq!(swap_chain_name("NEW"), "NEW");
    }
}
