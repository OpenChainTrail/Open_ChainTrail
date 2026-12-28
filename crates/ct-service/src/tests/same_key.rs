//! An address named by the same key's address on another chain (ADR-0133): the address pages, and
//! the UI's demo of it.

use super::*;
use ct_core::{AccountTx, Address, Asset, ShownKeys, SignedTx};
use ct_trace::account::testing::{MemoryAccount, atx};
use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};
use ct_trace::same_key::account_twins;
use ct_trace::testing::{MemoryBitcoin, addr, tx, with_funding};

/// The exchange's wallet on Ethereum, which carries the label. Made up, like every address here.
const EXCHANGE: &str = "0x7b1fd09c36ea2584c0d35fa1962eb74d80c3e95f";
const FIRST: &str = "4f0c9ad2e7b1683d5ca47e20f9381bb6d57e0a9c24f8163be0d97a5c18e362f4";
const SECOND: &str = "b83e51f7096dc2a4e81b7f35d02c96ae4710fd8b935ea62c07d4f1896b2ea35d";
const SIGNED: &str = "e2470bd86f13a95c7be8d20f4361c9ae05f7b8123d6ec94a50f1d72b8ac4963e";

fn at(hex: &str) -> Address {
    Address::parse(Chain::Ethereum, hex).unwrap()
}

/// The address with these digits on Tron.
fn tron(hex: &str) -> Address {
    let twins = account_twins(&at(hex));
    twins
        .into_iter()
        .find(|a| a.chain() == Chain::Tron)
        .unwrap()
}

fn pack(rows: &str) -> String {
    format!(
        "[pack]\nid = \"synthetic-demo\"\ntitle = \"Synthetic demo labels\"\n\
         source = \"https://example.org\"\nlicence = \"made up\"\nas_of = \"2026-12-25\"\n\
         category = \"unknown_service\"\nconfidence = \"high\"\n\n\
         [[group]]\nentity = \"Example Exchange\"\ncategory = \"exchange\"\n{rows}\n"
    )
}

fn labels() -> String {
    pack(&format!("ethereum = [\"{EXCHANGE}\"]"))
}

/// 1,800 USDT paid to a wallet on Tron that pays it to the exchange, whose own key has signed
/// there; its Tron address has no label.
fn chain() -> MemoryAccount {
    let usdt = Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap();
    let payer = tron("0x2ce94710ab5fd6830e97c1b4826ad03f5b7e1c98");
    let wallet = tron("0x90d5be3f47c12a68e0fb9375d1c4862ea07b3fd1");
    let paid = |n: u32, id: &str, time: u64, from: &Address, to: &Address| -> AccountTx {
        let asset = Asset::token(Chain::Tron, usdt.clone(), "USDT", 6);
        let moves = [(from.clone(), to.clone(), asset, 1_800_000_000)];
        let mut t = atx(n, 78_640_000 + u64::from(n) * 211, 0, from, 0, &moves);
        t.hash = id.into();
        t.block.as_mut().unwrap().time = time;
        for x in &mut t.transfers {
            x.tx_hash = id.into();
            x.time = time;
        }
        t
    };
    let mut chain = MemoryAccount::new([
        paid(1, FIRST, 1_797_340_811, &payer, &wallet),
        paid(2, SECOND, 1_797_341_444, &wallet, &tron(EXCHANGE)),
    ])
    .with_chain(Chain::Tron);
    let signed = SignedTx {
        time: 1_797_600_000,
        tx_hash: SIGNED.into(),
        key: tron(EXCHANGE),
    };
    chain.signed.insert(tron(EXCHANGE), vec![signed]);
    chain
}

/// `app/ui/fixtures/<name>` must be what this code gives; `CT_WRITE_UI_FIXTURES=1` writes it.
fn same_as_the_uis(name: &str, view: &impl serde::Serialize) {
    let text = serde_json::to_string_pretty(view).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures")
        .join(name);
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo again"
    );
}

/// A service with [`labels`] and these sources.
fn service_with(
    name: &str,
    labels: &str,
    bitcoin: MemoryBitcoin,
    tron: MemoryAccount,
) -> (AppService, std::path::PathBuf) {
    let dir = temp_dir(name);
    std::fs::create_dir_all(dir.join("labels")).unwrap();
    std::fs::write(dir.join("labels/a.toml"), labels).unwrap();
    let service =
        AppService::with_provider(Box::new(bitcoin), ServiceConfig::in_folder(&dir), None).unwrap();
    (service.with_account_provider(Box::new(tron)), dir)
}

#[tokio::test]
async fn an_accounts_page_says_whose_key_runs_it() {
    let facts = |chain: MemoryAccount, address: Address| async move {
        let (s, dir) = service_with("same-key", &labels(), MemoryBitcoin::default(), chain);
        let req = AccountPlaceRequest {
            chain: Chain::Tron,
            address: address.to_string(),
        };
        let view = s.account_facts(req).await.unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        view
    };
    let view = facts(chain(), tron(EXCHANGE)).await;
    let found = view.by_key.as_ref().expect("labelled on Ethereum");
    assert_eq!(
        (found.entity.as_str(), found.rule.as_str()),
        ("Example Exchange", "label.same_key")
    );
    assert_eq!(found.confidence, ct_core::Confidence::High);
    assert!(found.evidence[0].contains(SIGNED));
    // The rollups' address is the same text as Ethereum's, so it is listed once.
    assert_eq!(view.same_key.len(), 1);
    assert_eq!(view.same_key[0].address, EXCHANGE);
    same_as_the_uis("synthetic-tron_facts_same_key.json", &view);
    // Another key signed for it, or it is a contract: no name.
    let mut handed_over = chain();
    let signed = handed_over.signed.get_mut(&tron(EXCHANGE)).unwrap();
    signed[0].key = tron("0x90d5be3f47c12a68e0fb9375d1c4862ea07b3fd1");
    assert!(facts(handed_over, tron(EXCHANGE)).await.by_key.is_none());
    let contract = chain().with_contract(&tron(EXCHANGE), None);
    let view = facts(contract, tron(EXCHANGE)).await;
    assert!(view.by_key.is_none() && view.same_key.is_empty());
}

#[tokio::test]
async fn a_bitcoin_page_lists_the_other_addresses_of_the_key() {
    // A key of the linking study's vectors (its private key was made for the test).
    const KEY: &str = "02d714a52f5e70b65f8f5a7d787f0f733c8c47ff3b4676393fa49c724e79dca694";
    let key = ct_heuristics::one_key::Key::parse(KEY).unwrap();
    let own = key.bitcoin()[3].clone();
    let page = |shown: bool| {
        let own = own.clone();
        let labels = pack(&format!("ethereum = [\"{}\"]", key.ethereum()));
        async move {
            let (id, before) = ("ab".repeat(32), "cd".repeat(32));
            let mut spend = tx(
                &id,
                900_000,
                &[(&before, 0, &own, 50_000)],
                &[(&addr(9), 49_000)],
            );
            spend.inputs[0].keys = shown.then(|| ShownKeys::one(KEY.into()));
            let bitcoin = MemoryBitcoin::new(with_funding([spend]));
            let (s, dir) = service_with("same-key-btc", &labels, bitcoin, chain());
            let req = AddressRequest {
                address: own.to_string(),
                pages: 1,
                after: None,
            };
            let view = s.btc_address(req).await.unwrap();
            std::fs::remove_dir_all(&dir).unwrap();
            view
        }
    };
    let view = page(true).await;
    assert_eq!(view.by_key.unwrap().rule, "label.same_key");
    let chains: Vec<Chain> = view.same_key.iter().map(|k| k.chain).collect();
    assert_eq!(chains[..2], [Chain::Ethereum, Chain::Tron]);
    assert_eq!(chains[2..], [Chain::Bitcoin; 4]);
    assert!(!view.same_key.iter().any(|k| k.address == own.to_string()));
    let view = page(false).await;
    assert!(view.by_key.is_none() && view.same_key.is_empty());
}

#[tokio::test]
async fn the_demo_trace_to_the_same_key_is_what_the_service_gives() {
    let mut index = ct_labels::LabelIndex::new();
    index.add_pack_text(&labels(), "demo.toml", "test").unwrap();
    let seed = AccountSeed {
        tx_hash: FIRST.into(),
        to: tron("0x90d5be3f47c12a68e0fb9375d1c4862ea07b3fd1"),
        token: Some(Address::parse(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t").unwrap()),
        more: Vec::new(),
    };
    let config = AccountTraceConfig::default();
    let report = trace_account(&chain(), &index, seed, config, &mut |_| {})
        .await
        .unwrap();
    assert_eq!(report.leads.len(), 1);
    assert_eq!(report.leads[0].title, "Likely Example Exchange (exchange)");
    assert_eq!(report.leads[0].address, Some(tron(EXCHANGE)));
    let view = AccountTraceView {
        graph: ct_trace::account::graph::build(&report),
        label_notes: crate::label_notes::account(&index, &report),
        report,
        generated_at: 1_797_950_000,
        data: None,
        lookalike: None,
        busy_start: None,
        pays_into: Vec::new(),
        fee_payer: Vec::new(),
        swap_payees: Vec::new(),
        swaps: Vec::new(),
        payout_matches: Vec::new(),
        start_payers: Vec::new(),
    };
    same_as_the_uis("synthetic-tron_trace_same_key.json", &view);
}
