//! Issuer freeze lists checked again with this crate's own requests and parsing (ADR-0051):
//! whether an address is on Tether's or Circle's list in the official token contract, and
//! that a listing the app found is one (listed in that block, not in the one before, by a
//! transaction whose receipt holds the listing event naming the address).
//!
//! The list of contracts and calls is this module's own, written from the issuers' contracts,
//! not taken from `ct_core`.

use ct_core::Chain;
use ct_providers::{ProviderError, Result, Transport};
use serde_json::{Value, json};

use super::eth::EthRpc;

/// One issuer list: chain, token contract (Ethereum form lowercase, Tron Base58), the call
/// asking about an address, the listing event, and whether that event indexes the address.
struct List {
    chain: Chain,
    token: &'static str,
    call: &'static str,
    signature: &'static str,
    event: &'static str,
    indexed: bool,
}

/// `isBlackListed(address)` / `AddedBlackList(address)` (Tether);
/// `isBlacklisted(address)` / `Blacklisted(address indexed)` (Circle).
const TETHER_CALL: &str = "e47d6060";
const TETHER_EVENT: &str = "42e160154868087d6bfdc0ca23d96a1c1cfa32f1b72ba9ba27b69b98a0d819dc";
const CIRCLE_CALL: &str = "fe575a87";
const CIRCLE_EVENT: &str = "ffa4e6181777692565cf28528fc88fd1516ea86b56da075235fa575af6a4b855";

const LISTS: [List; 6] = [
    List {
        chain: Chain::Ethereum,
        token: "0xdac17f958d2ee523a2206206994597c13d831ec7",
        call: TETHER_CALL,
        signature: "isBlackListed(address)",
        event: TETHER_EVENT,
        indexed: false,
    },
    List {
        chain: Chain::Ethereum,
        token: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
        call: CIRCLE_CALL,
        signature: "isBlacklisted(address)",
        event: CIRCLE_EVENT,
        indexed: true,
    },
    List {
        chain: Chain::Tron,
        token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
        call: TETHER_CALL,
        signature: "isBlackListed(address)",
        event: TETHER_EVENT,
        indexed: false,
    },
    List {
        chain: Chain::Arbitrum,
        token: "0xaf88d065e77c8cc2239327c5edb3a432268e5831",
        call: CIRCLE_CALL,
        signature: "isBlacklisted(address)",
        event: CIRCLE_EVENT,
        indexed: true,
    },
    List {
        chain: Chain::Optimism,
        token: "0x0b2c639c533813f4aa9d7837caf62653d097ff85",
        call: CIRCLE_CALL,
        signature: "isBlacklisted(address)",
        event: CIRCLE_EVENT,
        indexed: true,
    },
    List {
        chain: Chain::Base,
        token: "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913",
        call: CIRCLE_CALL,
        signature: "isBlacklisted(address)",
        event: CIRCLE_EVENT,
        indexed: true,
    },
];

/// PublicNode's Tron full node: a second node for Tron's current contract state.
pub const TRON_PUBLICNODE: &str = "https://tron-rpc.publicnode.com";
pub const TRON_PUBLICNODE_HOST: &str = "tron-rpc.publicnode.com";

fn list(chain: Chain, token: &str) -> Result<&'static List> {
    let t = if chain == Chain::Tron {
        token.to_string()
    } else {
        token.to_ascii_lowercase()
    };
    LISTS
        .iter()
        .find(|l| l.chain == chain && l.token == t)
        .ok_or_else(|| {
            ProviderError::InvalidInput(format!("{token} keeps no freeze list this checker knows"))
        })
}

fn bad(source: &str, detail: String) -> ProviderError {
    ProviderError::BadResponse {
        source_name: source.to_string(),
        detail,
    }
}

/// The 20 bytes of an Ethereum-form address, lowercase hex.
fn evm_hex(address: &str) -> Option<String> {
    let h = address.strip_prefix("0x")?;
    (h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit())).then(|| h.to_ascii_lowercase())
}

/// The 20 bytes of a Tron address, decoded here (Base58Check, prefix 0x41).
fn tron_hex(address: &str) -> Option<String> {
    let p = bs58::decode(address).with_check(None).into_vec().ok()?;
    (p.len() == 21 && p[0] == 0x41).then(|| hex::encode(&p[1..]))
}

/// A 32-byte boolean word: `Some(true|false)`, `None` for anything else.
fn boolean(word: &str) -> Option<bool> {
    let w = word.strip_prefix("0x").unwrap_or(word);
    if w.len() != 64 || !w.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match w.trim_start_matches('0') {
        "" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

/// Whether `holder` is on the list kept in `token` as of `block` (Ethereum and the rollups).
/// Before the contract existed the call answers `0x`: not listed.
pub async fn eth_listed(rpc: &EthRpc, token: &str, holder: &str, block: u64) -> Result<bool> {
    let l = list(rpc.chain(), token)?;
    let h = evm_hex(holder).ok_or_else(|| ProviderError::InvalidInput(holder.to_string()))?;
    let v = rpc
        .call_for(
            "eth_call",
            json!([{"to": l.token, "data": format!("0x{}{h:0>64}", l.call)}, format!("0x{block:x}")]),
        )
        .await?;
    match v.as_str() {
        Some("0x") => Ok(false),
        Some(w) => {
            boolean(w).ok_or_else(|| bad(rpc.name(), format!("{} at {block}: {w}", l.signature)))
        }
        None => Err(bad(rpc.name(), format!("{} at {block}: {v}", l.signature))),
    }
}

/// Whether `tx` put `holder` on the list in `block`: listed at `block`, not at `block - 1`, and
/// the transaction's receipt (in that block, successful) holds the token's listing event
/// naming the holder.
pub async fn eth_listing(
    rpc: &EthRpc,
    token: &str,
    holder: &str,
    block: u64,
    tx: &str,
) -> Result<bool> {
    let l = list(rpc.chain(), token)?;
    let h = evm_hex(holder).ok_or_else(|| ProviderError::InvalidInput(holder.to_string()))?;
    if block == 0
        || !eth_listed(rpc, token, holder, block).await?
        || eth_listed(rpc, token, holder, block - 1).await?
    {
        return Ok(false);
    }
    let r = rpc
        .call_for("eth_getTransactionReceipt", json!([tx]))
        .await?;
    let in_block = r["blockNumber"]
        .as_str()
        .and_then(|b| u64::from_str_radix(b.trim_start_matches("0x"), 16).ok());
    if in_block != Some(block) || r["status"].as_str() != Some("0x1") {
        return Ok(false);
    }
    let word = format!("0x{h:0>64}");
    let event = format!("0x{}", l.event);
    Ok(r["logs"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|log: &Value| {
            let topics: Vec<String> = log["topics"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str().map(str::to_ascii_lowercase))
                .collect();
            log["address"]
                .as_str()
                .map(str::to_ascii_lowercase)
                .as_deref()
                == Some(l.token)
                && topics.first() == Some(&event)
                && if l.indexed {
                    topics.get(1) == Some(&word)
                } else {
                    log["data"].as_str().map(str::to_ascii_lowercase).as_deref()
                        == Some(word.as_str())
                }
        }))
}

/// Whether `holder` is on the Tron list kept in `token` now, asked of the full node at `node`
/// (`/wallet/triggerconstantcontract`).
pub async fn tron_listed(
    transport: &dyn Transport,
    source: &str,
    node: &str,
    token: &str,
    holder: &str,
) -> Result<bool> {
    let l = list(Chain::Tron, token)?;
    let h = tron_hex(holder).ok_or_else(|| ProviderError::InvalidInput(holder.to_string()))?;
    let body = json!({
        "owner_address": "T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb",
        "contract_address": l.token,
        "function_selector": l.signature,
        "parameter": format!("{h:0>64}"),
        "visible": true,
    })
    .to_string();
    let url = format!(
        "{}/wallet/triggerconstantcontract",
        node.trim_end_matches('/')
    );
    let text = transport.post_json_text(source, &url, &body).await?;
    let v: Value = serde_json::from_str(&text).map_err(|e| bad(source, format!("{url}: {e}")))?;
    if v["result"]["result"].as_bool() != Some(true) {
        return Err(bad(source, format!("{}: {}", l.signature, v["result"])));
    }
    v["constant_result"][0]
        .as_str()
        .and_then(boolean)
        .ok_or_else(|| bad(source, format!("{}: {}", l.signature, v["constant_result"])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_match_the_issuers_calls() {
        assert!(
            list(
                Chain::Ethereum,
                "0xDAC17F958D2EE523A2206206994597C13D831EC7"
            )
            .is_ok()
        );
        assert!(list(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").is_ok());
        assert!(
            list(
                Chain::Arbitrum,
                "0xdac17f958d2ee523a2206206994597c13d831ec7"
            )
            .is_err()
        );
        assert_eq!(boolean(&format!("{:0>64}", "1")), Some(true));
        assert_eq!(boolean(&"0".repeat(64)), Some(false));
        assert_eq!(boolean(&format!("{:0>64}", "2")), None);
        assert_eq!(boolean("0x01"), None);
        assert_eq!(
            tron_hex("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").as_deref(),
            Some("a614f803b6fd780986a42c78ec9c7f77e6ded13c")
        );
    }
}
