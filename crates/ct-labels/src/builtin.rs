//! Label packs compiled into the binary, from `data/labels/*.toml` (see `build.rs`).

/// `(file name, contents)` of every built-in pack.
pub fn builtin_packs() -> &'static [(&'static str, &'static str)] {
    BUILTIN
}

const BUILTIN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/builtin_packs.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_pack_is_valid() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        assert_eq!(index.packs().len(), BUILTIN.len());
        assert!(BUILTIN.iter().any(|(n, _)| *n == "ofac-sdn.toml"));
    }

    /// The exchanges' own lists (ADR-0043): worded as the exchange's statement, with the date
    /// it was listed, and best among the labels of an address older packs also carry.
    #[test]
    fn exchange_packs_state_their_basis_and_listing_dates() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        for id in [
            "ex-binance",
            "ex-okx",
            "ex-bybit",
            "ex-htx",
            "ex-swissborg",
            "ex-bitstamp",
        ] {
            assert!(
                index.packs().iter().any(|p| p.meta.id == id),
                "{id} is built in"
            );
        }
        // Binance's first Bitcoin reserve address, in its file since 2022.
        let address = ct_core::Address::parse(
            ct_core::Chain::Bitcoin,
            "1PJiGp2yDLvUgqeBsuZVCBADArNsk6XEiw",
        )
        .unwrap();
        let all = index.all(&address);
        let own = all
            .iter()
            .find(|r| r.pack_id == "ex-binance")
            .expect("listed by Binance");
        assert_eq!(own.entity, "Binance");
        assert_eq!(own.basis, Some(crate::Basis::EntityPublished));
        assert_eq!(own.confidence, ct_core::Confidence::High);
        assert!(own.listed_from.is_some() && own.listed_to.is_none());
        assert!(own.role.as_deref().unwrap().starts_with("reserve wallet"));
        let note = own.to_label().note.unwrap();
        assert!(note.contains("listed since "), "{note}");
        assert_eq!(
            all[0].pack_id, "ex-binance",
            "the exchange's own list comes first"
        );
        // Every label of the address names the same exchange: no pack contradicts the list.
        assert!(all.iter().all(|r| r.entity == "Binance"));
    }

    /// Candidate packs (`data/label-candidates`, ADR-0043) are not built in, but each must be a
    /// valid pack that states its basis, and must not name another owner than a built-in label of
    /// high confidence does.
    #[test]
    fn candidate_packs_are_valid_and_not_built_in() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/label-candidates");
        let index = crate::LabelIndex::with_builtin().unwrap();
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|x| x != "toml") {
                continue;
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                BUILTIN.iter().all(|(n, _)| *n != name),
                "{name} is built in"
            );
            let pack =
                crate::PackFile::parse(&std::fs::read_to_string(&path).unwrap(), &name).unwrap();
            assert!(pack.pack.basis.is_some(), "{name} states its basis");
            for label in pack.labels().unwrap() {
                assert!(
                    label.source.starts_with("https://"),
                    "{name}: a source per group"
                );
                assert!(
                    label.note.is_some() && label.role.is_some(),
                    "{name}: note and role"
                );
                for known in index.all(&label.address) {
                    assert!(
                        known.confidence < ct_core::Confidence::High
                            || known.entity.contains(&label.entity),
                        "{name}: {} is {} in {}",
                        label.address.as_str(),
                        known.entity,
                        known.pack_id
                    );
                }
                seen += 1;
            }
        }
        assert!(seen > 0);
    }

    #[test]
    fn ofac_snapshot_covers_ethereum_and_tron() {
        let (_, text) = BUILTIN.iter().find(|(n, _)| *n == "ofac-sdn.toml").unwrap();
        let labels = crate::PackFile::parse(text, "ofac-sdn")
            .unwrap()
            .labels()
            .unwrap();
        let count = |chain| labels.iter().filter(|l| l.address.chain() == chain).count();
        // The 2026-11-23 snapshot has 353 Tron (TRX, USDT-TRC20) and 128 Ethereum labels; a
        // refresh with far fewer points to an importer problem, not to OFAC.
        assert!(count(ct_core::Chain::Tron) > 100);
        assert!(count(ct_core::Chain::Ethereum) > 50);
        assert!(
            labels
                .iter()
                .all(|l| l.category == ct_core::EntityCategory::Sanctioned)
        );
    }
}
