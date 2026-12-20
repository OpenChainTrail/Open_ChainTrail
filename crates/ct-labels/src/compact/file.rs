//! The data file that holds every built-in address set (ADR-0092), written by `build.rs` and
//! read by `sets_file.rs`. This file is compiled into both (build.rs includes it by path), so it
//! uses nothing but `std` and `sha2`.
//!
//! Layout, every number little-endian: `MAGIC`, `VERSION`, three zero bytes, the number of sets
//! (u32) and the bytes of the index (u32); then the index, one entry per set in the order of
//! their file names: the name's bytes (u16) and the name, then where the set starts in the file
//! and its bytes (u64 each); then the sets, each in its compact form (ADR-0087), one after
//! another with nothing between, the first right after the index. The head (header and index)
//! and the sets tile the file, so a digest of each part covers every byte of it.

use sha2::{Digest, Sha256};

/// The file's name, beside the program or in its resource folder.
pub const FILE_NAME: &str = "chaintrail-address-sets.bin";
/// The first bytes of the file.
pub const MAGIC: [u8; 4] = *b"CTAS";
/// Changes when the layout does.
pub const VERSION: u8 = 1;
/// Bytes before the index.
pub const HEADER: usize = 16;

/// One part of the file: where it starts, its bytes and their SHA-256.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    pub offset: u64,
    pub len: u64,
    pub sha256: [u8; 32],
}

/// What the program was built with: the file's bytes and SHA-256, its head and each set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expected {
    /// Where the build wrote the file (its output folder).
    pub built: &'static str,
    pub bytes: u64,
    /// SHA-256 of the whole file, as hex.
    pub sha256: &'static str,
    /// The header and the index.
    pub head: Part,
    /// Every set, in the order of the index.
    pub sets: &'static [Part],
}

/// Bytes of the head for sets of these names.
pub fn head_len<'a>(names: impl IntoIterator<Item = &'a str>) -> usize {
    HEADER + names.into_iter().map(|n| 2 + n.len() + 16).sum::<usize>()
}

/// The head of a file of these sets, `(name, bytes)` in order, the first right after the head.
pub fn head(sets: &[(&str, u64)]) -> Result<Vec<u8>, String> {
    let len = head_len(sets.iter().map(|(n, _)| *n));
    let index = u32::try_from(len - HEADER).map_err(|_| "the index is too large".to_string())?;
    let count = u32::try_from(sets.len()).map_err(|_| "too many sets".to_string())?;
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[VERSION, 0, 0, 0]);
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&index.to_le_bytes());
    let mut offset = len as u64;
    for (name, bytes) in sets {
        let n = u16::try_from(name.len()).map_err(|_| format!("set name {name:?} is too long"))?;
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        out.extend_from_slice(&bytes.to_le_bytes());
        offset += bytes;
    }
    debug_assert_eq!(out.len(), len);
    Ok(out)
}

/// One entry of a file's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub offset: u64,
    pub len: u64,
}

/// The bytes of a file's head, from its header: an error where they are not this format's.
pub fn read_head_len(header: &[u8]) -> Result<usize, String> {
    if header.len() < HEADER
        || header[..4] != MAGIC
        || header[4] != VERSION
        || header[5..8] != [0; 3]
    {
        return Err("not a file of address sets of this program's format".into());
    }
    let index = u32::from_le_bytes([header[12], header[13], header[14], header[15]]);
    Ok(HEADER + index as usize)
}

/// The index of a file whose first bytes are `head` (at least its whole head): every set, its
/// place and its bytes; an error where the sets do not tile the file of `file_len` bytes.
pub fn read_index(head: &[u8], file_len: u64) -> Result<Vec<Entry>, String> {
    let len = read_head_len(head)?;
    if head.len() < len {
        return Err("the file ends inside its index".into());
    }
    let count = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize;
    let mut at = HEADER;
    let mut next = len as u64;
    let mut out = Vec::with_capacity(count);
    let take = |at: &mut usize, n: usize| -> Result<&[u8], String> {
        let part = head
            .get(*at..*at + n)
            .filter(|_| *at + n <= len)
            .ok_or("an index entry runs past the index")?;
        *at += n;
        Ok(part)
    };
    let u64_of = |b: &[u8]| u64::from_le_bytes(b.try_into().expect("8 bytes"));
    for _ in 0..count {
        let n = take(&mut at, 2)?;
        let n = u16::from_le_bytes([n[0], n[1]]) as usize;
        let name = std::str::from_utf8(take(&mut at, n)?)
            .map_err(|_| "a set name that is not UTF-8")?
            .to_string();
        let offset = u64_of(take(&mut at, 8)?);
        let bytes = u64_of(take(&mut at, 8)?);
        if offset != next {
            return Err(format!(
                "set {name:?} does not start where the one before ends"
            ));
        }
        next = offset
            .checked_add(bytes)
            .ok_or("a set past the largest file")?;
        out.push(Entry {
            name,
            offset,
            len: bytes,
        });
    }
    if at != len {
        return Err("the index holds more than its sets".into());
    }
    if next != file_len {
        return Err(format!(
            "the sets end at byte {next}, and the file at byte {file_len}"
        ));
    }
    Ok(out)
}

/// SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// SHA-256 as lowercase hex.
pub fn hex(digest: &[u8]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}
