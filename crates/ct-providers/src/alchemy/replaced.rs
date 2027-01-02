//! Rows from blocks the network replaced (ADR-0029).
//!
//! Alchemy's Transfers API can keep rows it indexed from a block that a reorganization later
//! replaced. Seen 2026-12-09: block 26,022,196 was first a block of the 00:05:23 slot, then the
//! block of the 00:05:35 slot; for transaction `0xb508ead…`, which both held, the API lists its
//! WETH transfer twice (log 831, in the receipt, with 00:05:35; log 1526, which the receipt
//! does not have, with 00:05:23) and its own row with 00:05:23. A token history read from it
//! counts the transfer twice.
//!
//! Such a copy contradicts the other rows (two times for one transaction or one block) or a
//! receipt already read (its logs carry the block's time). Only then is the block read from the
//! chain: its header gives its time and the transactions it holds. In it:
//! - a row with the block's time stays;
//! - a copy of a transaction's own row (its ether value is the transaction's, whatever block
//!   held it) stays, with the block's time;
//! - a copy of a token transfer stays only if the transaction's receipt has that log (same
//!   token, sender, recipient and amount), with the block's time; then every token transfer
//!   of the address the receipt records must be listed;
//! - a copy of an internal transfer is an error: what the calls moved in the block that stayed
//!   is in no receipt, so it is not known;
//! - a transaction's own row in a block that does not hold it is dropped where the same
//!   transaction's own row in a block that does is listed too (seen 2026-12-25: held by a
//!   replaced block 26,692,002, then by 26,692,046); any other row of a transaction the block
//!   does not hold is an error: where it went is not listed.
//!
//! A copy that contradicts nothing (a lone row without logs) is not found here; "Verify facts"
//! finds its time (ADR-0015).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ct_core::Address;
use serde_json::{Value, json};

use super::{Alchemy, Cat, Row};
use crate::error::Result;
use crate::evm::{self, hex_u64};

impl Alchemy {
    /// `rows` (from and to `address`) with copies from replaced blocks settled (see the
    /// module). `receipts`: receipts already read, by hash; those it reads are added.
    pub(super) async fn settle(
        &self,
        rows: Vec<Row>,
        address: &Address,
        receipts: &mut HashMap<String, Value>,
    ) -> Result<Vec<Row>> {
        let suspect = suspect_blocks(&rows, receipts);
        if suspect.is_empty() {
            return Ok(rows);
        }
        let calls: Vec<(&str, Value)> = suspect
            .iter()
            .map(|b| ("eth_getBlockByNumber", json!([format!("0x{b:x}"), false])))
            .collect();
        let answers = self.batch(&calls).await?;
        // Each block as the chain has it: its time and the transactions it holds.
        let mut blocks: HashMap<u64, (u64, BTreeSet<String>)> = HashMap::new();
        for (b, v) in suspect.iter().zip(answers) {
            if hex_u64(&v["number"]) != Some(*b) {
                return Err(self.bad(format!("block {b}: answered with {}", v["number"])));
            }
            let time = hex_u64(&v["timestamp"])
                .ok_or_else(|| self.bad(format!("block {b}: time {}", v["timestamp"])))?;
            let txs = v["transactions"]
                .as_array()
                .ok_or_else(|| self.bad(format!("block {b}: no transactions")))?
                .iter()
                .map(|h| {
                    h.as_str()
                        .map(str::to_ascii_lowercase)
                        .ok_or_else(|| self.bad(format!("block {b}: transaction {h}")))
                })
                .collect::<Result<_>>()?;
            blocks.insert(*b, (time, txs));
        }
        // Transactions whose own row is listed in the block that holds them.
        let at_home: BTreeSet<String> = rows
            .iter()
            .filter(|r| r.cat == Cat::External)
            .filter(|r| blocks.get(&r.block).is_some_and(|b| b.1.contains(&r.hash)))
            .map(|r| r.hash.clone())
            .collect();
        let copy = |r: &Row| blocks.get(&r.block).is_some_and(|(t, _)| *t != r.time);
        let need: BTreeSet<String> = rows
            .iter()
            .filter(|r| r.cat == Cat::Erc20 && copy(r) && !receipts.contains_key(&r.hash))
            .map(|r| r.hash.clone())
            .collect();
        if !need.is_empty() {
            receipts.extend(self.receipts(&need).await?);
        }
        let mut out = Vec::with_capacity(rows.len());
        // Transactions a token copy was dropped from: the tokens it listed.
        let mut dropped: BTreeMap<String, BTreeSet<Address>> = BTreeMap::new();
        for mut r in rows {
            let Some((time, txs)) = blocks.get(&r.block) else {
                out.push(r);
                continue;
            };
            if !txs.contains(&r.hash) {
                if r.cat == Cat::External && at_home.contains(&r.hash) {
                    continue;
                }
                return Err(self.unavailable(format!(
                    "Alchemy lists transaction {} in block {}, which does not hold it: the row is from a block the network replaced, and where the transaction went is not listed",
                    r.hash, r.block
                )));
            }
            if r.time == *time {
                out.push(r);
                continue;
            }
            match r.cat {
                Cat::External => {
                    r.time = *time;
                    out.push(r);
                }
                Cat::Internal => {
                    return Err(self.unavailable(format!(
                        "Alchemy lists an internal transfer of transaction {} from a block the network replaced (block {} at time {}; the block that stayed is at {time}): what its calls moved in the block that stayed is not known",
                        r.hash, r.block, r.time
                    )));
                }
                Cat::Erc20 => {
                    let receipt = &receipts[&r.hash];
                    if hex_u64(&receipt["blockNumber"]) != Some(r.block) {
                        return Err(self.bad(format!(
                            "{}: in block {} by the block, {} by its receipt",
                            r.hash, r.block, receipt["blockNumber"]
                        )));
                    }
                    if in_receipt(self.chain_id(), &r, receipt) {
                        r.time = *time;
                        out.push(r);
                    } else if let Some(t) = r.token.clone() {
                        dropped.entry(r.hash.clone()).or_default().insert(t);
                    }
                }
            }
        }
        for (hash, tokens) in &dropped {
            let listed: BTreeSet<u32> = out
                .iter()
                .filter(|r| &r.hash == hash && r.cat == Cat::Erc20)
                .filter_map(|r| r.log_index)
                .collect();
            let logs = receipts[hash]["logs"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            for l in &logs {
                let Some(Ok((token, from, to, raw))) = evm::transfer_log(self.chain_id(), l) else {
                    continue;
                };
                if raw == 0 || !tokens.contains(&token) || (&from != address && &to != address) {
                    continue;
                }
                let index = hex_u64(&l["logIndex"]).and_then(|i| u32::try_from(i).ok());
                if !index.is_some_and(|i| listed.contains(&i)) {
                    return Err(self.unavailable(format!(
                        "the receipt of transaction {hash} records a transfer of {token} (log {}) that Alchemy lists only from a block the network replaced",
                        l["logIndex"]
                    )));
                }
            }
        }
        Ok(out)
    }
}

/// Blocks whose rows contradict each other or a receipt: two times in one block, two blocks or
/// times for one transaction, a receipt in another block or whose logs carry another time.
pub(super) fn suspect_blocks(rows: &[Row], receipts: &HashMap<String, Value>) -> BTreeSet<u64> {
    let mut by_block: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    let mut by_tx: BTreeMap<&str, BTreeSet<(u64, u64)>> = BTreeMap::new();
    for r in rows {
        by_block.entry(r.block).or_default().insert(r.time);
        by_tx
            .entry(r.hash.as_str())
            .or_default()
            .insert((r.block, r.time));
    }
    let mut out: BTreeSet<u64> = by_block
        .iter()
        .filter(|(_, times)| times.len() > 1)
        .map(|(b, _)| *b)
        .collect();
    for seen in by_tx.values().filter(|s| s.len() > 1) {
        out.extend(seen.iter().map(|(b, _)| *b));
    }
    for r in rows {
        let Some(receipt) = receipts.get(&r.hash) else {
            continue;
        };
        let time = receipt["logs"]
            .as_array()
            .and_then(|logs| logs.iter().find_map(|l| hex_u64(&l["blockTimestamp"])));
        if hex_u64(&receipt["blockNumber"]) != Some(r.block) || time.is_some_and(|t| t != r.time) {
            out.insert(r.block);
        }
    }
    out
}

/// Whether the receipt has the token row's transfer at its log index.
fn in_receipt(chain: ct_core::Chain, r: &Row, receipt: &Value) -> bool {
    let (Some(index), Some(raw), Some(token)) = (r.log_index, r.raw, &r.token) else {
        return false;
    };
    let Some(logs) = receipt["logs"].as_array() else {
        return false;
    };
    logs.iter()
        .filter(|l| hex_u64(&l["logIndex"]) == Some(u64::from(index)))
        .any(|l| {
            matches!(evm::transfer_log(chain, l), Some(Ok((t, f, to, v)))
                if &t == token && f == r.from && r.to.as_ref() == Some(&to) && v == raw)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use ct_core::{Address, Chain};
    use serde_json::{Value, json};

    use super::{Cat, Row, in_receipt, suspect_blocks};
    use crate::evm::TRANSFER_TOPIC;

    fn address(n: u8) -> Address {
        Address::parse(Chain::Ethereum, &format!("0x{n:040x}")).unwrap()
    }

    fn row(hash: &str, block: u64, time: u64) -> Row {
        Row {
            uid: format!("{hash}:token:1"),
            hash: hash.to_owned(),
            block,
            time,
            cat: Cat::Erc20,
            from: address(1),
            to: Some(address(2)),
            token: Some(address(3)),
            raw: Some(7),
            log_index: Some(1),
            path: Vec::new(),
        }
    }

    fn transfer_log(
        index: u64,
        token: &Address,
        from: &Address,
        to: &Address,
        amount: u128,
    ) -> Value {
        let topic_address = |a: &Address| format!("0x{:0>64}", &a.as_str()[2..]);
        json!({
            "address": token.as_str(),
            "topics": [
                TRANSFER_TOPIC,
                topic_address(from),
                topic_address(to),
            ],
            "data": format!("0x{amount:064x}"),
            "logIndex": format!("0x{index:x}"),
        })
    }

    #[test]
    fn suspect_blocks_only_marks_disagreements() {
        let none = HashMap::new();
        assert!(suspect_blocks(&[], &none).is_empty());

        let max = u64::MAX;
        let agreeing = vec![
            row("0xone", max, max),
            row("0xtwo", max, max),
            row("0xtwo", max, max),
        ];
        assert!(suspect_blocks(&agreeing, &none).is_empty());

        let two_times_in_block = vec![row("0xone", 10, 20), row("0xtwo", 10, 21)];
        assert_eq!(
            suspect_blocks(&two_times_in_block, &none),
            [10].into_iter().collect()
        );

        let same_payment_in_two_blocks = vec![row("0xone", 10, 20), row("0xone", 11, 20)];
        assert_eq!(
            suspect_blocks(&same_payment_in_two_blocks, &none),
            [10, 11].into_iter().collect()
        );

        let same_payment_at_two_times = vec![row("0xone", 10, 20), row("0xone", 10, 21)];
        assert_eq!(
            suspect_blocks(&same_payment_at_two_times, &none),
            [10].into_iter().collect()
        );
    }

    #[test]
    fn suspect_blocks_checks_receipt_block_and_log_times() {
        let payment = row("0xreceipt", 10, 20);
        let receipt_in_another_block =
            HashMap::from([("0xreceipt".to_owned(), json!({"blockNumber": "0xb"}))]);
        assert_eq!(
            suspect_blocks(&[payment], &receipt_in_another_block),
            [10].into_iter().collect()
        );

        let payment = row("0xreceipt", 10, 20);
        let receipt_without_block = HashMap::from([("0xreceipt".to_owned(), json!({"logs": []}))]);
        assert_eq!(
            suspect_blocks(&[payment], &receipt_without_block),
            [10].into_iter().collect()
        );

        let payment = row("0xreceipt", 10, 20);
        let receipt_with_another_log_time = HashMap::from([(
            "0xreceipt".to_owned(),
            json!({
                "blockNumber": "0xa",
                "logs": [
                    {},
                    {"blockTimestamp": "0x15"},
                ],
            }),
        )]);
        assert_eq!(
            suspect_blocks(&[payment], &receipt_with_another_log_time),
            [10].into_iter().collect()
        );

        let payment = row("0xreceipt", 10, 20);
        let receipt_without_log_times = HashMap::from([(
            "0xreceipt".to_owned(),
            json!({"blockNumber": "0xa", "logs": [{}, {}]}),
        )]);
        assert!(suspect_blocks(&[payment], &receipt_without_log_times).is_empty());

        let payment = row("0xreceipt", 10, 20);
        let receipt_without_logs =
            HashMap::from([("0xreceipt".to_owned(), json!({"blockNumber": "0xa"}))]);
        assert!(suspect_blocks(&[payment], &receipt_without_logs).is_empty());
    }

    #[test]
    fn in_receipt_requires_the_same_transfer_at_the_row_index() {
        let token = address(3);
        let from = address(1);
        let to = address(2);
        let amount = u128::MAX;
        let payment = row("0xtransfer", 10, 20);
        let receipt = json!({
            "logs": [transfer_log(1, &token, &from, &to, amount)],
        });
        let mut matching_row = payment;
        matching_row.raw = Some(amount);
        assert!(in_receipt(Chain::Ethereum, &matching_row, &receipt));

        let mut different_index = row("0xtransfer", 10, 20);
        different_index.raw = Some(amount);
        different_index.log_index = Some(2);
        assert!(!in_receipt(Chain::Ethereum, &different_index, &receipt));

        let mut different_token = row("0xtransfer", 10, 20);
        different_token.raw = Some(amount);
        different_token.token = Some(address(4));
        assert!(!in_receipt(Chain::Ethereum, &different_token, &receipt));

        let mut different_sender = row("0xtransfer", 10, 20);
        different_sender.raw = Some(amount);
        different_sender.from = address(4);
        assert!(!in_receipt(Chain::Ethereum, &different_sender, &receipt));

        let mut different_recipient = row("0xtransfer", 10, 20);
        different_recipient.raw = Some(amount);
        different_recipient.to = Some(address(4));
        assert!(!in_receipt(Chain::Ethereum, &different_recipient, &receipt));

        let mut different_amount = row("0xtransfer", 10, 20);
        different_amount.raw = Some(amount - 1);
        assert!(!in_receipt(Chain::Ethereum, &different_amount, &receipt));

        let mut no_index = row("0xtransfer", 10, 20);
        no_index.raw = Some(amount);
        no_index.log_index = None;
        assert!(!in_receipt(Chain::Ethereum, &no_index, &receipt));

        let mut no_amount = row("0xtransfer", 10, 20);
        no_amount.raw = None;
        assert!(!in_receipt(Chain::Ethereum, &no_amount, &receipt));

        let mut no_token = row("0xtransfer", 10, 20);
        no_token.raw = Some(amount);
        no_token.token = None;
        assert!(!in_receipt(Chain::Ethereum, &no_token, &receipt));

        assert!(!in_receipt(
            Chain::Ethereum,
            &matching_row,
            &json!({"logs": []})
        ));
        assert!(!in_receipt(Chain::Ethereum, &matching_row, &json!({})));
    }
}
