//! Which of a payment's two outputs is its change, by a score card (`docs/TRACING.md` §3.5,
//! "The change link"): facts about each output add or take points, and only a clear lead of a
//! never-used address is an answer. The points were fitted on payments of April and May 2025
//! whose change later spending showed, then frozen and tested on other years (ADR-0120).

use ct_core::claim::MEDIUM_SCORE;
use ct_core::{Confidence, ScriptType, SignatureKind, TxHabits, UtxoTx};
use serde::{Deserialize, Serialize};

use super::change::ChangeGuess;

/// Points are tenths of a natural-log unit. Same script type as all inputs.
pub const CARD_SAME_TYPE: i32 = 6;
/// The value in sats ends in exactly three zeros.
pub const CARD_THREE_ZEROS: i32 = -34;
/// It ends in four zeros or more.
pub const CARD_FOUR_ZEROS: i32 = -46;
/// Two or more inputs, and the value is below the smallest of them.
pub const CARD_BELOW_SMALLEST: i32 = 33;
/// It is the last output.
pub const CARD_LAST: i32 = 8;
/// Its address was never paid and never spent before.
pub const CARD_NEW: i32 = 18;
/// It was spent by a transaction of another version.
pub const CARD_OTHER_VERSION: i32 = -33;
/// By one with another lock-time habit.
pub const CARD_OTHER_LOCK_TIME: i32 = -36;
/// By one with another sequence habit.
pub const CARD_OTHER_SEQUENCE: i32 = -21;
/// By one with another signature habit.
pub const CARD_OTHER_SIGNATURES: i32 = -28;
/// The answer leads by at least this: 99 to 1.
pub const CARD_MIN_LEAD: i32 = 46;
/// In a trace, a lead of at least this keeps a guess the payment's own signals already made.
pub const CARD_LEAN: i32 = 25;
/// "The block's height" as a lock time reaches this many blocks below it.
const LOCK_TIME_BELOW: u64 = 101;
/// So many signatures without a long one say that a wallet never makes one.
const SIGNATURES_FOR_HABIT: usize = 4;

/// What the spending transaction does differently from the payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Differs {
    pub version: bool,
    pub lock_time: bool,
    pub sequence: bool,
    pub signatures: bool,
}

/// The facts about one output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Facts {
    pub same_type: bool,
    pub zeros: u32,
    pub below_smallest: bool,
    pub last: bool,
    pub new: bool,
    /// `None` where it was not seen spent.
    pub spent: Option<Differs>,
}

impl Facts {
    pub fn points(&self) -> i32 {
        let on = |fact: bool, points: i32| if fact { points } else { 0 };
        let d = self.spent.unwrap_or_default();
        on(self.same_type, CARD_SAME_TYPE)
            + on(self.zeros == 3, CARD_THREE_ZEROS)
            + on(self.zeros >= 4, CARD_FOUR_ZEROS)
            + on(self.below_smallest, CARD_BELOW_SMALLEST)
            + on(self.last, CARD_LAST)
            + on(self.new, CARD_NEW)
            + on(d.version, CARD_OTHER_VERSION)
            + on(d.lock_time, CARD_OTHER_LOCK_TIME)
            + on(d.sequence, CARD_OTHER_SEQUENCE)
            + on(d.signatures, CARD_OTHER_SIGNATURES)
    }
}

/// Which of two outputs is the change: the one that leads clearly, at a never-used address.
pub fn decide(outputs: [Facts; 2]) -> Option<usize> {
    leader(outputs, CARD_MIN_LEAD)
}

/// The output that leads by at least `lead` points, if its address was never used before.
fn leader(outputs: [Facts; 2], lead: i32) -> Option<usize> {
    let ahead = outputs[1].points() - outputs[0].points();
    let best = usize::from(ahead > 0);
    (ahead.abs() >= lead && outputs[best].new).then_some(best)
}

/// The traces' change guess with the card beside it (ADR-0123); `card` is `None` where a fact
/// could not be read. An output the card names is the answer: Medium, or High where the rule on
/// the transaction alone says the same at High. Where the card is silent, that rule's answer is
/// used only if the card leans to it (Medium); otherwise it is Low, which no trace uses.
pub fn with_card(alone: Option<ChangeGuess>, card: Option<[Facts; 2]>) -> Option<ChangeGuess> {
    let Some(n) = card.and_then(decide).map(|n| n as u32) else {
        let leans = card.and_then(|c| leader(c, CARD_LEAN));
        return alone.map(|g| {
            let kept = leans.map(|n| n as u32) == Some(g.output);
            let most = [Confidence::Low, Confidence::Medium][usize::from(kept)];
            ChangeGuess {
                confidence: g.confidence.min(most),
                ..g
            }
        });
    };
    let mut evidence = vec![CARD_EVIDENCE.to_string()];
    let agrees = alone.filter(|g| g.output == n);
    let confidence = agrees
        .as_ref()
        .map_or(Confidence::Medium, |g| g.confidence.max(Confidence::Medium));
    let score = agrees.as_ref().map_or(MEDIUM_SCORE, |g| g.score);
    evidence.extend(agrees.into_iter().flat_map(|g| g.evidence));
    Some(ChangeGuess {
        output: n,
        score: score.max(MEDIUM_SCORE),
        confidence,
        evidence,
    })
}

/// What the card's answer rests on, in one line.
pub const CARD_EVIDENCE: &str = "an address never used before, and the payment's facts and what spent its two outputs point at it by 99 to 1 (score card)";

/// Whether the card reads `tx` at all: confirmed, exactly two outputs, to two different
/// addresses, neither of them an input's, and every input's address known. The caller leaves
/// out what several parties built together.
pub fn readable(tx: &UtxoTx) -> bool {
    let [a, b] = tx.outputs.as_slice() else {
        return false;
    };
    let (Some(a), Some(b)) = (&a.address, &b.address) else {
        return false;
    };
    let paid_back = |i: &ct_core::TxInput| i.address.as_ref().is_none_or(|x| x == a || x == b);
    tx.block.is_some() && !tx.is_coinbase() && a != b && !tx.inputs.iter().any(paid_back)
}

fn zeros(mut v: u64) -> u32 {
    let mut n = 0;
    while v > 0 && v.is_multiple_of(10) {
        v /= 10;
        n += 1;
    }
    n
}

#[derive(PartialEq, Eq)]
enum LockTime {
    None,
    Height,
    Other,
}

fn lock_time(tx: &TxHabits) -> LockTime {
    let height = tx.block.as_ref().map_or(0, |b| b.height);
    match u64::from(tx.locktime) {
        0 => LockTime::None,
        l if l <= height && height - l <= LOCK_TIME_BELOW => LockTime::Height,
        _ => LockTime::Other,
    }
}

/// All inputs' sequence numbers as one habit: `None` where they are mixed.
fn sequence(tx: &TxHabits) -> Option<u8> {
    let habit = |s: u32| match s {
        0xffff_ffff => 0,
        0xffff_fffe => 1,
        0xffff_fffd => 2,
        0 => 3,
        _ => 4,
    };
    let first = tx.inputs.first()?.0;
    let one = tx.inputs.iter().all(|i| i.0 == first);
    one.then(|| habit(first))
}

/// Older-kind signatures, and those of them that are a byte longer.
fn signatures(tx: &TxHabits) -> (usize, usize) {
    let of = |k| tx.inputs.iter().filter(|i| i.1 == Some(k)).count();
    let long = of(SignatureKind::DerLong);
    (of(SignatureKind::Der) + long, long)
}

fn differs(tx: &TxHabits, spender: &TxHabits) -> Differs {
    let ((n, long), (m, other)) = (signatures(tx), signatures(spender));
    Differs {
        version: tx.version != spender.version,
        lock_time: lock_time(tx) != lock_time(spender),
        sequence: sequence(tx) != sequence(spender),
        signatures: (long > 0 && other == 0 && m >= SIGNATURES_FOR_HABIT)
            || (long == 0 && other > 0 && n >= SIGNATURES_FOR_HABIT),
    }
}

/// The facts about output `n` of a [`readable`] `tx`. `new`: its address was never paid and
/// never spent before; `spender`: the confirmed transaction that spends it, where seen.
pub fn facts(tx: &UtxoTx, n: usize, new: bool, spender: Option<&TxHabits>) -> Facts {
    let out = &tx.outputs[n];
    let same = |t: &Option<ScriptType>| t.as_ref() == Some(&out.script_type);
    let smallest = tx.inputs.iter().map(|i| i.value).min().unwrap_or(0);
    Facts {
        same_type: tx.inputs.iter().all(|i| same(&i.script_type)),
        zeros: zeros(out.value),
        below_smallest: tx.inputs.len() > 1 && out.value < smallest,
        last: n == 1,
        new,
        spent: spender
            .filter(|s| s.block.is_some())
            .map(|s| differs(&tx.into(), s)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TRACING.md §3.2's table of the card beside the signals.
    #[test]
    fn the_traces_guess_with_the_card_beside_the_signals() {
        use Confidence::*;
        let alone = |output, confidence| {
            Some(ChangeGuess {
                output,
                score: 0.65,
                confidence,
                evidence: vec!["a signal".into()],
            })
        };
        let said = |g: Option<ChangeGuess>| g.map(|g| (g.output, g.confidence, g.evidence.len()));
        // Output 1 leads by `lead`: 32 as change of one input at a new address, 46 and more
        // where the other was spent differently.
        let facts = |new: bool, other_version: bool| {
            let mut f = [Facts::default(); 2];
            f[1] = Facts {
                same_type: true,
                last: true,
                new,
                ..f[1]
            };
            f[0].spent = Some(Differs {
                version: other_version,
                ..Differs::default()
            });
            Some(f)
        };
        let (names, leans) = (facts(true, true), facts(true, false));
        // The lead is there, the address was used before; and nothing could be read.
        for against in [facts(false, true), None] {
            for level in [High, Medium, Low] {
                let g = with_card(alone(1, level), against);
                assert_eq!(said(g), Some((1, Low, 1)));
            }
        }
        for (level, kept, agrees) in [
            (High, Medium, High),
            (Medium, Medium, Medium),
            (Low, Low, Medium),
        ] {
            assert_eq!(said(with_card(alone(1, level), leans)), Some((1, kept, 1)));
            assert_eq!(said(with_card(alone(0, level), leans)), Some((0, Low, 1)));
            assert_eq!(
                said(with_card(alone(1, level), names)),
                Some((1, agrees, 2))
            );
            // The card names the other output: its answer, and none of the signals' evidence.
            assert_eq!(
                said(with_card(alone(0, level), names)),
                Some((1, Medium, 1))
            );
        }
        assert_eq!(said(with_card(None, names)), Some((1, Medium, 1)));
        assert_eq!(said(with_card(None, leans)), None);
    }

    /// 150 made-up payments scored by the study's own script.
    #[test]
    fn it_scores_as_the_tested_script_does() {
        let text = include_str!("../../tests/fixtures/change_card.json");
        let v: serde_json::Value = serde_json::from_str(text).unwrap();
        let all = v["vectors"].as_array().unwrap();
        let mut answers = 0;
        for x in all {
            let of = |n: usize| {
                let o = &x["outputs"][n];
                let is = |k: &str| o[k].as_bool().unwrap_or(false);
                let facts = Facts {
                    same_type: is("same_type_as_all_inputs"),
                    zeros: o["trailing_zeros"].as_u64().unwrap() as u32,
                    below_smallest: is("below_smallest_of_two_or_more_inputs"),
                    last: is("last"),
                    new: is("new_address"),
                    spent: is("spent").then(|| Differs {
                        version: is("other_version"),
                        lock_time: is("other_lock_time_habit"),
                        sequence: is("other_sequence_habit"),
                        signatures: is("other_signature_habit"),
                    }),
                };
                assert_eq!(i64::from(facts.points()), o["points"].as_i64().unwrap());
                facts
            };
            let want = x["answer"].as_u64().map(|n| n as usize);
            assert_eq!(decide([of(0), of(1)]), want, "{x}");
            answers += usize::from(want.is_some());
        }
        assert!(all.len() == 150 && answers > 20 && answers < 130);
    }
}
