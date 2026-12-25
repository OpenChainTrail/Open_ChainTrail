//! The public keys an input shows of the address it empties, read from the raw transaction and
//! proved against the address where the transaction's id does not cover them (ADR-0132): the id
//! leaves the witness out, so a key or a script that lies there counts only when it hashes to
//! what the spent output names.

use ct_core::ShownKeys;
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
fn witness_key(witness: &[Vec<u8>], program: &[u8]) -> Result<ShownKeys, String> {
    match witness {
        [_, key] if hash160(key) == *program => Ok(if is_key(key) {
            ShownKeys::one(hex::encode(key))
        } else {
            ShownKeys::default()
        }),
        _ => Err("the key in its witness is not the address's".into()),
    }
}

/// The keys of a plain shared-signature script, in its order; none for another script.
fn shared(script: &[u8]) -> ShownKeys {
    if script::classify(script) != Kind::Multisig {
        return ShownKeys::default();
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
        return ShownKeys::default();
    }
    ShownKeys {
        needs: usize::from(script[0] - 0x50),
        keys: keys.into_iter().map(hex::encode).collect(),
    }
}

/// What the app keeps as `TxInput::keys` for this input, from the chain. `Err`: the witness
/// given does not fit the address, so nothing can be said by it.
pub(super) fn shown(prev_script: &[u8], input: &RawInput) -> Result<ShownKeys, String> {
    let given = last_push(&input.script_sig);
    match script::classify(prev_script) {
        Kind::P2pkh(_) if is_key(given) => Ok(ShownKeys::one(hex::encode(given))),
        Kind::P2wpkh => witness_key(&input.witness, &prev_script[2..]),
        Kind::P2sh(_) => match script::classify(given) {
            Kind::P2wpkh => witness_key(&input.witness, &given[2..]),
            _ => Ok(shared(given)),
        },
        _ => Ok(ShownKeys::default()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btc::raw::{self, RawTx};

    /// What the app keeps for an input of a saved answer, from the words its source writes the
    /// scripts out in. A script in the witness is kept whole, apart from the keys.
    fn written(i: &serde_json::Value) -> ShownKeys {
        let words = |name: &str| -> Vec<String> {
            let text = i[name].as_str().unwrap_or_default();
            text.split(' ').map(str::to_string).collect()
        };
        let script = words("inner_redeemscript_asm");
        if script.last().is_some_and(|w| w == "OP_CHECKMULTISIG") {
            return ShownKeys {
                needs: script[0]["OP_PUSHNUM_".len()..].parse().unwrap(),
                keys: script.into_iter().filter(|w| w.len() >= 66).collect(),
            };
        }
        let in_witness = || i["witness"][1].as_str().unwrap().to_string();
        match i["prevout"]["scriptpubkey_type"].as_str().unwrap() {
            "p2pkh" => ShownKeys::one(words("scriptsig_asm").pop().unwrap()),
            "v0_p2wpkh" => ShownKeys::one(in_witness()),
            "p2sh" if script[0] == "OP_0" && script[1] == "OP_PUSHBYTES_20" => {
                ShownKeys::one(in_witness())
            }
            _ => ShownKeys::default(),
        }
    }

    /// A saved real transaction: the keys its source writes out for each input, what its raw
    /// bytes give, and the scripts of the outputs it spends. The bytes are put together from the saved answer; that they are
    /// the chain's is shown by the transaction's id.
    fn saved(name: &str) -> (Vec<ShownKeys>, RawTx, Vec<Vec<u8>>) {
        let path = format!(
            "{}/../ct-providers/tests/fixtures/esplora/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let json = std::fs::read_to_string(path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let bytes = |v: &serde_json::Value| hex::decode(v.as_str().unwrap_or_default()).unwrap();
        let int = |v: &serde_json::Value| v.as_u64().unwrap();
        let mut out = Vec::new();
        let size = |out: &mut Vec<u8>, n: usize| match u8::try_from(n) {
            Ok(n) if n < 0xfd => out.push(n),
            _ => {
                out.push(0xfd);
                out.extend_from_slice(&u16::try_from(n).unwrap().to_le_bytes());
            }
        };
        let data = |out: &mut Vec<u8>, b: &[u8]| {
            size(out, b.len());
            out.extend_from_slice(b);
        };
        // A version may be written as a negative number: the same four bytes.
        let four = |v: &serde_json::Value| {
            let n = v.as_i64().unwrap();
            i32::try_from(n).map_or_else(
                |_| u32::try_from(n).unwrap().to_le_bytes(),
                i32::to_le_bytes,
            )
        };
        out.extend_from_slice(&four(&v["version"]));
        let (vin, vout) = (v["vin"].as_array().unwrap(), v["vout"].as_array().unwrap());
        let signed_apart = vin.iter().any(|i| i["witness"].is_array());
        if signed_apart {
            out.extend_from_slice(&[0, 1]);
        }
        size(&mut out, vin.len());
        for i in vin {
            let mut prev = bytes(&i["txid"]);
            prev.reverse();
            out.extend_from_slice(&prev);
            out.extend_from_slice(&four(&i["vout"]));
            data(&mut out, &bytes(&i["scriptsig"]));
            out.extend_from_slice(&four(&i["sequence"]));
        }
        size(&mut out, vout.len());
        for o in vout {
            out.extend_from_slice(&int(&o["value"]).to_le_bytes());
            data(&mut out, &bytes(&o["scriptpubkey"]));
        }
        for i in vin.iter().filter(|_| signed_apart) {
            let items = i["witness"].as_array().cloned().unwrap_or_default();
            size(&mut out, items.len());
            for w in &items {
                data(&mut out, &bytes(w));
            }
        }
        out.extend_from_slice(&four(&v["locktime"]));
        let raw = raw::parse(&out).unwrap();
        assert_eq!(raw.txid, v["txid"].as_str().unwrap(), "{name}");
        let spent = vin
            .iter()
            .map(|i| bytes(&i["prevout"]["scriptpubkey"]))
            .collect();
        (vin.iter().map(written).collect(), raw, spent)
    }

    const SHARED: [&str; 5] = [
        "tx_shared_bitmex_36ab6548.json",
        "tx_shared_bitmex_2d07777e.json",
        "tx_shared_bitx_4cc9fd26.json",
        "tx_shared_roobet_d1d27402.json",
        "tx_shared_bitflyer_033bbbe2.json",
    ];

    #[test]
    fn the_checker_reads_the_keys_the_source_writes_out() {
        let (mut keys, mut scripts) = (0, 0);
        for name in SHARED
            .into_iter()
            .chain(["tx_segwit_taproot.json", "tx_two_party_c38aac99.json"])
        {
            let (written, raw, spent) = saved(name);
            for ((k, ri), po) in written.iter().zip(&raw.inputs).zip(&spent) {
                assert_eq!(shown(po, ri).as_ref(), Ok(k), "{name}");
                assert_ne!(script_fits(po, ri), Some(false), "{name}");
                keys += k.keys.len();
                scripts += usize::from(script_fits(po, ri).is_some());
            }
        }
        assert!(keys > 30 && scripts > 30, "{keys} {scripts}");
    }

    /// The witness is not covered by the transaction's id, so a source could give another: a
    /// key or a script that is not the address's is refused.
    #[test]
    fn a_key_or_script_put_in_the_witness_is_refused() {
        let (_, raw, spent) = saved("tx_shared_roobet_d1d27402.json");
        let mut other = raw.inputs[0].clone();
        other.witness = raw.inputs[1].witness.clone();
        assert_eq!(script_fits(&spent[0], &raw.inputs[0]), Some(true));
        assert_eq!(script_fits(&spent[0], &other), Some(false));

        let key = hex::decode(format!("02{}", "ab".repeat(32))).unwrap();
        let mut program = vec![0x00, 0x14];
        program.extend_from_slice(&hash160(&key));
        let mut input = raw.inputs[0].clone();
        input.script_sig = Vec::new();
        input.witness = vec![vec![0x30], key.clone()];
        assert_eq!(
            shown(&program, &input),
            Ok(ShownKeys::one(hex::encode(&key)))
        );
        input.witness[1][5] ^= 1;
        assert!(shown(&program, &input).is_err());
        input.witness.pop();
        assert!(shown(&program, &input).is_err());
    }
}
