//! Contracts known by their code (ADR-0127): the address page, and the UI's demo trace.

use super::*;
use ct_core::{AccountTx, Address, Asset};
use ct_trace::account::testing::{MemoryAccount, atx, eth, ether};
use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};

/// ADR-0127: the address page says whose customers' deposit address a contract likely is, by
/// its code, with the label of the wallet such contracts pay as that label's own record.
#[tokio::test]
async fn an_address_page_says_whose_deposit_contract_it_is() {
    let by_code = |code: &'static str| async move {
        let tx = atx(1, 100, 0, &eth(1), 21_000, &[(eth(1), eth(2), ether(), 5)]);
        service()
            .with_account_provider(Box::new(MemoryAccount::new([tx]).with_code(&eth(2), code)))
            .account_facts(AccountPlaceRequest {
                chain: Chain::Ethereum,
                address: eth(2).to_string(),
            })
            .await
            .unwrap()
            .deposit_code
    };
    let bitso = by_code("0x7a3670f78c75958f13f8579474b348612a80af61fa9b61b2c81c415523f17059")
        .await
        .expect("Bitso's deposit contracts are in the built-in list");
    let label = bitso.label.expect("the wallet they pay is labelled");
    assert_eq!(label.entity, "Bitso");
    assert_eq!(bitso.pays, "0x29d5527caa78f1946a409fa6acaf14a0a4a0274b");
    assert_eq!(bitso.confidence, ct_core::Confidence::Medium);
    assert!(bitso.contracts > bitso.paying && bitso.paying >= 20);
    // Eight of a family's contracts seen paying Kraken: a possibility and no more.
    let few = by_code("0xf61d7ead23eca97195821e508616148c11ae4cccfbcae60721253ddcaeed2a93")
        .await
        .unwrap();
    assert_eq!((few.confidence, few.paying), (ct_core::Confidence::Low, 8));
    assert!(few.label.is_some());
    // Any other contract says nothing.
    let other = by_code("0x00000000000000000000000000000000000000000000000000000000000000aa");
    assert!(other.await.is_none());
}

/// Labels, a listed code and four addresses, all made up: a payment of 2,500 USDT to a wallet that
/// pays it into a contract with that code, which pays an exchange's wallet.
struct Demo {
    labels: ct_labels::LabelIndex,
    chain: MemoryAccount,
    seed: AccountSeed,
}

fn demo() -> Demo {
    const CODE: &str = "0x4c1b7e02d95fa386c0e8712b6fd4935ae01c7f28b643d90ea5712c8f03b6d4e9";
    const EXCHANGE: &str = "0xd8074ae3b16c95f20ea94d7c63b05182f9c6e73a";
    let at = |hex: &str| Address::parse(Chain::Ethereum, hex).unwrap();
    let payer = at("0x5c1f0b6a9e27d4438bb21f7c90ad63e4f7105d2b");
    let wallet = at("0x93ae47d10c6b28f5e0d7431a5fb8c2960e14d7a3");
    let contract = at("0x2e70b9c4583fd16a7b0498ecf2d35a61c80fe41d");
    let usdt = at("0xdac17f958d2ee523a2206206994597c13d831ec7");
    let mut labels = ct_labels::LabelIndex::new();
    for (id, rows) in [
        (
            "synthetic-demo",
            format!(
                "[[group]]\nentity = \"Example Exchange\"\ncategory = \"exchange\"\n\
                 ethereum = [\"{EXCHANGE}\"]\n"
            ),
        ),
        (
            "synthetic-codes",
            format!(
                "[[code]]\nkeccak256 = \"{CODE}\"\npays = \"{EXCHANGE}\"\n\
                 contracts = 52400\npaying = 465\nexample = \"{contract}\"\n"
            ),
        ),
    ] {
        let text = format!(
            "[pack]\nid = \"{id}\"\ntitle = \"Synthetic demo labels\"\n\
             source = \"https://example.org\"\nlicence = \"made up\"\nas_of = \"2026-12-22\"\n\
             category = \"unknown_service\"\nconfidence = \"high\"\n\n{rows}"
        );
        labels.add_pack_text(&text, "demo.toml", "test").unwrap();
    }
    let paid = |n: u32, id: &str, time: u64, from: &Address, to: &Address| -> AccountTx {
        let asset = Asset::token(Chain::Ethereum, usdt.clone(), "USDT", 6);
        let moves = [(from.clone(), to.clone(), asset, 2_500_000_000)];
        let mut t = atx(n, 24_310_000 + u64::from(n) * 57, 0, from, 90_000, &moves);
        t.hash = id.into();
        t.block.as_mut().unwrap().time = time;
        for x in &mut t.transfers {
            x.tx_hash = id.into();
            x.time = time;
        }
        t
    };
    let first = "0x1d6e90b34fa7c258e0b9437d6a1cf825940be37d5f8a62c1047e9bd35a8f60c2";
    let second = "0xa94f03c7b1e6582d7f90ce341ba8d6250f7ce1498b3d06a5e2c17f49d80b365e";
    Demo {
        chain: MemoryAccount::new([
            paid(1, first, 1_797_340_811, &payer, &wallet),
            paid(2, second, 1_797_341_495, &wallet, &contract),
        ])
        .with_code(&contract, CODE),
        seed: AccountSeed {
            tx_hash: first.into(),
            to: wallet,
            token: Some(usdt),
            more: Vec::new(),
        },
        labels,
    }
}

/// The UI's demo trace into such a contract (`app/ui/fixtures/synthetic-eth_trace_deposit_code.json`).
/// `CT_WRITE_UI_FIXTURES=1` writes the file; otherwise it must be what this code gives, so the
/// screens are tested on the engine's own words.
#[tokio::test]
async fn the_demo_trace_into_a_deposit_contract_is_what_the_service_gives() {
    let Demo {
        labels,
        chain,
        seed,
    } = demo();
    let report = trace_account(
        &chain,
        &labels,
        seed,
        AccountTraceConfig::default(),
        &mut |_| {},
    )
    .await
    .unwrap();
    assert_eq!(report.leads.len(), 1);
    assert_eq!(
        report.leads[0].title,
        "Likely Example Exchange (exchange): deposit address"
    );
    let view = AccountTraceView {
        graph: ct_trace::account::graph::build(&report),
        label_notes: crate::label_notes::account(&labels, &report),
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
    let text = serde_json::to_string_pretty(&view).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures/synthetic-eth_trace_deposit_code.json");
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo trace again"
    );
}
