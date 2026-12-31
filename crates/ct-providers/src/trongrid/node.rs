//! Another company's Tron node, for when TronGrid is down or its day is used up (ADR-0179): single
//! payments, the newest block and what a contract answers now, by the same calls (java-tron's
//! `/wallet/…`). A node keeps no lists of an address's movements, so histories and counts are
//! TronGrid's alone.
//!
//! - **Alchemy**, with the key the user has for Ethereum: every transaction since 2018, with what
//!   contracts paid out in each. The key goes in a header; a word stands in its place in the address.
//! - **ZAN**, without a key: no payments made by contracts, nothing of the first days of June 2018,
//!   and about one request a second (measured 2026-12-31: two in fifty refused at 0.6 seconds).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ct_core::{Address, Asset, Chain};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{CALLER, TronGrid};
use crate::error::{ProviderError, Result};
use crate::http::{HostKeys, Transport, decode_json};

/// Alchemy's Tron node: the user's Alchemy key goes to it as `Authorization: Bearer <key>`.
pub const ALCHEMY_TRON_HOST: &str = "tron-mainnet.g.alchemy.com";
/// Its address, with a word where its own examples have the key.
pub const ALCHEMY_TRON_URL: &str = "https://tron-mainnet.g.alchemy.com/v2/key";
/// ZAN's open Tron node.
pub const ZAN_HOST: &str = "api.zan.top";
pub const ZAN_TRON_URL: &str = "https://api.zan.top/tron-mainnet";

/// The waits before asking again where a node says in its answer that it was asked too fast.
const PAUSES: [Duration; 3] = [
    Duration::from_millis(1_500),
    Duration::from_secs(3),
    Duration::from_secs(6),
];

/// What another company's node lacks of TronGrid's.
#[derive(Debug, Clone)]
pub(super) struct Other {
    /// Where the key it needs is kept, if it needs one.
    key: Option<HostKeys>,
    /// It holds every transaction, with what contracts paid out in each.
    pub(super) whole: bool,
}

/// What a node says went wrong in an answer that reads like any other (HTTP 200).
fn refusal(source: &str, answer: &Value) -> Option<ProviderError> {
    let said = answer.get("error").or_else(|| answer.get("Error"))?;
    let text = said.as_str().or_else(|| said["message"].as_str());
    let detail: String = text.unwrap_or("an error").chars().take(200).collect();
    let low = detail.to_ascii_lowercase();
    let too_fast = [
        "limit exceeded",
        "too fast",
        "too many requests",
        "rate limit",
    ];
    if too_fast.iter().any(|w| low.contains(w)) {
        return Some(ProviderError::RateLimited(source.to_string()));
    }
    Some(ProviderError::BadResponse {
        source_name: source.to_string(),
        detail,
    })
}

/// The text a contract's `symbol()` answers: a string as contracts write it (where it starts, how
/// long it is, its bytes), or up to 32 bytes on their own.
fn text_of(answer: &str) -> Option<String> {
    let bytes = hex::decode(answer).ok()?;
    let text = if bytes.len() > 64 {
        let long = usize::try_from(super::hex_u128(&answer[64..128])?).ok()?;
        bytes.get(64..64usize.checked_add(long)?)?
    } else {
        &bytes
    };
    let text = String::from_utf8_lossy(text);
    let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    (!text.is_empty()).then(|| text.chars().take(32).collect())
}

impl TronGrid {
    /// Alchemy's node, which is asked while `keys` (those `http` sends) hold the user's Alchemy key
    /// for it.
    pub fn alchemy_node(http: Arc<dyn Transport>, keys: HostKeys) -> Self {
        let other = Other {
            key: Some(keys),
            whole: true,
        };
        TronGrid {
            other: Some(other),
            ..Self::with_transport(ALCHEMY_TRON_HOST, ALCHEMY_TRON_URL, http)
        }
    }

    /// ZAN's open node.
    pub fn zan_node(http: Arc<dyn Transport>) -> Self {
        let other = Other {
            key: None,
            whole: false,
        };
        TronGrid {
            other: Some(other),
            ..Self::with_transport(ZAN_HOST, ZAN_TRON_URL, http)
        }
    }

    /// An error where this is a node, which keeps no lists.
    pub(super) fn needs_lists(&self) -> Result<()> {
        match self.other {
            None => Ok(()),
            Some(_) => Err(ProviderError::Unsupported(format!(
                "{}: lists of an address's movements",
                self.name
            ))),
        }
    }

    /// One call to the node, asked again after a pause where it says it was asked too fast.
    pub(super) async fn node_call<T: DeserializeOwned>(
        &self,
        path: &str,
        body: Option<&str>,
    ) -> Result<T> {
        let url = format!("{}{path}", self.base);
        if let Some(keys) = self.other.as_ref().and_then(|o| o.key.as_ref())
            && !keys.has(&self.name)
        {
            return Err(ProviderError::Unsupported(format!(
                "{} without an Alchemy key",
                self.name
            )));
        }
        let mut pauses = PAUSES.iter();
        loop {
            let text = match body {
                Some(b) => self.http.post_json_text(&self.name, &url, b).await?,
                None => self.http.get_text(&self.name, &url).await?,
            };
            let answer: Value = decode_json(&self.name, &url, &text)?;
            match refusal(&self.name, &answer) {
                None => return decode_json(&self.name, &url, &text),
                Some(e) if e.is_transient() => match pauses.next() {
                    Some(pause) => tokio::time::sleep(*pause).await,
                    None => return Err(e),
                },
                Some(e) => return Err(e),
            }
        }
    }

    /// Decimals and symbol of each token, as its contract answers now. One that does not say its
    /// decimals is left out.
    pub(super) async fn tokens_by_call(
        &self,
        contracts: &[String],
    ) -> Result<HashMap<Address, Asset>> {
        let mut out = HashMap::new();
        for c in contracts {
            let Ok(contract) = Address::parse(Chain::Tron, c) else {
                continue;
            };
            let ask = async |call: &str| -> Result<String> {
                let body = serde_json::json!({
                    "owner_address": CALLER,
                    "contract_address": c,
                    "function_selector": call,
                    "visible": true,
                });
                let path = "/wallet/triggerconstantcontract";
                let v: Value = self.node_call(path, Some(&body.to_string())).await?;
                let word = v["constant_result"][0].as_str().unwrap_or_default();
                Ok(word.to_string())
            };
            let decimals = ask("decimals()").await?;
            let decimals = (decimals.len() == 64)
                .then(|| super::hex_u128(&decimals))
                .flatten();
            let Some(decimals) = decimals.and_then(|d| u8::try_from(d).ok()) else {
                continue;
            };
            let symbol = text_of(&ask("symbol()").await?).unwrap_or_else(|| "?".into());
            let asset = Asset::token(Chain::Tron, contract.clone(), &symbol, decimals);
            out.insert(contract, asset);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_in_an_answer_is_never_read_as_nothing_found() {
        let says = |body: &str| refusal("node", &serde_json::from_str(body).unwrap());
        // As ZAN answered with HTTP 200 on 2026-12-31.
        let fast = r#"{"error":"cu limit exceeded; Request too fast per second. Please visit"}"#;
        assert!(says(fast).is_some_and(|e| e.is_transient()));
        let other = [
            r#"{"error":{"code":-32600,"message":"Method \"x\" is not available"}}"#,
            r#"{"Error":"class java.lang.NullPointerException : null"}"#,
        ];
        for body in other {
            let e = says(body).expect(body);
            assert!(!e.is_transient() && e.should_fall_back(), "{e}");
        }
        assert!(says("{}").is_none());
        assert!(says(r#"{"txID":"00","ret":[{"contractRet":"SUCCESS"}]}"#).is_none());
    }

    #[test]
    fn a_symbol_reads_in_both_ways_contracts_write_it() {
        let word = |n: u8| format!("{n:064x}");
        let usdt = format!("{}{}{:0<64}", word(32), word(4), hex::encode("USDT"));
        assert_eq!(text_of(&usdt).as_deref(), Some("USDT"));
        let short = format!("{:0<64}", hex::encode("WIN"));
        assert_eq!(text_of(&short).as_deref(), Some("WIN"));
        // Longer than what follows, no text, no hex: nothing.
        let too_long = format!("{}{}{:0<64}", word(32), word(40), hex::encode("USDT"));
        for bad in [too_long.as_str(), &word(0), "", "xyz"] {
            assert_eq!(text_of(bad), None, "{bad}");
        }
    }
}
