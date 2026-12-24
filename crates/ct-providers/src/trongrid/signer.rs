//! Which key signed a Tron transaction (ADR-0121). A Tron account can hand its signing rights to
//! another key, so the key is read from the signature itself: it is recovered from the signature
//! over the transaction's id, and the id is made again from the signed bytes first. Which right was
//! used, and what for, is read from those bytes too: the account lists leave the right out.

use ct_core::{Address, SignedTx};
use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sha3::Keccak256;

/// Contracts that move funds or call a contract. A right used for anything else, as to lend out
/// energy or bandwidth, is what a rental service is given: it says nothing of who holds the funds.
/// By their numbers in the chain's own format: `TransferContract`, `TransferAssetContract`,
/// `TriggerSmartContract`.
const FUNDS: [u64; 3] = [1, 2, 31];

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "txID")]
    tx_id: String,
    block_timestamp: u64,
    #[serde(default)]
    signature: Vec<String>,
    raw_data_hex: String,
    raw_data: Raw,
}

#[derive(Deserialize)]
struct Raw {
    contract: Vec<Contract>,
}

#[derive(Deserialize)]
struct Contract {
    parameter: Parameter,
}

#[derive(Deserialize)]
struct Parameter {
    value: Value,
}

#[derive(Deserialize)]
struct Value {
    owner_address: String,
}

/// The transaction of a list row and the key behind it, where `account` sent it and the
/// signature says something of who holds the account. A row that does not read is left out: a
/// sign is missed, never made up.
pub(super) fn signed_by(account: &Address, row: serde_json::Value) -> Option<SignedTx> {
    let row: Row = serde_json::from_value(row).ok()?;
    let ([contract], [signature]) = (row.raw_data.contract.as_slice(), row.signature.as_slice())
    else {
        return None;
    };
    let owner = Address::tron_from_hex(&contract.parameter.value.owner_address).ok()?;
    let raw = hex::decode(&row.raw_data_hex).ok()?;
    let id = Sha256::digest(&raw);
    if owner != *account || hex::encode(id) != row.tx_id.to_ascii_lowercase() {
        return None;
    }
    let (kind, right) = used(&raw)?;
    if right != OWNER && !FUNDS.contains(&kind) {
        return None;
    }
    Some(SignedTx {
        time: row.block_timestamp / 1000,
        tx_hash: row.tx_id.to_ascii_lowercase(),
        key: key_address(&id, &hex::decode(signature).ok()?)?,
    })
}

/// The owner's right: what a contract that names none was signed with.
const OWNER: u64 = 0;

/// The kind of the one contract in a transaction's signed bytes and the right it was signed with
/// (fields 1 and 5 of field 11).
fn used(raw: &[u8]) -> Option<(u64, u64)> {
    let mut contracts = fields(raw)?.into_iter().filter(|(n, _)| *n == 11);
    let (Some((_, Field::Bytes(contract))), None) = (contracts.next(), contracts.next()) else {
        return None;
    };
    let (mut kind, mut right) = (0, OWNER);
    for field in fields(contract)? {
        match field {
            (1, Field::Number(n)) => kind = n,
            (5, Field::Number(n)) => right = n,
            _ => {}
        }
    }
    Some((kind, right))
}

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The numbered fields of a protocol-buffer message; none where it does not read to its end.
fn fields(mut rest: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    fn number(rest: &mut &[u8]) -> Option<u64> {
        let mut out = 0u64;
        for shift in (0..64).step_by(7) {
            let (byte, after) = rest.split_first()?;
            *rest = after;
            out |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(out);
            }
        }
        None
    }
    let mut out = Vec::new();
    while !rest.is_empty() {
        let tag = number(&mut rest)?;
        let value = match tag & 7 {
            0 => Field::Number(number(&mut rest)?),
            2 => {
                let length = usize::try_from(number(&mut rest)?).ok()?;
                let (bytes, after) = rest.split_at_checked(length)?;
                rest = after;
                Field::Bytes(bytes)
            }
            _ => return None,
        };
        out.push((tag >> 3, value));
    }
    Some(out)
}

/// The address of the key that made `signature` (r, s and the recovery byte) over `id`.
fn key_address(id: &[u8], signature: &[u8]) -> Option<Address> {
    let (rs, [v]) = signature.split_at_checked(64)? else {
        return None;
    };
    let v = if *v >= 27 { v - 27 } else { *v };
    let (rs, v) = (Signature::from_slice(rs).ok()?, RecoveryId::from_byte(v)?);
    let key = VerifyingKey::recover_from_prehash(id, &rs, v).ok()?;
    let point = key.to_sec1_point(false);
    let hash = <Keccak256 as sha3::Digest>::digest(&point.as_bytes()[1..]);
    Address::tron_from_hex(&hex::encode(&hash[12..])).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// Real rows of an address's list, those it sent.
    fn rows() -> Vec<(Address, Value)> {
        let text = include_str!("../../tests/fixtures/trongrid/trx_history-000.json");
        let page: Value = serde_json::from_str(text).unwrap();
        page["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["signature"][0].is_string())
            .map(|r| {
                let owner = &r["raw_data"]["contract"][0]["parameter"]["value"]["owner_address"];
                let owner = Address::tron_from_hex(owner.as_str().unwrap()).unwrap();
                (owner, r.clone())
            })
            .collect()
    }

    #[test]
    fn the_key_of_a_real_transaction_is_its_senders() {
        let rows = rows();
        assert!(rows.len() > 20, "{}", rows.len());
        for (owner, row) in &rows {
            let s = signed_by(owner, row.clone()).unwrap();
            assert_eq!(s.key, *owner, "{}", s.tx_hash);
            assert_eq!(s.tx_hash, row["txID"]);
        }
        // Not this account's transaction.
        let other = rows.iter().find(|(o, _)| *o != rows[0].0).unwrap();
        assert_eq!(signed_by(&other.0, rows[0].1.clone()), None);
    }

    #[test]
    fn what_says_nothing_of_the_funds_or_does_not_fit_is_left_out() {
        let (owner, row) = rows().swap_remove(0);
        let with = |change: &dyn Fn(&mut Value)| {
            let mut r = row.clone();
            change(&mut r);
            signed_by(&owner, r)
        };
        assert!(with(&|_| ()).is_some());
        // The recovery byte in its other form is the same key.
        let sig = row["signature"][0].as_str().unwrap();
        let v = u8::from_str_radix(&sig[128..], 16).unwrap();
        let moved = format!("{}{:02x}", &sig[..128], v + 27);
        assert_eq!(with(&|r| r["signature"] = json!([moved])), with(&|_| ()));
        // Signed by two; signed bytes of another transaction; no signature that reads.
        assert_eq!(with(&|r| r["signature"] = json!([sig, sig])), None);
        assert_eq!(with(&|r| r["raw_data_hex"] = json!("00")), None);
        assert_eq!(with(&|r| r["signature"] = json!(["00"])), None);
    }

    #[test]
    fn the_right_used_is_read_from_the_signed_bytes() {
        let (_, row) = rows().swap_remove(0);
        let raw = hex::decode(row["raw_data_hex"].as_str().unwrap()).unwrap();
        assert_eq!(used(&raw), Some((1, OWNER)));
        // Energy lent (contract 57) with a right handed out, a payment with it, and two contracts.
        let contract = |kind: u8, right: u8| [&[0x5a, 4, 8, kind, 0x28, right][..]].concat();
        assert_eq!(used(&contract(57, 2)), Some((57, 2)));
        assert_eq!(used(&contract(1, 2)), Some((1, 2)));
        assert_eq!(used(&[contract(1, 2), contract(1, 2)].concat()), None);
        assert_eq!(used(&[0x5a, 9, 8]), None);
        assert_eq!(used(&[0xff; 12]), None);
    }
}
