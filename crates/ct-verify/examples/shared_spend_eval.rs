//! ADR-0140's rule on whole transactions, with no request: an address spent together with a
//! labelled address of one service is in that service's wallet. One labelled input address is
//! hidden and named by the others, under the rule's own guards; the answer counts only where no
//! source names both sides, and without the packs this project made from shared spends, so no list
//! is checked against itself. Payments with a single labelled address beside the hidden one are
//! counted apart: they are what a count of clashing labels cannot see.
//!
//! The file: a line per address, `{"address", "txs": [{"txid", "h", "ins": [[address, sats]],
//! "outs": [[address, sats]]}]}` (read from mempool.space for ADR-0139, kept outside the
//! repository). It does not say how an input was signed, so that sign of a trade is not seen.
//!
//! `cargo run --release -p ct-verify --example shared_spend_eval -- FILE [--shapeless]`

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ct_core::{
    Address, BlockRef, Chain, Confidence, EntityCategory, ScriptType, TxInput, TxOutput, UtxoTx,
};
use ct_heuristics::btc::classify;
use ct_heuristics::btc::connect::joint;
use ct_labels::{Basis, LabelIndex, LabelRecord};
use ct_trace::btc::SAME_WALLET_EQUAL_OUTPUTS;

/// One spelling per service, as far as a pack's habits go.
fn name(entity: &str) -> String {
    let e = entity.split(" (").next().unwrap_or(entity).to_lowercase();
    let e = e.replace("htx", "huobi").replace("okex", "okx");
    if e == "bx.in.th" {
        return "bitcoinexchangethailand".into();
    }
    let ends = [
        ".com.br", ".com.au", ".co.kr", ".com", ".net", ".org", ".io", ".eu", ".us", ".cz", ".pl",
    ];
    let cut = ends.iter().find_map(|end| e.strip_suffix(end));
    cut.unwrap_or(&e)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Packs whose names rest on one source are one source: two copies of a list agree with each
/// other whatever the rule does.
fn source(pack: &str) -> &str {
    if pack.contains("walletexplorer") {
        "walletexplorer"
    } else {
        pack
    }
}

/// Labels made from shared spends by this project, whoever gave the name.
fn from_shared_spends(r: &LabelRecord) -> bool {
    r.basis == Some(Basis::Derived) || r.pack_id == "ledger-wallets-reported"
}

fn carries(r: &LabelRecord) -> bool {
    use EntityCategory::{MiningPool, Mixer, Sanctioned, UnknownService};
    r.category.is_endpoint()
        && !matches!(r.category, MiningPool | Mixer | Sanctioned | UnknownService)
        && r.confidence >= Confidence::Medium
}

fn parsed(v: &serde_json::Value) -> Option<UtxoTx> {
    let rows = |v: &serde_json::Value| -> Vec<(Option<Address>, u64)> {
        let rows = v.as_array().into_iter().flatten();
        rows.map(|r| {
            let a = r[0]
                .as_str()
                .and_then(|a| Address::parse(Chain::Bitcoin, a).ok());
            (a, r[1].as_u64().unwrap_or(0))
        })
        .collect()
    };
    let input = |(address, value)| TxInput {
        prev_txid: Some(String::new()),
        prev_vout: 0,
        address,
        value,
        script_type: None,
        is_coinbase: false,
        sequence: 0,
        witness_script: None,
        signed_alone: None,
        signature: None,
        keys: None,
    };
    let output = |(i, (address, value))| TxOutput {
        index: u32::try_from(i).unwrap_or(u32::MAX),
        address,
        value,
        script_type: ScriptType::Other(String::new()),
        script_pubkey: String::new(),
    };
    Some(UtxoTx {
        chain: Chain::Bitcoin,
        txid: v["txid"].as_str()?.to_string(),
        block: v["h"].as_u64().map(|height| BlockRef {
            height,
            hash: String::new(),
            time: 0,
        }),
        version: 2,
        locktime: 0,
        inputs: rows(&v["ins"]).into_iter().map(input).collect(),
        outputs: rows(&v["outs"])
            .into_iter()
            .enumerate()
            .map(output)
            .collect(),
        fee: 0,
        vsize: 0,
    })
}

/// Whether the payment may be several people's: the rule's own guards.
fn several(tx: &UtxoTx) -> bool {
    let mut values: HashMap<u64, usize> = HashMap::new();
    for o in &tx.outputs {
        *values.entry(o.value).or_default() += 1;
    }
    joint(tx).is_some() || values.values().any(|n| *n >= SAME_WALLET_EQUAL_OUTPUTS)
}

/// Right answers, the wrong ones, the services named and the addresses hidden.
type Tally = (u32, Vec<String>, BTreeMap<String, u32>, BTreeSet<Address>);

fn main() {
    let path = std::env::args().nth(1).expect("the file of transactions");
    // `--shapeless`: only payments of no service's shape (ADR-0162, a start address among them).
    let shapeless = std::env::args().any(|a| a == "--shapeless");
    let labels = LabelIndex::with_builtin().expect("the built-in labels");
    let file = std::fs::File::open(path).expect("the file");
    let mut txs: BTreeMap<String, UtxoTx> = BTreeMap::new();
    let mut flagged = BTreeSet::new();
    for line in std::io::BufRead::lines(std::io::BufReader::new(file)) {
        let v: serde_json::Value = serde_json::from_str(&line.expect("a line")).expect("JSON");
        for t in v["txs"].as_array().into_iter().flatten().filter_map(parsed) {
            if t.input_addresses().len() < 2
                || shapeless && classify(&t).service_confidence().is_some()
            {
                continue;
            }
            if several(&t) {
                flagged.insert(t.txid);
            } else {
                txs.insert(t.txid.clone(), t);
            }
        }
    }
    println!(
        "{} payments of two or more addresses; {} more left out as possibly several people's",
        txs.len(),
        flagged.len()
    );
    // (labelled addresses beside the hidden one, capped at 3) -> right, wrong, services, addresses
    let mut groups: BTreeMap<usize, Tally> = BTreeMap::new();
    for tx in txs.values() {
        let named: Vec<(&Address, Vec<Cow<LabelRecord>>)> = tx
            .input_addresses()
            .into_iter()
            .map(|a| {
                let all = labels.all(a);
                let kept = all.into_iter().filter(|r| !from_shared_spends(r));
                (
                    a,
                    kept.filter(|r| r.confidence >= Confidence::Medium)
                        .collect(),
                )
            })
            .filter(|(_, l): &(_, Vec<_>)| !l.is_empty())
            .collect();
        for (hidden, own) in &named {
            let truth: BTreeSet<String> = own
                .iter()
                .filter(|r| carries(r))
                .map(|r| name(&r.entity))
                .collect();
            let others: Vec<_> = named.iter().filter(|(a, _)| a != hidden).collect();
            let rows = || others.iter().flat_map(|(_, l)| l.iter());
            let said: BTreeSet<String> = rows().map(|r| name(&r.entity)).collect();
            let shared =
                rows().any(|r| own.iter().any(|o| source(&o.pack_id) == source(&r.pack_id)));
            if truth.is_empty() || shared || said.len() != 1 || !rows().all(|r| carries(r)) {
                continue;
            }
            let said = said.into_iter().next().expect("one name");
            let g = groups.entry(others.len().min(3)).or_default();
            g.3.insert((*hidden).clone());
            if truth.contains(&said) {
                g.0 += 1;
                *g.2.entry(said).or_default() += 1;
            } else {
                g.1.push(format!(
                    "{hidden} in {}: said {said}, is {truth:?}",
                    tx.txid
                ));
            }
        }
    }
    for (n, (right, wrong, services, addresses)) in &groups {
        let n = if *n == 3 {
            "3 or more".into()
        } else {
            n.to_string()
        };
        println!(
            "{n} labelled beside it: same service {right}, another {} ({} addresses), {services:?}",
            wrong.len(),
            addresses.len()
        );
        for w in wrong.iter().take(40) {
            println!("  {w}");
        }
    }
}
