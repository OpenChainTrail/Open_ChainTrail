//! What the note says about real payments into Relay, read live (ADR-0180 "Measured"). Not a test of a rule:
//! it prints one line a payment, to be read. `CT_RELAY_PAYMENTS` names a file of JSON lines, `{"chain","tx",
//! "token","amount","at"}` (`token` null for ether); without it nothing is read. Needs `CT_ALCHEMY_KEY`.
//!
//! `cargo test -p ct-service --lib relay::tests::measure -- --ignored --nocapture`

use ct_providers::{default_http_client, evm_provider};
use serde_json::{Value, json};

use super::*;

#[tokio::test]
#[ignore = "reads live services; prints, checks nothing"]
async fn print_what_is_said_of_real_payments() {
    let Ok(file) = std::env::var("CT_RELAY_PAYMENTS") else {
        return;
    };
    let _units = ct_providers::allowance::watch("payments through Relay", &[]);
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
    let (thor, near) = (ThorNode::new(http.clone()), NearLedger::new(http));
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        let named = |c: &&Chain| json!(**c) == v["chain"];
        let chain = *chains.iter().find(named).unwrap();
        let whole: u128 = v["amount"].as_str().unwrap().parse().unwrap();
        let p = Paid {
            at: v["at"].as_u64(),
            paid: Deposit {
                tx: v["tx"].as_str().unwrap().into(),
                address: Address::parse(chain, RELAY_DEPOSITORY).unwrap(),
                asset: match v["token"].as_str() {
                    None => Asset::native(chain),
                    Some(c) => Asset::token(chain, Address::parse(chain, c).unwrap(), "", 6),
                },
                whole,
                traced: whole,
                leads: vec![0],
                labelled: true,
            },
        };
        let start = Instant::now();
        let note = notes(&readers, vec![p], u64::MAX).await;
        let seconds = start.elapsed().as_secs_f32();
        println!(
            "{}",
            json!({"tx": v["tx"], "note": note[0], "seconds": seconds})
        );
    }
}
