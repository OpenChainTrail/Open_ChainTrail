//! What the note says about real payments into a bridge, read live (ADR-0184 "Measured"). Not a test of a rule:
//! it prints one line a payment, to be read. `CT_BRIDGE_PAYMENTS` names a file of JSON lines, `{"chain","tx"}`;
//! without it nothing is read. Needs `CT_ALCHEMY_KEY`.
//!
//! `cargo test -p ct-service --lib own_address::tests::measure -- --ignored --nocapture`

use ct_providers::{default_http_client, evm_provider};
use serde_json::{Value, json};

use super::*;

#[tokio::test]
#[ignore = "reads live services; prints, checks nothing"]
async fn print_what_is_said_of_real_payments() {
    let Ok(file) = std::env::var("CT_BRIDGE_PAYMENTS") else {
        return;
    };
    let _units = ct_providers::allowance::watch("payments through bridges", &[]);
    let http = default_http_client().unwrap();
    let key: Arc<dyn Fn() -> Option<String> + Send + Sync> =
        Arc::new(|| std::env::var("CT_ALCHEMY_KEY").ok());
    let chains = [
        Chain::Ethereum,
        Chain::Arbitrum,
        Chain::Optimism,
        Chain::Base,
    ];
    let accounts: Vec<Box<dyn AccountProvider>> = chains
        .map(|c| Box::new(evm_provider(c, http.clone(), key.clone()).unwrap()) as Box<_>)
        .into();
    let bitcoin = MemoryBitcoin::new([]);
    let further = Further::all(&http, &key);
    let (thor, near) = (ThorNode::new(http.clone()), NearLedger::new(http));
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &further,
    };
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        let named = |c: &&Chain| json!(**c) == v["chain"];
        let chain = *chains.iter().find(named).unwrap();
        let hash = v["tx"].as_str().unwrap();
        let reader = accounts.iter().find(|r| r.chain() == chain).unwrap();
        let Some((asset, traced)) = reader.tx(hash).await.ok().and_then(|t| gave(&t)) else {
            println!("{}", json!({"tx": hash, "gave": null}));
            continue;
        };
        let address = Address::parse(chain, &hash[..42]).unwrap();
        let of = Ending {
            tx: hash.into(),
            address,
            asset,
            traced,
            lead: 0,
        };
        let start = Instant::now();
        let note = note(&readers, &of).await;
        let seconds = start.elapsed().as_secs_f32();
        println!(
            "{}",
            json!({"tx": v["tx"], "note": note.as_ref().ok(), "failed": note.as_ref().err().map(|e| ct_providers::redact_ids(&e.to_string())), "seconds": seconds})
        );
    }
}
