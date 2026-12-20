//! The compact form of an address set (ADR-0087), written by `build.rs` and read in place by
//! `compact.rs`. This file is compiled into both (build.rs includes it by path), so it uses
//! nothing but `std`.
//!
//! A set is its records in ascending order, each once (ADR-0062). The first 8 bytes of each
//! record, read as a big-endian number less the first record's, are stored as Elias-Fano: the
//! low `low_bits` bits of each as they are, packed, and the rest (the record's bucket) in unary
//! in the "high" bits, where record `i` of bucket `h` sets bit `h + i` and a zero closes each
//! bucket. Every `SAMPLE`-th bucket's first bit is noted, so that a search starts near its
//! bucket. The bytes after the first 8 (12 of a 20-byte record, none of an 8-byte key) follow as
//! they are, in the records' order.
//!
//! Layout, every number little-endian: `MAGIC`, `VERSION`, the record's bytes, `low_bits`, a
//! zero byte; the count, the first record's prefix and the span (last prefix less first), each
//! a u64; the samples (u32 each); the high bits and the low bits (u64 words); the tails.

/// The first bytes of a set in its compact form.
pub const MAGIC: [u8; 4] = *b"CTEF";
/// Changes when the layout does.
pub const VERSION: u8 = 1;
/// Bytes before the samples.
pub const HEADER: usize = 32;
/// Bytes of each record that Elias-Fano encodes; the rest are kept as they are.
pub const PREFIX: usize = 8;
/// One sample per this many buckets.
pub const SAMPLE: u64 = 256;

/// The sizes of a set's parts, from its header's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    /// Buckets of the high bits (each closed by a zero).
    pub buckets: u64,
    /// Bits of the high part: one per record, one per bucket.
    pub high_bits: u64,
    pub samples: usize,
    pub high_words: usize,
    pub low_words: usize,
    pub tail_bytes: usize,
}

impl Layout {
    /// `None` where the numbers do not make a set this format can hold: a record shorter than
    /// the prefix, `low_bits` past 63, or high bits a u32 sample cannot point into.
    pub fn of(count: u64, record: usize, low_bits: u32, span: u64) -> Option<Layout> {
        if !(PREFIX..=255).contains(&record) || low_bits > 63 {
            return None;
        }
        let buckets = if count == 0 {
            0
        } else {
            (span >> low_bits).checked_add(1)?
        };
        let high_bits = count.checked_add(buckets)?;
        if high_bits > u64::from(u32::MAX) {
            return None;
        }
        Some(Layout {
            buckets,
            high_bits,
            samples: usize::try_from(buckets.div_ceil(SAMPLE)).ok()?,
            high_words: usize::try_from(high_bits.div_ceil(64)).ok()?,
            low_words: usize::try_from(count.checked_mul(u64::from(low_bits))?.div_ceil(64))
                .ok()?,
            tail_bytes: usize::try_from(count).ok()?.checked_mul(record - PREFIX)?,
        })
    }

    /// Bytes of the whole set in this layout.
    pub fn bytes(&self) -> usize {
        HEADER + 4 * self.samples + 8 * (self.high_words + self.low_words) + self.tail_bytes
    }
}

/// The first 8 bytes of record `i`, as a number.
fn prefix(records: &[u8], record: usize, i: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&records[i * record..i * record + PREFIX]);
    u64::from_be_bytes(b)
}

/// The records' count, and their first prefix and span; an error unless they are whole records
/// of `record` bytes, ascending, each once.
fn check(records: &[u8], record: usize) -> Result<(usize, u64, u64), String> {
    if !(PREFIX..=255).contains(&record) {
        return Err(format!(
            "records of {record} bytes: from {PREFIX} to 255 can be stored"
        ));
    }
    if !records.len().is_multiple_of(record) {
        return Err(format!(
            "{} bytes are not whole records of {record}",
            records.len()
        ));
    }
    let n = records.len() / record;
    let mut chunks = records.chunks_exact(record);
    if let Some(mut last) = chunks.next() {
        for (i, next) in chunks.enumerate() {
            if next <= last {
                return Err(format!(
                    "record {} is not above the one before it: the records must ascend, each once",
                    i + 1
                ));
            }
            last = next;
        }
    }
    Ok(match n {
        0 => (0, 0, 0),
        _ => {
            let first = prefix(records, record, 0);
            (n, first, prefix(records, record, n - 1) - first)
        }
    })
}

/// The number of low bits that makes the set smallest.
pub fn best_low_bits(count: u64, record: usize, span: u64) -> u32 {
    (0..64)
        .filter_map(|l| Layout::of(count, record, l, span).map(|layout| (layout.bytes(), l)))
        .min()
        .map_or(0, |(_, l)| l)
}

/// `records` (ascending, each once, `record` bytes each) in the compact form, at the size
/// `best_low_bits` gives.
pub fn encode(records: &[u8], record: usize) -> Result<Vec<u8>, String> {
    let (n, _, span) = check(records, record)?;
    encode_with(records, record, best_low_bits(n as u64, record, span))
}

/// As `encode`, with `low_bits` chosen by the caller (tests try every number).
pub fn encode_with(records: &[u8], record: usize, low_bits: u32) -> Result<Vec<u8>, String> {
    let (n, base, span) = check(records, record)?;
    let layout = Layout::of(n as u64, record, low_bits, span).ok_or_else(|| {
        format!("{n} records of {record} bytes with {low_bits} low bits do not fit the format")
    })?;
    let mask = (1u64 << low_bits) - 1;
    let mut samples = vec![0u32; layout.samples];
    let mut high = vec![0u64; layout.high_words];
    let mut low = vec![0u64; layout.low_words];
    let mut tails = Vec::with_capacity(layout.tail_bytes);
    // The next sampled bucket: `t * SAMPLE`.
    let mut t = 0usize;
    for i in 0..n {
        let d = prefix(records, record, i) - base;
        let h = d >> low_bits;
        // A sampled bucket at or below this record's starts after the records before it.
        while (t as u64) * SAMPLE <= h {
            samples[t] = u32::try_from(t as u64 * SAMPLE + i as u64).expect("Layout checks");
            t += 1;
        }
        let bit = h + i as u64;
        high[(bit / 64) as usize] |= 1 << (bit % 64);
        if low_bits > 0 {
            let at = i as u64 * u64::from(low_bits);
            let (w, s) = ((at / 64) as usize, (at % 64) as u32);
            low[w] |= (d & mask) << s;
            if s + low_bits > 64 {
                low[w + 1] |= (d & mask) >> (64 - s);
            }
        }
        tails.extend_from_slice(&records[i * record + PREFIX..(i + 1) * record]);
    }
    while t < layout.samples {
        samples[t] = u32::try_from(t as u64 * SAMPLE + n as u64).expect("Layout checks");
        t += 1;
    }
    let mut out = Vec::with_capacity(layout.bytes());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[VERSION, record as u8, low_bits as u8, 0]);
    for v in [n as u64, base, span] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    for w in high.into_iter().chain(low) {
        out.extend_from_slice(&w.to_le_bytes());
    }
    out.extend_from_slice(&tails);
    assert_eq!(out.len(), layout.bytes());
    Ok(out)
}
