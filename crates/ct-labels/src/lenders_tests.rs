//! Tron wallets that pay the fees of one company's deposit addresses only (ADR-0150): the
//! `[[lender]]` rows of a pack, how the index answers for them, and what the built-in list holds.

use ct_core::{Address, Chain, Confidence, LabelLookup};

use crate::builtin::builtin_packs;
use crate::{LabelIndex, PackFile};

const LENDER: &str = "TSCsF4wVuwvYKfVtTnzsTrfjRYs2m11rAy";
const PACK: &str = r#"
[pack]
id = "lenders"
title = "Lenders"
source = "https://example.org/ledger"
licence = "Ledger facts"
as_of = "2026-12-26"
category = "unknown_service"
confidence = "medium"

[[lender]]
address = "TSCsF4wVuwvYKfVtTnzsTrfjRYs2m11rAy"
first = "2026-04-20"
last = "2026-12-23"
periods = 8
addresses = 4683
"#;

fn pack(text: &str) -> PackFile {
    PackFile::parse(text, "lenders.toml").unwrap()
}

#[test]
fn a_lender_row_is_checked_and_round_trips() {
    let p = pack(PACK);
    assert_eq!(p.lender_rows().unwrap().len(), 1);
    assert_eq!(pack(&p.to_toml()), p);
    for (from, to, why) in [
        ("\"TSCsF4", "\"TSCsF5", "TSCsF5"),
        ("2026-04-20", "2026-13-20", "is not a date"),
        ("2026-04-20", "2026-12-24", "seen from 2026-12-24"),
        ("periods = 8", "periods = 0", "in 0 periods"),
        ("addresses = 4683", "addresses = 0", "with 0 addresses"),
    ] {
        let text = PACK.replacen(from, to, 1);
        assert_ne!(text, PACK, "{to}");
        let e = pack(&text).lender_rows().unwrap_err().to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
    let row = PACK.split_once("[[lender]]").unwrap().1;
    let e = pack(&format!("{PACK}\n[[lender]]{row}"))
        .lender_rows()
        .unwrap_err();
    assert!(e.to_string().contains("listed twice"), "{e}");
}

#[test]
fn the_index_answers_for_a_lender_and_gives_it_no_label() {
    let at = Address::parse(Chain::Tron, LENDER).unwrap();
    let mut index = LabelIndex::new();
    index.add_pack(pack(PACK), "mine.toml").unwrap();
    assert_eq!(index.len(), 0, "a lender is no labelled address");
    assert_eq!(index.lookup(&at), None);
    assert_eq!(index.packs()[0].lenders, 1);
    let l = index.fee_lender(&at).unwrap();
    assert_eq!((l.periods, l.addresses), (8, 4683));
    assert_eq!((l.first, l.last), (1_776_643_200, 1_797_984_000));
    assert_eq!(
        (l.source.as_str(), l.as_of.as_deref()),
        ("lenders", Some("2026-12-26"))
    );
    // The pack loaded again replaces what it said, and one without the row takes it back.
    index
        .add_pack(
            pack(&PACK.replace("periods = 8", "periods = 9")),
            "mine.toml",
        )
        .unwrap();
    assert_eq!(index.fee_lender(&at).unwrap().periods, 9);
    let none = PACK.split_once("[[lender]]").unwrap().0;
    index.add_pack(pack(none), "mine.toml").unwrap();
    assert_eq!(index.fee_lender(&at), None);
}

/// Two packs list the wallet: the one loaded last answers, and the other again when it is gone.
#[test]
fn of_two_packs_with_one_lender_the_last_loaded_answers() {
    let at = Address::parse(Chain::Tron, LENDER).unwrap();
    let other = PACK
        .replace("id = \"lenders\"", "id = \"later\"")
        .replace("periods = 8", "periods = 3");
    let mut index = LabelIndex::new();
    index.add_pack(pack(PACK), "mine.toml").unwrap();
    index.add_pack(pack(&other), "later.toml").unwrap();
    let l = index.fee_lender(&at).unwrap();
    assert_eq!((l.source.as_str(), l.periods), ("later", 3));
    let none = other.split_once("[[lender]]").unwrap().0;
    index.add_pack(pack(none), "later.toml").unwrap();
    let l = index.fee_lender(&at).unwrap();
    assert_eq!((l.source.as_str(), l.periods), ("lenders", 8));
}

/// The built-in list: every lender carries one company's label, sure enough to pass on.
#[test]
fn the_built_in_lenders_are_named_by_their_own_labels() {
    let index = LabelIndex::with_builtin().unwrap();
    let (name, text) = builtin_packs()
        .iter()
        .find(|(name, _)| name.starts_with("energy-lenders"))
        .expect("the list of lenders is built in");
    let list = PackFile::parse(text, name).unwrap();
    assert!(list.groups.is_empty() && list.sets.is_empty() && list.keys.is_empty());
    let rows = list.lender_rows().unwrap();
    assert!(rows.len() >= 40, "{}", rows.len());
    for (_, address, ..) in rows {
        assert!(index.fee_lender(&address).is_some());
        let label = index.lookup(&address).expect("a lender has a label");
        assert!(label.claim.confidence() >= Confidence::Medium, "{address}");
        assert!(!label.entity.is_empty(), "{address}");
    }
}
