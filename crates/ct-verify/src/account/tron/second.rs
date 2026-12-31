//! What only another company's node adds to the checks (ADR-0179): refusals told from answers, what a
//! wallet holds now and held at a block, and TronGrid's whole list of a token to compare it with.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Cursor, Move, TransferKind, TronNode, bad, check_address, u128_of};
use crate::account::facts::{LifeRow, hex_u128};
use ct_providers::{ProviderError, Result};

/// The waits before asking again where a node says it was asked too fast.
const WAITS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];

/// The wait for a machine of a public node to have the newest blocks: five of them.
pub(super) const BEHIND: Duration = Duration::from_secs(15);

/// Another company's node.
#[derive(Debug, Clone, Copy)]
pub(super) struct Second {
    /// It keeps what contracts paid out in a transaction.
    pub(super) internal: bool,
    /// It answers what an account held at a past block. A node that does not may answer 0 for every
    /// account without saying so (ZAN, 2026-12-31): never asked.
    past_balances: bool,
}

pub(super) const ALCHEMY: Second = Second {
    internal: true,
    past_balances: true,
};
pub(super) const ZAN: Second = Second {
    internal: false,
    past_balances: false,
};

/// What went wrong, where an answer that came as any other (HTTP 200) says so.
fn error_in(source: &str, v: &Value) -> Option<ProviderError> {
    let e = ["error", "Error"].iter().find_map(|k| v.get(k))?;
    let text = match e {
        Value::String(s) => s.clone(),
        other => other["message"]
            .as_str()
            .unwrap_or("an error without words")
            .to_string(),
    };
    let lower = text.to_lowercase();
    let slow_down = lower.contains("limit") || lower.contains("too fast") || lower.contains("many");
    Some(if slow_down {
        ProviderError::RateLimited(source.to_string())
    } else {
        bad(source, text.chars().take(200).collect::<String>())
    })
}

impl TronNode {
    /// What a request to a second node answers, asked again after a wait where it says "slower".
    pub(super) async fn asked_again(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        let url = format!("{}{path}", self.base);
        let mut waits = WAITS.iter();
        loop {
            let text = match body {
                None => self.transport.get_text(&self.name, &url).await?,
                Some(b) => {
                    let b = b.to_string();
                    self.transport.post_json_text(&self.name, &url, &b).await?
                }
            };
            let v: Value =
                serde_json::from_str(&text).map_err(|e| bad(&self.name, format!("{path}: {e}")))?;
            match error_in(&self.name, &v) {
                None => return Ok(v),
                Some(e @ ProviderError::RateLimited(_)) => match waits.next() {
                    Some(w) => tokio::time::sleep(*w).await,
                    None => return Err(e),
                },
                Some(e) => return Err(e),
            }
        }
    }

    /// A second node may lack what another keeps (ZAN's first days of June 2018): that it shows
    /// nothing never says there is no such transaction.
    pub(super) fn not_held(&self, hash: &str) -> ProviderError {
        ProviderError::NotHeld {
            source_name: self.name.clone(),
            detail: format!("{hash}: not among the transactions this node holds"),
        }
    }

    /// The TRX of `address` at the end of block `block`, by the node's own record of that block.
    pub(super) async fn trx_at(&self, address: &str, block: u64) -> Result<u128> {
        if !self.second.is_some_and(|s| s.past_balances) {
            return Err(ProviderError::Unsupported(format!(
                "{}: balances",
                self.name
            )));
        }
        check_address(address)?;
        let header = self
            .get(&format!("/wallet/getblock?id_or_num={block}&detail=false"))
            .await?;
        let id = header["blockID"]
            .as_str()
            .filter(|h| h.len() == 64 && h.starts_with(&format!("{block:016x}")))
            .ok_or_else(|| bad(&self.name, format!("block {block}: no id")))?;
        let asked = json!({
            "account_identifier": { "address": address },
            "block_identifier": { "hash": id, "number": block },
            "visible": true,
        });
        let v = self
            .asked_again("/wallet/getaccountbalance", Some(&asked))
            .await?;
        // It names the block the balance last changed in, up to the one asked for.
        if v["block_identifier"]["number"]
            .as_u64()
            .is_none_or(|n| n > block)
        {
            return Err(bad(&self.name, format!("no balance at block {block}")));
        }
        // A zero is left out, as every zero of a node's answers.
        match &v["balance"] {
            Value::Null => Ok(0),
            b => u128_of(b).ok_or_else(|| bad(&self.name, "a balance that is no number")),
        }
    }

    /// What `token`'s contract says `address` holds now, by the newest block that is final.
    pub(super) async fn token_now(&self, address: &str, token: &str) -> Result<u128> {
        if self.second.is_none() {
            return Err(ProviderError::Unsupported(format!(
                "{}: token balances",
                self.name
            )));
        }
        check_address(token)?;
        let body = bs58::decode(check_address(address)?)
            .with_check(Some(0x41))
            .into_vec()
            .map_err(|_| ProviderError::InvalidInput(format!("not a Tron address: {address}")))?;
        let asked = json!({
            "owner_address": address,
            "contract_address": token,
            "function_selector": "balanceOf(address)",
            "parameter": format!("{:0>64}", hex::encode(&body[1..])),
            "visible": true,
        });
        let v = self
            .asked_again("/walletsolidity/triggerconstantcontract", Some(&asked))
            .await?;
        // A call that failed can still carry 32 bytes, which are no balance.
        let ran = v["result"]["result"] == json!(true)
            && v["transaction"]["ret"][0]["ret"]
                .as_str()
                .is_none_or(|r| r == "SUCESS" || r == "SUCCESS");
        if !ran {
            return Err(bad(&self.name, format!("{token}: balanceOf failed")));
        }
        v["constant_result"][0]
            .as_str()
            .filter(|w| w.len() == 64)
            .and_then(hex_u128)
            .ok_or_else(|| bad(&self.name, format!("{token} does not say what it holds")))
    }

    /// Every transfer of `token` from or to `address` TronGrid lists, newest first; `None` where it
    /// lists more than `most`.
    pub(super) async fn token_rows(
        &self,
        address: &str,
        token: &str,
        most: usize,
    ) -> Result<Option<Vec<LifeRow>>> {
        if !self.lists {
            return Err(ProviderError::Unsupported(format!(
                "{}: lists of transfers",
                self.name
            )));
        }
        check_address(address)?;
        check_address(token)?;
        let list = format!("transactions/trc20?contract_address={token}&");
        let (mut at, mut out) = (Cursor::Start, Vec::new());
        while !matches!(at, Cursor::End) {
            let end = (u64::MAX, NO_END_MS);
            for r in self.next_page(address, &list, end, &mut at).await? {
                if r["type"].as_str() != Some("Transfer") {
                    continue;
                }
                let text = |k: &str| r[k].as_str().map(str::to_string);
                let row = (|| {
                    (r["token_info"]["address"].as_str()? == token).then_some(())?;
                    let (from, to) = (text("from")?, text("to")?);
                    (from == address || to == address).then_some(())?;
                    Some(LifeRow {
                        tx_hash: text("transaction_id")?,
                        time: r["block_timestamp"].as_u64()? / 1000,
                        m: Move {
                            kind: TransferKind::Token,
                            from,
                            to,
                            token: Some(token.to_string()),
                            amount: u128_of(&r["value"])?,
                        },
                    })
                })();
                out.push(row.ok_or_else(|| {
                    bad(
                        &self.name,
                        format!("{address}: a listed transfer not readable"),
                    )
                })?);
            }
            if out.len() > most {
                return Ok(None);
            }
        }
        Ok(Some(out))
    }
}

/// A time after every block's (the year 2100): a list without an end.
const NO_END_MS: u64 = 4_102_444_800_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_that_reads_like_an_answer_is_an_error() {
        let of = |s: &str| error_in("node", &serde_json::from_str(s).unwrap());
        let slow = of(r#"{"error":"cu limit exceeded; Request too fast per second."}"#);
        assert!(matches!(slow, Some(ProviderError::RateLimited(_))));
        let other = of(r#"{"Error":"class org.tron.core.exception.X : no"}"#);
        assert!(matches!(other, Some(ProviderError::BadResponse { .. })));
        let coded = of(r#"{"error":{"code":-1,"message":"TRON_MAINNET is not enabled"}}"#);
        assert!(coded.is_some_and(|e| e.to_string().contains("not enabled")));
        assert!(of("{}").is_none());
    }

    /// Answers in the order given, whatever is asked.
    struct Said(std::sync::Mutex<Vec<&'static str>>);

    #[async_trait::async_trait]
    impl ct_providers::Transport for Said {
        async fn get_text(&self, _: &str, _: &str) -> Result<String> {
            Ok(self.0.lock().unwrap().remove(0).to_string())
        }
        async fn post_json_text(&self, h: &str, url: &str, _: &str) -> Result<String> {
            self.get_text(h, url).await
        }
    }

    /// "Too fast" in a block's place is waited out, and so is a machine that lacks the newest block.
    #[tokio::test(start_paused = true)]
    async fn a_block_is_asked_for_again_where_the_node_was_busy_or_behind() {
        let block = r#"{"block_header":{"raw_data":{"number":7,"timestamp":9000}}}"#;
        let slow = r#"{"error":"cu limit exceeded"}"#;
        let time = |said: Vec<&'static str>| async move {
            let said = std::sync::Arc::new(Said(said.into()));
            TronNode::zan(said).block_time_ms(7).await
        };
        assert_eq!(time(vec![slow, "{}", block]).await.unwrap(), 9000);
        assert!(time(vec!["{}", "{}"]).await.is_err());
    }

    /// A token payment is read from the one answer that holds its events; one without a clear
    /// result, or of another transaction, is not.
    #[tokio::test]
    async fn a_token_payment_takes_one_question() {
        let hash = "ab".repeat(32);
        let word = |b: &str| format!("{}{}", "0".repeat(24), b.repeat(20));
        let answer = |id: &str, receipt: &str| -> &'static str {
            let topics = [super::super::TRANSFER_TOPIC, &word("11"), &word("22")];
            let v = json!({
                "id": id, "blockNumber": 7, "blockTimeStamp": 9000, "fee": 5,
                "receipt": serde_json::from_str::<Value>(receipt).unwrap(),
                "log": [{ "address": "33".repeat(20), "topics": topics, "data": format!("{:064x}", 30) }],
            });
            v.to_string().leak()
        };
        let node = |said: Vec<&'static str>| {
            TronNode::zan(std::sync::Arc::new(Said(std::sync::Mutex::new(said))))
        };
        use crate::account::facts::FactSource;
        let good = node(vec![answer(&hash, r#"{"result":"SUCCESS"}"#)]);
        let f = good.token_tx(&hash, None).await.unwrap().unwrap();
        assert_eq!((f.block_height, f.time, f.moves.len()), (7, Some(9), 1));
        assert_eq!(
            (f.moves[0].amount, f.from, f.sees.native),
            (30, None, false)
        );
        // Read whole: the next answer asked for is the transaction's own, here not held.
        let unclear = node(vec![answer(&hash, "{}"), "{}"]);
        let e = unclear.token_tx(&hash, None).await.unwrap_err();
        assert!(matches!(e, ProviderError::NotHeld { .. }), "{e}");
        let other = node(vec![answer(&"cd".repeat(32), r#"{"result":"SUCCESS"}"#)]);
        assert!(other.token_tx(&hash, None).await.is_err());
    }

    /// The 32 bytes of a call that failed are no balance: the same ones are where it ran.
    #[tokio::test]
    async fn a_failed_call_gives_no_balance() {
        let answer = |ret: Value| -> &'static str {
            let v = json!({
                "result": { "result": true }, "transaction": { "ret": [ret] },
                "constant_result": ["0".repeat(64)],
            });
            v.to_string().leak()
        };
        let node = |said| TronNode::zan(std::sync::Arc::new(Said(std::sync::Mutex::new(said))));
        let (a, usdt) = (
            "TBqMnLpeUFNMtHvxRXfWnmejTUHGVjtQia",
            "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
        );
        let ran = node(vec![answer(json!({}))]);
        assert_eq!(ran.token_now(a, usdt).await.unwrap(), 0);
        let failed = node(vec![answer(json!({ "ret": "FAILED" }))]);
        assert!(failed.token_now(a, usdt).await.is_err());
    }
}
