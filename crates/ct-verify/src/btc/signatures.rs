//! What a trace says about an input's signatures, read again from the transaction's bytes:
//! the kind of its first one (the change card compares it, TRACING.md §3.5) and whether one
//! leaves the other inputs open (a purchase, not one wallet's spend). Written apart from the
//! reader's own parser.
//!
//! The transaction id covers a signature in the input script. One in the witness is only what
//! the source of the bytes says, as the size of a transaction is.

use ct_core::{SignatureKind, TxHabits, TxInput};

use super::raw::{RawInput, RawTx};

/// An ECDSA signature: the length of its first number.
fn ecdsa(item: &[u8]) -> Option<u8> {
    match item {
        [0x30, len, 0x02, r, .., _covers]
            if item.len() >= 9 && item.len() <= 73 && *len as usize + 3 == item.len() =>
        {
            Some(*r)
        }
        _ => None,
    }
}

/// The data an input script puts on the stack, in order.
fn pushed(mut s: &[u8]) -> Vec<&[u8]> {
    let mut items = Vec::new();
    while let Some((&op, rest)) = s.split_first() {
        let (len, rest) = match (op, rest) {
            (0x01..=0x4b, _) => (op as usize, rest),
            (0x4c, [n, rest @ ..]) => (*n as usize, rest),
            (0x4d, [a, b, rest @ ..]) => (*a as usize + 256 * *b as usize, rest),
            _ => {
                s = rest;
                continue;
            }
        };
        let (item, after) = rest.split_at(len.min(rest.len()));
        if len > 0 {
            items.push(item);
        }
        s = after;
    }
    items
}

/// The kind of the input's first signature, and whether one covers its own input only.
fn read(input: &RawInput, taproot: bool) -> (SignatureKind, bool) {
    let in_script = pushed(&input.script_sig);
    let witness: Vec<&[u8]> = input.witness.iter().map(Vec::as_slice).collect();
    let first = in_script
        .iter()
        .chain(&witness)
        .find_map(|item| ecdsa(item));
    let kind = match first {
        Some(33) => SignatureKind::DerLong,
        Some(_) => SignatureKind::Der,
        None => SignatureKind::Other,
    };
    let open = |item: &&[u8]| item.last().is_some_and(|covers| *covers >= 0x80);
    let by_ecdsa = |items: &[&[u8]]| items.iter().any(|i| ecdsa(i).is_some() && open(i));
    let in_witness = if taproot {
        // Without the annex and, where a script was run, the script and its control block.
        let mut items = &witness[..];
        if let [rest @ .., [0x50, ..]] = items
            && !rest.is_empty()
        {
            items = rest;
        }
        if let [rest @ .., _, _] = items {
            items = rest;
        }
        items.iter().any(|i| i.len() == 65 && open(i))
    } else {
        by_ecdsa(&witness)
    };
    (kind, by_ecdsa(&in_script) || in_witness)
}

/// Where what the trace says of input `k`'s signatures is not what its bytes hold; nothing for
/// what an older recording does not say. `taproot`: whether the output it spends is one.
pub fn differences(k: usize, said: &TxInput, input: &RawInput, taproot: bool) -> Vec<String> {
    let (kind, alone) = read(input, taproot);
    let mut wrong = Vec::new();
    if said.signature.is_some_and(|s| s != kind) {
        wrong.push(format!("input {k}: a first signature of another kind"));
    }
    if said.signed_alone.is_some_and(|s| s != alone) {
        wrong.push(format!(
            "input {k}: another answer to what its signature covers"
        ));
    }
    wrong
}

/// Where what the trace says of how a transaction was put together is not what its bytes hold.
pub fn other_habits(said: &TxHabits, raw: &RawTx) -> Vec<String> {
    let mut wrong = Vec::new();
    if said.version != raw.version {
        wrong.push(format!("version {} (chain: {})", said.version, raw.version));
    }
    if said.locktime != raw.locktime {
        let (said, chain) = (said.locktime, raw.locktime);
        wrong.push(format!("locktime {said} (chain: {chain})"));
    }
    if said.inputs.len() != raw.inputs.len() {
        let (said, chain) = (said.inputs.len(), raw.inputs.len());
        wrong.push(format!("{said} inputs (chain: {chain})"));
    }
    for (k, ((sequence, signature), input)) in said.inputs.iter().zip(&raw.inputs).enumerate() {
        if *sequence != input.sequence {
            let chain = input.sequence;
            wrong.push(format!("input {k}: sequence {sequence} (chain: {chain})"));
        }
        // Which kind the first signature is does not depend on the output spent.
        if signature.is_some_and(|s| s != read(input, false).0) {
            wrong.push(format!("input {k}: a first signature of another kind"));
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A signature whose first number has `r` bytes, covering `covers`.
    fn der(r: usize, covers: u8) -> Vec<u8> {
        let mut v = vec![0x30, (r + 36) as u8, 0x02, r as u8];
        v.extend(vec![0x11; r]);
        v.extend([0x02, 32]);
        v.extend([0x22; 32]);
        v.push(covers);
        v
    }

    fn input(script_sig: Vec<u8>, witness: Vec<Vec<u8>>) -> RawInput {
        RawInput {
            prev_txid: "00".repeat(32),
            prev_vout: 0,
            script_sig,
            sequence: 0,
            witness,
        }
    }

    fn push(item: &[u8]) -> Vec<u8> {
        [&[item.len() as u8], item].concat()
    }

    #[test]
    fn signatures_are_read_from_the_script_and_the_witness() {
        use SignatureKind::*;
        let key = vec![0x02; 33];
        let of = |script, witness, taproot| read(&input(script, witness), taproot);
        assert_eq!(of(push(&der(32, 1)), vec![], false), (Der, false));
        assert_eq!(of(push(&der(33, 1)), vec![], false), (DerLong, false));
        assert_eq!(of(push(&der(31, 0x81)), vec![], false), (Der, true));
        // Several signatures, after the empty item: the first says the kind, any one is open.
        let multi = [vec![0], push(&der(32, 1)), push(&der(33, 0x83))].concat();
        assert_eq!(of(multi, vec![], false), (Der, true));
        let v0 = vec![der(33, 0x82), key.clone()];
        assert_eq!(of(vec![], v0, false), (DerLong, true));
        // A longer push, and one cut short.
        let long = [vec![0x4c, 71], der(32, 1)].concat();
        assert_eq!(of(long, vec![], false), (Der, false));
        assert_eq!(of(vec![0x4b, 0x30], vec![], false), (Other, false));
        assert_eq!(of(vec![0x4d, 0x01], vec![], false), (Other, false));
    }

    #[test]
    fn a_taproot_script_control_block_or_annex_is_no_signature() {
        let of = |witness| read(&input(vec![], witness), true);
        let schnorr = |covers: u8| [vec![9; 64], vec![covers]].concat();
        let kind = SignatureKind::Other;
        assert_eq!(of(vec![vec![9; 64]]), (kind, false));
        assert_eq!(of(vec![schnorr(1)]), (kind, false));
        assert_eq!(of(vec![schnorr(0x83)]), (kind, true));
        assert_eq!(of(vec![schnorr(0x83), vec![0x50, 1]]), (kind, true));
        // A script and a control block of 65 bytes ending high.
        let script = vec![vec![9; 64], schnorr(0xac), schnorr(0xc0)];
        assert_eq!(of(script), (kind, false));
        let script = vec![schnorr(0x81), vec![0xac], schnorr(0xc0)];
        assert_eq!(of(script), (kind, true));
    }

    #[test]
    fn a_wrong_claim_is_said_and_a_missing_one_is_not() {
        let raw = input(push(&der(33, 1)), vec![]);
        let mut said: TxInput = serde_json::from_value(serde_json::json!({
            "prev_txid": null, "prev_vout": 0, "address": null, "value": 0, "script_type": null,
            "is_coinbase": false, "sequence": 0
        }))
        .unwrap();
        let faults = |said: &TxInput| differences(0, said, &raw, false).len();
        assert_eq!(faults(&said), 0);
        said.signature = Some(SignatureKind::DerLong);
        said.signed_alone = Some(false);
        assert_eq!(faults(&said), 0);
        said.signature = Some(SignatureKind::Der);
        assert_eq!(faults(&said), 1);
        said.signed_alone = Some(true);
        assert_eq!(faults(&said), 2);
    }

    #[test]
    fn each_wrong_habit_is_said_alone() {
        let raw = RawTx {
            txid: "00".repeat(32),
            version: 2,
            inputs: vec![
                input(push(&der(33, 1)), vec![]),
                input(vec![], vec![der(32, 1), vec![0x02; 33]]),
            ],
            outputs: vec![],
            locktime: 700_000,
            weight: 0,
        };
        let right = TxHabits {
            block: None,
            version: 2,
            locktime: 700_000,
            inputs: vec![
                (0, Some(SignatureKind::DerLong)),
                (0, Some(SignatureKind::Der)),
            ],
        };
        assert_eq!(other_habits(&right, &raw), Vec::<String>::new());
        // What an older recording does not say is not wrong.
        let mut said = right.clone();
        said.inputs[1].1 = None;
        assert_eq!(other_habits(&said, &raw), Vec::<String>::new());
        type Change = fn(&mut TxHabits);
        let cases: [(&str, Change); 5] = [
            ("version 1 (chain: 2)", |h| h.version = 1),
            ("locktime 0 (chain: 700000)", |h| h.locktime = 0),
            ("1 inputs (chain: 2)", |h| {
                h.inputs.pop();
            }),
            ("input 1: sequence 5 (chain: 0)", |h| h.inputs[1].0 = 5),
            ("input 0: a first signature of another kind", |h| {
                h.inputs[0].1 = Some(SignatureKind::Der)
            }),
        ];
        for (what, change) in cases {
            let mut said = right.clone();
            change(&mut said);
            assert_eq!(other_habits(&said, &raw), [what]);
        }
    }
}
