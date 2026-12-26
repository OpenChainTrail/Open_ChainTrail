//! Whether a payment divides its money by a round share (TRACING.md §3.2, ADR-0144): 85% to one
//! output and the rest, less the fee, to the other.
//!
//! Change is what is left over after a payment, so its share of the coins spent is any number. A
//! payment that hands out a round share to the millionth was made to divide the money, and then
//! neither part need be the sender's. The shape alone does not say so of a stranger's payment (it
//! would be read into chance): it is only asked where a label says the money spent is a crime's.

use ct_core::UtxoTx;

use super::spendable_outputs;

/// A share is one of these steps: 5%, 10% … 95%.
pub const SPLIT_STEP_PERCENT: u64 = 5;
/// An output's value is a round share of the coins spent when it is at most this many
/// millionths of them away from it.
pub const SPLIT_TOLERANCE_MILLIONTHS: u64 = 1;
/// An output that is a multiple of this (sats) is a round amount, which explains itself.
pub const SPLIT_ROUND_SATS: u64 = 100_000;

/// The two shares in percent, larger first, where one of exactly two outputs is a round share of
/// all the coins spent and neither is a round amount.
pub fn round_split(tx: &UtxoTx) -> Option<[u8; 2]> {
    let outputs: Vec<u64> = spendable_outputs(tx).map(|o| o.value).collect();
    let [a, b] = outputs[..] else { return None };
    if [a, b].iter().any(|v| v % SPLIT_ROUND_SATS == 0) {
        return None;
    }
    let spent: u128 = tx.inputs.iter().map(|i| u128::from(i.value)).sum();
    let tolerance = spent * u128::from(SPLIT_TOLERANCE_MILLIONTHS);
    let share = |v: u64| {
        (1..100 / SPLIT_STEP_PERCENT)
            .map(|k| k * SPLIT_STEP_PERCENT)
            .find(|p| {
                (u128::from(v) * 1_000_000).abs_diff(spent * u128::from(*p) * 10_000) <= tolerance
            })
    };
    let p = share(a).or_else(|| share(b))? as u8;
    Some([p.max(100 - p), p.min(100 - p)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::btc::fixtures::tx;

    #[test]
    fn a_ransom_divided_by_a_round_share_is_seen() {
        // The Colonial Pipeline ransom's first payment on.
        let path = "../ct-trace/tests/golden/colonial-pipeline-2021.json";
        let golden: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let id = "0677781a5079eae8e5cbd5e6d9dcc5c02da45351a3638b85c88e5e3ecdc105a7";
        let t: UtxoTx = serde_json::from_value(golden["txs"][id].clone()).unwrap();
        assert_eq!(round_split(&t), Some([85, 15]));
        // A little beside it, or a round amount, is any payment with its change.
        let mut off = t.clone();
        off.outputs[0].value += 200_000;
        assert_eq!(round_split(&off), None);
        let mut round = t;
        round.outputs[1].value = 1_125_000_000;
        assert_eq!(round_split(&round), None);
    }

    #[test]
    fn known_change_is_not() {
        for name in [
            "change_address_reuse",
            "change_multi_input",
            "change_round_only",
            "change_type_and_round",
            "change_type_only",
        ] {
            assert_eq!(round_split(&tx(name)), None, "{name}");
        }
    }
}
