//! Labels looked up, added and removed.

use super::*;

/// A label is looked up on the chain the trace is on: the same hex address on a rollup
/// is not Ethereum's party (audit LA-11).
#[test]
fn a_label_lookup_with_a_chain_answers_for_that_chain() {
    let dir = tempfile::tempdir().unwrap();
    let hex = "0x00000000000000000000000000000000000000aa";
    std::fs::write(
        dir.path().join("two-chains.toml"),
        format!(
            r#"[pack]
id = "two-chains"
title = "One address on two chains"
source = "test"
licence = "test"
category = "exchange"
confidence = "medium"

[[group]]
entity = "Party on Ethereum"
ethereum = ["{hex}"]

[[group]]
entity = "Party on Base"
base = ["{hex}"]
"#
        ),
    )
    .unwrap();
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig {
            extra_labels: Some(dir.path().to_path_buf()),
            ..ServiceConfig::in_folder(&dir.path().join("app"))
        },
        None,
    )
    .unwrap();
    let names = |chain: Option<Chain>| -> Vec<String> {
        s.label_lookup(LabelLookupRequest {
            address: hex.to_uppercase().replace("0X", "0x"),
            chain,
        })
        .unwrap()
        .into_iter()
        .filter(|l| l.pack == "two-chains")
        .map(|l| l.entity)
        .collect()
    };
    assert_eq!(names(Some(Chain::Base)), ["Party on Base"]);
    assert_eq!(names(Some(Chain::Ethereum)), ["Party on Ethereum"]);
    // Without a chain a 0x address is Ethereum's, as before.
    assert_eq!(names(None), ["Party on Ethereum"]);
    assert!(names(Some(Chain::Arbitrum)).is_empty());
    // An address that is not one of the chain named is refused.
    assert!(
        s.label_lookup(LabelLookupRequest {
            address: hex.into(),
            chain: Some(Chain::Tron),
        })
        .is_err()
    );
}

/// A label the user adds for a rollup address is stored under that chain, so a trace on
/// the rollup meets it and Ethereum's address of the same hex does not (audit LA-11).
#[test]
fn a_label_added_with_a_chain_is_kept_for_that_chain() {
    let dir = tempfile::tempdir().unwrap();
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig::in_folder(dir.path()),
        None,
    )
    .unwrap();
    let hex = "0x00000000000000000000000000000000000000bb";
    let added = s
        .label_add(AddLabelRequest {
            address: hex.into(),
            chain: Some(Chain::Base),
            entity: "Mine on Base".into(),
            category: ct_core::EntityCategory::Exchange,
            confidence: ct_core::Confidence::Low,
            note: None,
            source: None,
        })
        .unwrap();
    assert_eq!(added.len(), 1);
    let on = |chain: Chain| {
        s.label_lookup(LabelLookupRequest {
            address: hex.into(),
            chain: Some(chain),
        })
        .unwrap()
        .into_iter()
        .map(|l| l.entity)
        .collect::<Vec<_>>()
    };
    assert_eq!(on(Chain::Base), ["Mine on Base"]);
    assert!(on(Chain::Ethereum).is_empty());
    let text = std::fs::read_to_string(dir.path().join("labels/user.toml")).unwrap();
    assert!(text.contains("base = ["), "{text}");
    // A chain the address cannot be on is refused, nothing written.
    assert!(
        s.label_add(AddLabelRequest {
            address: hex.into(),
            chain: Some(Chain::Bitcoin),
            entity: "x".into(),
            category: ct_core::EntityCategory::Exchange,
            confidence: ct_core::Confidence::Low,
            note: None,
            source: None,
        })
        .is_err()
    );
}

/// "Remove my label" takes away the user's own label only, on its chain; a built-in label at
/// the same address stays, and a name only a built-in pack gives cannot be removed:
/// there was no other way than editing the file.
#[test]
fn only_the_users_own_label_can_be_removed() {
    let dir = tempfile::tempdir().unwrap();
    let s = AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig::in_folder(dir.path()),
        None,
    )
    .unwrap();
    // Sanctioned by OFAC (the built-in `ofac-sdn` pack).
    let tron = "TUoixKFaWVsHxGWgnYyMzpkrT22YqU7VvH";
    let names = |labels: Vec<LabelView>| {
        let mut n: Vec<String> = labels.into_iter().map(|l| l.entity).collect();
        n.sort();
        n
    };
    let mine = s
        .label_add(AddLabelRequest {
            address: tron.into(),
            chain: None,
            entity: "My note on it".into(),
            category: ct_core::EntityCategory::Scam,
            confidence: ct_core::Confidence::Low,
            note: None,
            source: None,
        })
        .unwrap();
    assert_eq!(names(mine), ["ISIL KHORASAN", "My note on it"]);
    let remove = |entity: &str| {
        s.label_remove(RemoveLabelRequest {
            address: tron.into(),
            chain: None,
            entity: entity.into(),
        })
    };
    // A built-in label is not the user's to remove.
    let e = remove("ISIL KHORASAN").unwrap_err();
    assert_eq!(e.kind, ErrorKind::NotFound);
    assert!(
        e.message.contains("Built-in labels cannot be removed"),
        "{e}"
    );
    assert_eq!(names(remove("My note on it").unwrap()), ["ISIL KHORASAN"]);
    // Gone after a restart too.
    let again = AppService::with_provider(
        Box::new(MemoryBitcoin::new([])),
        ServiceConfig::in_folder(dir.path()),
        None,
    )
    .unwrap();
    let now = again
        .label_lookup(LabelLookupRequest {
            address: tron.into(),
            chain: None,
        })
        .unwrap();
    assert_eq!(names(now), ["ISIL KHORASAN"]);
    assert_eq!(
        remove("My note on it").unwrap_err().kind,
        ErrorKind::NotFound
    );
}

#[test]
fn user_labels_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let a = Address::parse(Chain::Bitcoin, "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").unwrap();
    let path = labels::add_user_label(
        dir.path(),
        &a,
        "Genesis",
        ct_core::EntityCategory::Individual,
        ct_core::Confidence::Low,
        Some("note".into()),
        None,
    )
    .unwrap();
    let mut index = ct_labels::LabelIndex::new();
    index.load_dir(path.parent().unwrap()).unwrap();
    assert_eq!(index.lookup(&a).unwrap().entity, "Genesis");
    assert!(
        labels::add_user_label(
            dir.path(),
            &a,
            "x",
            ct_core::EntityCategory::Individual,
            ct_core::Confidence::Certain,
            None,
            None
        )
        .is_err()
    );
}
