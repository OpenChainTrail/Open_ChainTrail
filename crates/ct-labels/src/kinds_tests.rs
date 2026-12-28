//! The kind of service a built-in label gives, not only its name: a wrong kind ("Darknet market" on
//! the Ronin Bridge, "Scam" on 1inch's router) reaches the screen and the reports.

use std::collections::BTreeMap;

use ct_core::EntityCategory as C;
use ct_core::{Address, Chain};

use crate::builtin::builtin_packs;
use crate::{LabelIndex, PackFile};

fn is_crime(c: C) -> bool {
    matches!(
        c,
        C::Darknet | C::Scam | C::Hack | C::Ransomware | C::TerroristFinancing
    )
}

/// Addresses whose owner is public knowledge, by what each is. Every label a pack gives one of
/// them has this kind, or says only that it is a service.
const KNOWN_BITCOIN: &[(C, &[&str])] = &[(
    C::Exchange,
    &[
        "34xp4vRoCGJym3xR7yCVPFHoCNxv4Twseo", // Binance
        "bc1qgdjqv0av3q56jvd82tkdjpy7gdp9ut8tlqmgrpmv24sq90ecnvqqjwvw97", // Bitfinex
    ],
)];
const KNOWN_ETHEREUM: &[(C, &[&str])] = &[
    (
        C::Exchange,
        &[
            "0x3f5ce5fbfe3e9af3971dd833d26ba9b5c936f0be", // Binance
            "0x28c6c06298d514db089934071355e5743bf21d60", // Binance
            "0xbe0eb53f46cd790cd13851d5eff43d12404d33e8", // Binance
            "0x71660c4005ba85c37ccec55d0c4493e66fe775d3", // Coinbase
            "0x2910543af39aba0cd09dbb2d50200b3e800a63d2", // Kraken
            "0x6cc5f688a315f3dc28a7781717a9a798a59fda7b", // OKX
            "0x2b5634c42055806a59e9107ed44d43c426e58258", // KuCoin
            "0x1522900b6dafac587d499a862861c0869be6e428", // Bitstamp
            "0x742d35cc6634c0532925a3b844bc454e4438f44e", // Bitfinex
            "0xd793281182a0e3e023116004778f45c29fc14f19", // Gate
        ],
    ),
    (
        C::Bridge,
        &[
            "0x1a2a1c938ce3ec39b6d47113c7955baa9dd454f2", // Ronin
            "0x64192819ac13ef72bf6b5ae239ac672b43a9af08", // Ronin
            "0x99c9fc46f92e8a1c0dec1b1747d010903e884be1", // OP Mainnet
            "0x3154cf16ccdb4c6d922629664174b904d80f2c35", // Base
            "0x3ee18b2214aff97000d974cf647e7c347e8fa585", // Wormhole
        ],
    ),
    (
        C::Dex,
        &[
            "0x7a250d5630b4cf539739df2c5dacb4c659f2488d", // Uniswap
            "0x5c69bee701ef814a2b6a3edd4b1652cb9cc5aa6f", // Uniswap
            "0x11111112542d85b3ef69ae05771c2dccff4faa26", // 1inch
            "0x1111111254eeb25477b68fb85ed929f73a960582", // 1inch
        ],
    ),
    (
        C::SwapService,
        &["0x70faa28a6b8d6829a4b1e649d26ec9a2a39ba413"], // ShapeShift
    ),
    (
        C::Mixer,
        &["0x12d66f87a04a9e220743712ce6d9bb1b5616b8fc"], // Tornado Cash
    ),
    (
        C::UnknownService,
        &[
            "0x7be8076f4ea4a4ad08075c2508e481d6c946d12b", // OpenSea's exchange contract
            "0x495f947276749ce646f68ac8c248420045cb7b5e", // OpenSea's shared storefront
            "0xb8c77482e45f1f44de1745f52c74426c631bdd52", // the BNB token's contract
            "0x71c7656ec7ab88b098defb751b7401b5f6d8976f", // Etherscan's donation address
        ],
    ),
];

#[test]
fn well_known_addresses_have_the_right_kind() {
    let index = LabelIndex::with_builtin().unwrap();
    let mut wrong = Vec::new();
    for (chain, known) in [
        (Chain::Bitcoin, KNOWN_BITCOIN),
        (Chain::Ethereum, KNOWN_ETHEREUM),
    ] {
        for (want, addresses) in known {
            for text in *addresses {
                let records = index.all(&Address::parse(chain, text).unwrap());
                if records.first().map(|r| r.category) != Some(*want) {
                    wrong.push(format!("{text}: the first label is not {want:?}"));
                }
                for r in &records {
                    if r.category != *want && r.category != C::UnknownService {
                        wrong.push(format!(
                            "{text}: {} says {:?} ({}), not {want:?}",
                            r.pack_id, r.category, r.entity
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// An exchange's wallet a court names, a token's contract named the same way, and the exchange wallet
/// an old file of thefts lists.
const BOTH_ARE_TRUE: [&str; 3] = [
    "34Jpa4Eu3ApoPVUKNTN2WeuXVVq1jzxgPi",
    "0x46705dfff24256421a05d056c29e81bdc09723b8",
    "1Ni8z1MbaF4ri8GGE67BWtLu66YnXj2BuW",
];

/// No address carries a crime label beside one that says it is a service's own contract or wallet,
/// except where both are true: a court names an exchange's wallet, or a file the wallet a thief used.
#[test]
fn no_service_is_called_a_crime() {
    let mut by_address: BTreeMap<String, Vec<(String, String, C)>> = BTreeMap::new();
    for (name, text) in builtin_packs() {
        let pack = PackFile::parse(text, name).unwrap();
        for l in pack.labels().unwrap() {
            by_address
                .entry(format!("{:?} {}", l.address.chain(), l.address))
                .or_default()
                .push((pack.pack.id.clone(), l.entity.clone(), l.category));
        }
    }
    let mut wrong = Vec::new();
    for (address, labels) in &by_address {
        let service = labels.iter().any(|(_, _, c)| {
            matches!(
                c,
                C::Exchange | C::Dex | C::Defi | C::Bridge | C::TokenIssuer | C::MiningPool
            )
        });
        for (pack, entity, category) in labels {
            let both = BOTH_ARE_TRUE.iter().any(|a| address.ends_with(a));
            if service && is_crime(*category) && !both {
                wrong.push(format!("{address}: {entity} ({pack}, {category:?})"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
