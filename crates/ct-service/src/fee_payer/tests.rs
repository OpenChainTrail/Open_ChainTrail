//! Whose deposit address an end is, by who pays its fees (ADR-0150): the linking study's pages
//! read as TronGrid sends them, the way through the service, and the UI's demo trace.

use std::sync::Arc;

use async_trait::async_trait;
use ct_core::{Address, Asset, Chain, Confidence, FeeLoan, FeePage};
use ct_labels::LabelIndex;
use ct_providers::{Transport, TronGrid};
use ct_trace::account::testing::{AccountRecording, MemoryAccount, atx};
use ct_trace::account::{AccountSeed, AccountTraceConfig, AccountTraceReport, trace_account};
use serde_json::Value;

use super::{agree, at_ends, keep};
use crate::views::{AccountTraceView, AssetView, FeePayerView, PaysIntoView};

const USDT: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const FIRST: &str = "5c08b1f7e92da346701bce58d3f94a6207e1bd85c6ea3f1940572bd86cf0a913";
const LOAN: &str = "e3714da80f5c29b6d4087b1ea6f25c93107d8be42af9560cb83e1f74a2d05b6c";

fn at(hex41: &str) -> Address {
    Address::tron_from_hex(hex41).unwrap()
}

fn pack(id: &str, rows: &str) -> String {
    format!(
        "[pack]\nid = \"{id}\"\ntitle = \"Synthetic demo labels\"\n\
         source = \"https://example.org\"\nlicence = \"made up\"\nas_of = \"2026-12-26\"\n\
         category = \"exchange\"\nconfidence = \"high\"\n\n{rows}"
    )
}

/// 1,250 USDT paid to `end`, where it still lies.
fn paid_to(end: &Address) -> (MemoryAccount, AccountSeed) {
    let usdt = Address::parse(Chain::Tron, USDT).unwrap();
    let payer = at("4168e3b1970fd52ca4860e9b7315cd42f0a87e61b9");
    let asset = Asset::token(Chain::Tron, usdt.clone(), "USDT", 6);
    let mut t = atx(
        1,
        79_410_000,
        0,
        &payer,
        0,
        &[(payer.clone(), end.clone(), asset, 1_250_000_000)],
    );
    t.hash = FIRST.into();
    t.block.as_mut().unwrap().time = 1_798_010_400;
    for x in &mut t.transfers {
        x.tx_hash = FIRST.into();
        x.time = 1_798_010_400;
    }
    let seed = AccountSeed {
        tx_hash: FIRST.into(),
        to: end.clone(),
        token: Some(usdt),
        more: Vec::new(),
    };
    (MemoryAccount::new([t]).with_chain(Chain::Tron), seed)
}

async fn traced(labels: &LabelIndex, end: &Address) -> AccountTraceReport {
    let (chain, seed) = paid_to(end);
    trace_account(
        &chain,
        labels,
        seed,
        AccountTraceConfig::default(),
        &mut |_| {},
    )
    .await
    .unwrap()
}

/// Every request answered with one saved page.
struct Page(String);

#[async_trait]
impl Transport for Page {
    async fn get_text(&self, _: &str, url: &str) -> ct_providers::Result<String> {
        assert!(
            url.contains(
                "/transactions?only_confirmed=true&order_by=block_timestamp,desc&limit=200"
            )
        );
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn the_studys_pages_say_what_the_study_says() {
    let data: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/fee_payer/pages.json")).unwrap();
    let mut index = LabelIndex::new();
    let day = |ms: &Value| ct_core::time::format_utc(ms.as_u64().unwrap() / 1000)[..10].to_string();
    let (mut lenders, mut names) = (String::new(), String::new());
    for (address, rows) in data["table"].as_object().unwrap() {
        let r = &rows[0];
        names.push_str(&format!(
            "[[group]]\nentity = {}\ntron = [\"{}\"]\n",
            r["name"],
            at(address)
        ));
        if r["kind"] == "lender" {
            lenders.push_str(&format!(
                "[[lender]]\naddress = \"{}\"\nfirst = \"{}\"\nlast = \"{}\"\nperiods = {}\naddresses = 100\n",
                at(address), day(&r["first_ms"]), day(&r["last_ms"]), r["windows"]
            ));
        }
    }
    for (address, name) in data["labels"].as_object().unwrap() {
        names.push_str(&format!(
            "[[group]]\nentity = {name}\ntron = [\"{}\"]\n",
            at(address)
        ));
    }
    index
        .add_pack_text(&pack("lenders", &lenders), "l.toml", "test")
        .unwrap();
    index
        .add_pack_text(&pack("names", &names), "n.toml", "test")
        .unwrap();

    let cases = data["page_cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    let mut said = 0;
    for c in cases {
        let end = at(c["address"].as_str().unwrap());
        let report = traced(&index, &end).await;
        let source =
            TronGrid::with_transport("t", "https://t", Arc::new(Page(c["page"].to_string())));
        let notes = at_ends(&source, &index, &report, None).await;
        let got = notes
            .first()
            .map(|n| (n.entity.as_str(), n.claim.confidence()));
        let level = match c["level"].as_str() {
            Some("high") => Confidence::High,
            _ => Confidence::Medium,
        };
        assert_eq!(got, c["say"].as_str().map(|s| (s, level)), "{}", c["id"]);
        if let Some(n) = notes.first() {
            // A loan may be of bandwidth: the reader does not tell, so the note does not either.
            let ct_core::Claim::Inference { evidence, .. } = &n.claim else {
                panic!("{:?}", n.claim)
            };
            assert!(
                evidence[0].contains("lent this address energy or bandwidth in transaction"),
                "{}",
                evidence[0]
            );
            assert_eq!(
                (n.address.clone(), n.leads.clone()),
                (end.to_string(), vec![0])
            );
            said += 1;
        }
    }
    assert_eq!(said, 8);
}

/// An exchange, its lender, and an address the lender lent to: all made up.
struct Demo {
    labels: LabelIndex,
    lender: Address,
    end: Address,
}

fn demo(label: &str) -> Demo {
    let lender = at("41d27a5b0e84f3916c7de850ab34f2c96187e03bd4");
    let end = at("413f96c1e70ab82d54967fe3084bc5d1a29e70f86d");
    let rows = format!(
        "[[lender]]\naddress = \"{lender}\"\nfirst = \"2025-06-03\"\nlast = \"2026-12-23\"\nperiods = 19\naddresses = 41250\n"
    );
    let mut labels = LabelIndex::new();
    labels
        .add_pack_text(&pack("synthetic-lenders", &rows), "l.toml", "test")
        .unwrap();
    let named = format!("[[group]]\n{label}\ntron = [\"{lender}\"]\n");
    labels
        .add_pack_text(&pack("synthetic-demo", &named), "n.toml", "test")
        .unwrap();
    Demo {
        labels,
        lender,
        end,
    }
}

const EXCHANGE: &str = "entity = \"Example Exchange 2\"\nconfidence = \"medium\"";

impl Demo {
    fn page(&self) -> FeePage {
        FeePage {
            loans: vec![FeeLoan {
                tx_hash: LOAN.into(),
                block_height: 79_410_020,
                time: 1_798_010_460,
                lender: self.lender.clone(),
            }],
            paid: Vec::new(),
            more: false,
        }
    }

    async fn notes(&self, page: FeePage, as_of: Option<u64>) -> Vec<FeePayerView> {
        let report = traced(&self.labels, &self.end).await;
        let (mut chain, _) = paid_to(&self.end);
        chain.fee_pages.insert(self.end.clone(), page);
        at_ends(&chain, &self.labels, &report, as_of).await
    }
}

#[tokio::test]
async fn the_name_is_the_lenders_label_and_never_surer() {
    let d = demo(EXCHANGE);
    let n = d.notes(d.page(), None).await.remove(0);
    assert_eq!(n.entity, "Example Exchange");
    assert_eq!(n.claim.confidence(), Confidence::Medium);
    assert_eq!(
        (n.lender.clone(), n.loan_tx.as_str()),
        (d.lender.to_string(), LOAN)
    );
    // The loan joins the trace's facts, for the check to read again.
    let mut facts = AccountRecording::default();
    keep(&mut facts, std::slice::from_ref(&n));
    assert_eq!(facts.fee_loans[LOAN].receiver, d.end.to_string());
    // As of a block before the loan, nothing is known.
    assert!(d.notes(d.page(), Some(79_410_019)).await.is_empty());
    // A label that may well be wrong, or two that disagree, name nobody.
    let low = demo("entity = \"Example Exchange\"\nconfidence = \"low\"");
    assert!(low.notes(low.page(), None).await.is_empty());
    let mut two = demo(EXCHANGE);
    let other = format!(
        "[[group]]\nentity = \"Other\"\ntron = [\"{}\"]\n",
        two.lender
    );
    two.labels
        .add_pack_text(&pack("other", &other), "o.toml", "test")
        .unwrap();
    assert!(two.notes(two.page(), None).await.is_empty());
}

#[tokio::test]
async fn one_address_has_one_name() {
    let d = demo(EXCHANGE);
    let note = d.notes(d.page(), None).await;
    let busy = |entity: &str| PaysIntoView {
        address: d.end.to_string(),
        entity: entity.into(),
        asset: AssetView {
            symbol: "USDT".into(),
            decimals: 6,
            contract: None,
        },
        payments: 3,
        payments_to: 3,
        wallets: 1,
        amount: 3,
        amount_to: 3,
        first_time: None,
        last_time: None,
        newest: false,
        more: false,
        leads: vec![0],
        claim: ct_core::Claim::Fact,
    };
    for (entity, left) in [("Example Exchange 7", (1, 0)), ("Other", (0, 1))] {
        let (mut fees, mut pays) = (note.clone(), vec![busy(entity)]);
        agree(&mut fees, &mut pays);
        assert_eq!((fees.len(), pays.len()), left, "{entity}");
    }
}

/// `app/ui/fixtures/synthetic-tron_trace_fee_payer.json` must be what this code gives;
/// `CT_WRITE_UI_FIXTURES=1` writes it.
#[tokio::test]
async fn the_demo_trace_to_an_address_lent_to_is_what_the_service_gives() {
    let d = demo(EXCHANGE);
    let report = traced(&d.labels, &d.end).await;
    assert_eq!(report.leads.len(), 1);
    let fee_payer = d.notes(d.page(), None).await;
    let view = AccountTraceView {
        graph: ct_trace::account::graph::build(&report),
        label_notes: crate::label_notes::account(&d.labels, &report),
        report,
        generated_at: 1_798_272_000,
        data: None,
        lookalike: None,
        busy_start: None,
        pays_into: Vec::new(),
        fee_payer,
        swap_payees: Vec::new(),
        swaps: Vec::new(),
        payout_matches: Vec::new(),
        start_payers: Vec::new(),
    };
    let text = serde_json::to_string_pretty(&view).unwrap() + "\n";
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/ui/fixtures/synthetic-tron_trace_fee_payer.json");
    if std::env::var_os("CT_WRITE_UI_FIXTURES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).unwrap_or_default(),
        text,
        "run with CT_WRITE_UI_FIXTURES=1 to write the UI's demo again"
    );
}
