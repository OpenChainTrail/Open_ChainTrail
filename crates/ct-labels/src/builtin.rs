//! Label packs compiled into the binary, from `data/labels/*.toml` (see `build.rs`), and the
//! address sets of the data file installed with it.

use crate::LabelError;

/// `(file name, contents)` of every built-in pack.
pub fn builtin_packs() -> &'static [(&'static str, &'static str)] {
    BUILTIN
}

static BUILTIN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/builtin_packs.rs"));

/// `(file name, contents)` of every built-in address set, `data/labels/sets/*.bin` (ADR-0062),
/// the contents in the compact form `build.rs` writes them in (ADR-0087), not the file's bytes.
/// They are read from the data file installed beside the program (ADR-0092), checked against
/// the digests built into it on the first call; an error where the file is missing or another.
pub fn builtin_sets() -> Result<&'static [(&'static str, &'static [u8])], LabelError> {
    // Leaked once: the sets are the mapped file's, which lives as long as the program.
    static SETS: std::sync::OnceLock<Vec<(&'static str, &'static [u8])>> =
        std::sync::OnceLock::new();
    if let Some(sets) = SETS.get() {
        return Ok(sets);
    }
    let file = crate::sets_file::opened().map_err(LabelError::Sets)?;
    Ok(SETS.get_or_init(|| file.sets()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_pack_is_valid() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        assert_eq!(index.packs().len(), BUILTIN.len());
        assert!(BUILTIN.iter().any(|(n, _)| *n == "ofac-sdn.toml"));
    }

    /// The labels of every address a pack of an exchange's own list holds today, best first. Such
    /// a list changes by itself every week (ADR-0106), so a test names none of its addresses: the
    /// day the exchange stops listing it would hold that week's labels back.
    fn listed_now<'a>(
        index: &'a crate::LabelIndex,
        id: &str,
        chain: ct_core::Chain,
    ) -> Vec<Vec<std::borrow::Cow<'a, crate::LabelRecord>>> {
        let file = format!("{id}.toml");
        let (name, text) = BUILTIN.iter().find(|(n, _)| *n == file).unwrap();
        let labels = crate::PackFile::parse(text, name)
            .unwrap()
            .labels()
            .unwrap();
        labels
            .iter()
            .filter(|l| l.address.chain() == chain && l.listed_to.is_none())
            .map(|l| index.all(&l.address))
            .collect()
    }

    /// The exchanges' own lists (ADR-0044): worded as the exchange's statement, with the date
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
            "ex-kraken",
            "ex-block",
        ] {
            assert!(
                index.packs().iter().any(|p| p.meta.id == id),
                "{id} is built in"
            );
        }
        let mut elsewhere = 0;
        for all in listed_now(&index, "ex-binance", ct_core::Chain::Bitcoin) {
            assert_eq!(
                all[0].pack_id, "ex-binance",
                "the exchange's own list comes first"
            );
            let own = &all[0];
            assert_eq!(own.entity, "Binance");
            assert_eq!(own.basis, Some(crate::Basis::EntityPublished));
            assert_eq!(own.confidence, ct_core::Confidence::High);
            assert!(own.listed_from.is_some());
            assert!(own.role.as_deref().unwrap().starts_with("reserve wallet"));
            let note = own.to_label().note.unwrap();
            assert!(note.contains("listed since "), "{note}");
            // Every label of the address names the same exchange: no pack contradicts the list.
            assert!(all.iter().all(|r| r.entity.starts_with("Binance")));
            elsewhere += usize::from(all.len() > 1);
        }
        assert!(elsewhere > 0, "older packs carry some of them too");
    }

    /// KuCoin's wallet list of 2022 gives a block height per row, not a chain: its Arbitrum One and OP
    /// Mainnet wallets are labelled on those chains (the balance at that block agrees), Medium, as
    /// KuCoin's statement of that date, and the same address on Ethereum keeps its own label.
    #[test]
    fn kucoins_rollup_wallets_are_named_on_their_own_chain() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        for (chain, text) in [
            (
                ct_core::Chain::Arbitrum,
                "0xf3f094484ec6901ffc9681bcb808b96bafd0b8a8",
            ),
            (
                ct_core::Chain::Optimism,
                "0xa3f45e619ce3aae2fa5f8244439a66b203b78bcc",
            ),
        ] {
            let address = ct_core::Address::parse(chain, text).unwrap();
            let all = index.all(&address);
            assert_eq!(all[0].pack_id, "kucoin-rollup-wallets-2022", "{text}");
            assert_eq!(all[0].entity, "KuCoin");
            assert_eq!(all[0].basis, Some(crate::Basis::EntityPublished));
            assert_eq!(all[0].confidence, ct_core::Confidence::Medium);
            assert!(
                all[0]
                    .caution
                    .as_deref()
                    .unwrap()
                    .contains("11 November 2022")
            );
            // Listed on the rollup only: the pack says nothing of the address on Ethereum.
            let on_ethereum = ct_core::Address::parse(ct_core::Chain::Ethereum, text).unwrap();
            assert!(
                index
                    .all(&on_ethereum)
                    .iter()
                    .all(|r| r.pack_id != "kucoin-rollup-wallets-2022")
            );
        }
    }

    /// Kraken's own word in a court record lifts its hot wallets above the Etherscan crawl (Low):
    /// the label a trace uses is Kraken's statement, Medium, with its caution and date.
    #[test]
    fn an_exchanges_statement_in_court_comes_before_the_crawl() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        let address = ct_core::Address::parse(
            ct_core::Chain::Ethereum,
            "0x2910543af39aba0cd09dbb2d50200b3e800a63d2",
        )
        .unwrap();
        let all = index.all(&address);
        assert_eq!(all[0].pack_id, "court-exchange-statements");
        assert_eq!(all[0].entity, "Kraken");
        assert_eq!(all[0].basis, Some(crate::Basis::EntityPublished));
        assert_eq!(all[0].confidence, ct_core::Confidence::Medium);
        assert_eq!(all[0].as_of.as_deref(), Some("2023-07-28"));
        assert!(all[0].caution.as_deref().unwrap().contains("July 2023"));
        assert!(all.iter().any(|r| r.pack_id == "gs-etherscan-exchanges"));
        assert!(all.iter().all(|r| r.entity.starts_with("Kraken")));
    }

    /// KuCoin's own notice of its 2020 theft, read with the ledger (ADR-0091), lifts its hot wallet
    /// above the Etherscan crawl: the label a trace uses is our match, Medium, dated to the notice, with a
    /// caution that says the wallet was retired that day.
    #[test]
    fn an_exchanges_incident_notice_comes_before_the_crawl() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        for hot in [
            "0x2b5634c42055806a59e9107ed44d43c426e58258",
            "0x689c56aef474df92d44a1b70850f808488f9769c",
        ] {
            let address = ct_core::Address::parse(ct_core::Chain::Ethereum, hot).unwrap();
            let all = index.all(&address);
            assert_eq!(all[0].pack_id, "exchange-incident-wallets", "{hot}");
            assert_eq!(all[0].entity, "KuCoin");
            assert_eq!(all[0].basis, Some(crate::Basis::Derived));
            assert_eq!(all[0].confidence, ct_core::Confidence::Medium);
            assert_eq!(all[0].listed_to.as_deref(), Some("2020-09-26"));
            let caution = all[0].caution.as_deref().unwrap();
            assert!(caution.starts_with("OpenChainTrail's match"), "{caution}");
            assert!(caution.contains("retired"), "{caution}");
            assert!(all.iter().any(|r| r.pack_id == "gs-etherscan-exchanges"));
            assert!(all.iter().all(|r| r.entity.starts_with("KuCoin")));
        }
    }

    /// CoinEx's notice of its 2023 theft names the thieves' addresses only: the wallets that paid them are
    /// our match, Medium, dated to the notice, one of them before named only by the crawl.
    #[test]
    fn coinexs_incident_notice_names_its_drained_wallets() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        for hot in [
            "0x33ddd548fe3a082d753e5fe721a26e1ab43e3598",
            "0x53eb3ea47643e87e8f25dd997a37b3b5260e7336",
            "0xd782e53a49d564f5fce4ba99555dd25d16d02a75",
        ] {
            let address = ct_core::Address::parse(ct_core::Chain::Ethereum, hot).unwrap();
            let all = index.all(&address);
            assert_eq!(all[0].pack_id, "exchange-incident-wallets", "{hot}");
            assert_eq!(all[0].entity, "CoinEx");
            assert_eq!(all[0].basis, Some(crate::Basis::Derived));
            assert_eq!(all[0].confidence, ct_core::Confidence::Medium);
            assert_eq!(all[0].listed_to.as_deref(), Some("2023-09-12"));
            assert!(
                all.iter()
                    .all(|r| r.entity.to_lowercase().starts_with("coinex"))
            );
        }
    }

    /// Bitstamp's wallet transparency list grew from 11 to 653 addresses on our chains (2026-12-20),
    /// its Bitcoin wallets among them, and names the wallets the crawl called "Bitstamp 2" to "6".
    #[test]
    fn bitstamps_own_list_names_its_bitcoin_wallets() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        let listed = listed_now(&index, "ex-bitstamp", ct_core::Chain::Bitcoin);
        assert!(!listed.is_empty());
        for all in listed {
            assert_eq!(all[0].pack_id, "ex-bitstamp");
            assert_eq!(all[0].confidence, ct_core::Confidence::High);
            assert_eq!(all[0].basis, Some(crate::Basis::EntityPublished));
        }
        let crawl = ct_core::Address::parse(
            ct_core::Chain::Ethereum,
            "0x1522900b6dafac587d499a862861c0869be6e428",
        )
        .unwrap();
        let all = index.all(&crawl);
        assert_eq!(all[0].pack_id, "ex-bitstamp");
        assert!(all.iter().all(|r| r.entity.starts_with("Bitstamp")));
    }

    /// A label the project matched itself is never worded as an authority's or the entity's own
    /// statement: a group whose role says it was inferred or
    /// matched, or a sending or paying wallet a filing does not print, states `derived`.
    #[test]
    fn project_matches_are_worded_as_derived() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        let mut derived = 0;
        for (name, text) in BUILTIN {
            let pack = crate::PackFile::parse(text, name).unwrap();
            for label in pack.labels().unwrap() {
                let role = label.role.as_deref().unwrap_or("").to_lowercase();
                let inferred = role.contains("inferred") || role.contains("matched");
                let sender = pack.pack.id == "court-exchange-wallets"
                    && role.contains("read from the ledger")
                    && !role.starts_with("deposit address");
                // The pack of addresses whose documents redact them: every match is ours.
                let redacted = pack.pack.id == "court-redacted-addresses";
                if inferred || sender || redacted {
                    assert_eq!(
                        label.basis,
                        Some(crate::Basis::Derived),
                        "{name}: {} ({role}) is the project's match",
                        label.entity
                    );
                }
                if label.basis == Some(crate::Basis::Derived) {
                    derived += 1;
                    let record = index
                        .all(&label.address)
                        .into_iter()
                        .find(|r| r.pack_id == pack.pack.id)
                        .unwrap();
                    assert_eq!(record.basis, Some(crate::Basis::Derived), "{name}");
                }
            }
        }
        assert!(derived >= 82, "{derived}");
    }

    /// Labels taken from court records say what a filing says and no more, so each carries a
    /// caution (ADR-0044 point 4); so does every label of the category that states no crime, and
    /// the packs that came in as candidates keep a source, a note and a role per group.
    #[test]
    fn court_and_research_labels_carry_their_caution() {
        let index = crate::LabelIndex::with_builtin().unwrap();
        let mut forfeiture = 0;
        for (name, text) in BUILTIN {
            let pack = crate::PackFile::parse(text, name).unwrap();
            let reviewed = [
                "court-case-captions",
                "court-defendant-property",
                "court-exchange-statements",
                "court-exchange-wallets",
                "court-redacted-addresses",
                "court-order-deposits",
                "defihacklabs-attackers",
                "exchange-incident-wallets",
                "fbi-notices",
                "tayvano-service-deposits",
                "tayvano-thefts",
            ]
            .contains(&pack.pack.id.as_str());
            for label in pack.labels().unwrap() {
                // A label that says an address took part in a crime names who says so and what
                // the label does not establish (docs/LEGAL_REVIEW.md, finding 2).
                use ct_core::EntityCategory as C;
                if matches!(
                    label.category,
                    C::Scam | C::Ransomware | C::Hack | C::Darknet | C::TerroristFinancing
                ) {
                    assert!(
                        pack.pack.basis.is_some(),
                        "{name}: crime label without basis"
                    );
                    // The one named in a crime label never published it: an attacker does not
                    // list its own address (as the Ronin pack once said).
                    assert_ne!(
                        pack.pack.basis,
                        Some(crate::Basis::EntityPublished),
                        "{name}: crime label {} worded as the entity's own list",
                        label.entity
                    );
                    assert!(
                        label.caution.is_some(),
                        "{name}: crime label {} without caution",
                        label.entity
                    );
                }
                if label.category == ct_core::EntityCategory::Forfeiture {
                    forfeiture += 1;
                    assert!(
                        label.caution.is_some(),
                        "{name}: forfeiture without caution"
                    );
                    // A case caption alone states nothing about the address: Low. The one
                    // Medium label rests on an affidavit that says what the address received
                    // and that it was seized there.
                    if !name.ends_with("court-redacted-addresses.toml") {
                        assert!(label.confidence <= ct_core::Confidence::Low, "{name}");
                    }
                }
                if reviewed {
                    assert!(pack.pack.basis.is_some(), "{name} states its basis");
                    assert!(label.caution.is_some(), "{name}: a caution per label");
                    assert!(label.source.starts_with("https://"), "{name}: a source");
                    assert!(
                        label.note.is_some() && label.role.is_some(),
                        "{name}: note and role"
                    );
                    let record = index
                        .all(&label.address)
                        .into_iter()
                        .find(|r| r.pack_id == pack.pack.id)
                        .unwrap();
                    assert!(
                        record
                            .to_label()
                            .note
                            .unwrap()
                            .starts_with(label.caution.as_deref().unwrap()),
                        "{name}: the caution goes first in a trace's note"
                    );
                }
            }
        }
        assert!(forfeiture > 0);
    }

    /// Candidate packs (`data/label-candidates`, ADR-0044) are not built in, but each must be a
    /// valid pack that states its basis, and must not name another owner than a built-in label of
    /// high confidence does. The folder may be empty: the sets read and approved move to
    /// `data/labels`.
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
        let _ = seen;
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
