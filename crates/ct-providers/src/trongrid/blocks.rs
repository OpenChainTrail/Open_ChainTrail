//! Which of Tron's blocks was made at a given time, without asking anybody (ADR-0179).
//!
//! Tron makes at most one block in each 3-second slot, stamped with its slot's time. TronGrid's
//! token lists state that time and not the block. With every slot that holds no block known, the
//! block follows: `data/tron-blocks.bin` lists them all up to its last block, from Google's public
//! record of the chain (`tools/tron_blocks.py` makes it and says how it is written). Later
//! blocks are dated from others ([`super::slots`]) or looked up.

use std::sync::OnceLock;

/// A slot, in seconds.
const SLOT: u64 = 3;
const HEAD: &[u8] = b"TRONBLOCKS 1\n";
static LISTED: &[u8] = include_bytes!("../../data/tron-blocks.bin");

/// Blocks one slot apart, from the one after a gap to the next gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    /// The slot its first block is in, counted from block 1's.
    slot: u32,
    /// Its first block.
    block: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Blocks {
    /// When block 1 was made, in seconds.
    start: u64,
    runs: Vec<Run>,
    /// The last block the list covers, and its time.
    last: (u64, u64),
}

/// The list this version of the program holds.
pub(super) fn listed() -> &'static Blocks {
    static BLOCKS: OnceLock<Blocks> = OnceLock::new();
    // A test reads the file, so it cannot be a damaged one. An empty list says nothing of any time.
    BLOCKS.get_or_init(|| {
        read(LISTED).unwrap_or(Blocks {
            start: 0,
            runs: Vec::new(),
            last: (0, 0),
        })
    })
}

/// The next whole number of `b`: seven bits to a byte, the lowest first.
fn number(b: &mut &[u8]) -> Option<u64> {
    let mut n = 0u64;
    for shift in (0..63).step_by(7) {
        let (first, rest) = b.split_first()?;
        *b = rest;
        n |= u64::from(first & 0x7f) << shift;
        if first & 0x80 == 0 {
            return Some(n);
        }
    }
    None
}

/// The blocks a file lists. `None` where anything in it does not add up: the last block's time as
/// it states it must be the one its gaps give.
fn read(file: &[u8]) -> Option<Blocks> {
    let mut b = file.strip_prefix(HEAD)?;
    let start = number(&mut b)?;
    let last = (number(&mut b)?, number(&mut b)?);
    let gaps = usize::try_from(number(&mut b)?).ok()?;
    let mut runs = Vec::with_capacity(gaps.min(b.len()) + 1);
    let (mut block, mut empty) = (0u64, 0u64);
    runs.push(Run { slot: 0, block: 1 });
    for _ in 0..gaps {
        let (more, left) = (number(&mut b)?, number(&mut b)?);
        if more == 0 || left == 0 {
            return None;
        }
        block = block.checked_add(more)?;
        empty = empty.checked_add(left)?;
        runs.push(Run {
            // Block n is in slot n - 1 when none before it is empty.
            slot: u32::try_from(block.checked_add(empty)?).ok()?,
            block: u32::try_from(block + 1).ok()?,
        });
    }
    let slots = last.0.checked_sub(1)?.checked_add(empty)?;
    let adds_up = b.is_empty() && last.0 > block && start + slots * SLOT == last.1;
    adds_up.then_some(Blocks { start, runs, last })
}

impl Blocks {
    /// When the last block it covers was made (milliseconds), and which that is.
    pub(super) fn last(&self) -> (u64, u64) {
        (self.last.1 * 1_000, self.last.0)
    }

    /// The block made at `ms` (milliseconds). `None` where the list does not say: a time after its
    /// last block, or one at which no block was made.
    pub(super) fn at(&self, ms: u64) -> Option<u64> {
        if !ms.is_multiple_of(1_000) || ms / 1_000 > self.last.1 {
            return None;
        }
        let since = (ms / 1_000).checked_sub(self.start)?;
        if !since.is_multiple_of(SLOT) {
            return None;
        }
        let slot = since / SLOT;
        let next = (self.runs).partition_point(|r| u64::from(r.slot) <= slot);
        let run = self.runs.get(next.checked_sub(1)?)?;
        let block = u64::from(run.block) + slot - u64::from(run.slot);
        // An empty slot: the block it would be is the next run's first, made later.
        let made = (self.runs.get(next)).is_none_or(|r| block < u64::from(r.block));
        made.then_some(block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(n: u64) -> Vec<u8> {
        let (mut n, mut out) = (n, Vec::new());
        loop {
            let low = (n & 0x7f) as u8;
            n >>= 7;
            out.push(if n > 0 { low | 0x80 } else { low });
            if n == 0 {
                return out;
            }
        }
    }

    /// A file of these gaps (blocks since the one before, slots left empty).
    fn file(start: u64, last: (u64, u64), gaps: &[(u64, u64)]) -> Vec<u8> {
        let mut f = HEAD.to_vec();
        for n in [start, last.0, last.1, gaps.len() as u64] {
            f.extend(written(n));
        }
        for (more, left) in gaps {
            f.extend(written(*more));
            f.extend(written(*left));
        }
        f
    }

    #[test]
    fn a_block_follows_from_its_time_and_the_empty_slots_before_it() {
        // Blocks 1 to 5 at 300 to 312; two slots empty; 6 and 7 at 321 and 324; one empty; 8 at 330.
        let b = read(&file(300, (9, 333), &[(5, 2), (2, 1)])).unwrap();
        let at = |s: u64| b.at(s * 1_000);
        let made = [
            (300, 1),
            (303, 2),
            (312, 5),
            (321, 6),
            (324, 7),
            (330, 8),
            (333, 9),
        ];
        for (time, block) in made {
            assert_eq!(at(time), Some(block), "at {time}");
        }
        // No block: the empty slots, a time off the slots, before the first, after the last.
        for time in [315, 318, 327, 301, 299, 297, 0, 336, 1_000_000] {
            assert_eq!(at(time), None, "at {time}");
        }
        assert_eq!(b.at(300_001), None);
    }

    #[test]
    fn a_file_that_does_not_add_up_is_not_read() {
        let good = file(300, (9, 333), &[(5, 2), (2, 1)]);
        assert!(read(&good).is_some());
        // Another time for the last block; a gap of nothing; bytes missing; bytes left over.
        assert_eq!(read(&file(300, (9, 336), &[(5, 2), (2, 1)])), None);
        assert_eq!(read(&file(300, (9, 327), &[(5, 0), (2, 1)])), None);
        assert_eq!(read(&good[..good.len() - 1]), None);
        assert_eq!(read(&[good.as_slice(), &[0]].concat()), None);
        assert_eq!(read(b"another file"), None);
        assert_eq!(read(&[HEAD, &[0xff; 40]].concat()), None);
    }

    /// Block numbers and times as Tron's own nodes and indexes gave them to our recorded traces,
    /// 2018 to 2026: the list was made from another record of the chain.
    #[test]
    fn the_list_gives_the_blocks_recorded_from_the_chain() {
        let recorded = include_str!("../../tests/fixtures/tron_block_times.csv");
        let mut rows = 0;
        for line in recorded.lines().filter(|l| !l.starts_with('#')) {
            let (time, block) = line.split_once(',').expect("time,block");
            let time: u64 = time.parse().unwrap();
            assert_eq!(listed().at(time * 1_000), block.parse().ok(), "at {time}");
            rows += 1;
        }
        assert!(rows > 500, "{rows} rows");
    }

    #[test]
    fn the_list_reaches_from_the_first_block_to_its_last() {
        let b = listed();
        assert_eq!(b.at(1_529_891_469_000), Some(1));
        assert_eq!(b.at(b.last.1 * 1_000), Some(b.last.0));
        assert!(b.last.0 >= 89_356_001 && b.runs.len() > 230_000);
        // Every block but the first of a run is one slot after the one before it.
        let runs = b.runs.windows(2);
        assert!(runs.into_iter().all(|w| w[1].block > w[0].block
            && w[1].slot - w[0].slot > w[1].block - w[0].block));
    }
}
