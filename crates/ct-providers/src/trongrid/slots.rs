//! Block heights from block times (ADR-0118).
//!
//! Tron makes at most one block in each 3-second slot, stamped with its slot's time. After the
//! block that ends a maintenance period (every six hours, at 00:00, 06:00, 12:00 and 18:00 UTC)
//! two slots are always left out. So between two blocks whose heights are known, the slots
//! that hold no block can be counted: when none is missing but those two at each maintenance,
//! every slot between them has its block, and the height of each follows from its time. When
//! any other is missing, nothing is said: which one it was is not known.

use std::collections::HashMap;

/// A slot, in milliseconds.
const SLOT_MS: u64 = 3_000;
/// The time between two maintenance periods, in milliseconds.
const MAINTENANCE_MS: u64 = 6 * 3_600 * 1_000;
/// The slots left out after each maintenance (java-tron's `MAINTENANCE_SKIP_SLOTS`).
const SKIPPED_SLOTS: u64 = 2;

/// Slots left out by the maintenances between a block at `from` and a later one at `to`: the
/// block stamped with the maintenance's own time comes before its gap.
fn skipped(from: u64, to: u64) -> u64 {
    let ended = |t: u64| t.saturating_sub(1) / MAINTENANCE_MS;
    (ended(to) - ended(from)) * SKIPPED_SLOTS
}

/// The slots from a block at `from` to one at `to` that hold a block when none is missed.
fn blocks_between(from: u64, to: u64) -> Option<u64> {
    let apart = to.checked_sub(from)?;
    // No block is stamped in the slots a maintenance leaves out.
    let left_out = |t: u64| (1..=SKIPPED_SLOTS * SLOT_MS).contains(&(t % MAINTENANCE_MS));
    if !apart.is_multiple_of(SLOT_MS) || left_out(from) || left_out(to) {
        return None;
    }
    (apart / SLOT_MS).checked_sub(skipped(from, to))
}

/// The height of the block at `ts`, between the blocks `a` and `b` (time, height), when it
/// follows from theirs.
fn height_between(a: (u64, u64), b: (u64, u64), ts: u64) -> Option<u64> {
    let (n, all) = (blocks_between(a.0, ts)?, blocks_between(a.0, b.0)?);
    (a.0 < ts && ts < b.0 && b.1.checked_sub(a.1)? == all && blocks_between(ts, b.0)? == all - n)
        .then(|| a.1 + n)
}

fn sorted(known: &HashMap<u64, u64>) -> Vec<(u64, u64)> {
    let mut v: Vec<_> = known.iter().map(|(t, h)| (*t, *h)).collect();
    v.sort_unstable();
    v
}

/// Adds to `known` (time to height) every block of `wanted` whose height follows from it.
pub(super) fn fill(known: &mut HashMap<u64, u64>, wanted: impl Iterator<Item = u64>) {
    let at = sorted(known);
    for ts in wanted {
        let i = at.partition_point(|(t, _)| *t < ts);
        if i == 0 || i == at.len() || at[i].0 == ts {
            continue;
        }
        if let Some(h) = height_between(at[i - 1], at[i], ts) {
            known.insert(ts, h);
        }
    }
}

/// The blocks of `wanted` (oldest first) to look up so that more of the rest follow: the first
/// one before every known block, the last one after them, and the middle one of each stretch
/// between two of them.
pub(super) fn to_ask(known: &HashMap<u64, u64>, wanted: impl Iterator<Item = u64>) -> Vec<u64> {
    let at = sorted(known);
    let mut stretches: std::collections::BTreeMap<usize, Vec<u64>> = Default::default();
    for ts in wanted.filter(|ts| !known.contains_key(ts)) {
        stretches
            .entry(at.partition_point(|(t, _)| *t < ts))
            .or_default()
            .push(ts);
    }
    let mut ask = Vec::new();
    for (i, blocks) in stretches {
        let (first, last) = (blocks[0], blocks[blocks.len() - 1]);
        if i > 0 && i < at.len() {
            ask.push(blocks[blocks.len() / 2]);
            continue;
        }
        if i == 0 {
            ask.push(first);
        }
        if i == at.len() && !(i == 0 && first == last) {
            ask.push(last);
        }
    }
    ask
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2024-05-25 18:00:00 UTC, a maintenance; heights are made up.
    const M: u64 = 1_716_660_000_000;

    fn s(seconds: i64) -> u64 {
        M.checked_add_signed(seconds * 1_000).unwrap()
    }

    fn filled(known: &[(u64, u64)], wanted: &[u64]) -> Vec<Option<u64>> {
        let mut k: HashMap<u64, u64> = known.iter().copied().collect();
        fill(&mut k, wanted.iter().copied());
        wanted.iter().map(|t| k.get(t).copied()).collect()
    }

    #[test]
    fn a_stretch_with_every_block_dates_each() {
        assert_eq!(
            filled(&[(s(60), 100), (s(90), 110)], &[s(63), s(75), s(87)]),
            [Some(101), Some(105), Some(109)]
        );
        // One block missed somewhere between: nothing is said.
        assert_eq!(
            filled(&[(s(60), 100), (s(90), 109)], &[s(63), s(87)]),
            [None, None]
        );
        // More blocks than slots, or a time off the slots: nothing either.
        assert_eq!(filled(&[(s(60), 100), (s(90), 111)], &[s(63)]), [None]);
        assert_eq!(filled(&[(s(60), 100), (s(90), 110)], &[s(64)]), [None]);
        // Outside the known blocks nothing follows.
        assert_eq!(
            filled(&[(s(60), 100), (s(90), 110)], &[s(57), s(93)]),
            [None, None]
        );
    }

    /// As read from the chain at seven maintenances from 2019 to 2026: a block at -3 s, one at
    /// the maintenance's own time, the next at +9 s.
    #[test]
    fn a_maintenance_leaves_out_the_two_slots_after_its_block() {
        let ends = [(s(-6), 100), (s(12), 104)];
        assert_eq!(
            filled(&ends, &[s(-3), s(0), s(9)]),
            [Some(101), Some(102), Some(103)]
        );
        // No block can be stamped in the slots left out.
        assert_eq!(filled(&ends, &[s(3), s(6)]), [None, None]);
        // From the maintenance's own block, and up to it.
        assert_eq!(filled(&[(s(0), 100), (s(12), 102)], &[s(9)]), [Some(101)]);
        assert_eq!(filled(&[(s(-6), 100), (s(0), 102)], &[s(-3)]), [Some(101)]);
        // The two missing slots of a stretch without a maintenance are any two.
        assert_eq!(filled(&[(s(60), 100), (s(78), 104)], &[s(69)]), [None]);
        // Across a maintenance, one more missing: nothing is said.
        assert_eq!(filled(&[(s(-6), 100), (s(15), 104)], &[s(-3)]), [None]);
    }

    #[test]
    fn asks_for_the_ends_and_the_middle_of_each_open_stretch() {
        let known: HashMap<u64, u64> = [(s(60), 100), (s(90), 109)].into();
        let ask = |w: &[u64]| to_ask(&known, w.iter().copied());
        assert_eq!(
            ask(&[s(51), s(57), s(63), s(66), s(69), s(93), s(99)]),
            [s(51), s(66), s(99)]
        );
        assert!(ask(&[s(60), s(90)]).is_empty());
        let none = HashMap::new();
        assert_eq!(to_ask(&none, [s(60)].into_iter()), [s(60)]);
        assert_eq!(
            to_ask(&none, [s(60), s(63), s(66)].into_iter()),
            [s(60), s(66)]
        );
    }
}
