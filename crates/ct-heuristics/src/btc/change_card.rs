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
/// used only if the card leans to it (Medium); otherwise it is Low, which no trace uses. Where
/// both say one output at Medium, whether the card names it or leans to it changes nothing, the
/// evidence included: a trace need not read what would tell (`hangs_on`).
pub fn with_card(alone: Option<ChangeGuess>, card: Option<[Facts; 2]>) -> Option<ChangeGuess> {
    let Some(n) = card.and_then(decide).map(|n| n as u32) else {
        let leans = card.and_then(|c| leader(c, CARD_LEAN));
        return alone.map(|g| {
            let kept = leans.map(|n| n as u32) == Some(g.output);
            let most = [Confidence::Low, Confidence::Medium][usize::from(kept)];
            let mut evidence = g.evidence;
            if kept {
                evidence.insert(0, CARD_LEANS_EVIDENCE.to_string());
            }
            ChangeGuess {
                confidence: g.confidence.min(most),
                evidence,
                ..g
            }
        });
    };
    let agrees = alone.filter(|g| g.output == n);
    let medium = agrees.as_ref().map(|g| g.confidence) == Some(Confidence::Medium);
    let said = [CARD_EVIDENCE, CARD_LEANS_EVIDENCE][usize::from(medium)];
    let mut evidence = vec![said.to_string()];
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

/// The facts about one output read so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Read {
    /// `new` and `spent` mean nothing until they are read.
    pub facts: Facts,
    pub new: bool,
    pub spent: bool,
    /// Whether the payment's own signatures let its spender's differ (either kind shown).
    pub signed: bool,
}

/// The sixteen ways a spending transaction can differ.
fn ways() -> impl Iterator<Item = Differs> {
    (0..16).map(|k| Differs {
        version: k & 1 > 0,
        lock_time: k & 2 > 0,
        sequence: k & 4 > 0,
        signatures: k & 8 > 0,
    })
}

impl Read {
    /// What the payment itself shows of its output `n`, nothing else read.
    pub fn start(tx: &UtxoTx, n: usize) -> Self {
        let (all, long) = signatures(&tx.into());
        Read {
            facts: facts(tx, n, false, None),
            signed: long > 0 || all >= SIGNATURES_FOR_HABIT,
            ..Read::default()
        }
    }

    /// What `new` can still be, and the points the spending can still give.
    fn open(&self) -> (Vec<bool>, Vec<i32>) {
        let of = |spent| {
            let new = false;
            Facts {
                new,
                spent,
                ..self.facts
            }
            .points()
        };
        let new = match self.new {
            true => vec![self.facts.new],
            false => vec![false, true],
        };
        let points = match self.spent {
            true => vec![of(self.facts.spent)],
            false => ways()
                .filter(|d| self.signed || !d.signatures)
                .map(|d| of(Some(d)))
                .collect(),
        };
        (new, points)
    }
}

/// The traces' answer ([`with_card`]) as far as they use it, from each output's points and
/// whether its address is new: the output, and whether at High.
fn used(alone: Option<(usize, Confidence)>, of: [(i32, bool); 2]) -> Option<(usize, bool)> {
    let points = of.map(|(p, new)| p + if new { CARD_NEW } else { 0 });
    let ahead = points[1] - points[0];
    let best = usize::from(ahead > 0);
    let (lead, new) = (ahead.abs(), of[best].1);
    let kept = alone.is_some_and(|(n, c)| n == best && c.followable() && lead >= CARD_LEAN);
    let named = lead >= CARD_MIN_LEAD;
    let high = named && alone == Some((best, Confidence::High));
    (new && (named || kept)).then_some((best, high))
}

/// Which unread facts of the two outputs the traces' answer still hangs on: for each output,
/// whether its address being new can change it, and whether what spent it can. All `false`:
/// the answer is settled, whatever the rest is.
pub fn hangs_on(alone: Option<&ChangeGuess>, read: [Read; 2]) -> [(bool, bool); 2] {
    let alone = alone.map(|g| (g.output as usize, g.confidence));
    let open = [read[0].open(), read[1].open()];
    [0, 1].map(|n| {
        let ((new, points), (their_new, their_points)) = (&open[n], &open[1 - n]);
        let (mut by_new, mut by_spent) = (false, false);
        for theirs in their_points {
            for other in their_new {
                let answer = |p: i32, new: bool| {
                    let mut of = [(*theirs, *other); 2];
                    of[n] = (p, new);
                    used(alone, of)
                };
                by_new |= points
                    .iter()
                    .any(|p| answer(*p, new[0]) != answer(*p, new[new.len() - 1]));
                by_spent |= new.iter().any(|w| {
                    points
                        .iter()
                        .any(|p| answer(*p, *w) != answer(points[0], *w))
                });
            }
        }
        (by_new, by_spent)
    })
}

/// What the card's answer rests on, in one line.
pub const CARD_EVIDENCE: &str = "an address never used before, and the payment's facts and what spent its two outputs point at it by 99 to 1 (score card)";

/// The same where the card is asked beside signals that name the output already: it leads by
/// `CARD_LEAN` or more.
pub const CARD_LEANS_EVIDENCE: &str = "the payment's facts, what spent its two outputs and an address never used before lean to it too (score card)";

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
    use ct_core::{Address, BlockRef, Chain, TxInput, TxOutput};

    fn address(n: u8) -> Address {
        Address::bitcoin_p2pkh([n; 20])
    }

    fn output(index: u32, address_n: u8, value: u64) -> TxOutput {
        TxOutput {
            index,
            address: Some(address(address_n)),
            value,
            script_type: ScriptType::P2pkh,
            script_pubkey: String::new(),
        }
    }

    fn input(address_n: Option<u8>, signature: Option<SignatureKind>) -> TxInput {
        TxInput {
            prev_txid: Some("funding".into()),
            prev_vout: 0,
            address: address_n.map(address),
            value: 100,
            script_type: Some(ScriptType::P2pkh),
            is_coinbase: false,
            sequence: u32::MAX,
            witness_script: None,
            signed_alone: None,
            signature,
            keys: None,
        }
    }

    fn payment() -> UtxoTx {
        UtxoTx {
            chain: Chain::Bitcoin,
            txid: "payment".into(),
            block: Some(BlockRef {
                height: 100,
                hash: "block".into(),
                time: 1_700_000_000,
            }),
            version: 2,
            locktime: 0,
            inputs: vec![input(Some(1), None)],
            outputs: vec![output(0, 2, 40), output(1, 3, 50)],
            fee: 10,
            vsize: 100,
        }
    }

    #[test]
    fn readable_requires_a_confirmed_two_output_payment_to_distinct_non_input_addresses() {
        let good = payment();
        assert!(readable(&good));

        let mut tx = good.clone();
        tx.outputs.clear();
        assert!(!readable(&tx));

        let mut tx = good.clone();
        tx.outputs.pop();
        assert!(!readable(&tx));

        let mut tx = good.clone();
        tx.outputs.push(output(2, 4, 1));
        assert!(!readable(&tx));

        let mut tx = good.clone();
        tx.outputs[1].address = None;
        assert!(!readable(&tx));

        let mut tx = good.clone();
        tx.outputs[1].address = tx.outputs[0].address.clone();
        assert!(!readable(&tx));

        for address_n in [2, 3] {
            let mut tx = good.clone();
            tx.inputs[0].address = Some(address(address_n));
            assert!(!readable(&tx));
        }

        let mut tx = good.clone();
        tx.inputs[0].address = None;
        assert!(!readable(&tx));

        let mut tx = good.clone();
        tx.block = None;
        assert!(!readable(&tx));

        let mut tx = good;
        tx.inputs[0].is_coinbase = true;
        assert!(!readable(&tx));
    }

    #[test]
    fn ways_contains_every_combination_of_the_four_differences_once() {
        use std::collections::HashSet;

        let all: Vec<_> = ways().collect();
        assert_eq!(all.len(), 16);
        let mut combinations = HashSet::new();
        let mut counts = [0; 4];
        for d in all {
            let flags = [d.version, d.lock_time, d.sequence, d.signatures];
            let mask = flags.iter().enumerate().fold(0_u8, |mask, (n, set)| {
                counts[n] += usize::from(*set);
                mask | (u8::from(*set) << n)
            });
            assert!(combinations.insert(mask), "duplicate combination {mask}");
        }
        assert_eq!(combinations.len(), 16);
        assert_eq!(counts, [8; 4]);
    }

    #[test]
    fn start_waits_for_enough_signatures_to_establish_a_habit() {
        let cases = [
            (vec![None], false),
            (
                vec![Some(SignatureKind::Der); SIGNATURES_FOR_HABIT - 1],
                false,
            ),
            (vec![Some(SignatureKind::Der); SIGNATURES_FOR_HABIT], true),
            (vec![Some(SignatureKind::DerLong)], true),
        ];
        for (signatures, signed) in cases {
            let mut tx = payment();
            tx.inputs = signatures
                .into_iter()
                .map(|signature| input(Some(1), signature))
                .collect();
            let read = Read::start(&tx, 0);
            assert_eq!(read.signed, signed);
            assert!(!read.new);
            assert!(!read.spent);
            assert!(!read.facts.new);
            assert_eq!(read.facts.spent, None);
        }

        for (value, zeros) in [(0, 0), (1, 0), (ct_core::MAX_SATS, 14)] {
            let mut tx = payment();
            tx.outputs[0].value = value;
            assert_eq!(Read::start(&tx, 0).facts.zeros, zeros);
        }
    }

    #[test]
    fn decide_requires_the_full_lead_and_a_new_address_for_either_output() {
        let output_one_under = [
            Facts {
                same_type: true,
                zeros: 4,
                ..Facts::default()
            },
            Facts {
                last: true,
                new: true,
                spent: Some(Differs {
                    sequence: true,
                    ..Differs::default()
                }),
                ..Facts::default()
            },
        ];
        assert_eq!(
            output_one_under[1].points() - output_one_under[0].points(),
            CARD_MIN_LEAD - 1
        );
        assert_eq!(decide(output_one_under), None);

        let output_one_at = [
            Facts {
                same_type: true,
                spent: Some(Differs {
                    version: true,
                    sequence: true,
                    ..Differs::default()
                }),
                ..Facts::default()
            },
            Facts {
                last: true,
                new: true,
                spent: Some(Differs {
                    signatures: true,
                    ..Differs::default()
                }),
                ..Facts::default()
            },
        ];
        assert_eq!(
            output_one_at[1].points() - output_one_at[0].points(),
            CARD_MIN_LEAD
        );
        assert_eq!(decide(output_one_at), Some(1));

        let output_zero_under = [
            Facts {
                new: true,
                ..Facts::default()
            },
            Facts {
                same_type: true,
                zeros: 4,
                below_smallest: true,
                last: true,
                new: false,
                spent: Some(Differs {
                    signatures: true,
                    ..Differs::default()
                }),
            },
        ];
        assert_eq!(
            output_zero_under[0].points() - output_zero_under[1].points(),
            CARD_MIN_LEAD - 1
        );
        assert_eq!(decide(output_zero_under), None);

        let output_zero_at = [
            Facts {
                new: true,
                ..Facts::default()
            },
            Facts {
                last: true,
                spent: Some(Differs {
                    lock_time: true,
                    ..Differs::default()
                }),
                ..Facts::default()
            },
        ];
        assert_eq!(
            output_zero_at[0].points() - output_zero_at[1].points(),
            CARD_MIN_LEAD
        );
        assert_eq!(decide(output_zero_at), Some(0));

        let tie = [Facts::default(), Facts::default()];
        assert_eq!(decide(tie), None);

        let previously_used = [
            Facts::default(),
            Facts {
                same_type: true,
                below_smallest: true,
                last: true,
                ..Facts::default()
            },
        ];
        assert!(previously_used[1].points() >= CARD_MIN_LEAD);
        assert!(!previously_used[1].new);
        assert_eq!(decide(previously_used), None);
    }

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
            // The card's own word first, then the signal's: nothing hangs on "names" or "leans".
            assert_eq!(said(with_card(alone(1, level), leans)), Some((1, kept, 2)));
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

    /// Whatever the unread facts turn out to be: where none is said to matter, `with_card`
    /// gives one answer, and each that is said to matter can change it alone.
    #[test]
    fn an_answer_is_settled_only_when_no_unread_fact_can_change_it() {
        let ways: Vec<Differs> = ways().collect();
        let used = |g: Option<ChangeGuess>| {
            g.filter(|g| g.confidence.followable())
                .map(|g| (g.output, g.confidence, g.evidence))
        };
        let (mut yes, mut no) = (0, 0);
        for n in 0..4096usize {
            let of = |bits: usize| Facts {
                same_type: bits & 1 > 0,
                below_smallest: bits & 2 > 0,
                zeros: if bits & 4 > 0 { 3 } else { 0 },
                new: bits & 8 > 0,
                ..Facts::default()
            };
            let mut read = [of(n), of(n >> 4)].map(|facts| Read {
                facts,
                new: n & 256 > 0,
                spent: n & 512 > 0,
                signed: n % 7 < 4,
            });
            read[1].facts.last = true;
            read[1].new = n & 1024 > 0;
            read[1].spent = n & 2048 > 0;
            let guesses = [
                None,
                Some((1, Confidence::High)),
                Some((0, Confidence::Medium)),
            ];
            let alone = guesses[n % 3].map(|(output, confidence)| ChangeGuess {
                output,
                score: 0.9,
                confidence,
                evidence: Vec::new(),
            });
            // The answer with the unread facts as the ten bits of `k` say.
            let answers: Vec<_> = (0..1024usize)
                .map(|k| {
                    let mut f = read.map(|r| r.facts);
                    for (i, r) in read.iter().enumerate() {
                        if !r.new {
                            f[i].new = k >> (8 + i) & 1 > 0;
                        }
                        if !r.spent {
                            let way = k >> (4 * i) & if r.signed { 15 } else { 7 };
                            f[i].spent = Some(ways[way]);
                        }
                    }
                    used(with_card(alone.clone(), Some(f)))
                })
                .collect();
            let changes = |bits: usize| (0..1024).any(|k| answers[k] != answers[k & !bits]);
            let said = hangs_on(alone.as_ref(), read);
            assert_eq!(
                said,
                [(changes(256), changes(15)), (changes(512), changes(240))],
                "{n}: {read:?}"
            );
            let settled = said == [(false, false); 2];
            assert_eq!(settled, answers.iter().all(|a| *a == answers[0]));
            yes += usize::from(settled);
            no += usize::from(!settled);
        }
        assert!(yes > 300 && no > 300, "{yes} {no}");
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

    fn habits(
        height: Option<u64>,
        locktime: u32,
        inputs: &[(u32, Option<SignatureKind>)],
    ) -> TxHabits {
        TxHabits {
            block: height.map(|height| ct_core::BlockRef {
                height,
                hash: String::new(),
                time: 0,
            }),
            version: 2,
            locktime,
            inputs: inputs.to_vec(),
        }
    }

    fn signed_inputs(count: usize, kind: SignatureKind) -> Vec<(u32, Option<SignatureKind>)> {
        vec![(0xffff_ffff, Some(kind)); count]
    }

    fn payment_of(inputs: &[(u64, Option<ScriptType>)], outputs: &[(u64, ScriptType)]) -> UtxoTx {
        UtxoTx {
            chain: ct_core::Chain::Bitcoin,
            txid: String::new(),
            block: Some(ct_core::BlockRef {
                height: 1_000,
                hash: String::new(),
                time: 0,
            }),
            version: 2,
            locktime: 0,
            inputs: inputs
                .iter()
                .map(|(value, script_type)| ct_core::TxInput {
                    prev_txid: Some(String::new()),
                    prev_vout: 0,
                    address: None,
                    value: *value,
                    script_type: script_type.clone(),
                    is_coinbase: false,
                    sequence: 0xffff_ffff,
                    witness_script: None,
                    signed_alone: None,
                    signature: None,
                    keys: None,
                })
                .collect(),
            outputs: outputs
                .iter()
                .enumerate()
                .map(|(index, (value, script_type))| ct_core::TxOutput {
                    index: index as u32,
                    address: None,
                    value: *value,
                    script_type: script_type.clone(),
                    script_pubkey: String::new(),
                })
                .collect(),
            fee: 0,
            vsize: 0,
        }
    }

    #[test]
    fn zeros_counts_only_trailing_decimal_zeroes() {
        assert_eq!(zeros(0), 0);
        assert_eq!(zeros(123), 0);
        assert_eq!(zeros(ct_core::MAX_SATS), 14);
        assert_eq!(zeros(u64::MAX), 0);
        assert_eq!(zeros(10), 1);
        assert_eq!(zeros(120_000), 4);
    }

    #[test]
    fn lock_time_uses_the_block_height_window() {
        let at_height = |locktime| habits(Some(1_000), locktime, &[]);
        assert!(matches!(lock_time(&at_height(0)), LockTime::None));
        assert!(matches!(lock_time(&at_height(899)), LockTime::Height));
        assert!(matches!(lock_time(&at_height(898)), LockTime::Other));
        assert!(matches!(lock_time(&at_height(1_000)), LockTime::Height));
        assert!(matches!(lock_time(&at_height(1_001)), LockTime::Other));
        assert!(matches!(lock_time(&habits(None, 1, &[])), LockTime::Other));
    }

    #[test]
    fn sequence_classifies_uniform_and_mixed_inputs() {
        for (value, want) in [
            (0xffff_ffff, 0),
            (0xffff_fffe, 1),
            (0xffff_fffd, 2),
            (0, 3),
            (1, 4),
        ] {
            assert_eq!(sequence(&habits(None, 0, &[(value, None)])), Some(want));
        }
        assert_eq!(
            sequence(&habits(None, 0, &[(0xffff_ffff, None), (0, None)])),
            None
        );
        assert_eq!(sequence(&habits(None, 0, &[])), None);
    }

    #[test]
    fn signatures_counts_der_kinds_and_ignores_other_kinds() {
        assert_eq!(signatures(&habits(None, 0, &[])), (0, 0));
        assert_eq!(signatures(&habits(None, 0, &[(0xffff_ffff, None)])), (0, 0));
        assert_eq!(
            signatures(&habits(None, 0, &[(0, Some(SignatureKind::Other))])),
            (0, 0)
        );
        assert_eq!(
            signatures(&habits(
                None,
                0,
                &[(0, Some(SignatureKind::Der)), (0, Some(SignatureKind::Der)),],
            )),
            (2, 0)
        );
        assert_eq!(
            signatures(&habits(None, 0, &[(0, Some(SignatureKind::DerLong)); 2])),
            (2, 2)
        );
        assert_eq!(
            signatures(&habits(
                None,
                0,
                &[
                    (0, Some(SignatureKind::Der)),
                    (0, Some(SignatureKind::DerLong)),
                    (0, Some(SignatureKind::Other)),
                ],
            )),
            (2, 1)
        );
    }

    #[test]
    fn differs_reports_each_habit_alone_and_signature_thresholds_both_ways() {
        let original = habits(Some(1_000), 1_000, &[(0xffff_ffff, None)]);
        let mut spender = original.clone();
        spender.version += 1;
        assert_eq!(
            differs(&original, &spender),
            Differs {
                version: true,
                ..Differs::default()
            }
        );

        let mut spender = original.clone();
        spender.locktime = 0;
        assert_eq!(
            differs(&original, &spender),
            Differs {
                lock_time: true,
                ..Differs::default()
            }
        );

        let mut spender = original.clone();
        spender.inputs[0].0 = 0xffff_fffe;
        assert_eq!(
            differs(&original, &spender),
            Differs {
                sequence: true,
                ..Differs::default()
            }
        );

        let long_payment = habits(Some(1_000), 0, &signed_inputs(1, SignatureKind::DerLong));
        for count in [SIGNATURES_FOR_HABIT - 1, SIGNATURES_FOR_HABIT] {
            let der_spender = habits(Some(1_000), 0, &signed_inputs(count, SignatureKind::Der));
            assert_eq!(
                differs(&long_payment, &der_spender).signatures,
                count == SIGNATURES_FOR_HABIT
            );
        }

        for count in [SIGNATURES_FOR_HABIT - 1, SIGNATURES_FOR_HABIT] {
            let der_payment = habits(Some(1_000), 0, &signed_inputs(count, SignatureKind::Der));
            let long_spender = habits(Some(1_000), 0, &signed_inputs(1, SignatureKind::DerLong));
            assert_eq!(
                differs(&der_payment, &long_spender).signatures,
                count == SIGNATURES_FOR_HABIT
            );
        }
    }

    #[test]
    fn facts_require_all_input_types_and_multiple_inputs_for_below_smallest() {
        let p2wpkh = ScriptType::P2wpkh;
        let p2pkh = ScriptType::P2pkh;
        let mixed = payment_of(
            &[(10, Some(p2wpkh.clone())), (20, Some(p2pkh))],
            &[(5, p2wpkh.clone())],
        );
        assert!(!facts(&mixed, 0, false, None).same_type);

        let one_input = payment_of(&[(10, Some(p2wpkh.clone()))], &[(5, p2wpkh.clone())]);
        assert!(!facts(&one_input, 0, false, None).below_smallest);

        let two_inputs = payment_of(
            &[(10, Some(p2wpkh.clone())), (20, Some(p2wpkh.clone()))],
            &[(5, p2wpkh.clone())],
        );
        assert!(facts(&two_inputs, 0, false, None).below_smallest);

        let at_smallest = payment_of(
            &[(10, Some(p2wpkh.clone())), (10, Some(p2wpkh.clone()))],
            &[(10, p2wpkh)],
        );
        assert!(!facts(&at_smallest, 0, false, None).below_smallest);
    }

    #[test]
    fn facts_do_not_compare_an_unconfirmed_spender() {
        let tx = payment_of(
            &[(10, Some(ScriptType::P2wpkh))],
            &[(5, ScriptType::P2wpkh)],
        );
        let unconfirmed = habits(None, 0, &[(0xffff_fffe, None)]);
        assert_eq!(facts(&tx, 0, false, Some(&unconfirmed)).spent, None);
    }

    #[test]
    fn two_lock_times_near_their_own_heights_are_one_habit() {
        // Different numbers, the same habit: each is the height of its own payment's time.
        let paid = habits(Some(1_000), 1_000, &[]);
        let spender = habits(Some(2_000), 1_990, &[]);
        assert!(!differs(&paid, &spender).lock_time);
    }

    #[test]
    fn only_the_second_output_is_the_last() {
        let tx = payment();
        assert!(!facts(&tx, 0, false, None).last);
        assert!(facts(&tx, 1, false, None).last);
    }
}
