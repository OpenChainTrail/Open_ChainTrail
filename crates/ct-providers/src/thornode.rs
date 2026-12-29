//! THORChain's own record of a payment into it (ADR-0104), from a public THORChain node. No
//! key.
//!
//! One request per payment: `/thorchain/tx/status/<id>` answers with the payment as the
//! network's nodes observed it (chain, sender, the vault or router paid, coin, memo) and the
//! transactions it signed to pay out for it. A payment the network never observed has no
//! `tx` in the answer. The record is the network's statement about itself; what the other
//! chain shows for a payment out is read from that chain by the caller, never taken from
//! here.

use std::sync::Arc;

use ct_core::{SwapLeg, SwapOut, SwapRecord, memo_answer, swap_tx_id};
use serde::Deserialize;

use crate::error::{ProviderError, Result};
use crate::http::{HttpClient, Transport, get_json};

pub const THORNODE_HOST: &str = "gateway.liquify.com";
const THORNODE_API: &str = "https://gateway.liquify.com/chain/thorchain_api/thorchain";
const SOURCE: &str = "THORChain node";
/// A payment on the network's own ledger has this in place of a transaction id.
const NO_TX: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub struct ThorNode {
    transport: Arc<dyn Transport>,
}

#[derive(Deserialize)]
struct Status {
    tx: Option<Tx>,
    #[serde(default)]
    planned_out_txs: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    out_txs: Option<Vec<Tx>>,
    #[serde(default)]
    stages: Stages,
}

#[derive(Deserialize)]
struct Tx {
    id: String,
    chain: String,
    #[serde(default)]
    from_address: String,
    #[serde(default)]
    to_address: String,
    #[serde(default)]
    coins: Vec<Coin>,
    #[serde(default)]
    memo: String,
}

#[derive(Deserialize)]
struct Coin {
    asset: String,
    amount: String,
}

#[derive(Deserialize, Default)]
struct Stages {
    inbound_confirmation_counted: Option<Completed>,
    inbound_finalised: Option<Completed>,
    swap_status: Option<Pending>,
    outbound_signed: Option<Completed>,
}

#[derive(Deserialize)]
struct Pending {
    #[serde(default)]
    pending: bool,
}

#[derive(Deserialize)]
struct Completed {
    #[serde(default)]
    completed: bool,
}

fn bad(detail: impl Into<String>) -> ProviderError {
    ProviderError::BadResponse {
        source_name: SOURCE.to_string(),
        detail: detail.into(),
    }
}

/// The one coin of a recorded transaction. A transaction of several coins or none is not a
/// payment this reader understands: an error, never a guess.
fn one_coin(tx: &Tx) -> Result<(String, u128)> {
    let [coin] = tx.coins.as_slice() else {
        return Err(bad(format!(
            "a recorded transaction with {} coins",
            tx.coins.len()
        )));
    };
    let amount = coin
        .amount
        .parse()
        .map_err(|_| bad("an amount that is not a whole number"))?;
    if coin.asset.is_empty() || coin.asset.len() > 120 {
        return Err(bad("a coin without a readable name"));
    }
    Ok((coin.asset.clone(), amount))
}

/// A short text field of the record: bounded and printable, so a node's answer cannot put
/// anything else on screen.
fn field(s: &str, what: &str) -> Result<String> {
    if s.len() > 200 || !s.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Err(bad(format!("{what} is not plain text")));
    }
    Ok(s.to_string())
}

fn record(asked: &str, status: Status) -> Result<Option<SwapRecord>> {
    let Some(tx) = status.tx else {
        return Ok(None);
    };
    if swap_tx_id(&tx.id).as_deref() != Some(asked) {
        return Err(bad(
            "the record of another transaction than the one asked for",
        ));
    }
    let (asset, amount) = one_coin(&tx)?;
    let signed = status.out_txs.unwrap_or_default();
    let mut outs = Vec::with_capacity(signed.len());
    for o in &signed {
        let (asset, amount) = one_coin(o)?;
        let on_ledger = o.chain == "THOR" || o.id == NO_TX;
        let tx_id = if on_ledger {
            None
        } else {
            Some(field(&o.id, "a paying transaction's id")?)
        };
        outs.push(SwapOut {
            chain: field(&o.chain, "a chain code")?,
            tx: tx_id,
            to: field(&o.to_address, "a recipient")?,
            asset,
            amount,
            refund: memo_answer(&o.memo).is_some_and(|a| a.refund),
        });
    }
    let planned = status.planned_out_txs.map_or(0, |p| p.len());
    let stages = status.stages;
    // A large payment is swapped only once its confirmations are counted: nothing is planned
    // before that.
    let open = [
        stages.inbound_confirmation_counted,
        stages.inbound_finalised,
        stages.outbound_signed,
    ];
    let pending = stages.swap_status.is_some_and(|s| s.pending)
        || open.into_iter().flatten().any(|s| !s.completed)
        || planned > outs.len();
    Ok(Some(SwapRecord {
        deposit: SwapLeg {
            chain: field(&tx.chain, "a chain code")?,
            tx: asked.to_string(),
            from: field(&tx.from_address, "the sender")?,
            to: field(&tx.to_address, "the address paid")?,
            asset,
            amount,
        },
        memo: field(&tx.memo, "the memo")?,
        outs,
        pending,
    }))
}

impl ThorNode {
    pub fn new(http: HttpClient) -> Self {
        Self::with_transport(Arc::new(http))
    }

    pub fn with_transport(transport: Arc<dyn Transport>) -> Self {
        ThorNode { transport }
    }

    /// The network's record of the payment made by transaction `id` (hex, with or without
    /// `0x`, any case); `None` when the network never observed it.
    pub async fn record(&self, id: &str) -> Result<Option<SwapRecord>> {
        let asked = swap_tx_id(id)
            .ok_or_else(|| ProviderError::InvalidInput("not a transaction id".into()))?;
        let url = format!("{THORNODE_API}/tx/status/{asked}");
        match get_json::<Status>(self.transport.as_ref(), THORNODE_HOST, &url).await {
            Ok(status) => record(&asked, status),
            Err(ProviderError::NotFound(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::Fixtures;

    fn node() -> ThorNode {
        ThorNode::with_transport(Arc::new(Fixtures::new("thornode", "status")))
    }

    #[tokio::test]
    async fn bitcoin_paid_out_as_ether() {
        let r = node()
            .record("2cc9b437e2d4a82f81834641577167d1cd86c674077d701e6a1204403e6357b5")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.deposit.chain, "BTC");
        assert_eq!(r.deposit.asset, "BTC.BTC");
        assert_eq!(r.deposit.amount, 191_800_000);
        assert_eq!(r.deposit.to, "bc1q62jdkwdwxhuxrtdz85e2gftc50fshnf3u7ze8w");
        assert!(
            r.memo
                .starts_with("=:e:0x445eED1Ac16c0669c182fF2174E37cea7A069e65:")
        );
        assert!(!r.pending);
        assert_eq!(
            r.outs,
            vec![SwapOut {
                chain: "ETH".into(),
                tx: Some("220E5041B3DC804D30E004490CC835147DA761DEEC197A4467565B5EC0963BA7".into()),
                to: "0x445eED1Ac16c0669c182fF2174E37cea7A069e65".into(),
                asset: "ETH.ETH".into(),
                amount: 5_893_605_699,
                refund: false,
            }]
        );
    }

    #[tokio::test]
    async fn a_token_on_ethereum_paid_out_as_bitcoin() {
        let r = node()
            .record("0xcf6d94523dbe783f3dd85efe535931a2792164b520edc14d329a1a84f41fed0b")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.deposit.chain, "ETH");
        assert_eq!(
            r.deposit.asset,
            "ETH.USDC-0XA0B86991C6218B36C1D19D4A2E9EB0CE3606EB48"
        );
        assert_eq!(r.deposit.amount, 453_000_000_000);
        assert_eq!(r.outs.len(), 1);
        assert_eq!(r.outs[0].chain, "BTC");
        assert_eq!(r.outs[0].amount, 9_990_793);
        assert_eq!(r.outs[0].to, "bc1qdxdmm5cv8pjs2rt8qh9v7arwu9etef466fss8p");
    }

    #[tokio::test]
    async fn a_fee_paid_on_the_networks_ledger_has_no_transaction() {
        // Bitcoin to USDT on Tron, with an affiliate's fee in RUNE on THORChain itself.
        let r = node()
            .record("2182D8560952D232597AD9E9AFF1582A45AF0264CBED60DBB3F7919562755A73")
            .await
            .unwrap()
            .unwrap();
        let tron: Vec<_> = r.outs.iter().filter(|o| o.chain == "TRON").collect();
        assert_eq!(tron.len(), 1);
        assert_eq!(tron[0].to, "TEjCXUqZbTugaf94aRwwDRRa7wETfCWzxk");
        assert_eq!(
            tron[0].asset,
            "TRON.USDT-TR7NHQJEKQXGTCI8Q8ZY4PL8OTSZGJLJ6T"
        );
        assert_eq!(tron[0].amount, 13_495_707_051_400);
        let ledger: Vec<_> = r.outs.iter().filter(|o| o.chain == "THOR").collect();
        assert_eq!(ledger.len(), 1);
        assert_eq!(ledger[0].tx, None);
    }

    #[tokio::test]
    async fn part_swapped_and_part_given_back() {
        let r = node()
            .record("795978A4E51E18B1B4D3E1B92E4203A4F6FFB53142A22ED48671FBC48A340C89")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(r.outs.len(), 2);
        let back = r.outs.iter().find(|o| o.refund).unwrap();
        assert_eq!(back.chain, "BTC");
        assert_eq!(back.amount, 34_760_553);
        let swapped = r.outs.iter().find(|o| !o.refund).unwrap();
        assert_eq!(swapped.chain, "ZEC");
    }

    #[tokio::test]
    async fn a_payment_the_network_never_saw() {
        let id = "0000000000000000000000000000000000000000000000000000000000000001";
        assert_eq!(node().record(id).await.unwrap(), None);
        assert!(matches!(
            node().record("not an id").await,
            Err(ProviderError::InvalidInput(_))
        ));
    }

    #[test]
    fn answers_that_cannot_be_right_are_errors() {
        let id = "2CC9B437E2D4A82F81834641577167D1CD86C674077D701E6A1204403E6357B5";
        let parse = |json: &str| record(id, serde_json::from_str(json).unwrap());
        // Another transaction's record.
        let other =
            r#"{"tx":{"id":"AA","chain":"BTC","coins":[{"asset":"BTC.BTC","amount":"1"}]}}"#;
        assert!(parse(other).is_err());
        // Two coins, a fractional amount, a control character in an address.
        let two = format!(
            r#"{{"tx":{{"id":"{id}","chain":"BTC","coins":[{{"asset":"BTC.BTC","amount":"1"}},{{"asset":"BTC.BTC","amount":"1"}}]}}}}"#
        );
        assert!(parse(&two).is_err());
        let fraction = format!(
            r#"{{"tx":{{"id":"{id}","chain":"BTC","coins":[{{"asset":"BTC.BTC","amount":"1.5"}}]}}}}"#
        );
        assert!(parse(&fraction).is_err());
        let control = format!(
            r#"{{"tx":{{"id":"{id}","chain":"BTC","to_address":"bc1\u0007","coins":[{{"asset":"BTC.BTC","amount":"1"}}]}}}}"#
        );
        assert!(parse(&control).is_err());
        // Planned but not signed yet: still to be paid out.
        let planned = format!(
            r#"{{"tx":{{"id":"{id}","chain":"BTC","coins":[{{"asset":"BTC.BTC","amount":"1"}}]}},"planned_out_txs":[{{}}]}}"#
        );
        assert!(parse(&planned).unwrap().unwrap().pending);
        // Seen, but its confirmations not counted yet: nothing is planned so far.
        for (counted, finalised) in [(false, false), (true, false), (true, true)] {
            let early = format!(
                r#"{{"tx":{{"id":"{id}","chain":"BTC","coins":[{{"asset":"BTC.BTC","amount":"1"}}]}},"stages":{{"inbound_observed":{{"completed":true}},"inbound_confirmation_counted":{{"completed":{counted}}},"inbound_finalised":{{"completed":{finalised}}}}}}}"#
            );
            let r = parse(&early).unwrap().unwrap();
            assert_eq!(r.pending, !finalised, "{early}");
        }
    }
}
