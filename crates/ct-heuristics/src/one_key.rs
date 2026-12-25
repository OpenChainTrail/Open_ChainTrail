//! One key, many addresses (TRACING.md §3.7, ADR-0133). A single-key address is made from its
//! public key alone, by a fixed recipe: five forms on Bitcoin, one address on Ethereum and its
//! rollups, one on Tron. A payment out of a Bitcoin address shows the key, so it also shows
//! those other addresses, and whoever holds the one can spend from them all.

use std::collections::HashSet;
use std::sync::OnceLock;

use ct_core::{Address, BitcoinAddressKind, Chain};
use k256::elliptic_curve::ops::Reduce;
use k256::elliptic_curve::point::AffineCoordinates;
use k256::elliptic_curve::sec1::ToSec1Point;
use k256::elliptic_curve::{BatchNormalize, FieldBytes};
use k256::{AffinePoint, ProjectivePoint, PublicKey, Scalar, Secp256k1};
use ripemd::Ripemd160;
use sha2::{Digest, Sha256};
use sha3::Keccak256;

/// A public key, and what can be worked out from it alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    point: AffinePoint,
    /// As Bitcoin writes it: the 33 bytes of the shorter form.
    short: Vec<u8>,
    /// The 65 bytes of the older form: 4, then both coordinates.
    long: Vec<u8>,
}

pub(crate) fn hash160(bytes: &[u8]) -> [u8; 20] {
    <Ripemd160 as ripemd::Digest>::digest(Sha256::digest(bytes)).into()
}

pub(crate) fn bitcoin(kind: BitcoinAddressKind, program: &[u8]) -> Address {
    Address::bitcoin_from_program(kind, program).expect("a program of this kind's length")
}

impl Key {
    /// A key in hex, in either form. `None` for anything that is no point of the curve.
    pub fn parse(hex_key: &str) -> Option<Key> {
        let point = *PublicKey::from_sec1_bytes(&hex::decode(hex_key).ok()?)
            .ok()?
            .as_affine();
        Some(Key {
            point,
            short: point.to_sec1_point(true).as_bytes().to_vec(),
            long: point.to_sec1_point(false).as_bytes().to_vec(),
        })
    }

    /// The account's 20 bytes, the same on Ethereum, its rollups and Tron.
    fn account(&self) -> [u8; 20] {
        let hash = <Keccak256 as sha3::Digest>::digest(&self.long[1..]);
        hash[12..].try_into().expect("20 of 32 bytes")
    }

    /// The account this key runs on Ethereum (and, as the same text, on its rollups).
    pub fn ethereum(&self) -> Address {
        Address::parse(
            Chain::Ethereum,
            &format!("0x{}", hex::encode(self.account())),
        )
        .expect("20 bytes in hex")
    }

    /// The account this key runs on Tron.
    pub fn tron(&self) -> Address {
        Address::tron_from_hex(&format!("41{}", hex::encode(self.account())))
            .expect("20 bytes in hex")
    }

    /// The addresses this key runs on Bitcoin, one for each form a wallet makes of one key.
    pub fn bitcoin(&self) -> Vec<Address> {
        let hash = hash160(&self.short);
        let mut wrapped = vec![0x00, 0x14];
        wrapped.extend_from_slice(&hash);
        let mut all = vec![
            bitcoin(BitcoinAddressKind::P2pkh, &hash),
            bitcoin(BitcoinAddressKind::P2pkh, &hash160(&self.long)),
            bitcoin(BitcoinAddressKind::P2sh, &hash160(&wrapped)),
            bitcoin(BitcoinAddressKind::P2wpkh, &hash),
        ];
        all.extend(
            self.taproot()
                .map(|x| bitcoin(BitcoinAddressKind::P2tr, &x)),
        );
        all
    }

    /// The key a wallet's taproot address shows when the address has no script (BIP 86): this
    /// one, moved by a number made from itself.
    fn taproot(&self) -> Option<[u8; 32]> {
        let x = &self.short[1..];
        let tag = Sha256::digest(b"TapTweak");
        let tweak: [u8; 32] = Sha256::new()
            .chain_update(tag)
            .chain_update(tag)
            .chain_update(x)
            .finalize()
            .into();
        // The one of the two points with this x whose y is even.
        let mut even = vec![0x02];
        even.extend_from_slice(x);
        let even = *PublicKey::from_sec1_bytes(&even).ok()?.as_affine();
        let moved = ProjectivePoint::GENERATOR * scalar(&tweak) + even;
        Some(moved.to_affine().x().into())
    }

    /// Whether the private key is no secret: one of the numbers from 1 to 1,048,576, or made
    /// from a phrase everybody tries. Anybody can spend from such an address, so what is known
    /// of one of its addresses says nothing of the others.
    pub fn is_no_secret(&self) -> bool {
        phrases().contains(&start_of(&self.point)) || self.is_small_number()
    }

    /// Whether the private key is a number from 1 to [`SMALL_NUMBERS`]. The point is stepped
    /// down in strides; one of the steps lands within [`NEAR`] of nought, on either side, where
    /// every point is known.
    fn is_small_number(&self) -> bool {
        let near = near_nought();
        let stride = (ProjectivePoint::GENERATOR * Scalar::from(STRIDE)).to_affine();
        let mut at = ProjectivePoint::from(self.point);
        let mut left = SMALL_NUMBERS.div_ceil(STRIDE) + 1;
        while left > 0 {
            let mut steps = [ProjectivePoint::IDENTITY; CHUNK];
            for step in &mut steps {
                *step = at;
                at -= stride;
            }
            // Nought itself has no coordinates: the stride before it is not that far down.
            if steps.contains(&ProjectivePoint::IDENTITY) {
                return true;
            }
            let found = ProjectivePoint::batch_normalize(&steps)
                .iter()
                .any(|p| near.contains(&start_of(p)));
            if found {
                return true;
            }
            left = left.saturating_sub(CHUNK as u64);
        }
        false
    }
}

/// Whether the account `address` is run by a private key everybody knows: one of the first
/// numbers or a famous phrase ([`PHRASES`]). Less than [`Key::is_no_secret`] tells, which needs
/// the public key: an account's address alone does not give it.
pub fn is_known_account(address: &Address) -> bool {
    static KNOWN: OnceLock<HashSet<String>> = OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let famous = PHRASES
            .iter()
            .map(|p| ProjectivePoint::GENERATOR * scalar(&Sha256::digest(p.as_bytes()).into()));
        let mut points: Vec<ProjectivePoint> = famous.collect();
        let mut at = ProjectivePoint::GENERATOR;
        for _ in 0..NEAR {
            points.push(at);
            at += AffinePoint::GENERATOR;
        }
        points
            .iter()
            .filter_map(|p| Key::parse(&hex::encode(p.to_affine().to_sec1_point(true).as_bytes())))
            .map(|k| hex::encode(k.account()))
            .collect()
    });
    address.account_hex().is_some_and(|h| known.contains(&h))
}

/// Private keys up to this number are tried by everybody (the "bitcoin puzzle" and many a
/// first experiment lie among them).
const SMALL_NUMBERS: u64 = 1 << 20;

/// The points known by heart lie this near to nought, on either side.
const NEAR: u64 = 2048;

/// How far each step goes down: the known points on both sides, and nought.
const STRIDE: u64 = 2 * NEAR + 1;

/// Points turned into coordinates at once.
const CHUNK: usize = 64;

/// The first eight bytes of a point's x, which a point and its opposite share.
fn start_of(p: &AffinePoint) -> [u8; 8] {
    let x: [u8; 32] = p.x().into();
    x[..8].try_into().expect("8 of 32 bytes")
}

/// The points of the numbers 1 to [`NEAR`].
fn near_nought() -> &'static HashSet<[u8; 8]> {
    static POINTS: OnceLock<HashSet<[u8; 8]>> = OnceLock::new();
    POINTS.get_or_init(|| {
        let mut all = HashSet::new();
        let mut at = ProjectivePoint::GENERATOR;
        while (all.len() as u64) < NEAR {
            let mut points = [ProjectivePoint::IDENTITY; CHUNK];
            for p in &mut points {
                *p = at;
                at += AffinePoint::GENERATOR;
            }
            all.extend(
                ProjectivePoint::batch_normalize(&points)
                    .iter()
                    .map(start_of),
            );
        }
        all
    })
}

fn scalar(bytes: &[u8; 32]) -> Scalar {
    let bytes: FieldBytes<Secp256k1> = (*bytes).into();
    <Scalar as Reduce<FieldBytes<Secp256k1>>>::reduce(&bytes)
}

/// Phrases whose SHA-256 has been used as a private key ("brain wallets") and is tried by
/// everybody since. Not every such phrase: the ones known best.
const PHRASES: &[&str] = &[
    "",
    " ",
    "0",
    "1",
    "123",
    "1234",
    "12345",
    "123456",
    "1234567890",
    "a",
    "abc",
    "abc123",
    "admin",
    "apple",
    "asdf",
    "bitcoin",
    "bitcoin is awesome",
    "blockchain",
    "brainwallet",
    "cat",
    "computer",
    "correct horse battery staple",
    "dog",
    "god",
    "hello",
    "hello world",
    "Hello World",
    "how much wood could a woodchuck chuck if a woodchuck could chuck wood",
    "iloveyou",
    "just another brick in the wall",
    "letmein",
    "love",
    "money",
    "nothing",
    "password",
    "password1",
    "private key",
    "qwerty",
    "satoshi",
    "Satoshi Nakamoto",
    "satoshi nakamoto",
    "secret",
    "test",
    "testing",
    "the quick brown fox jumps over the lazy dog",
    "The quick brown fox jumps over the lazy dog",
    "to be or not to be",
    "wallet",
];

/// The points of [`PHRASES`].
fn phrases() -> &'static HashSet<[u8; 8]> {
    static POINTS: OnceLock<HashSet<[u8; 8]>> = OnceLock::new();
    POINTS.get_or_init(|| {
        PHRASES
            .iter()
            .map(|p| {
                let secret: [u8; 32] = Sha256::digest(p.as_bytes()).into();
                start_of(&(ProjectivePoint::GENERATOR * scalar(&secret)).to_affine())
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Vectors {
        keys: Vec<Vector>,
    }

    #[derive(serde::Deserialize)]
    struct Vector {
        public_key: String,
        p2pkh_compressed: String,
        p2pkh_uncompressed: String,
        p2sh_p2wpkh: String,
        p2wpkh: String,
        p2tr_bip86: String,
        ethereum: String,
        tron: String,
    }

    /// The point of a private key, as text.
    fn public(secret: Scalar) -> String {
        let p = (ProjectivePoint::GENERATOR * secret).to_affine();
        hex::encode(p.to_sec1_point(true).as_bytes())
    }

    /// Keys made for the test, their addresses made by two programs that share nothing with
    /// this one (the linking study's Python and Rust).
    #[test]
    fn a_keys_addresses_are_those_two_other_programs_made() {
        let v: Vectors =
            serde_json::from_str(include_str!("one_key/vectors.json")).expect("the vectors");
        assert_eq!(v.keys.len(), 8);
        for k in v.keys {
            let key = Key::parse(&k.public_key).expect("a key");
            let text: Vec<String> = key.bitcoin().iter().map(Address::to_string).collect();
            assert_eq!(
                text,
                [
                    k.p2pkh_compressed,
                    k.p2pkh_uncompressed,
                    k.p2sh_p2wpkh,
                    k.p2wpkh,
                    k.p2tr_bip86
                ]
            );
            assert_eq!(key.ethereum().eip55().as_deref(), Some(&*k.ethereum));
            assert_eq!(key.tron().as_str(), k.tron);
            // The older form of the same key is the same key.
            assert_eq!(Key::parse(&hex::encode(&key.long)), Some(key.clone()));
            assert!(!key.is_no_secret());
        }
    }

    /// The accounts of the numbers and phrases everybody tries, by their address alone.
    #[test]
    fn an_account_everybody_can_guess_is_known_by_its_address() {
        let account = |secret: Scalar| Key::parse(&public(secret)).expect("a key").ethereum();
        for n in [1, 2, NEAR] {
            assert!(is_known_account(&account(Scalar::from(n))), "{n}");
        }
        let secret: [u8; 32] = Sha256::digest(b"password").into();
        let key = Key::parse(&public(scalar(&secret))).expect("a key");
        assert!(is_known_account(&key.ethereum()) && is_known_account(&key.tron()));
        assert!(!is_known_account(&account(Scalar::from(NEAR + 1))));
        assert!(
            !is_known_account(&key.bitcoin()[0]),
            "Bitcoin shows its key"
        );
    }

    #[test]
    fn what_is_no_key_gives_none() {
        for bad in [
            "",
            "02",
            "zz",
            "00",
            &format!("02{}", "ff".repeat(32)),
            &"04".repeat(65),
        ] {
            assert_eq!(Key::parse(bad), None, "{bad}");
        }
    }

    /// Every number up to the limit is known, wherever the strides fall, and the first past
    /// what the last stride reaches is not.
    #[test]
    fn a_private_key_everybody_can_guess_is_known() {
        for n in [
            1,
            2,
            NEAR,
            NEAR + 1,
            STRIDE - 1,
            STRIDE,
            STRIDE + 1,
            STRIDE * CHUNK as u64,
            STRIDE * CHUNK as u64 + NEAR,
            STRIDE * CHUNK as u64 + NEAR + 1,
            777_777,
            SMALL_NUMBERS - 1,
            SMALL_NUMBERS,
        ] {
            let key = Key::parse(&public(Scalar::from(n))).expect("a key");
            assert!(key.is_no_secret(), "{n}");
        }
        for n in [SMALL_NUMBERS * 2, u64::from(u32::MAX), u64::MAX] {
            let key = Key::parse(&public(Scalar::from(n))).expect("a key");
            assert!(!key.is_no_secret(), "{n}");
        }
        // The key of the number 1, as every wallet writes its addresses.
        let one = Key::parse(&public(Scalar::ONE)).expect("a key");
        assert_eq!(
            one.ethereum().as_str(),
            "0x7e5f4552091a69125d5dfcb7b8c2659029395bdf"
        );
        assert_eq!(
            one.bitcoin()[0].as_str(),
            "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH"
        );
    }

    #[test]
    fn a_private_key_made_from_a_famous_phrase_is_known() {
        for p in ["password", "correct horse battery staple", ""] {
            let secret: [u8; 32] = Sha256::digest(p.as_bytes()).into();
            let key = Key::parse(&public(scalar(&secret))).expect("a key");
            assert!(key.is_no_secret(), "{p}");
        }
        // The address "correct horse battery staple" is famous for.
        let secret: [u8; 32] = Sha256::digest(b"correct horse battery staple").into();
        let key = Key::parse(&public(scalar(&secret))).expect("a key");
        assert_eq!(
            key.bitcoin()[1].as_str(),
            "1JwSSubhmg6iPtRjtyqhUYYH7bZg3Lfy1T"
        );
        let secret: [u8; 32] = Sha256::digest(b"a phrase nobody would think of 7421").into();
        assert!(!Key::parse(&public(scalar(&secret))).unwrap().is_no_secret());
    }
}
