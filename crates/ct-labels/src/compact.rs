//! An address set in its compact form (ADR-0087), searched where it lies in the mapped data
//! file (ADR-0092): nothing is decoded or copied at start. The format is described in `compact/encode.rs`,
//! which `build.rs` uses to write every built-in set.

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod encode;
// Writing the file is build.rs's; the program only reads it.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod file;

use encode::{HEADER, Layout, MAGIC, PREFIX, SAMPLE, VERSION};

/// A set's header, read once, and its parts, borrowed from the static bytes.
#[derive(Clone, Copy)]
pub(crate) struct CompactSet {
    /// The whole set as embedded.
    bytes: &'static [u8],
    count: u64,
    record: usize,
    low_bits: u32,
    /// The first record's prefix, and the last's less it.
    base: u64,
    span: u64,
    samples: &'static [u8],
    high: &'static [u8],
    low: &'static [u8],
    tails: &'static [u8],
}

/// Two sets are equal when their bytes are: everything else is read from them.
impl PartialEq for CompactSet {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.bytes, other.bytes) || self.bytes == other.bytes
    }
}

/// The header's numbers, not the records (hundreds of megabytes in all).
impl std::fmt::Debug for CompactSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompactSet")
            .field("count", &self.count)
            .field("record", &self.record)
            .field("low_bits", &self.low_bits)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&bytes[at..at + 8]);
    u64::from_le_bytes(b)
}

/// The position of the `k`-th set bit of `x` (from 0); `x` has more than `k`.
fn select(mut x: u64, mut k: u32) -> u64 {
    let mut base = 0;
    loop {
        let c = (x & 0xff).count_ones();
        if k < c {
            break;
        }
        k -= c;
        x >>= 8;
        base += 8;
    }
    for _ in 0..k {
        x &= x - 1;
    }
    base + u64::from(x.trailing_zeros())
}

impl CompactSet {
    /// Reads a set's header and finds its parts; an error where the bytes are not a whole set
    /// of this format.
    pub(crate) fn parse(bytes: &'static [u8]) -> Result<Self, String> {
        if bytes.len() < HEADER || bytes[..4] != MAGIC || bytes[4] != VERSION || bytes[7] != 0 {
            return Err("not an address set of this program's format".into());
        }
        let (record, low_bits) = (usize::from(bytes[5]), u32::from(bytes[6]));
        let (count, base, span) = (u64_at(bytes, 8), u64_at(bytes, 16), u64_at(bytes, 24));
        let layout = Layout::of(count, record, low_bits, span)
            .filter(|l| l.bytes() == bytes.len())
            .ok_or("an address set whose header does not match its length")?;
        let (samples, rest) = bytes[HEADER..].split_at(4 * layout.samples);
        let (high, rest) = rest.split_at(8 * layout.high_words);
        let (low, tails) = rest.split_at(8 * layout.low_words);
        Ok(Self {
            bytes,
            count,
            record,
            low_bits,
            base,
            span,
            samples,
            high,
            low,
            tails,
        })
    }

    /// The set as embedded (tests).
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> &'static [u8] {
        self.bytes
    }

    /// Number of records.
    pub(crate) fn len(&self) -> usize {
        self.count as usize
    }

    /// Bytes of one record.
    pub(crate) fn record(&self) -> usize {
        self.record
    }

    fn high_word(&self, w: u64) -> u64 {
        u64_at(self.high, w as usize * 8)
    }

    /// Where bucket `h`'s bits start in the high part: from the sample below it, past the zero
    /// that closes each bucket between.
    fn bucket_start(&self, h: u64) -> u64 {
        let t = (h / SAMPLE) as usize;
        let mut at = [0u8; 4];
        at.copy_from_slice(&self.samples[t * 4..t * 4 + 4]);
        let start = u64::from(u32::from_le_bytes(at));
        let mut skip = (h % SAMPLE) as u32;
        if skip == 0 {
            return start;
        }
        let mut w = start / 64;
        // The zeros at and after `start` in its word. Bits past the end read as zeros, but the
        // zero sought closes a bucket and so comes before them.
        let mut zeros = !self.high_word(w) & (u64::MAX << (start % 64));
        loop {
            let c = zeros.count_ones();
            if skip <= c {
                return w * 64 + select(zeros, skip - 1) + 1;
            }
            skip -= c;
            w += 1;
            zeros = !self.high_word(w);
        }
    }

    /// The number of ones from bit `at` of the high part on: the records of the bucket there.
    fn ones_from(&self, at: u64) -> u64 {
        let (mut w, s) = (at / 64, at % 64);
        let run = u64::from((self.high_word(w) >> s).trailing_ones());
        if run < 64 - s {
            return run;
        }
        let mut total = run;
        loop {
            w += 1;
            let more = u64::from(self.high_word(w).trailing_ones());
            total += more;
            if more < 64 {
                return total;
            }
        }
    }

    /// Record `i`'s low bits.
    fn low_at(&self, i: u64) -> u64 {
        if self.low_bits == 0 {
            return 0;
        }
        let at = i * u64::from(self.low_bits);
        let (w, s) = ((at / 64) as usize, (at % 64) as u32);
        let mut v = u64_at(self.low, w * 8) >> s;
        if s + self.low_bits > 64 {
            v |= u64_at(self.low, (w + 1) * 8) << (64 - s);
        }
        v & ((1u64 << self.low_bits) - 1)
    }

    /// Record `i`'s bytes after the prefix.
    fn tail_at(&self, i: u64) -> &'static [u8] {
        let width = self.record - PREFIX;
        let at = i as usize * width;
        &self.tails[at..at + width]
    }

    /// Whether `key`, a record of the set's width, is one of its records. The key's bucket is
    /// found from the samples; its records are searched by their low bits, then their tails.
    pub(crate) fn contains(&self, key: &[u8]) -> bool {
        if key.len() != self.record || self.count == 0 {
            return false;
        }
        let mut p = [0u8; 8];
        p.copy_from_slice(&key[..PREFIX]);
        let Some(d) = u64::from_be_bytes(p)
            .checked_sub(self.base)
            .filter(|d| *d <= self.span)
        else {
            return false;
        };
        let h = d >> self.low_bits;
        let low = d & ((1u64 << self.low_bits) - 1);
        let start = self.bucket_start(h);
        // Ones before the bucket's start are the records of the buckets below it.
        let first = start - h;
        let (mut lo, mut hi) = (first, first + self.ones_from(start));
        let tail = &key[PREFIX..];
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let order = self
                .low_at(mid)
                .cmp(&low)
                .then_with(|| self.tail_at(mid).cmp(tail));
            match order {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => return true,
            }
        }
        false
    }

    /// Every record, in order, as the source file held them (tests: a set is checked against
    /// its source and its pack's digest through this).
    #[cfg(test)]
    pub(crate) fn decode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len() * self.record);
        let mut i = 0u64;
        for w in 0..self.high.len() as u64 / 8 {
            let mut word = self.high_word(w);
            while word != 0 && i < self.count {
                let bit = w * 64 + u64::from(word.trailing_zeros());
                word &= word - 1;
                let h = bit - i;
                let prefix = self.base + ((h << self.low_bits) | self.low_at(i));
                out.extend_from_slice(&prefix.to_be_bytes());
                out.extend_from_slice(self.tail_at(i));
                i += 1;
            }
        }
        assert_eq!(i, self.count, "every record decoded");
        out
    }
}

/// Whether `key` is one of `records` (ascending, `record` bytes each), by a plain binary search:
/// the answer the compact search must give (tests).
#[cfg(test)]
pub(crate) fn binary_search(records: &[u8], record: usize, key: &[u8]) -> bool {
    let (mut lo, mut hi) = (0, records.len() / record);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match records[mid * record..(mid + 1) * record].cmp(key) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => return true,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// splitmix64: the same keys every run.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn fill(&mut self, out: &mut [u8]) {
            for chunk in out.chunks_mut(8) {
                let v = self.next().to_le_bytes();
                chunk.copy_from_slice(&v[..chunk.len()]);
            }
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// A set made in a test, kept for the test's life as the built-in ones are.
    fn compact(records: &[u8], record: usize) -> CompactSet {
        let bytes = encode::encode(records, record).unwrap();
        CompactSet::parse(Box::leak(bytes.into_boxed_slice())).unwrap()
    }

    fn compact_with(records: &[u8], record: usize, low_bits: u32) -> Option<CompactSet> {
        let bytes = encode::encode_with(records, record, low_bits).ok()?;
        Some(CompactSet::parse(Box::leak(bytes.into_boxed_slice())).unwrap())
    }

    /// Records from a set of keys, ascending.
    fn sorted(keys: &BTreeSet<Vec<u8>>) -> Vec<u8> {
        keys.iter().flatten().copied().collect()
    }

    /// `key` with its last byte one up and one down (wrapping within the byte).
    fn beside(key: &[u8]) -> [Vec<u8>; 2] {
        let last = key.len() - 1;
        let mut up = key.to_vec();
        up[last] = up[last].wrapping_add(1);
        let mut down = key.to_vec();
        down[last] = down[last].wrapping_sub(1);
        [up, down]
    }

    /// The compact set answers as a binary search of `records` for each record, the keys
    /// beside each, `random` keys made up and `random` keys near a record (its first four
    /// bytes, the rest made up).
    fn answers_as_binary_search(
        set: &CompactSet,
        records: &[u8],
        record: usize,
        rng: &mut Rng,
        random: usize,
    ) {
        assert_eq!(set.len() * record, records.len());
        assert_eq!(set.decode(), records);
        let n = set.len();
        for key in records.chunks_exact(record) {
            assert!(set.contains(key), "{key:02x?} is found");
            for near in beside(key) {
                assert_eq!(
                    set.contains(&near),
                    binary_search(records, record, &near),
                    "{near:02x?}"
                );
            }
        }
        let mut key = vec![0u8; record];
        for i in 0..random {
            rng.fill(&mut key);
            if i % 2 == 1 && n > 0 {
                let at = rng.below(n) * record;
                key[..4].copy_from_slice(&records[at..at + 4]);
            }
            assert_eq!(
                set.contains(&key),
                binary_search(records, record, &key),
                "{key:02x?}"
            );
        }
        // A key of another width is never in the set.
        assert!(!set.contains(&key[..record - 1]));
    }

    fn random_records(rng: &mut Rng, n: usize, record: usize) -> Vec<u8> {
        let mut keys = BTreeSet::new();
        let mut key = vec![0u8; record];
        while keys.len() < n {
            rng.fill(&mut key);
            keys.insert(key.clone());
        }
        sorted(&keys)
    }

    #[test]
    fn an_empty_set_holds_nothing() {
        for record in [8, 20, 32] {
            let set = compact(&[], record);
            assert_eq!(set.len(), 0);
            assert_eq!(set.bytes().len(), HEADER);
            assert!(!set.contains(&vec![0; record]));
            assert!(!set.contains(&vec![0xff; record]));
            assert!(set.decode().is_empty());
        }
    }

    #[test]
    fn a_set_of_one_record() {
        let mut rng = Rng(1);
        for record in [8, 20, 32] {
            for key in [vec![0u8; record], vec![0xff; record], {
                let mut k = vec![0u8; record];
                rng.fill(&mut k);
                k
            }] {
                let set = compact(&key, record);
                answers_as_binary_search(&set, &key, record, &mut rng, 10_000);
            }
        }
    }

    /// The lowest and highest keys there can be, and keys below the first and above the last.
    #[test]
    fn the_first_and_last_keys() {
        let mut rng = Rng(2);
        for record in [8, 20, 32] {
            let mut keys: BTreeSet<Vec<u8>> = [vec![0u8; record], vec![0xff; record]].into();
            let mut key = vec![0u8; record];
            while keys.len() < 1000 {
                rng.fill(&mut key);
                keys.insert(key.clone());
            }
            let records = sorted(&keys);
            let set = compact(&records, record);
            answers_as_binary_search(&set, &records, record, &mut rng, 100_000);
            // A set whose records lie in a narrow range: keys outside it are refused early.
            let inner: Vec<u8> = records[record..records.len() - record].to_vec();
            let set = compact(&inner, record);
            assert!(!set.contains(&vec![0u8; record]));
            assert!(!set.contains(&vec![0xff; record]));
            answers_as_binary_search(&set, &inner, record, &mut rng, 100_000);
        }
    }

    /// Records whose first 8 bytes are all the same are one bucket, told apart by their tails
    /// alone; and records that differ only in the low bits share a bucket too.
    #[test]
    fn all_records_in_one_bucket() {
        let mut rng = Rng(3);
        for record in [20, 32] {
            let mut keys = BTreeSet::new();
            let mut key = vec![0u8; record];
            while keys.len() < 5000 {
                rng.fill(&mut key);
                key[..8].copy_from_slice(&[0x42; 8]);
                keys.insert(key.clone());
            }
            let records = sorted(&keys);
            let set = compact(&records, record);
            assert_eq!(set.span, 0);
            answers_as_binary_search(&set, &records, record, &mut rng, 100_000);
        }
        // Records below 2^63 with 63 low bits: every one in bucket 0, the low bits telling
        // them apart.
        let keys: BTreeSet<Vec<u8>> = random_records(&mut rng, 3000, 8)
            .as_chunks::<8>()
            .0
            .iter()
            .map(|k| [&[k[0] & 0x7f], &k[1..]].concat())
            .collect();
        let records = sorted(&keys);
        let set = compact_with(&records, 8, 63).unwrap();
        assert_eq!(set.span >> 63, 0);
        answers_as_binary_search(&set, &records, 8, &mut rng, 100_000);
    }

    /// Every number of low bits the format can hold gives the same answers: the size is the
    /// only thing `best_low_bits` chooses.
    #[test]
    fn every_number_of_low_bits_answers_alike() {
        let mut rng = Rng(4);
        for record in [8, 20, 32] {
            let records = random_records(&mut rng, 700, record);
            // Keys close together too, so that small numbers of low bits fit the format.
            let close: Vec<u8> = {
                let mut keys = BTreeSet::new();
                let mut key = vec![0u8; record];
                while keys.len() < 700 {
                    rng.fill(&mut key);
                    key[..5].copy_from_slice(&[0x80, 0, 0, 0, 0]);
                    keys.insert(key.clone());
                }
                sorted(&keys)
            };
            let mut tried = 0;
            for records in [&records, &close] {
                for low_bits in 0..64 {
                    if let Some(set) = compact_with(records, record, low_bits) {
                        answers_as_binary_search(&set, records, record, &mut rng, 2000);
                        tried += 1;
                    }
                }
            }
            assert!(tried > 64, "{tried}");
        }
    }

    /// Large random sets of each width, with many samples, against a few million keys.
    #[test]
    fn random_sets_answer_as_binary_search() {
        let mut rng = Rng(5);
        for (record, n) in [(8, 300_000), (20, 200_000), (32, 100_000)] {
            let records = random_records(&mut rng, n, record);
            let set = compact(&records, record);
            assert!(set.samples.len() > 100);
            answers_as_binary_search(&set, &records, record, &mut rng, 2_000_000);
        }
    }

    /// The compact form is smaller than the records it holds, and the chosen number of low
    /// bits is the one Elias-Fano's own rule gives, or beside it.
    #[test]
    fn the_compact_form_is_smaller() {
        let mut rng = Rng(6);
        for (record, n) in [(8, 100_000), (20, 100_000), (32, 10_000)] {
            let records = random_records(&mut rng, n, record);
            let set = compact(&records, record);
            let saved = (records.len() - set.bytes().len()) as f64 * 8.0 / n as f64;
            // log2(n) bits of each record's first 8 bytes are saved, less about 2.
            let expected = (n as f64).log2() - 2.5;
            assert!(saved > expected, "{saved} bits a record saved");
            let rule = (u64::MAX / n as u64).ilog2();
            assert!(set.low_bits.abs_diff(rule) <= 1, "{} {rule}", set.low_bits);
        }
    }

    /// What the encoder refuses: records out of order, repeated, ragged or too short; and what
    /// the reader refuses: bytes that are not a whole set.
    #[test]
    fn malformed_sets_are_refused() {
        let a = [1u8; 8];
        let b = [2u8; 8];
        assert!(encode::encode(&[b, a].concat(), 8).is_err());
        assert!(encode::encode(&[a, a].concat(), 8).is_err());
        assert!(encode::encode(&[a, b].concat()[..15], 8).is_err());
        assert!(encode::encode(&[1, 2, 3, 4, 5, 6, 7], 7).is_err());
        let good = encode::encode(&[a, b].concat(), 8).unwrap();
        assert!(CompactSet::parse(Box::leak(good.clone().into_boxed_slice())).is_ok());
        let short: &'static [u8] = Box::leak(good[..good.len() - 1].to_vec().into_boxed_slice());
        assert!(CompactSet::parse(short).is_err());
        let mut other = good;
        other[0] = b'X';
        assert!(CompactSet::parse(Box::leak(other.into_boxed_slice())).is_err());
        assert!(CompactSet::parse(&[]).is_err());
    }

    /// Every built-in set against its source file in `data/labels/sets`, read here: the same
    /// count, every record found, the keys beside each answered as a binary search of the file
    /// answers them, and, per width of record, about three million keys made up or near a
    /// record, spread over the sets of that width.
    #[test]
    fn built_in_sets_answer_as_their_source_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/labels/sets");
        let mut by_width: std::collections::BTreeMap<usize, Vec<(&str, usize)>> =
            Default::default();
        for (name, text) in crate::builtin_packs() {
            for set in crate::PackFile::parse(text, name).unwrap().sets {
                let (file, _) = crate::builtin_sets()
                    .unwrap()
                    .iter()
                    .find(|(n, _)| *n == set.file)
                    .unwrap();
                by_width
                    .entry(set.record())
                    .or_default()
                    .push((file, set.count));
            }
        }
        assert_eq!(
            by_width.keys().copied().collect::<Vec<_>>(),
            [8, 20, 32],
            "the widths the built-in sets use"
        );
        let mut rng = Rng(7);
        let mut checked = 0;
        for (record, files) in &by_width {
            let per_set = 3_000_000usize.div_ceil(files.len());
            for (file, count) in files {
                let (_, bytes) = crate::builtin_sets()
                    .unwrap()
                    .iter()
                    .find(|(n, _)| n == file)
                    .unwrap();
                let set = CompactSet::parse(bytes).unwrap();
                let source = std::fs::read(dir.join(file)).unwrap();
                assert_eq!(set.len(), *count, "{file}");
                assert_eq!(source.len(), count * record, "{file}");
                assert_eq!(set.record(), *record, "{file}");
                for (i, key) in source.chunks_exact(*record).enumerate() {
                    assert!(set.contains(key), "{file}: record {i} is found");
                    // The keys beside it: in the file only as the record before or after it,
                    // unless the last byte wrapped.
                    let [up, down] = beside(key);
                    let listed = |near: &[u8], j: Option<usize>| match key[record - 1] {
                        0xff | 0 => binary_search(&source, *record, near),
                        _ => j.is_some_and(|j| {
                            source.get(j * record..(j + 1) * record) == Some(near)
                        }),
                    };
                    assert_eq!(set.contains(&up), listed(&up, Some(i + 1)), "{file}");
                    assert_eq!(
                        set.contains(&down),
                        listed(&down, i.checked_sub(1)),
                        "{file}"
                    );
                }
                let mut key = vec![0u8; *record];
                for j in 0..per_set {
                    rng.fill(&mut key);
                    if j % 2 == 1 {
                        let at = rng.below(*count) * record;
                        key[..4].copy_from_slice(&source[at..at + 4]);
                    }
                    assert_eq!(
                        set.contains(&key),
                        binary_search(&source, *record, &key),
                        "{file}: {key:02x?}"
                    );
                }
                checked += count;
            }
        }
        assert!(checked > 30_000_000, "{checked}");
    }
}
