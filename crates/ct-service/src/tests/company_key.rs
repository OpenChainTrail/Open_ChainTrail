//! An address named by a company's key in its script (ADR-0132): the address page, and the UI's
//! demo of it.

use super::*;
use ct_core::{Address, ShownKeys, UtxoTx};
use ct_labels::LabelIndex;
use ct_trace::testing::{MemoryBitcoin, addr, tx, with_funding};
use ct_trace::{Direction, Seed, TraceConfig, trace_bitcoin};

const COMPANY: &str = "03b7f1a92c4de05638ac91e7d2065fb4837cc1de90a5421b6f3e08d79a24c6518e";
const CUSTOMER: &str = "02e41d6a07c98b52f3106ed7ab5c84f92e7730d5b1c6f82a49e05d3f7b186ca2d4";
/// The payment the demo starts at, and the wallet it is made to.
const PAID: &str = "5d0c7ea91f42b83607ce1d95ab30f8674e2b9cd3510f7a68e4b2c91d076fa385";
const SWEEP: &str = "b1830f5e6c29d7a4508e6bf2d1937ac04f5e82bd960c17a3e8d5402f9b7c61ea";

/// The exchange's own wallet, made up like every address here.
fn exchange() -> Address {
    addr(141)
}

fn keys(company: &str) -> ShownKeys {
    ShownKeys {
        needs: 2,
        keys: vec![company.into(), CUSTOMER.into()],
    }
}

/// The address the two keys share, as a bc1 address.
fn shared() -> Address {
    ct_heuristics::btc::company_key::shared_addresses(&keys(COMPANY)).remove(2)
}

fn labels(shared_with: usize) -> String {
    let pack = |id: &str, rows: String| {
        format!(
            "[pack]\nid = \"{id}\"\ntitle = \"Synthetic demo labels\"\n\
             source = \"https://example.org\"\nlicence = \"made up\"\nas_of = \"2026-12-24\"\n\
             category = \"unknown_service\"\nconfidence = \"high\"\n\n{rows}"
        )
    };
    match shared_with {
        0 => pack(
            "synthetic-demo",
            format!(
                "[[group]]\nentity = \"Example Exchange\"\ncategory = \"exchange\"\n\
                 bitcoin = [\"{}\"]\n",
                exchange()
            ),
        ),
        of => pack(
            "synthetic-keys",
            format!(
                "[[key]]\nkeys = [\"{}\"]\nneeds = 2\nof = {of}\nnamed_by = \"{}\"\n\
                 addresses = 4210\nnamed = 4185\nexample = \"{}\"\n",
                &COMPANY[2..],
                exchange(),
                shared()
            ),
        ),
    }
}

/// Made up: 0.42 bitcoin paid to a wallet that pays it into a customer's address of an
/// exchange, which then sweeps it into its own wallet.
fn chain() -> Vec<UtxoTx> {
    let payer = addr(142);
    let wallet = addr(143);
    let between = "7a94e1c0d35b628f9ae07c41b6d2503f8e19ca7b40d6f25839ce1b07a2f4d865";
    let funded = "2f6ab8d10794ce53b1a7e08d6c4f9325d0be71a86f3c5942e7d08b1a95c63f4e";
    let mut sweep = tx(
        SWEEP,
        929_406,
        &[(between, 0, &shared(), 41_996_000)],
        &[(&exchange(), 41_993_500)],
    );
    sweep.inputs[0].keys = Some(keys(COMPANY));
    let mut txs = with_funding([
        tx(
            PAID,
            929_391,
            &[(funded, 0, &payer, 42_004_000)],
            &[(&wallet, 42_000_000)],
        ),
        tx(
            between,
            929_402,
            &[(PAID, 0, &wallet, 42_000_000)],
            &[(&shared(), 41_996_000)],
        ),
        sweep,
    ]);
    for t in &mut txs {
        let b = t.block.as_mut().unwrap();
        b.time = 1_797_340_811 - (929_406 - b.height) * 600;
    }
    txs
}

fn index(shared_with: usize) -> LabelIndex {
    let mut index = LabelIndex::new();
    for text in [labels(0), labels(shared_with)] {
        index.add_pack_text(&text, "demo.toml", "test").unwrap();
    }
    index
}

/// `app/ui/fixtures/<name>` must be what this code gives; `CT_WRITE_UI_FIXTURES=1` writes it.
pub(super) fn same_as_the_uis(name: &str, view: &impl serde::Serialize) {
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

#[tokio::test]
async fn an_address_page_says_whose_key_the_address_holds() {
    let page = |shared_with: usize, address: Address| async move {
        let dir = temp_dir("company-key");
        std::fs::create_dir_all(dir.join("labels")).unwrap();
        for (name, text) in [("a", labels(0)), ("b", labels(shared_with))] {
            std::fs::write(dir.join(format!("labels/{name}.toml")), text).unwrap();
        }
        let view = AppService::with_provider(
            Box::new(MemoryBitcoin::new(chain())),
            ServiceConfig::in_folder(&dir),
            None,
        )
        .unwrap()
        .btc_address(AddressRequest {
            address: address.to_string(),
            pages: 1,
            after: None,
        })
        .await
        .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        view
    };
    let mut view = page(2, shared()).await;
    let found = view.by_key.as_ref().expect("the exchange's key is listed");
    assert_eq!(found.entity, "Example Exchange");
    assert_eq!(found.confidence, ct_core::Confidence::Medium);
    assert_eq!(found.rule, "label.company_key");
    assert!(view.labels.is_empty());
    // The source in memory gives no totals: what came in went out again.
    (view.summary.received, view.summary.spent) = (41_996_000, 41_996_000);
    same_as_the_uis("synthetic-btc_address_company_key.json", &view);
    // An address with the key among three, of which two others could sign, is not listed so.
    assert!(page(3, shared()).await.by_key.is_none());
    // One without a payment out, or whose payment shows no key.
    assert!(page(2, exchange()).await.by_key.is_none());
}

#[tokio::test]
async fn the_demo_trace_into_a_companys_shared_address_is_what_the_service_gives() {
    let (labels, txs) = (index(2), chain());
    let report = trace_bitcoin(
        &MemoryBitcoin::new(txs.clone()),
        &labels,
        Seed::Output {
            txid: PAID.into(),
            vout: 0,
        },
        TraceConfig {
            direction: Direction::Forward,
            ..TraceConfig::default()
        },
        &mut |_| {},
    )
    .await
    .unwrap();
    assert_eq!(report.leads.len(), 1);
    assert_eq!(report.leads[0].title, "Likely Example Exchange (exchange)");
    assert_eq!(report.leads[0].address, Some(shared()));
    let txs = txs.into_iter().map(|t| (t.txid.clone(), t)).collect();
    let view = TraceView {
        payout_matches: Vec::new(),
        start_payers: crate::start_payment::bitcoin_payers(&report, &txs),
        output_values: crate::start_payment::bitcoin_output_values(&report, &txs),
        graph: ct_trace::graph::build(&report),
        label_notes: crate::label_notes::bitcoin(&labels, &report, []),
        report,
        generated_at: 1_797_950_000,
        data: None,
        payout_chains: Vec::new(),
        swap_vaults: Vec::new(),
        splits: Vec::new(),
        pays_into: Vec::new(),
        swaps: Vec::new(),
    };
    same_as_the_uis("synthetic-btc_trace_company_key.json", &view);
}
