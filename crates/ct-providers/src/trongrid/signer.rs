//! Which key signed a Tron transaction (ADR-0121). A Tron account can hand its signing rights to
//! another key, so the key is read from the signature itself: it is recovered from the signature
//! over the transaction's id, and the id is made again from the signed bytes first. Which right was
//! used, and what for, is read from those bytes too: the account lists leave the right out, of
//! the bytes as well, so it is put back and the id says whether that is what was signed.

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
    if owner != *account {
        return None;
    }
    let id = hex::decode(&row.tx_id).ok()?;
    let raw = as_signed(hex::decode(&row.raw_data_hex).ok()?, &id)?;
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

/// The rights an account can hand out: a witness's (1) and up to eight others (2 to 9).
const HANDED_OUT: std::ops::RangeInclusive<u8> = 1..=9;

/// The bytes that were signed: `raw`, or `raw` with the right the list left out, whichever has
/// this transaction's id. None where neither has.
fn as_signed(raw: Vec<u8>, id: &[u8]) -> Option<Vec<u8>> {
    let has_id = |bytes: &[u8]| Sha256::digest(bytes)[..] == *id;
    if has_id(&raw) {
        return Some(raw);
    }
    HANDED_OUT
        .filter_map(|right| with_right(&raw, right))
        .find(|bytes| has_id(bytes))
}

/// `raw` with `right` named at the end of its contract, where the chain's format writes it.
fn with_right(raw: &[u8], right: u8) -> Option<Vec<u8>> {
    fn number(out: &mut Vec<u8>, mut n: u64) {
        while n >= 0x80 {
            out.push(n as u8 | 0x80);
            n >>= 7;
        }
        out.push(n as u8);
    }
    let mut out = Vec::with_capacity(raw.len() + 4);
    for (tag, value) in fields(raw)? {
        match value {
            Field::Number(n) => {
                number(&mut out, tag << 3);
                number(&mut out, n);
            }
            Field::Bytes(bytes) => {
                let named: &[u8] = if tag == 11 { &[5 << 3, right] } else { &[] };
                number(&mut out, tag << 3 | 2);
                number(&mut out, (bytes.len() + named.len()) as u64);
                out.extend_from_slice(bytes);
                out.extend_from_slice(named);
            }
        }
    }
    Some(out)
}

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
    fn a_right_the_list_left_out_is_put_back() {
        use k256::ecdsa::SigningKey;
        let (owner, row) = rows().swap_remove(0);
        let raw = hex::decode(row["raw_data_hex"].as_str().unwrap()).unwrap();
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        // The row as the list gives it: the id and signature of the bytes with the right, the
        // bytes without it.
        let listed = |signed: &[u8]| {
            let id = Sha256::digest(signed);
            let (rs, v) = key.sign_prehash_recoverable(&id);
            let mut r = row.clone();
            r["txID"] = json!(hex::encode(id));
            r["signature"] = json!([format!("{}{:02x}", hex::encode(rs.to_bytes()), v.to_byte())]);
            signed_by(&owner, r)
        };
        let own = listed(&raw).unwrap().key;
        assert_ne!(own, owner);
        for right in [1, 2, 3, 9] {
            let signed = with_right(&raw, right).unwrap();
            assert_eq!(signed.len(), raw.len() + 2);
            assert_eq!(used(&signed), Some((1, u64::from(right))));
            assert_eq!(listed(&signed).unwrap().key, own);
        }
        // Bytes that differ in anything else are not this transaction's.
        assert_eq!(listed(&with_right(&raw, 10).unwrap()), None);
    }

    #[test]
    fn a_signature_in_its_other_form_is_the_same_key() {
        // Either s or its negative signs, and the chain takes both.
        let (owner, row) = rows().swap_remove(0);
        let sig = hex::decode(row["signature"][0].as_str().unwrap()).unwrap();
        let rs = Signature::from_slice(&sig[..64]).unwrap();
        let other = Signature::from_scalars(rs.r(), -*rs.s()).unwrap();
        let mut r = row.clone();
        r["signature"] = json!([format!(
            "{}{:02x}",
            hex::encode(other.to_bytes()),
            (sig[64] % 27) ^ 1
        )]);
        assert_eq!(signed_by(&owner, r), signed_by(&owner, row));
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
