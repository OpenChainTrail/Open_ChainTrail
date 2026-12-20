//! Lightning channel closes (`docs/TRACING.md` §3.3, "Lightning channels").
//!
//! A channel is a 2-of-2 multisig output. While it is open, payments move off-chain, so the
//! balances its close pays out are not the coins that went in: tracing through a close is an
//! allocation, never a fact.

use ct_core::UtxoTx;
use serde::{Deserialize, Serialize};

use super::spendable_outputs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelClose {
    /// Both parties signed a closing transaction (at most two outputs).
    Mutual,
    /// One party broadcast its commitment transaction (obscured commitment number in the
    /// locktime and sequence).
    Force,
}

impl ChannelClose {
    pub fn describe(self) -> &'static str {
        match self {
            ChannelClose::Mutual => "likely Lightning channel close (mutual)",
            ChannelClose::Force => "likely Lightning channel close (force close)",
        }
    }
}

/// A witness script `2 <key> <key> 2 OP_CHECKMULTISIG`, as Esplora prints it.
fn is_two_of_two(asm: &str) -> bool {
    let t: Vec<&str> = asm.split_whitespace().collect();
    t.len() == 7
        && t[0] == "OP_PUSHNUM_2"
        && t[1] == "OP_PUSHBYTES_33"
        && t[3] == "OP_PUSHBYTES_33"
        && t[5] == "OP_PUSHNUM_2"
        && t[6] == "OP_CHECKMULTISIG"
}

/// Whether `tx` closes a Lightning channel: its one input spends a 2-of-2 multisig, and it
/// is a commitment transaction (BOLT 3 locktime/sequence markers) or pays at most two
/// outputs. Other 2-of-2 wallets exist, so callers treat this as likely, not certain.
pub fn channel_close(tx: &UtxoTx) -> Option<ChannelClose> {
    let [input] = tx.inputs.as_slice() else {
        return None;
    };
    if !is_two_of_two(input.witness_script.as_deref()?) {
        return None;
    }
    if tx.locktime >> 24 == 0x20 && input.sequence >> 24 == 0x80 {
        return Some(ChannelClose::Force);
    }
    (spendable_outputs(tx).count() <= 2).then_some(ChannelClose::Mutual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btc::fixtures;

    #[test]
    fn real_mutual_close() {
        // Channel 812449x1696x0 (raspinode / CoinGate), closed in 4f5e53ec….
        assert_eq!(
            channel_close(&fixtures::tx("lightning_mutual_close")),
            Some(ChannelClose::Mutual)
        );
        for name in [
            "batch_payout_156out",
            "change_type_and_round",
            "coinjoin_joinmarket",
        ] {
            assert_eq!(channel_close(&fixtures::tx(name)), None, "{name}");
        }
    }

    /// The real mutual close, changed by hand one thing at a time: each part of the rule is
    /// needed.
    #[test]
    fn only_a_single_two_of_two_input_closes_a_channel() {
        let real = fixtures::tx("lightning_mutual_close");
        let script = real.inputs[0].witness_script.clone().unwrap();
        let t: Vec<&str> = script.split_whitespace().collect();
        assert_eq!(t.len(), 7, "{script}");
        assert!(is_two_of_two(&script));
        // Every token of `2 <key> <key> 2 OP_CHECKMULTISIG` is checked.
        for (at, other) in [
            (0, "OP_PUSHNUM_1"),
            (1, "OP_PUSHBYTES_32"),
            (3, "OP_PUSHBYTES_65"),
            (5, "OP_PUSHNUM_3"),
            (6, "OP_CHECKSIG"),
        ] {
            let mut changed = t.clone();
            changed[at] = other;
            let asm = changed.join(" ");
            assert!(!is_two_of_two(&asm), "{asm}");
            let mut tx = real.clone();
            tx.inputs[0].witness_script = Some(asm);
            assert_eq!(channel_close(&tx), None);
        }
        // A 2-of-3, and a script that only starts like one.
        assert!(!is_two_of_two(&format!(
            "{} {} {}",
            t[..5].join(" "),
            t[1],
            t[2]
        )));
        assert!(!is_two_of_two(&t[..6].join(" ")));
        assert!(!is_two_of_two(""));
        // No witness script, or a second input: not a close.
        let mut tx = real.clone();
        tx.inputs[0].witness_script = None;
        assert_eq!(channel_close(&tx), None);
        let mut tx = real.clone();
        tx.inputs.push(tx.inputs[0].clone());
        assert_eq!(channel_close(&tx), None);
    }

    /// A commitment transaction carries BOLT 3's markers in both the locktime's and the
    /// sequence's top byte, and may pay more than two outputs (HTLCs); without both markers
    /// only two outputs or fewer read as a close. Hand-made from the real mutual close.
    #[test]
    fn a_force_close_needs_both_markers() {
        let real = fixtures::tx("lightning_mutual_close");
        assert!(spendable_outputs(&real).count() <= 2);
        let mut many = real.clone();
        while spendable_outputs(&many).count() < 3 {
            let mut o = many.outputs[0].clone();
            o.index = many.outputs.len() as u32;
            many.outputs.push(o);
        }
        assert_eq!(channel_close(&many), None);
        let marked = |locktime: u32, sequence: u32| {
            let mut tx = many.clone();
            tx.locktime = locktime;
            tx.inputs[0].sequence = sequence;
            channel_close(&tx)
        };
        assert_eq!(marked(0x20ab_cdef, 0x80ab_cdef), Some(ChannelClose::Force));
        assert_eq!(marked(0x2000_0000, 0x8000_0000), Some(ChannelClose::Force));
        // One marker alone, or the marker in another byte: no close.
        assert_eq!(marked(0x20ab_cdef, 0xffff_fffd), None);
        assert_eq!(marked(0, 0x80ab_cdef), None);
        assert_eq!(marked(0x0000_0020, 0x0000_0080), None);
        assert_eq!(marked(0x21ab_cdef, 0x80ab_cdef), None);
        assert_eq!(marked(0x20ab_cdef, 0x81ab_cdef), None);
        // With two outputs the markers make it a force close, their lack a mutual one.
        let mut two = real.clone();
        two.locktime = 0x20ab_cdef;
        two.inputs[0].sequence = 0x80ab_cdef;
        assert_eq!(channel_close(&two), Some(ChannelClose::Force));
    }

    #[test]
    fn a_close_is_worded_as_likely() {
        assert_eq!(
            ChannelClose::Mutual.describe(),
            "likely Lightning channel close (mutual)"
        );
        assert_eq!(
            ChannelClose::Force.describe(),
            "likely Lightning channel close (force close)"
        );
    }
}
