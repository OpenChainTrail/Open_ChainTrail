//! Who pays an account's fees on Tron (ADR-0150): the loans of energy or bandwidth to it and the
//! payments of USDT it made, from one page of its transactions.

use ct_core::{Address, Asset, Chain, FeeLoan, FeePage};
use serde::Deserialize;

/// The selector of a token's `transfer(address,uint256)`.
const TRANSFER: &str = "a9059cbb";

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "txID")]
    tx_id: String,
    #[serde(rename = "blockNumber")]
    block_number: u64,
    block_timestamp: u64,
    ret: Vec<Ret>,
    raw_data: Raw,
}

#[derive(Deserialize)]
struct Ret {
    #[serde(rename = "contractRet")]
    contract_ret: String,
}

#[derive(Deserialize)]
struct Raw {
    contract: Vec<Contract>,
}

#[derive(Deserialize)]
struct Contract {
    #[serde(rename = "type")]
    kind: String,
    parameter: Parameter,
}

#[derive(Deserialize)]
struct Parameter {
    value: Value,
}

#[derive(Deserialize)]
struct Value {
    owner_address: String,
    receiver_address: Option<String>,
    contract_address: Option<String>,
    data: Option<String>,
}

/// The loans to `account` and its payments among `rows`. A row that does not read, or whose
/// transaction did not succeed, is left out: a loan is missed, never made up.
pub(super) fn fee_page(account: &Address, rows: Vec<serde_json::Value>, more: bool) -> FeePage {
    let mut page = FeePage {
        more,
        ..FeePage::default()
    };
    for row in rows {
        let Ok(row) = serde_json::from_value::<Row>(row) else {
            continue;
        };
        if row.ret.first().is_none_or(|r| r.contract_ret != "SUCCESS") {
            continue;
        }
        let Some(c) = row.raw_data.contract.first() else {
            continue;
        };
        let v = &c.parameter.value;
        let Ok(owner) = Address::tron_from_hex(&v.owner_address) else {
            continue;
        };
        match c.kind.as_str() {
            "DelegateResourceContract" if is(v.receiver_address.as_deref(), account) => {
                page.loans.push(FeeLoan {
                    tx_hash: row.tx_id.to_ascii_lowercase(),
                    block_height: row.block_number,
                    time: row.block_timestamp / 1000,
                    lender: owner,
                });
            }
            "TriggerSmartContract" if owner == *account => {
                let to = v
                    .contract_address
                    .as_deref()
                    .filter(|c| is_usdt(c))
                    .and(v.data.as_deref())
                    .and_then(paid);
                page.paid.extend(to.map(|to| (row.block_number, to)));
            }
            _ => {}
        }
    }
    page
}

fn is(hex: Option<&str>, account: &Address) -> bool {
    hex.and_then(|h| Address::tron_from_hex(h).ok())
        .is_some_and(|a| a == *account)
}

fn is_usdt(contract: &str) -> bool {
    Address::tron_from_hex(contract)
        .ok()
        .and_then(|c| Asset::well_known(&c))
        .is_some_and(|a| a.chain == Chain::Tron && a.symbol == "USDT")
}

/// Whom a token call pays, where it is a plain transfer of more than nothing.
fn paid(data: &str) -> Option<Address> {
    let data = data.to_ascii_lowercase();
    let words = data.strip_prefix(TRANSFER)?;
    let (to, amount) = (words.get(24..64)?, words.get(64..128)?);
    if !amount.bytes().all(|b| b.is_ascii_hexdigit()) || amount.bytes().all(|b| b == b'0') {
        return None;
    }
    Address::tron_from_hex(&format!("41{to}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value as Json, json};

    /// A saved page of a real account (`heights_lookups-001`): one wallet lent it energy twice.
    #[test]
    fn a_real_page_gives_its_loans_with_the_lender() {
        let saved: Json = serde_json::from_str(include_str!(
            "../../tests/fixtures/trongrid/heights_lookups-001.json"
        ))
        .unwrap();
        let rows = saved["data"].as_array().unwrap().clone();
        let account = Address::tron_from_hex("416b916007f3f5605ff847c88cf87d06e906f3d812").unwrap();
        let page = fee_page(&account, rows.clone(), true);
        assert!(page.more);
        assert_eq!(page.loans.len(), 2);
        let l = page
            .loans
            .iter()
            .find(|l| l.block_height == 66_573_501)
            .unwrap();
        assert_eq!(
            l.tx_hash,
            "338c3bcac0615d118dab953912cfd19af7d18e81001d55d641cd5e9b617cd32d"
        );
        assert_eq!(l.time, 1_730_369_781);
        assert_eq!(
            l.lender,
            Address::tron_from_hex("4188403ac26730e33164eeac403291b48f300b782f").unwrap()
        );
        // The same page read for the lender: what it lent is no loan to it.
        assert!(fee_page(&l.lender.clone(), rows, false).loans.is_empty());
    }

    const A: &str = "410fd4bdf739ebd876d4ec68743504d13d6178804c";
    const B: &str = "419fa0838b46cfad3ca38e08795b6eff10794b3016";

    fn payment(result: &str, contract: &str, data: &str) -> Json {
        json!({"txID": "ab", "blockNumber": 5, "block_timestamp": 15000, "ret": [{"contractRet": result}],
            "raw_data": {"contract": [{"type": "TriggerSmartContract", "parameter": {"value":
                {"owner_address": A, "contract_address": contract, "data": data}}}]}})
    }

    #[test]
    fn only_payments_of_usdt_that_took_effect_count_as_paid() {
        const USDT: &str = "41a614f803b6fd780986a42c78ec9c7f77e6ded13c";
        let account = Address::tron_from_hex(A).unwrap();
        let call =
            |selector: &str, amount: &str| format!("{selector}{:0>64}{amount:0>64}", &B[2..]);
        for (row, counts) in [
            (payment("SUCCESS", USDT, &call(TRANSFER, "5f5e100")), true),
            (payment("OUT_OF_ENERGY", USDT, &call(TRANSFER, "1")), false),
            (payment("SUCCESS", B, &call(TRANSFER, "1")), false),
            (payment("SUCCESS", USDT, &call("095ea7b3", "1")), false),
            (payment("SUCCESS", USDT, &call(TRANSFER, "0")), false),
            (payment("SUCCESS", USDT, TRANSFER), false),
            (json!({"internal_tx_id": "1"}), false),
        ] {
            let page = fee_page(&account, vec![row.clone()], false);
            assert_eq!(page.paid.len(), usize::from(counts), "{row}");
            if counts {
                assert_eq!(page.paid[0], (5, Address::tron_from_hex(B).unwrap()));
            }
        }
    }
}
