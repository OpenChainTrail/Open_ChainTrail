//! Where a withdrawal from a rollup was finalized on Ethereum (ADR-0027), found by what
//! Ethereum's portal or outbox knows it by (`ct_core::WithdrawalRef`), never by amount or
//! time.
//!
//! The portal's `finalizedWithdrawals(hash)` (OP Stack) and the outbox's `isSpent(position)`
//! (Arbitrum) turn true in the block that finalizes the withdrawal and stay true: the block is
//! found by bisecting historic calls (about 25), then that block's own event of the
//! finalization (one block of `eth_getLogs`, which the free plan allows) names the
//! transaction. What reached the recipient is read from that transaction's receipt:
//! - OP Stack, straight from the message passer: the portal's `WithdrawalFinalized(hash,
//!   success)`; on success the portal's call paid the target.
//! - OP Stack, through the standard bridge: between the portal's previous finalization in the
//!   transaction and this one, Ethereum's messenger relays the message (`RelayedMessage`
//!   under the message's hash) and Ethereum's standard bridge records the payment
//!   (`ETHBridgeFinalized` of the same sender, recipient and amount); `FailedRelayedMessage`
//!   instead leaves the ether in the messenger until the message is replayed.
//! - Arbitrum: after the outbox's `OutBoxTransactionExecuted` of the position and before its
//!   next, the bridge's `BridgeCallTriggered` pays the destination (the outbox reverts the
//!   whole execution when that call fails).

use ct_core::{
    Address, ArrivalOutcome, Asset, BridgeArrival, BridgeDeposit, BridgeProtocol, Chain,
    WithdrawalRef,
};
use serde_json::{Value, json};

use super::Alchemy;
use super::arrivals::{ETH_BRIDGE_FINALIZED, FAILED_RELAYED_MESSAGE};
use crate::Result;
use crate::bridges::{ARB_ONE_BRIDGE, OP_PORTALS};
use crate::evm::{hex_str_u128, hex_u64};
use crate::withdrawals::{ARB_ONE_OUTBOX, OP_L1};

/// OP Stack portal: `finalizedWithdrawals(bytes32)`.
const FINALIZED_WITHDRAWALS: &str = "0xa14238e7";
/// OP Stack portal: `WithdrawalFinalized(bytes32 indexed withdrawalHash, bool success)`.
pub(crate) const WITHDRAWAL_FINALIZED: &str =
    "0xdb5c7652857aa163daadd670e116628fb42e869d8ac4251ef8971d9e5727df1b";
/// OP Stack messengers: `RelayedMessage(bytes32 indexed msgHash)`.
pub(crate) const RELAYED_MESSAGE: &str =
    "0x4641df4a962071e12719d8c8c8e5ac7fc4d97b927346a3d7a335b1f7517e133c";
/// Arbitrum outbox: `isSpent(uint256)`.
const IS_SPENT: &str = "0x5a129efe";
/// Arbitrum outbox: `OutBoxTransactionExecuted(address indexed to, address indexed l2Sender,
/// uint256 indexed zero, uint256 transactionIndex)`.
pub(crate) const OUTBOX_EXECUTED: &str =
    "0x20af7f3bbfe38132b8900ae295cd9c8d1914be7052d061a511f3f728dab18964";
/// Arbitrum bridge: `BridgeCallTriggered(address indexed outbox, address indexed to, uint256
/// value, bytes data)`.
pub(crate) const BRIDGE_CALL_TRIGGERED: &str =
    "0x2d9d115ef3e4a606d698913b1eae831a3cdfe20d9a83d48007b0526749c3d466";

fn lower(v: &Value) -> Option<String> {
    v.as_str().map(str::to_ascii_lowercase)
}

fn topics(l: &Value) -> Vec<String> {
    l["topics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(lower)
        .collect()
}

/// The address in a 32-byte word, lowercase `0x` hex.
fn word_hex(w: &str) -> Option<String> {
    let h = w.strip_prefix("0x")?;
    // ASCII first: a multi-byte character across the cut would panic the slice.
    (h.len() == 64 && h.is_ascii() && h[..24].bytes().all(|b| b == b'0'))
        .then(|| format!("0x{}", &h[24..]))
}

fn data_word(l: &Value, i: usize) -> Option<String> {
    let d = l["data"].as_str()?.strip_prefix("0x")?;
    d.get(i * 64..i * 64 + 64)
        .map(|w| format!("0x{}", w.to_ascii_lowercase()))
}

fn log_index(l: &Value) -> Option<u32> {
    hex_u64(&l["logIndex"]).and_then(|i| u32::try_from(i).ok())
}

/// How Ethereum knows a withdrawal: the contract, the call that says whether it is finalized,
/// and the protocol's wait before it can be.
struct Lookup<'a> {
    w: &'a WithdrawalRef,
    call: String,
    wait: &'static str,
}

impl Alchemy {
    /// Whether `l.w` is finalized as of `block`. Before the contract existed, the call answers
    /// nothing (`0x`): not finalized.
    async fn finalized_at(&self, l: &Lookup<'_>, block: u64) -> Result<bool> {
        let v = self
            .call(
                "eth_call",
                json!([{"to": l.w.contract, "data": l.call}, format!("0x{block:x}")]),
            )
            .await?;
        let s = v
            .as_str()
            .ok_or_else(|| self.bad(format!("eth_call at {block}: {v}")))?;
        let h = s
            .strip_prefix("0x")
            .ok_or_else(|| self.bad(format!("eth_call at {block}: {s}")))?;
        if h.is_empty() {
            return Ok(false);
        }
        match hex_str_u128(s) {
            Some(0) => Ok(false),
            Some(1) if h.len() == 64 => Ok(true),
            _ => Err(self.bad(format!("eth_call at {block}: {s} is not a boolean"))),
        }
    }

    /// Where withdrawal `d` was finalized on Ethereum and what it paid (ADR-0027). `Ok(Unknown)`
    /// when it is not finalized (yet).
    pub async fn finalization(&self, d: &BridgeDeposit) -> Result<ArrivalOutcome> {
        let Some(w) = &d.withdrawal else {
            return Err(self.bad("not a withdrawal"));
        };
        let lookup = self.lookup_of(d, w)?;
        let tip = self.call("eth_blockNumber", json!([])).await?;
        let tip = hex_u64(&tip).ok_or_else(|| self.bad(format!("block number {tip}")))?;
        if !self.finalized_at(&lookup, tip).await? {
            return Ok(ArrivalOutcome::Unknown {
                reason: format!(
                    "not finalized on Ethereum as of block {tip} ({}); read again later",
                    lookup.wait
                ),
            });
        }
        let block = self.first_finalized(&lookup, tip).await?;
        let event = &self.finalization_event(d, w, block).await?;
        let tx_hash = lower(&event["transactionHash"])
            .filter(|h| h.len() == 66)
            .ok_or_else(|| self.bad(format!("block {block}: event without a transaction")))?;
        let event_index =
            log_index(event).ok_or_else(|| self.bad(format!("{tx_hash}: log index")))?;
        let (receipt, time) = self.finalizing_receipt(&tx_hash, block).await?;
        let logs: Vec<&Value> = receipt["logs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l["removed"].as_bool() != Some(true))
            .collect();
        let recipient = Address::parse(Chain::Ethereum, &d.recipient)
            .map_err(|e| self.bad(format!("recipient {}: {e}", d.recipient)))?;
        let found = Finalized {
            d,
            w,
            tx_hash,
            block,
            time,
            event_index,
            recipient,
            logs,
        };
        match d.protocol {
            BridgeProtocol::Arbitrum => Ok(found.paid_by_the_outbox()),
            _ => self.paid_by_the_portal(&found, event),
        }
    }

    /// Where a withdrawal's finalization is read: its portal or outbox, one this app knows.
    fn lookup_of<'w>(&self, d: &BridgeDeposit, w: &'w WithdrawalRef) -> Result<Lookup<'w>> {
        let chain = self.net.chain;
        if w.chain != chain || chain != Chain::Ethereum {
            return Err(self.bad(format!(
                "the withdrawal is finalized on {}, not {}",
                w.chain.display_name(),
                chain.display_name()
            )));
        }
        let id = w.id.strip_prefix("0x").filter(|h| h.len() == 64);
        let id = id.ok_or_else(|| self.bad(format!("withdrawal id {}", w.id)))?;
        Ok(match d.protocol {
            BridgeProtocol::OpStack if OP_PORTALS.iter().any(|(p, _)| *p == w.contract) => Lookup {
                w,
                call: format!("{FINALIZED_WITHDRAWALS}{id}"),
                wait: "OP Stack withdrawals can be finalized 7 days after they are proven on Ethereum, and many never are",
            },
            BridgeProtocol::Arbitrum if w.contract == ARB_ONE_OUTBOX => Lookup {
                w,
                call: format!("{IS_SPENT}{id}"),
                wait: "Arbitrum withdrawals can be executed about 7 days after them, and some never are",
            },
            _ => {
                return Err(self.bad(format!(
                    "{} is not a portal or outbox this app reads",
                    w.contract
                )));
            }
        })
    }

    /// The first block in which it is finalized, given that it is at `tip`.
    async fn first_finalized(&self, lookup: &Lookup<'_>, tip: u64) -> Result<u64> {
        let (mut lo, mut hi) = (0u64, tip);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.finalized_at(lookup, mid).await? {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Ok(lo)
    }

    /// The one event of `block` that finalizes the withdrawal.
    async fn finalization_event(
        &self,
        d: &BridgeDeposit,
        w: &WithdrawalRef,
        block: u64,
    ) -> Result<Value> {
        let mut filter_topics = vec![json!(match d.protocol {
            BridgeProtocol::Arbitrum => OUTBOX_EXECUTED,
            _ => WITHDRAWAL_FINALIZED,
        })];
        if d.protocol == BridgeProtocol::OpStack {
            filter_topics.push(json!(w.id));
        }
        let logs = self
            .call(
                "eth_getLogs",
                json!([{
                    "fromBlock": format!("0x{block:x}"),
                    "toBlock": format!("0x{block:x}"),
                    "address": w.contract,
                    "topics": filter_topics,
                }]),
            )
            .await?;
        let events: Vec<&Value> = logs
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l["removed"].as_bool() != Some(true))
            .filter(|l| {
                let t = topics(l);
                match d.protocol {
                    BridgeProtocol::Arbitrum => {
                        t.len() == 4
                            && t[0] == OUTBOX_EXECUTED
                            && data_word(l, 0).as_deref() == Some(w.id.as_str())
                    }
                    _ => t.len() == 2 && t[0] == WITHDRAWAL_FINALIZED && t[1] == w.id,
                }
            })
            .collect();
        let [event] = events.as_slice() else {
            return Err(self.bad(format!(
                "block {block} finalizes withdrawal {} but holds {} events of it",
                w.id,
                events.len()
            )));
        };
        Ok((*event).clone())
    }

    /// The receipt of the transaction that finalized it, successful and of `block`, and the
    /// block's time.
    async fn finalizing_receipt(&self, tx_hash: &str, block: u64) -> Result<(Value, u64)> {
        let mut both = self
            .batch(&[
                ("eth_getTransactionReceipt", json!([tx_hash])),
                (
                    "eth_getBlockByNumber",
                    json!([format!("0x{block:x}"), false]),
                ),
            ])
            .await?;
        let b = both.pop().unwrap_or_default();
        let receipt = both.pop().unwrap_or_default();
        if hex_u64(&receipt["blockNumber"]) != Some(block)
            || receipt["blockHash"] != b["hash"]
            || receipt["status"].as_str() != Some("0x1")
        {
            return Err(self.bad(format!(
                "{tx_hash}: not a successful transaction of block {block}"
            )));
        }
        let time = hex_u64(&b["timestamp"])
            .ok_or_else(|| self.bad(format!("block {block}: time {}", b["timestamp"])))?;
        Ok((receipt, time))
    }

    /// What an OP Stack portal's finalization paid: by itself, or by the messenger's message to
    /// the standard bridge between the portal's previous finalization and this one.
    fn paid_by_the_portal(&self, found: &Finalized<'_>, event: &Value) -> Result<ArrivalOutcome> {
        let Finalized {
            d,
            w,
            tx_hash,
            event_index,
            logs,
            ..
        } = found;
        let event_index = *event_index;
        let success = data_word(event, 0)
            .as_deref()
            .and_then(hex_str_u128)
            .ok_or_else(|| self.bad(format!("{tx_hash}: finalization without success")))?;
        let Some(message) = &w.message else {
            // Straight from the message passer: the portal paid the target itself.
            return Ok(if success == 1 {
                found.arrived(event_index)
            } else {
                found.not_delivered(
                    "the portal's call to the recipient failed: the ether stayed in the portal (a failed withdrawal is not replayed)".into(),
                )
            });
        };
        let rollup = OP_PORTALS
            .iter()
            .find(|(p, _)| *p == w.contract)
            .map(|(_, c)| *c);
        let Some((_, messenger, bridge)) = OP_L1.iter().find(|(c, _, _)| Some(*c) == rollup) else {
            return Err(self.bad(format!("{}: no Ethereum messenger known", w.contract)));
        };
        // Between the portal's previous finalization in this transaction and this one.
        let previous = logs
            .iter()
            .filter(|l| {
                from(l) == w.contract
                    && topics(l).first().map(String::as_str) == Some(WITHDRAWAL_FINALIZED)
            })
            .filter_map(|l| log_index(l))
            .filter(|i| *i < event_index)
            .max();
        let window: Vec<&&Value> = logs
            .iter()
            .filter(|l| {
                let i = log_index(l).unwrap_or(u32::MAX);
                i < event_index && previous.is_none_or(|p| i > p)
            })
            .collect();
        let by_messenger = |sig: &str| {
            window.iter().any(|l| {
                let t = topics(l);
                from(l) == *messenger && t.len() == 2 && t[0] == sig && t[1] == *message
            })
        };
        if by_messenger(FAILED_RELAYED_MESSAGE) {
            return Ok(found.not_delivered(
                "Ethereum's messenger could not deliver the bridge's message: the ether waits in it until the message is replayed".into(),
            ));
        }
        if !by_messenger(RELAYED_MESSAGE) {
            return Ok(found.unknown("does not relay its message"));
        }
        let paid: Vec<u32> = window
            .iter()
            .filter(|l| {
                let t = topics(l);
                from(l) == *bridge
                    && t.len() == 3
                    && t[0] == ETH_BRIDGE_FINALIZED
                    && d.depositor.as_ref().is_some_and(|a| {
                        word_hex(&t[1]).as_deref() == Some(&a.as_str().to_ascii_lowercase())
                    })
                    && word_hex(&t[2]).as_deref() == Some(d.recipient.as_str())
                    && data_word(l, 0).as_deref().and_then(hex_str_u128) == Some(d.amount)
            })
            .filter_map(|l| log_index(l))
            .collect();
        Ok(match paid.as_slice() {
            [i] => found.arrived(*i),
            _ => found
                .unknown("Ethereum's standard bridge records no single payment of this withdrawal"),
        })
    }
}

/// The contract that emitted a log, in small letters.
fn from(l: &Value) -> String {
    lower(&l["address"]).unwrap_or_default()
}

/// The transaction that finalized a withdrawal, as read from its receipt and block.
struct Finalized<'a> {
    d: &'a BridgeDeposit,
    w: &'a WithdrawalRef,
    tx_hash: String,
    block: u64,
    time: u64,
    /// Of the event that finalizes it.
    event_index: u32,
    recipient: Address,
    logs: Vec<&'a Value>,
}

impl Finalized<'_> {
    fn arrived(&self, index: u32) -> ArrivalOutcome {
        ArrivalOutcome::Arrived(BridgeArrival {
            chain: Chain::Ethereum,
            tx_hash: self.tx_hash.clone(),
            block_height: self.block,
            time: self.time,
            recipient: self.recipient.clone(),
            asset: Asset::native(Chain::Ethereum),
            amount: self.d.amount,
            event_index: Some(index),
            withdrawal: Some(Box::new(self.w.clone())),
            cctp: None,
        })
    }

    fn not_delivered(&self, reason: String) -> ArrivalOutcome {
        ArrivalOutcome::NotDelivered {
            chain: Chain::Ethereum,
            tx_hash: self.tx_hash.clone(),
            reason,
        }
    }

    fn unknown(&self, what: &str) -> ArrivalOutcome {
        let tx_hash = &self.tx_hash;
        ArrivalOutcome::Unknown {
            reason: format!("Ethereum's transaction {tx_hash} finalizes the withdrawal but {what}"),
        }
    }

    /// What Arbitrum's outbox paid: the bridge's one call after this execution that pays the
    /// withdrawal's recipient and amount.
    fn paid_by_the_outbox(&self) -> ArrivalOutcome {
        let Finalized {
            d,
            event_index,
            logs,
            ..
        } = self;
        let event_index = *event_index;
        // The bridge's call after this execution, before the outbox's next.
        let next = logs
            .iter()
            .filter(|l| {
                from(l) == ARB_ONE_OUTBOX
                    && topics(l).first().map(String::as_str) == Some(OUTBOX_EXECUTED)
            })
            .filter_map(|l| log_index(l))
            .filter(|i| *i > event_index)
            .min()
            .unwrap_or(u32::MAX);
        let calls: Vec<u32> = logs
            .iter()
            .filter(|l| {
                let t = topics(l);
                let i = log_index(l).unwrap_or(0);
                from(l) == ARB_ONE_BRIDGE
                    && i > event_index
                    && i < next
                    && t.len() == 3
                    && t[0] == BRIDGE_CALL_TRIGGERED
                    && word_hex(&t[1]).as_deref() == Some(ARB_ONE_OUTBOX)
            })
            .filter_map(|l| {
                let t = topics(l);
                let paid = word_hex(&t[2]).as_deref() == Some(d.recipient.as_str())
                    && data_word(l, 0).as_deref().and_then(hex_str_u128) == Some(d.amount);
                if paid { log_index(l) } else { None }
            })
            .collect();
        match calls.as_slice() {
            [i] => self.arrived(*i),
            _ => {
                self.unknown("its bridge call does not pay this withdrawal's recipient and amount")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha3::{Digest, Keccak256};

    #[test]
    fn a_word_is_an_address_only_with_12_zero_high_bytes() {
        let tail = "5e903981f9c8fce6c2c48214e3c8056de91c291b";
        assert_eq!(
            word_hex(&format!("0x{}{tail}", "0".repeat(24))),
            Some(format!("0x{tail}"))
        );
        for high in ["100000000000000000000000", "000000000000000000000001"] {
            assert_eq!(word_hex(&format!("0x{high}{tail}")), None);
        }
        assert_eq!(word_hex(&format!("0x{}{tail}", "0".repeat(23))), None);
        assert_eq!(word_hex(tail), None);
        // 64 bytes with a two-byte character across byte 24: refused, no panic.
        assert_eq!(word_hex(&format!("0x0{}0", "é".repeat(31))), None);
    }

    #[test]
    fn topics_and_selectors_are_the_signatures() {
        let k = |s: &str| format!("0x{}", hex::encode(Keccak256::digest(s.as_bytes())));
        for (topic, sig) in [
            (WITHDRAWAL_FINALIZED, "WithdrawalFinalized(bytes32,bool)"),
            (RELAYED_MESSAGE, "RelayedMessage(bytes32)"),
            (
                OUTBOX_EXECUTED,
                "OutBoxTransactionExecuted(address,address,uint256,uint256)",
            ),
            (
                BRIDGE_CALL_TRIGGERED,
                "BridgeCallTriggered(address,address,uint256,bytes)",
            ),
        ] {
            assert_eq!(topic, k(sig), "{sig}");
        }
        assert_eq!(
            FINALIZED_WITHDRAWALS,
            &k("finalizedWithdrawals(bytes32)")[..10]
        );
        assert_eq!(IS_SPENT, &k("isSpent(uint256)")[..10]);
    }

    #[test]
    fn data_word_reads_each_requested_word_and_rejects_a_short_answer() {
        let first = "A".repeat(64);
        let second = "B".repeat(64);
        let third = "C".repeat(64);
        let data = json!({
            "data": format!("0x{first}{second}{third}"),
        });

        assert_eq!(
            data_word(&data, 0),
            Some(format!("0x{}", first.to_ascii_lowercase()))
        );
        assert_eq!(
            data_word(&data, 1),
            Some(format!("0x{}", second.to_ascii_lowercase()))
        );
        assert_eq!(
            data_word(&data, 2),
            Some(format!("0x{}", third.to_ascii_lowercase()))
        );

        let too_short = json!({"data": format!("0x{first}{second}")});
        assert_eq!(data_word(&too_short, 2), None);
    }
}
