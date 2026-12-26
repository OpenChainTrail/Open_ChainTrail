//! A swap network's vault told by the notes in its own payments (ADR-0148): the address page, and the
//! UI's demo of a busy one at the end of a trace. Every address and payment here is made up.

use super::*;
use ct_core::{Address, ScriptType, TxOutput, UtxoTx};
use ct_labels::LabelIndex;
use ct_trace::testing::{MemoryBitcoin, addr, tx, with_funding};
use ct_trace::{Seed, TraceConfig, trace_bitcoin};

/// The payment the demo starts at.
const PAID: &str = "7e0b52c94d1f86a3e95b07cd2814f6a07bd3915ce24f806a19c7d5e3b2084f61";
const INTO: &str = "c4918ef03a6d57b2f10c84e69d3b275aa8e60f14937cdb52e1487096bd3f5a2c";
const VAULT_ID: &str = "19af3c";

fn vault() -> Address {
    addr(151)
}

fn next_vault() -> Address {
    addr(152)
}

fn noted(mut t: UtxoTx, note: &str) -> UtxoTx {
    let hex: String = note.bytes().map(|b| format!("{b:02x}")).collect();
    t.outputs.push(TxOutput {
        index: t.outputs.len() as u32,
        address: None,
        value: 0,
        script_type: ScriptType::OpReturn,
        script_pubkey: format!("6a{:02x}{hex}", note.len()),
    });
    t
}

/// 0.3 bitcoin paid to a wallet that pays it into a vault, which makes `payouts` payments with the
/// network's notes and then moves the rest to the next vault.
fn chain(payouts: u32) -> Vec<UtxoTx> {
    let id = |n: u32| format!("{VAULT_ID}{n:058x}");
    let (payer, wallet) = (addr(153), addr(154));
    let mut txs = vec![
        tx(
            PAID,
            929_300,
            &[(&id(1), 0, &payer, 30_004_000)],
            &[(&wallet, 30_000_000)],
        ),
        tx(
            INTO,
            929_306,
            &[(PAID, 0, &wallet, 30_000_000)],
            &[(&vault(), 29_997_000)],
        ),
    ];
    let (mut from, mut left) = ((INTO.to_string(), 0), 29_997_000);
    for n in 0..payouts {
        let next = left - 1_202_000;
        let paid = tx(
            &id(100 + n),
            929_307 + u64::from(n),
            &[(&from.0, from.1, &vault(), left)],
            &[(&addr(160 + n as u8), 1_200_000), (&vault(), next)],
        );
        txs.push(noted(paid, &format!("OUT:{n:X}4C09")));
        (from, left) = ((id(100 + n), 1), next);
    }
    let on = tx(
        &id(200),
        929_400,
        &[(&from.0, from.1, &vault(), left)],
        &[(&next_vault(), left - 1_500)],
    );
    txs.push(noted(on, "MIGRATE:27000000"));
    let mut txs = with_funding(txs);
    for t in &mut txs {
        let b = t.block.as_mut().unwrap();
        b.time = 1_797_340_811 - (929_406 - b.height) * 600;
    }
    txs
}

fn labels(address: &Address) -> String {
    format!(
        "[pack]\nid = \"synthetic-demo\"\ntitle = \"Synthetic demo labels\"\n\
         source = \"https://example.org\"\nlicence = \"made up\"\nas_of = \"2026-12-24\"\n\
         category = \"bridge\"\nconfidence = \"high\"\n\n\
         [[group]]\nentity = \"THORChain\"\nbitcoin = [\"{address}\"]\n"
    )
}

#[tokio::test]
async fn an_address_page_says_a_vault_no_label_names() {
    let page = |payouts: u32, labelled: Address| async move {
        let dir = temp_dir("swap-vault");
        std::fs::create_dir_all(dir.join("labels")).unwrap();
        std::fs::write(dir.join("labels/a.toml"), labels(&labelled)).unwrap();
        let view = AppService::with_provider(
            Box::new(MemoryBitcoin::new(chain(payouts))),
            ServiceConfig::in_folder(&dir),
            None,
        )
        .unwrap()
        .btc_address(AddressRequest {
            address: vault().to_string(),
            pages: 1,
            after: None,
        })
        .await
        .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        view
    };
    let view = page(10, next_vault()).await;
    let found = view.swap_vault.expect("ten noted payments");
    assert_eq!(found.title, "Likely THORChain (bridge): vault");
    assert_eq!(found.network.as_deref(), Some("THORChain"));
    assert!(found.leads.is_empty());
    // One payment fewer; and an address that has a label of its own.
    assert!(page(9, next_vault()).await.swap_vault.is_none());
    assert!(page(10, vault()).await.swap_vault.is_none());
}

#[tokio::test]
async fn the_demo_trace_into_a_busy_vault_is_what_the_service_gives() {
    let mut index = LabelIndex::new();
    index
        .add_pack_text(&labels(&next_vault()), "demo.toml", "test")
        .unwrap();
    let txs = chain(12);
    let source = MemoryBitcoin::new(txs.clone()).with_summary(&vault(), 21_480, 10_315);
    let seed = Seed::Output {
        txid: PAID.into(),
        vout: 0,
    };
    let report = trace_bitcoin(&source, &index, seed, TraceConfig::default(), &mut |_| {})
        .await
        .unwrap();
    // The engine's own end stays what the address's activity makes it.
    assert_eq!(report.leads.len(), 1);
    assert_eq!(report.leads[0].title, "Likely service (busy wallet)");
    let (pays_into, swap_vaults) =
        crate::pays_into::at_busy_bitcoin_ends(&source, &index, &report, None).await;
    assert!(pays_into.is_empty());
    assert_eq!(swap_vaults[0].title, "Likely THORChain (bridge): vault");
    assert_eq!(swap_vaults[0].leads, [0]);
    let txs = txs.into_iter().map(|t| (t.txid.clone(), t)).collect();
    let view = TraceView {
        payout_matches: Vec::new(),
        start_payers: crate::start_payment::bitcoin_payers(&report, &txs),
        output_values: crate::start_payment::bitcoin_output_values(&report, &txs),
        graph: ct_trace::graph::build(&report),
        label_notes: crate::label_notes::bitcoin(&index, &report, []),
        report,
        generated_at: 1_797_950_000,
        data: None,
        payout_chains: Vec::new(),
        swap_vaults,
        splits: Vec::new(),
        pays_into,
        swaps: Vec::new(),
    };
    super::company_key::same_as_the_uis("synthetic-btc_trace_swap_vault.json", &view);
}
