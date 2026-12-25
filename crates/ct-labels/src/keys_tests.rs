//! Shared-signature addresses known by a company's keys (ADR-0132): the `[[key]]` rows of a
//! pack, how the index answers for them, and what the built-in list holds.

use ct_core::LabelLookup;

use crate::builtin::builtin_packs;
use crate::{LabelIndex, PackFile};

const X: &str = "78143ae674b77ed33bdc93abdea3b13cf5e13e849f5a8bdf86fffdecb26f230a";
const PACK: &str = r#"
[pack]
id = "keys"
title = "Keys"
source = "https://example.org/ledger"
licence = "Ledger facts"
as_of = "2026-12-24"
category = "unknown_service"
confidence = "medium"

[[key]]
keys = ["78143ae674b77ed33bdc93abdea3b13cf5e13e849f5a8bdf86fffdecb26f230a"]
needs = 2
of = 2
named_by = "3Cbspp2C4nb8gQc8o66zB4au3dTHCgUeK5"
addresses = 684
named = 680
example = "3Cbspp2C4nb8gQc8o66zB4au3dTHCgUeK5"
"#;

fn pack(text: &str) -> PackFile {
    PackFile::parse(text, "keys.toml").unwrap()
}

#[test]
fn a_key_row_is_checked_and_round_trips() {
    let p = pack(PACK);
    assert_eq!(p.key_rows().unwrap().len(), 1);
    assert_eq!(pack(&p.to_toml()), p);
    for (from, to, why) in [
        ("[\"78143a", "[\"78143A", "is not the x coordinate"),
        ("[\"78143a", "[\"0278143a", "is not the x coordinate"),
        (
            "keys = [\"78143ae674b77ed33bdc93abdea3b13cf5e13e849f5a8bdf86fffdecb26f230a\"]",
            "keys = []",
            "a row of 0 keys",
        ),
        ("needs = 2", "needs = 3", "3 of 2 to sign"),
        ("needs = 2", "needs = 0", "0 of 2 to sign"),
        ("of = 2", "of = 17", "2 of 17 to sign"),
        ("named = 680", "named = 685", "685 of 684 addresses"),
        ("named = 680", "named = 0", "0 of 684 addresses"),
        ("named_by = \"3C", "named_by = \"3D", "3Dbspp2C4nb8"),
        ("example = \"3C", "example = \"3D", "3Dbspp2C4nb8"),
    ] {
        let text = PACK.replacen(from, to, 1);
        assert_ne!(text, PACK, "{to}");
        let e = pack(&text).key_rows().unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
    let row = PACK.split_once("[[key]]").unwrap().1;
    let e = pack(&format!("{PACK}\n[[key]]{row}"))
        .key_rows()
        .unwrap_err();
    assert!(e.to_string().contains("listed twice"), "{e}");
}

#[test]
fn the_index_answers_for_a_key_with_what_was_counted() {
    let mut index = LabelIndex::new();
    index.add_pack(pack(PACK), "mine.toml").unwrap();
    assert_eq!(index.len(), 0, "a key is no labelled address");
    assert_eq!(index.packs()[0].keys, 1);
    let f = index.by_key(X).unwrap();
    assert_eq!((f.needs, f.of, f.addresses, f.named), (2, 2, 684, 680));
    assert_eq!(
        (f.source.as_str(), f.as_of.as_deref()),
        ("keys", Some("2026-12-24"))
    );
    assert_eq!(index.by_key(&"0".repeat(64)), None);
    // The pack loaded again replaces what it said, and one without the row takes it back.
    index
        .add_pack(
            pack(&PACK.replace("named = 680", "named = 684")),
            "mine.toml",
        )
        .unwrap();
    assert_eq!(index.by_key(X).unwrap().named, 684);
    let none = PACK.split_once("[[key]]").unwrap().0;
    index.add_pack(pack(none), "mine.toml").unwrap();
    assert_eq!(index.by_key(X), None);
}

/// The built-in list: every row was seen in many addresses with one name, and the companies the
/// labels already know are still named by the address the row points at.
#[test]
fn the_built_in_keys_are_sound_and_named() {
    let index = LabelIndex::with_builtin().unwrap();
    let (name, text) = builtin_packs()
        .iter()
        .find(|(name, _)| name.starts_with("company-keys"))
        .expect("the list of keys is built in");
    let list = PackFile::parse(text, name).unwrap();
    assert!(list.groups.is_empty() && list.sets.is_empty() && list.codes.is_empty());
    let mut names = Vec::new();
    for (row, named_by) in list.key_rows().unwrap() {
        assert!(row.named >= 100 && row.named * 2 > row.addresses);
        for k in &row.keys {
            assert_eq!(index.by_key(k).unwrap().named_by, named_by);
        }
        if let Some(l) = index.lookup(&named_by) {
            assert!(
                l.category.is_endpoint() || l.entity.is_empty(),
                "{}",
                l.entity
            );
            names.push(l.entity);
        }
    }
    for company in ["BitMEX", "Bit-x", "MoonBit.co.in"] {
        assert!(names.iter().any(|n| n == company), "{company}: {names:?}");
    }
}
