//! Contracts known by their code (ADR-0127): the `[[code]]` rows of a pack, how the index
//! answers for them, and what the built-in list holds.

use ct_core::{Address, Chain, EntityCategory as C, LabelLookup};

use crate::builtin::builtin_packs;
use crate::{LabelIndex, PackFile};

const CODE: &str = "0x7a3670f78c75958f13f8579474b348612a80af61fa9b61b2c81c415523f17059";
const PACK: &str = r#"
[pack]
id = "codes"
title = "Codes"
source = "https://example.org/ledger"
licence = "Ledger facts"
as_of = "2026-12-22"
category = "unknown_service"
confidence = "medium"

[[code]]
keccak256 = "0x7a3670f78c75958f13f8579474b348612a80af61fa9b61b2c81c415523f17059"
pays = "0x29D5527CaA78f1946a409FA6aCaf14A0a4A0274b"
contracts = 952460
paying = 465
example = "0xdb3114f00ca19c85ae1702b144a0f5eb7c7b8be2"
"#;

fn pack(text: &str) -> PackFile {
    PackFile::parse(text, "codes.toml").unwrap()
}

#[test]
fn a_code_row_is_checked_and_round_trips() {
    let p = pack(PACK);
    let rows = p.code_rows().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0.chain, Chain::Ethereum);
    assert_eq!(
        rows[0].1.as_str(),
        "0x29d5527caa78f1946a409fa6acaf14a0a4a0274b"
    );
    assert_eq!(pack(&p.to_toml()), p);
    for (from, to, why) in [
        ("\"0x7a36", "\"0x7A36", "is not a code hash"),
        ("\"0x7a36", "\"7a36", "is not a code hash"),
        ("f17059\"", "f170\"", "is not a code hash"),
        ("paying = 465", "paying = 0", "0 of 952460 contracts"),
        (
            "paying = 465",
            "paying = 952461",
            "952461 of 952460 contracts",
        ),
        ("\"0x29D5", "\"0x39D5", "0x39D5527CaA78"),
        ("\"0xdb31", "\"0xdb3", "0xdb314f00ca19"),
        (
            "[[code]]",
            "[[code]]\nchain = \"base\"",
            "on Ethereum only, not on Base",
        ),
    ] {
        let text = PACK.replacen(from, to, 1);
        assert_ne!(text, PACK, "{to}");
        let e = pack(&text).code_rows().unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
    let row = PACK.split_once("[[code]]").unwrap().1;
    let twice = pack(&format!("{PACK}\n[[code]]{row}"));
    let e = twice.code_rows().unwrap_err().to_string();
    assert!(e.contains("listed twice"), "{e}");
}

#[test]
fn the_index_answers_for_a_code_with_what_was_counted() {
    let mut index = LabelIndex::new();
    index.add_pack(pack(PACK), "mine.toml").unwrap();
    assert_eq!(index.len(), 0, "a code is no labelled address");
    assert_eq!(index.packs()[0].codes, 1);
    let f = index.by_code(Chain::Ethereum, CODE).unwrap();
    assert_eq!((f.contracts, f.paying), (952_460, 465));
    assert_eq!(
        (f.source.as_str(), f.as_of.as_deref()),
        ("codes", Some("2026-12-22"))
    );
    assert_eq!(
        index.by_code(Chain::Ethereum, &CODE.to_uppercase().replace("0X", "0x")),
        Some(f)
    );
    // The codes were counted on Ethereum: elsewhere the same code is another's to use.
    assert_eq!(index.by_code(Chain::Base, CODE), None);
    // The pack loaded again replaces what it said; a later pack with the code answers first.
    let newer = PACK.replace("paying = 465", "paying = 500");
    index.add_pack(pack(&newer), "mine.toml").unwrap();
    assert_eq!(index.by_code(Chain::Ethereum, CODE).unwrap().paying, 500);
    let other = PACK
        .replace("id = \"codes\"", "id = \"other\"")
        .replace("paying = 465", "paying = 7");
    index.add_pack(pack(&other), "other.toml").unwrap();
    assert_eq!(
        index.by_code(Chain::Ethereum, CODE).unwrap().source,
        "other"
    );
    let none = PACK.split_once("[[code]]").unwrap().0;
    index.add_pack(pack(none), "mine.toml").unwrap();
    assert_eq!(
        index.by_code(Chain::Ethereum, CODE).unwrap().source,
        "other"
    );
}

/// The built-in list: every code with five or more contracts seen paying, never a wallet that
/// the labels call a contract's pool, a mixer or a thief, and the companies the study named
/// still named by the labels of the wallets their contracts pay.
#[test]
fn the_built_in_codes_are_sound_and_named() {
    let index = LabelIndex::with_builtin().unwrap();
    let (name, text) = builtin_packs()
        .iter()
        .find(|(name, _)| name.starts_with("deposit-contracts"))
        .expect("the list of codes is built in");
    let list = PackFile::parse(text, name).unwrap();
    assert!(list.groups.is_empty() && list.sets.is_empty());
    let mut named = 0;
    for (row, pays) in list.code_rows().unwrap() {
        assert!(row.paying >= 5, "{}", row.keccak256);
        let f = index.by_code(Chain::Ethereum, &row.keccak256).unwrap();
        assert_eq!(f.pays, pays);
        let Some(l) = index.lookup(&pays) else {
            continue;
        };
        named += 1;
        assert!(
            matches!(
                l.category,
                C::Exchange
                    | C::SwapService
                    | C::WalletService
                    | C::PaymentProcessor
                    | C::Gambling
                    | C::Bridge
                    | C::UnknownService
            ),
            "{} pays {pays}, labelled {} ({:?})",
            row.keccak256,
            l.entity,
            l.category
        );
    }
    assert!(
        named >= 38,
        "{named} codes with a label at the wallet they pay"
    );
    for (wallet, entity) in [
        ("0xfbb1b73c4f0bda4f67dca266ce6ef42f520fbb98", "Bittrex"),
        ("0x29d5527caa78f1946a409fa6acaf14a0a4a0274b", "Bitso"),
        ("0x89e51fa8ca5d66cd220baed62ed01e8951aa7c40", "Kraken"),
    ] {
        let wallet = Address::parse(Chain::Ethereum, wallet).unwrap();
        let l = index.lookup(&wallet).unwrap();
        assert!(l.entity.starts_with(entity), "{wallet}: {}", l.entity);
    }
}
