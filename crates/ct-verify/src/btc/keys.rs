//! The public keys an input shows of the address it empties, read from the raw transaction and
//! proved against the address where the transaction's id does not cover them (ADR-0132): the id
//! leaves the witness out, so a key or a script that lies there counts only when it hashes to
//! what the spent output names.

use ripemd::Ripemd160;
use sha2::{Digest, Sha256};

use super::raw::RawInput;
use super::script::{self, Kind};

/// HASH160 as Bitcoin makes it: RIPEMD-160 of SHA-256.
fn hash160(bytes: &[u8]) -> [u8; 20] {
    <Ripemd160 as ripemd::Digest>::digest(Sha256::digest(bytes)).into()
}

/// The last piece of data a script pushes; empty when it pushes none or breaks off.
fn last_push(script: &[u8]) -> &[u8] {
    let mut rest = script;
    let mut last: &[u8] = &[];
    while let Some((&op, after)) = rest.split_first() {
        let (len, after) = match op {
            1..=75 => (usize::from(op), after),
            76 => match after.split_first() {
                Some((&n, after)) => (usize::from(n), after),
                None => return &[],
            },
            77 => match after {
                [a, b, after @ ..] => (usize::from(u16::from_le_bytes([*a, *b])), after),
                _ => return &[],
            },
            _ => (0, after),
        };
        let Some(data) = after.get(..len) else {
            return &[];
        };
        if len > 0 {
            last = data;
        }
        rest = &after[len..];
    }
    last
}

fn is_key(bytes: &[u8]) -> bool {
    match bytes.len() {
        33 => matches!(bytes[0], 2 | 3),
        65 => bytes[0] == 4,
        _ => false,
    }
}

/// The key in the witness of a single-key spend, where it hashes to `program`.
fn witness_key(witness: &[Vec<u8>], program: &[u8]) -> Result<Vec<String>, String> {
    match witness {
        [_, key] if hash160(key) == *program => Ok(if is_key(key) {
            vec![hex::encode(key)]
        } else {
            Vec::new()
        }),
        _ => Err("the key in its witness is not the address's".into()),
    }
}

/// The keys of a plain shared-signature script, in its order; none for another script.
fn shared(script: &[u8]) -> Vec<String> {
    if script::classify(script) != Kind::Multisig {
        return Vec::new();
    }
    // `m`, then each key behind its length, then `n` and the check: `classify` has seen that.
    let mut keys = Vec::new();
    let mut at = 1;
    while at < script.len() - 2 {
        let len = usize::from(script[at]);
        keys.push(&script[at + 1..at + 1 + len]);
        at += 1 + len;
    }
    if !keys.iter().all(|k| is_key(k)) {
        return Vec::new();
    }
    keys.into_iter().map(hex::encode).collect()
}

/// What the app keeps as `TxInput::keys` for this input, from the chain. `Err`: the witness
/// given does not fit the address, so nothing can be said by it.
pub(super) fn shown(prev_script: &[u8], input: &RawInput) -> Result<Vec<String>, String> {
    let given = last_push(&input.script_sig);
    match script::classify(prev_script) {
        Kind::P2pkh(_) if is_key(given) => Ok(vec![hex::encode(given)]),
        Kind::P2wpkh => witness_key(&input.witness, &prev_script[2..]),
        Kind::P2sh(_) => match script::classify(given) {
            Kind::P2wpkh => witness_key(&input.witness, &given[2..]),
            _ => Ok(shared(given)),
        },
        _ => Ok(Vec::new()),
    }
}

/// Whether the script a P2WSH spend (also one inside a P2SH address) runs is the one its
/// address names: SHA-256 of the witness's last item. `None` for another kind of spend.
pub(super) fn script_fits(prev_script: &[u8], input: &RawInput) -> Option<bool> {
    let inner = last_push(&input.script_sig);
    let program = match script::classify(prev_script) {
        Kind::P2wsh => &prev_script[2..],
        Kind::P2sh(_) if script::classify(inner) == Kind::P2wsh => &inner[2..],
        _ => return None,
    };
    let ws = input.witness.last()?;
    Some(Sha256::digest(ws)[..] == *program)
}
