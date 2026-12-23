use std::path::PathBuf;

use serde_json::Value;

use super::*;

/// The recorded trace results the UI's mock mode and tests use: real traces, some drawn by
/// earlier versions of the graph builder (those made before a result carried its data).
fn recorded() -> Vec<(String, Value)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/ui/fixtures");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the UI fixtures") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.contains("_trace_") || !name.ends_with(".json") {
            continue;
        }
        let v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        out.push((name, v));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(out.len() >= 15, "found {}", out.len());
    out
}

fn bitcoin(v: &Value) -> (TraceReport, GraphView) {
    (
        serde_json::from_value(v["report"].clone()).unwrap(),
        serde_json::from_value(v["graph"].clone()).unwrap(),
    )
}

fn account(v: &Value) -> (AccountTraceReport, AccountGraphView) {
    (
        serde_json::from_value(v["report"].clone()).unwrap(),
        serde_json::from_value(v["graph"].clone()).unwrap(),
    )
}

fn fault(v: &Value) -> Option<String> {
    if v["report"].get("chain").is_some() {
        let (r, g) = account(v);
        account_fault(&r, &g)
    } else {
        let (r, g) = bitcoin(v);
        bitcoin_fault(&r, &g)
    }
}

#[test]
fn every_recorded_result_adds_up() {
    let mut kinds = (0, 0);
    for (name, v) in recorded() {
        assert_eq!(fault(&v), None, "{name}");
        if v["report"].get("chain").is_some() {
            kinds.1 += 1;
        } else {
            kinds.0 += 1;
        }
    }
    assert!(kinds.0 >= 5 && kinds.1 >= 5, "{kinds:?}");
}

fn named(name: &str) -> Value {
    recorded()
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("{name}"))
        .1
}

#[test]
fn a_lead_changed_by_hand_is_caught() {
    // One lead's amount raised by 10 BTC in the file.
    let mut v = named("btc_trace_colonial.json");
    let lead = v["report"]["leads"][0]["amount"].as_u64().unwrap();
    v["report"]["leads"][0]["amount"] = (lead + 1_000_000_000).into();
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("its leads, fees and small branches come to ")
            && said.contains(" BTC, while it traced "),
        "{said}"
    );
    // Taking the same from the other lead keeps the sum, and leaves the graph, which still
    // shows each lead's own amount.
    let other = v["report"]["leads"][1]["amount"].as_u64().unwrap();
    v["report"]["leads"][1]["amount"] = (other - 1_000_000_000).into();
    v["report"]["leads"][1]["certain"] = (other - 1_000_000_000).into();
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("its graph shows ") && said.contains(" at the leads of "),
        "{said}"
    );
}

#[test]
fn small_branches_listed_beyond_what_is_counted_are_caught() {
    let mut v = named("btc_trace_large.json");
    let counted = v["report"]["stats"]["below_threshold"].as_u64().unwrap();
    let listed: u64 = v["report"]["small_branches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["amount"].as_u64().unwrap())
        .sum();
    let first = v["report"]["small_branches"][0]["amount"].as_u64().unwrap();
    // Exactly as much as is counted is fine; one satoshi more is not.
    v["report"]["small_branches"][0]["amount"] = (first + counted - listed).into();
    let (r, _) = bitcoin(&v);
    assert_ne!(
        bitcoin_fault(&r, &build(&r)).map(|f| f.contains("small branches it lists")),
        Some(true)
    );
    v["report"]["small_branches"][0]["amount"] = (first + counted - listed + 1).into();
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("the small branches it lists come to "),
        "{said}"
    );
}

#[test]
fn a_bitcoin_lead_surer_than_its_amount_is_caught() {
    // The sums still hold; only the part that is traced funds whatever the rule is too large.
    let mut v = named("btc_trace_colonial.json");
    let lead = v["report"]["leads"][0]["amount"].as_u64().unwrap();
    v["report"]["leads"][0]["certain"] = (lead + 1).into();
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("a lead's part that is traced funds whatever the rule ("),
        "{said}"
    );
    // Equal to the amount is as sure as a lead gets, and is fine.
    v["report"]["leads"][0]["certain"] = lead.into();
    assert_eq!(fault(&v), None);
}

#[test]
fn a_graph_amount_changed_by_hand_is_caught() {
    let base = named("btc_trace_forward.json");
    let mut v = base.clone();
    let a = v["graph"]["edges"][0]["amount"].as_u64().unwrap();
    v["graph"]["edges"][0]["amount"] = (a + 1).into();
    let said = fault(&v).expect("caught");
    assert!(
        said.contains("its graph shows ") || said.starts_with("a link of its graph"),
        "{said}"
    );
    // A point's totals changed with the link they add up is caught at the link.
    let mut v = base.clone();
    let e = v["graph"]["edges"][0].clone();
    v["graph"]["edges"][0]["amount"] = (a + 1).into();
    for n in v["graph"]["nodes"].as_array_mut().unwrap() {
        if n["id"] == e["source"] {
            n["amount_out"] = (n["amount_out"].as_u64().unwrap() + 1).into();
        }
        if n["id"] == e["target"] {
            n["amount_in"] = (n["amount_in"].as_u64().unwrap() + 1).into();
        }
    }
    let said = fault(&v).expect("caught");
    assert!(said.starts_with("its graph shows "), "{said}");
    // A lead's total on its point.
    let mut v = base;
    let n = v["graph"]["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|n| !n["lead"].is_null())
        .unwrap();
    n["lead"]["amount"] = (n["lead"]["amount"].as_u64().unwrap() + 1).into();
    let said = fault(&v).expect("caught");
    assert!(said.contains(" at the leads of "), "{said}");
}

#[test]
fn an_account_result_changed_by_hand_is_caught() {
    let base = named("tron_trace_sdny.json");
    let raise = |v: &mut Value, ptr: &str| {
        let x = v.pointer_mut(ptr).unwrap();
        let n: u128 = x.as_str().unwrap().parse().unwrap();
        *x = (n + 1_000_000).to_string().into();
    };
    let mut v = base.clone();
    raise(&mut v, "/report/leads/0/seed_equivalent");
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("its leads, fees and small branches come to ") && said.contains(" USDT"),
        "{said}"
    );
    let mut v = base.clone();
    raise(&mut v, "/graph/edges/0/seed_equivalent");
    let said = fault(&v).expect("caught");
    assert!(
        said.contains("its graph shows ") || said.starts_with("a link"),
        "{said}"
    );
    let mut v = base.clone();
    raise(&mut v, "/report/seed_amount");
    let said = fault(&v).expect("caught");
    assert!(
        said.starts_with("it traced ")
            && said.contains(", more than the transfer it starts from ("),
        "{said}"
    );
    // The listed small branches cannot come to more than the total under the minimum.
    let mut v = base;
    v["report"]["stats"]["below_threshold"] = "0".into();
    v["report"]["stats"]["fees"] = {
        let r = account(&v).0;
        let fees = r.seed_amount + r.stats.over_allocated
            - r.leads.iter().map(|l| l.seed_equivalent).sum::<u128>();
        fees.to_string().into()
    };
    let small = account(&v).0.small_branches.len();
    let said = fault(&v);
    if small > 0 {
        assert!(said.unwrap().starts_with("the small branches it lists"));
    } else {
        assert_eq!(said, None);
    }
}

/// Money taken out of a result by hand is refused as money put in is, down to one base unit, and
/// said with both totals.
#[test]
fn a_result_that_comes_to_less_than_it_traced_is_caught() {
    let mut v = named("tron_trace_sdny.json");
    let r = account(&v).0;
    let one = r.leads[0].seed_equivalent;
    v["report"]["leads"][0]["seed_equivalent"] = (one - 1).to_string().into();
    let usdt = |raw: u128| format!("{} USDT", Amount::new(raw, 6).to_decimal_string());
    assert_eq!(r.stats.over_allocated, 0);
    assert_eq!(
        fault(&v).expect("caught"),
        format!(
            "its leads, fees and small branches come to {}, while it traced {}",
            usdt(r.seed_amount - 1),
            usdt(r.seed_amount)
        )
    );

    let mut v = named("btc_trace_colonial.json");
    let r = bitcoin(&v).0;
    v["report"]["leads"][0]["amount"] = (r.leads[0].amount - 1).into();
    let btc = |sats: u64| format!("{} BTC", Amount::new(sats.into(), 8).to_decimal_string());
    assert_eq!(
        fault(&v).expect("caught"),
        format!(
            "its leads, fees and small branches come to {}, while it traced {}",
            btc(r.seed_amount - 1),
            btc(r.seed_amount)
        )
    );
}

#[test]
fn poison_amounts_are_not_held_to_the_amount_traced() {
    // Under Poison every amount is an upper bound: they may come to more than the seed, and
    // only the graph against its own report is checked.
    let v = named("eth_trace_weth_poison.json");
    let (r, g) = account(&v);
    assert!(!r.config.rule.conserves());
    assert_eq!(account_fault(&r, &g), None);
    let mut v = v;
    let x = v.pointer_mut("/graph/nodes/0/equiv_in").unwrap();
    let n: u128 = x.as_str().unwrap().parse().unwrap();
    *x = (n + 1).to_string().into();
    assert!(fault(&v).unwrap().starts_with("its graph shows "));
}

#[test]
fn an_earlier_drawing_of_a_seed_output_traced_as_nothing_is_the_same_result() {
    // A trace of a share of a whole transaction where one output's share rounds down to 0:
    // graphs drawn before 2026-12-18 drew that output with its whole value.
    let v = named("btc_trace_alloutputs.json");
    let (mut r, _) = bitcoin(&v);
    assert!(r.seed_outputs.len() > 1);
    // Make one followed output's traced part 0 and give it to another, then draw it as the
    // earlier builder did.
    let i = r
        .seed_outputs
        .iter()
        .position(|o| o.amount >= r.min_amount)
        .expect("an output above the minimum");
    let j = usize::from(i == 0);
    let moved = r.seed_outputs[i].traced;
    r.seed_outputs[i].traced = 0;
    r.seed_outputs[j].traced += moved;
    let mut earlier = r.clone();
    earlier.seed_outputs[i].traced = earlier.seed_outputs[i].amount;
    let old = build(&earlier);
    assert_ne!(
        serde_json::to_value(&old).unwrap(),
        serde_json::to_value(build(&r)).unwrap(),
        "the two drawings differ"
    );
    assert_eq!(bitcoin_fault(&r, &build(&r)), None);
    assert_eq!(bitcoin_fault(&r, &old), None, "the earlier drawing");
    // Any other drawing is not.
    let mut other = old;
    other.edges[0].amount += 1;
    assert!(bitcoin_fault(&r, &other).is_some());
}

#[test]
fn a_transfer_carrying_more_than_it_holds_is_caught_on_either_side_alone() {
    let base = named("tron_trace_hamas.json");
    let wanted = "carries more traced funds than the transfer holds";
    let flow = |v: &Value, key: &str| -> u128 {
        v.pointer(&format!("/report/flows/0/{key}"))
            .unwrap()
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(fault(&base), None);
    assert!(flow(&base, "amount") > 1 && flow(&base, "certain") <= flow(&base, "amount"));
    // Only the first side: more traced than the transfer holds, the certain part within it.
    let mut v = base.clone();
    let amount = flow(&v, "amount");
    v["report"]["flows"][0]["transfer_amount"] = (amount - 1).to_string().into();
    assert!(flow(&v, "certain") <= flow(&v, "amount"));
    let said = fault(&v).expect("caught");
    assert!(said.contains(wanted), "{said}");
    // Only the second side: the certain part above the amount, the amount within the transfer.
    let mut v = base;
    let amount = flow(&v, "amount");
    v["report"]["flows"][0]["certain"] = (amount + 1).to_string().into();
    assert!(flow(&v, "amount") <= flow(&v, "transfer_amount"));
    let said = fault(&v).expect("caught");
    assert!(said.contains(wanted), "{said}");
}
