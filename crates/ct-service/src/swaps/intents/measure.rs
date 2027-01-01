//! What the note says about real payments, read live (ADR-0125 "Measured"). Not a test of a
//! rule: it prints one line a payment, to be read. `CT_INTENTS_PAYMENTS` names a file of JSON
//! lines, `{"chain","id","address","coin"?,"symbol"?,"decimals"?,"amount","at","from"?}`;
//! without it nothing is read. It has two parts, so that the ledger and the chains can be read
//! at different times: a line without `record` gets what NEAR's ledger states of the payment,
//! and a line with it (the first part's output) gets what the other chains show. Ethereum and
//! the rollups need `CT_ALCHEMY_KEY`.
//!
//! `cargo test -p ct-service --lib intents::measure -- --ignored --nocapture`

use std::io::Write;
use std::sync::Arc;

use ct_providers::{default_bitcoin_provider, default_http_client, evm_provider, tron_provider};
use serde_json::{Value, json};

use super::*;

/// The pause between two payments: NEAR's ledger refuses a client that asks without one.
const PAUSE: Duration = Duration::from_secs(6);

fn payment(v: &Value) -> Payment {
    let text = |k: &str| v[k].as_str().unwrap_or_else(|| panic!("no {k} in {v}"));
    let chain: Chain = text("chain").parse().unwrap();
    let address = |v: &Value| {
        let a = v["value"].as_str().or(v.as_str()).unwrap();
        Address::parse(chain, a).unwrap()
    };
    let asset = match &v["coin"] {
        Value::Null => Asset::native(chain),
        c => {
            let decimals = v["decimals"].as_u64().unwrap() as u8;
            Asset::token(chain, address(c), text("symbol"), decimals)
        }
    };
    let whole: u128 = text("amount").parse().unwrap();
    Payment {
        id: text("id").into(),
        at: v["at"].as_u64().unwrap(),
        from: Some(&v["from"])
            .filter(|f| !f.is_null())
            .map(address)
            .into_iter()
            .collect(),
        rests: v["rests"].as_bool().unwrap_or(false),
        paid: Deposit {
            tx: text("id").split('@').next().unwrap().into(),
            address: address(&v["address"]),
            asset,
            whole,
            traced: whole,
            leads: vec![0],
            labelled: true,
        },
    }
}

fn stated(record: &Value) -> Vec<IntentsOut> {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let out = |o: &Value| IntentsOut {
        tx: text(&o["tx"]).unwrap(),
        at: o["at"].as_u64().unwrap(),
        token: text(&o["token"]).unwrap(),
        amount: text(&o["amount"]).unwrap().parse().unwrap(),
        decimals: o["decimals"].as_u64().map(|d| d as u8),
        to: match (text(&o["code"]), text(&o["address"])) {
            (Some(code), Some(address)) => IntentsTo::Chain { code, address },
            (None, Some(account)) => IntentsTo::Near(account),
            _ => IntentsTo::Unread,
        },
        paid_by: text(&o["paid_by"]),
    };
    record["outs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(out)
        .collect()
}

/// What the ledger states, as the second part reads it back.
fn written(found: &IntentsFound) -> Value {
    let r = match found {
        IntentsFound::NotCredited => return json!({"way": "not credited"}),
        IntentsFound::Unclear(why) => return json!({"way": "unclear", "why": why}),
        IntentsFound::Recorded(r) => r,
    };
    let IntentsWay::Followed {
        outs,
        inside,
        pending,
    } = &r.way
    else {
        return json!({"way": "mixed", "account": r.credit.account, "credited": r.credit.at});
    };
    let outs = outs.iter().map(|o| {
        let (code, address) = match &o.to {
            IntentsTo::Chain { code, address } => (Some(code), Some(address)),
            IntentsTo::Near(account) => (None, Some(account)),
            IntentsTo::Unread => (None, None),
        };
        json!({"tx": o.tx, "at": o.at, "token": o.token, "amount": o.amount.to_string(),
            "decimals": o.decimals, "code": code, "address": address, "paid_by": o.paid_by})
    });
    json!({"way": "followed", "pending": pending, "inside": inside, "credited": r.credit.at,
        "outs": outs.collect::<Vec<_>>()})
}

/// Every payment of the service's wallet to this address in the two hours after a withdrawal:
/// what the choice between them had before it.
async fn all_that_came(readers: &Readers<'_>, o: &IntentsOut) -> Value {
    let IntentsTo::Chain { code, address } = &o.to else {
        return Value::Null;
    };
    let (Some(chain), Some((_, payer))) = (intents_chain(code), intents_payer(&o.token)) else {
        return Value::Null;
    };
    let Some(reader) = readers.accounts.iter().find(|p| p.chain() == chain) else {
        return Value::Null;
    };
    let coin = intents_coin(&o.token).and_then(|c| c.contract);
    let asked = PaymentsAsked {
        address: Address::parse(chain, address).unwrap(),
        side: Side::In,
        other: Some(Address::parse(chain, payer).unwrap()),
        coins: vec![coin.map(|c| Address::parse(chain, &c).unwrap())],
        from: o.at,
        to: o.at + PAID_WITHIN_SECS,
    };
    match reader.payments_between(&asked).await {
        Ok(l) => json!({"complete": l.complete, "payments": l.payments.iter()
            .map(|p| json!([p.amount.raw.to_string(), p.time - o.at])).collect::<Vec<_>>()}),
        Err(e) => json!(e.to_string()),
    }
}

#[tokio::test]
#[ignore = "reads live services; prints, checks nothing"]
async fn print_what_is_said_of_real_payments() {
    let Ok(file) = std::env::var("CT_INTENTS_PAYMENTS") else {
        return;
    };
    let _units = ct_providers::allowance::watch("payments through NEAR Intents", &[]);
    let http = default_http_client().unwrap();
    let key: Arc<dyn Fn() -> Option<String> + Send + Sync> =
        Arc::new(|| std::env::var("CT_ALCHEMY_KEY").ok());
    let mut accounts: Vec<Box<dyn AccountProvider>> = vec![Box::new(tron_provider(http.clone()))];
    for chain in [
        Chain::Ethereum,
        Chain::Arbitrum,
        Chain::Optimism,
        Chain::Base,
    ] {
        accounts.push(Box::new(
            evm_provider(chain, http.clone(), key.clone()).unwrap(),
        ));
    }
    let bitcoin = default_bitcoin_provider().unwrap();
    let (thor, near) = (ThorNode::new(http.clone()), NearLedger::new(http));
    let readers = Readers {
        thor: &thor,
        near: &near,
        bitcoin: &bitcoin,
        accounts: &accounts,
        further: &[],
    };
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let mut v: Value = serde_json::from_str(line).unwrap();
        let p = payment(&v);
        let start = Instant::now();
        if v["record"].is_null() {
            let asked = IntentsPayment {
                id: &p.id,
                coin: &p.paid.asset,
                amount: p.paid.whole,
                at: p.at,
            };
            v["record"] = match near.record(&asked).await {
                Ok(found) => written(&found),
                Err(e) => json!({"way": "not read", "why": e.to_string()}),
            };
            v["ledger_seconds"] = json!(start.elapsed().as_secs_f32());
            tokio::time::sleep(PAUSE).await;
        } else {
            let mut shown = Vec::new();
            for o in stated(&v["record"]) {
                let view = out_view(&readers, &p, &o, Instant::now() + CHAINS_TIME).await;
                shown.push(json!({"view": view, "came": all_that_came(&readers, &o).await}));
            }
            v["shown"] = json!(shown);
            v["chain_seconds"] = json!(start.elapsed().as_secs_f32());
        }
        writeln!(std::io::stdout(), "{v}").unwrap();
    }
}
