//! Block headers and Merkle proofs: a transaction is in a block if its Merkle branch leads to
//! the root in the block's header, and the header is real if its hash meets the
//! proof-of-work target it states (no easier than Bitcoin's minimum difficulty).
//!
//! What this does not check: that the stated target is the one the chain required at that
//! height (that needs the headers of the whole retarget period). A header made at any
//! difficulty between the minimum and the real one would pass here; what stops it is the
//! next step, every source naming that block at that height (`check.rs`, `block_at`).

use super::raw::{display_hex, from_display_hex, sha256d};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Display hex.
    pub hash: String,
    /// Internal byte order.
    pub merkle_root: [u8; 32],
    pub time: u32,
    pub bits: u32,
}

/// The easiest target Bitcoin allows (difficulty 1, `bits` 0x1d00ffff), big-endian.
fn pow_limit() -> [u8; 32] {
    let mut t = [0u8; 32];
    t[4] = 0xff;
    t[5] = 0xff;
    t
}

/// The target `bits` encodes, big-endian; `None` if negative or overflowing.
pub fn target(bits: u32) -> Option<[u8; 32]> {
    let exponent = (bits >> 24) as usize;
    let mantissa = bits & 0x007f_ffff;
    if bits & 0x0080_0000 != 0 || exponent > 32 {
        return None;
    }
    let mut t = [0u8; 32];
    let m = mantissa.to_be_bytes(); // [0, a, b, c]
    for (k, byte) in m[1..].iter().enumerate() {
        // Byte k of the 3-byte mantissa sits at position 32 - exponent + k (never negative:
        // the exponent is at most 32).
        let pos = 32 + k - exponent;
        if pos < 32 {
            t[pos] = *byte;
        } else if *byte != 0 {
            // Shifted below the last byte: only zeros may be dropped (exponent < 3). Bitcoin
            // Core drops the others too; no real header has such a target (it is below 2^24),
            // so refusing it is only stricter.
            return None;
        }
    }
    Some(t)
}

/// Whether a header's hash (as a big-endian number) meets the target: at or below it, all 32 bytes.
fn meets(hash: &[u8; 32], target: &[u8; 32]) -> bool {
    hash <= target
}

/// Parse an 80-byte header and check its proof of work.
pub fn parse(bytes: &[u8]) -> Result<Header, String> {
    let b: &[u8; 80] = bytes
        .try_into()
        .map_err(|_| format!("a block header is 80 bytes, not {}", bytes.len()))?;
    let digest = sha256d(b);
    let merkle_root: [u8; 32] = b[36..68].try_into().unwrap();
    let time = u32::from_le_bytes(b[68..72].try_into().unwrap());
    let bits = u32::from_le_bytes(b[72..76].try_into().unwrap());
    let target = target(bits).ok_or_else(|| format!("invalid target bits {bits:08x}"))?;
    if target > pow_limit() {
        return Err(format!("target {bits:08x} is easier than Bitcoin allows"));
    }
    let mut value = digest;
    value.reverse(); // the hash as a big-endian number
    if !meets(&value, &target) {
        return Err("header hash does not meet its proof-of-work target".into());
    }
    Ok(Header {
        hash: display_hex(&digest),
        merkle_root,
        time,
        bits,
    })
}

/// The Merkle root a transaction's branch leads to. `branch` holds the sibling hashes from
/// the leaf up (display hex, as Esplora gives them); `pos` is the transaction's position.
pub fn merkle_root(txid: &str, branch: &[String], mut pos: u64) -> Result<[u8; 32], String> {
    let mut h = from_display_hex(txid)?;
    for sibling in branch {
        let s = from_display_hex(sibling)?;
        let mut pair = [0u8; 64];
        if pos & 1 == 0 {
            pair[..32].copy_from_slice(&h);
            pair[32..].copy_from_slice(&s);
        } else {
            pair[..32].copy_from_slice(&s);
            pair[32..].copy_from_slice(&h);
        }
        h = sha256d(&pair);
        pos >>= 1;
    }
    if pos != 0 {
        return Err("position is past the end of the Merkle branch".into());
    }
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The genesis block header.
    const GENESIS: &str = "0100000000000000000000000000000000000000000000000000000000000000000000003ba3edfd7a7b12b27ac72c3e67768f617fc81bc3888a51323a9fb8aa4b1e5e4a29ab5f49ffff001d1dac2b7c";

    #[test]
    fn genesis_header_meets_its_target() {
        let h = parse(&hex::decode(GENESIS).unwrap()).unwrap();
        assert_eq!(
            h.hash,
            "000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f"
        );
        assert_eq!(h.time, 1_231_006_505);
        assert_eq!(h.bits, 0x1d00ffff);
        // The genesis block has one transaction: its txid is the Merkle root.
        let root = merkle_root(
            "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b",
            &[],
            0,
        )
        .unwrap();
        assert_eq!(root, h.merkle_root);
    }

    /// Every byte of the hash counts: one that misses its target in the last byte is refused.
    #[test]
    fn a_hash_just_over_its_target_is_refused() {
        // Block 125,552's target has bytes past the fourth that are not zero.
        let target = target(0x1a44_b9f2).unwrap();
        assert!(meets(&target, &target));
        for k in 0..32 {
            let mut over = target;
            if over[k] < u8::MAX {
                over[k] += 1;
                assert!(!meets(&over, &target), "byte {k}");
            }
            let mut under = target;
            if under[k] > 0 {
                under[k] -= 1;
                assert!(meets(&under, &target), "byte {k}");
            }
        }
    }

    /// A position that does not fit the branch (more bits than the branch has levels) is
    /// refused: the branch would otherwise prove the transaction at a place in the block
    /// it does not have (this check could be removed with no test failing).
    #[test]
    fn a_position_past_the_end_of_the_branch_is_refused() {
        let txid = "4a5e1e4baab89f3a32518a88c31bc87f618f76673e2cc77ab2127b7afdeda33b";
        // No branch: a block of one transaction, at position 0 only.
        assert!(merkle_root(txid, &[], 0).is_ok());
        for pos in [1, 2, u64::MAX] {
            let e = merkle_root(txid, &[], pos).unwrap_err();
            assert!(e.contains("past the end"), "{e}");
        }
        // One level: positions 0 and 1, and they lead to different roots.
        let branch = [txid.to_string()];
        let left = merkle_root(txid, &branch, 0).unwrap();
        let right = merkle_root(txid, &branch, 1).unwrap();
        assert_eq!(left, right, "the same hash on both sides");
        let other = ["00".repeat(32)];
        assert_ne!(
            merkle_root(txid, &other, 0).unwrap(),
            merkle_root(txid, &other, 1).unwrap()
        );
        for pos in [2, 3, 4, 1 << 40] {
            assert!(merkle_root(txid, &branch, pos).is_err(), "position {pos}");
        }
    }

    #[test]
    fn a_changed_header_fails_its_proof_of_work() {
        let mut b = hex::decode(GENESIS).unwrap();
        b[79] ^= 1; // another nonce
        assert!(parse(&b).is_err());
        assert!(parse(&b[..79]).is_err());
    }

    /// A header that meets the target it states is still refused when that target is easier
    /// than Bitcoin's minimum difficulty: otherwise anyone could make a "proof of work" for a
    /// made-up block in a moment (removing the check failed no test).
    #[test]
    fn a_header_easier_than_bitcoin_allows_is_refused() {
        // bits 0x207fffff (the regression-test networks' target: about every second hash
        // meets it) and 0x2000ffff (one in 256), with a nonce found here that meets each.
        for bits in [0x207f_ffffu32, 0x2000_ffff] {
            let mut b = hex::decode(GENESIS).unwrap();
            b[72..76].copy_from_slice(&bits.to_le_bytes());
            let goal = target(bits).unwrap();
            let nonce = (0u32..100_000)
                .find(|n| {
                    b[76..80].copy_from_slice(&n.to_le_bytes());
                    let mut v = sha256d(&b);
                    v.reverse();
                    v <= goal
                })
                .expect("a nonce that meets the easy target");
            b[76..80].copy_from_slice(&nonce.to_le_bytes());
            let e = parse(&b).unwrap_err();
            assert!(e.contains("easier than Bitcoin allows"), "{bits:08x}: {e}");
        }
        // The easiest allowed target itself is accepted (the genesis block states it).
        assert!(parse(&hex::decode(GENESIS).unwrap()).is_ok());
    }

    /// One step over the easiest target is over it: the limit is Bitcoin's own, not a round number near it. The
    /// target is refused before the work is looked at, so no work has to be found for it here.
    #[test]
    fn the_easiest_target_is_bitcoins_own() {
        for bits in [0x1d01_0000u32, 0x1e00_ffff, 0x1f00_ffff] {
            let mut b = hex::decode(GENESIS).unwrap();
            b[72..76].copy_from_slice(&bits.to_le_bytes());
            let e = parse(&b).unwrap_err();
            assert!(e.contains("easier than Bitcoin allows"), "{bits:08x}: {e}");
        }
    }

    #[test]
    fn targets_from_bits() {
        assert_eq!(target(0x1d00ffff).unwrap(), pow_limit());
        let t = target(0x1715a35c).unwrap();
        // 0x15a35c × 256^(0x17 − 3): the mantissa's first byte at position 32 − 0x17 = 9.
        assert!(t[..9].iter().all(|b| *b == 0));
        assert_eq!(&t[9..12], &[0x15, 0xa3, 0x5c]);
        assert!(t[12..].iter().all(|b| *b == 0));
        assert!(target(0x1d80ffff).is_none());
        assert!(target(0x2100ffff).is_none());
        // The largest exponent: the mantissa fills the first three bytes.
        let t = target(0x2012_3456).unwrap();
        assert_eq!(&t[..3], &[0x12, 0x34, 0x56]);
        assert!(t[3..].iter().all(|b| *b == 0));
        // Exponents under 3 shift the mantissa below the last byte: zeros may be dropped,
        // any other byte is refused (stricter than Bitcoin Core, which drops it).
        let t = target(0x0112_0000).unwrap();
        assert_eq!(t[31], 0x12);
        assert!(t[..31].iter().all(|b| *b == 0));
        assert!(target(0x0112_3456).is_none());
        assert!(target(0x0212_3400).is_some());
        assert!(target(0x0212_3456).is_none());
    }
}
