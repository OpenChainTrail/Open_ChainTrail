//! What the note says about real orders on Tron, read live (ADR-0177 "Measured"). Not a test of a rule: it
//! prints one line a payment, to be read. `CT_BRIDGERS_ORDERS` names a file of JSON lines, `{"tx","token",
//! "amount","at"}` (`token` null for TRX); without it nothing is read. Ethereum needs `CT_ALCHEMY_KEY`.
//!
//! `cargo test -p ct-service --lib orders::measure -- --ignored --nocapture`

use std::sync::Arc;

use ct_providers::{default_bitcoin_provider, default_http_client, evm_provider, tron_provider};
use serde_json::{Value, json};

use super::*;

/// The pause between two payments.
const PAUSE: Duration = Duration::from_secs(1);

#[tokio::test]
#[ignore = "reads live services; prints, checks nothing"]
async fn print_what_is_said_of_real_orders() {
    let Ok(file) = std::env::var("CT_BRIDGERS_ORDERS") else {
        return;
    };
    let _units = ct_providers::allowance::watch("orders at Bridgers", &[]);
    let http = default_http_client().unwrap();
    let key: Arc<dyn Fn() -> Option<String> + Send + Sync> =
        Arc::new(|| std::env::var("CT_ALCHEMY_KEY").ok());
    let accounts: Vec<Box<dyn AccountProvider>> = vec![
        Box::new(tron_provider(http.clone())),
        Box::new(evm_provider(Chain::Ethereum, http.clone(), key).unwrap()),
    ];
    let bitcoin = default_bitcoin_provider().unwrap();
    let (thor, near) = (ThorNode::new(http.clone()), NearLedger::new(http));
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    let tron = |a: &str| Address::parse(Chain::Tron, a).unwrap();
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        let whole: u128 = v["amount"].as_str().unwrap().parse().unwrap();
        let p = PaidOrder {
            at: v["at"].as_u64(),
            paid: Deposit {
                tx: v["tx"].as_str().unwrap().into(),
                address: tron(BRIDGERS_TRON),
                asset: match v["token"].as_str() {
                    None => Asset::native(Chain::Tron),
                    Some(c) => Asset::token(Chain::Tron, tron(c), "", 6),
                },
                whole,
                traced: whole,
                leads: vec![0],
                labelled: true,
            },
        };
        let start = Instant::now();
        let note = order_notes(&readers, vec![p], u64::MAX).await;
        let seconds = start.elapsed().as_secs_f32();
        println!(
            "{}",
            json!({"tx": v["tx"], "note": note[0], "seconds": seconds})
        );
        tokio::time::sleep(PAUSE).await;
    }
}
