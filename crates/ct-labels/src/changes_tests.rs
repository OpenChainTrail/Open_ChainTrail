//! Addresses that a wallet's change comes back to (ADR-0149): the `[[change]]` rows of a pack, what
//! the index adds to a label for them, and the built-in list.

use ct_core::entity::CHANGE_COMES_BACK;
use ct_core::{Address, Chain, Confidence, LabelLookup};

use crate::builtin::builtin_packs;
use crate::{LabelIndex, PackFile};

const CHANGELLY: &str = "1ArG3JwEbF4WrCiEnXQXUAgQumAVzqnQHD";
const HEAD: &str = r#"
[pack]
id = "ID"
title = "Test"
source = "https://example.org/ledger"
licence = "Ledger facts"
as_of = "2026-12-26"
category = "unknown_service"
confidence = "medium"
"#;
const ROW: &str = r#"
[[change]]
address = "1ArG3JwEbF4WrCiEnXQXUAgQumAVzqnQHD"
paid = 399
left_over = 293
paid_back = 1566
named = 33
"#;

fn pack(id: &str, body: &str) -> PackFile {
    PackFile::parse(&(HEAD.replace("ID", id) + body), "t.toml").unwrap()
}

fn btc(a: &str) -> Address {
    Address::parse(Chain::Bitcoin, a).unwrap()
}

#[test]
fn a_change_row_is_checked_and_round_trips() {
    let p = pack("changes", ROW);
    assert_eq!(p.change_rows().unwrap().len(), 1);
    assert_eq!(PackFile::parse(&p.to_toml(), "t.toml").unwrap(), p);
    for (from, to, why) in [
        ("left_over = 293", "left_over = 400", "400 of 399"),
        ("named = 33", "named = 294", "294 of them"),
        ("named = 33", "named = 0", "0 of them"),
        ("paid_back = 1566", "paid_back = 0", "0 paid back"),
        ("\"1ArG", "\"1BrG", "1BrG3"),
    ] {
        let bad = pack("changes", &ROW.replacen(from, to, 1));
        let e = bad.change_rows().unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
        assert!(LabelIndex::default().add_pack(bad, "t").is_err(), "{to}");
    }
    let twice = pack("changes", &format!("{ROW}{ROW}"));
    let e = twice.change_rows().unwrap_err().to_string();
    assert!(e.contains("listed twice"), "{e}");
}

/// The row names nobody: it adds its words to the label the address has, and to no other.
#[test]
fn a_row_adds_its_words_to_the_label_and_labels_nothing_itself() {
    let named = |note: &str| {
        pack(
            "names",
            &format!(
                "[[group]]\nentity = \"Example Swap\"\ncategory = \"swap_service\"\n{note}bitcoin = [\"{CHANGELLY}\", \"1BoatSLRHtKNngkdXEeobR76b53LETtpyT\"]\n"
            ),
        )
    };
    let mut index = LabelIndex::default();
    index.add_pack(pack("changes", ROW), "t").unwrap();
    assert_eq!(index.lookup(&btc(CHANGELLY)), None);
    index.add_pack(named(""), "t").unwrap();
    let note = |i: &LabelIndex, a: &str| i.lookup(&btc(a)).unwrap().note;
    assert_eq!(note(&index, CHANGELLY).as_deref(), Some(CHANGE_COMES_BACK));
    assert_eq!(note(&index, "1BoatSLRHtKNngkdXEeobR76b53LETtpyT"), None);
    index
        .add_pack(named("note = \"Its wallet.\"\n"), "t")
        .unwrap();
    assert_eq!(
        note(&index, CHANGELLY).unwrap(),
        format!("Its wallet; {CHANGE_COMES_BACK}")
    );
    // The pack replaced by one without the row: the words go with it.
    index.add_pack(pack("changes", ""), "t").unwrap();
    assert_eq!(note(&index, CHANGELLY).as_deref(), Some("Its wallet."));
}

#[test]
fn the_built_in_list_adds_to_labels_that_every_user_has() {
    let index = LabelIndex::with_builtin().unwrap();
    let (file, text) = builtin_packs()
        .iter()
        .find(|(name, _)| *name == "change-addresses.toml")
        .unwrap();
    let pack = PackFile::parse(text, file).unwrap();
    let rows: Vec<Address> = pack
        .change_rows()
        .unwrap()
        .into_iter()
        .map(|(_, a)| a)
        .collect();
    assert_eq!(rows.len(), 27);
    for a in &rows {
        let l = index
            .lookup(a)
            .unwrap_or_else(|| panic!("{a} has no label"));
        assert!(l.claim.confidence() >= Confidence::Medium, "{l:?}");
        assert!(l.note.unwrap().ends_with(CHANGE_COMES_BACK), "{a}");
    }
    let l = index.lookup(&btc(CHANGELLY)).unwrap();
    assert_eq!(l.entity, "Changelly");
}
