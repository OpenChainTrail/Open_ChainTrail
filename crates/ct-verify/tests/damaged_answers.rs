//! The fact checker and the trace engines against damaged data (ADR-0118): saved real answers
//! and recordings with a few values wrong give an error or a result, never a panic.
//! `CT_DAMAGE_ROUNDS=20000` searches longer.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ct_core::{Address, Chain};
use ct_providers::damage::{Damaged, Dice, damaged, rounds, survives, words};
use ct_trace::account::testing::{AccountRecording, AccountReplay};
use ct_trace::account::{AccountSeed, AccountTraceConfig, trace_account};
use ct_trace::testing::{Recording, Replay};
use ct_trace::{Direction, NoLabels, Seed, TraceConfig, trace_bitcoin};
use ct_verify::account::eth::EthRpc;
use ct_verify::account::tron::{TRONGRID_NODE, TronNode, Tronscan};
use ct_verify::account::{Activity, FactSource, Span, verify_account_recording};
use ct_verify::btc::{EsploraProofs, ProofSource, header, raw, script, verify_recording};

type Set = BTreeMap<String, String>;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn golden(file: &str) -> String {
    read(&Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../ct-trace/tests/golden/{file}")))
}

fn set(name: &str) -> Set {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    serde_json::from_str(&read(&dir.join(format!("{name}.json")))).unwrap()
}

/// The saved sets whose name starts with one of `names`.
fn sets(names: &[&str]) -> Vec<Set> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| p.file_stem()?.to_str())
        .filter(|n| names.iter().any(|start| n.starts_with(start)))
        .map(set)
        .collect()
}

fn is_hash(w: &str) -> bool {
    let w = w.strip_prefix("0x").unwrap_or(w);
    w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit())
}

/// One question of the checker's, with an address, hash and token of its set.
async fn ask(s: &dyn FactSource, chain: Chain, set: &Set, dice: &mut Dice) {
    let addresses = words(set, |w| Address::parse(chain, w).is_ok());
    let hashes = words(set, is_hash);
    if let Some(h) = dice.pick(&hashes) {
        let _ = s.tx(h, None).await;
        let _ = s.signer(h).await;
        let _ = s.fee_loan(h).await;
        let _ = s.receipt_logs(h).await;
        let _ = s.bridge_delivery(h, dice.below(200) as u32).await;
    }
    let (Some(a), Some(token)) = (dice.pick(&addresses), dice.pick(&addresses)) else {
        return;
    };
    let top = [21_000_000, 71_413_650, 300_000_000][dice.below(3)];
    match dice.below(8) {
        0 => drop(s.is_contract(a).await),
        1 => drop(s.balance_at(a, top).await),
        2 => drop(s.token_balance_at(a, token, top).await),
        3 => drop(s.code_hash(a).await),
        4 => drop(s.verified_name(a).await),
        5 => drop(
            s.activity_at_least(a, Activity::Transactions, 60, top)
                .await,
        ),
        6 => drop(s.transfers_at_least(a, token, 60, top).await),
        _ => {
            let span = Span {
                from_block: top - 200_000,
                to_block: top,
                from_time: None,
                to_time: None,
            };
            let token = (dice.below(2) == 0).then_some(token.as_str());
            let _ = s.history(a, token, span).await;
        }
    }
}

fn tron(t: Arc<Damaged>) -> (TronNode, Tronscan) {
    let (grid, scan) = ("https://api.trongrid.io", "https://apilist.tronscanapi.com");
    (
        TronNode::new(TRONGRID_NODE, grid, t.clone()).with_lists(),
        Tronscan::new("apilist.tronscanapi.com", scan, t).with_lists(grid),
    )
}

#[tokio::test(start_paused = true)]
async fn tron_checkers_survive_damaged_answers() {
    let sets = sets(&["tron_"]);
    survives(rounds(1_500), async |seed| {
        let mut dice = Dice::new(seed);
        let set = dice.pick(&sets).unwrap();
        let (node, scan) = tron(Arc::new(Damaged::new(set.clone(), seed)));
        let s: [&dyn FactSource; 2] = [&node, &scan];
        ask(s[dice.below(2)], Chain::Tron, set, &mut dice).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn ethereum_checkers_survive_damaged_answers() {
    let sets = sets(&["inf_", "eth_2019", "eth_recent", "al_"]);
    survives(rounds(1_500), async |seed| {
        let mut dice = Dice::new(seed);
        let set = dice.pick(&sets).unwrap();
        let first = set.keys().next().unwrap();
        let t = Arc::new(Damaged::new(set.clone(), seed));
        // The saved address without its key's place, as the fixtures were filed.
        let url = first.split(' ').nth(1).unwrap_or(first);
        let base = url.trim_end_matches("<key>");
        let chain = [
            ("arb", Chain::Arbitrum),
            ("opt", Chain::Optimism),
            ("base", Chain::Base),
        ]
        .into_iter()
        .find(|(host, _)| url.starts_with(&format!("https://{host}")))
        .map_or(Chain::Ethereum, |(_, c)| c);
        let s = if url.contains("infura") {
            EthRpc::infura_with(base, "<key>", t)
        } else if url.contains("alchemy") {
            EthRpc::alchemy_with(base, "<key>", t)
        } else {
            EthRpc::new("node", url, t)
        };
        ask(&s.on_chain(chain), chain, set, &mut dice).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn bitcoin_proofs_survive_damaged_answers() {
    let sets = [set("colonial"), set("witness")];
    let bytes: Vec<Vec<u8>> = sets
        .iter()
        .flat_map(|s| s.iter().filter(|(k, _)| k.ends_with("/hex")))
        .filter_map(|(_, v)| hex_bytes(v.trim()))
        .collect();
    assert!(!bytes.is_empty());
    survives(rounds(3_000), async |seed| {
        let mut dice = Dice::new(seed);
        let mut b = dice.pick(&bytes).unwrap().clone();
        for _ in 0..=dice.below(4) {
            let i = dice.below(b.len());
            match dice.below(4) {
                0 => b.truncate(i),
                1 => b.insert(i, dice.roll() as u8),
                _ if i < b.len() => b[i] = [0, 0xff, 0xfd, 0xfe, dice.roll() as u8][dice.below(5)],
                _ => {}
            }
        }
        let _ = raw::parse(&b);
        let _ = header::parse(&b[..b.len().min(80)]);
        let _ = header::target(dice.roll() as u32);
        let from = dice.below(b.len());
        for s in [&b[..], &b[from..], &b[from..(from + 34).min(b.len())]] {
            let _ = (script::classify(s), script::address(s), script::asm(s));
        }
        let set = &sets[dice.below(2)];
        let t = Arc::new(Damaged::new(set.clone(), seed));
        let p = EsploraProofs::new("mempool.space", "https://mempool.space/api", t);
        let ids = words(set, is_hash);
        let id = dice.pick(&ids).unwrap();
        let _ = p.raw_tx(id).await;
        let _ = p.merkle_proof(id).await;
        let _ = p.block_header(id).await;
        let _ = p.tx_block(id).await;
        let _ = p.outspends(id).await;
        let addresses = words(set, |w| Address::parse(Chain::Bitcoin, w).is_ok());
        if let Some(a) = dice.pick(&addresses) {
            let _ = p.address_counts(a).await;
            let _ = p.address_page(a, None).await;
        }
    })
    .await;
}

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    let pairs = s.is_ascii() && s.len().is_multiple_of(2);
    pairs
        .then(|| {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
                .collect()
        })
        .flatten()
}

/// A whole check, its recording or its sources' answers damaged.
#[tokio::test(start_paused = true)]
async fn whole_checks_survive_damaged_data() {
    let bitcoin = golden("colonial-pipeline-2021.json");
    let account = golden("account/hamas-2025-tron-binance.json");
    let (proofs, facts) = (set("colonial"), set("tron_hamas"));
    survives(rounds(300), async |seed| {
        let mut dice = Dice::new(seed);
        let harm = |text: &str, dice: &mut Dice| match dice.below(3) {
            0 => text.to_string(),
            _ => damaged(text, dice),
        };
        if seed % 2 == 0 {
            let Ok(rec) = serde_json::from_str::<Recording>(&harm(&bitcoin, &mut dice)) else {
                return;
            };
            let t = Arc::new(Damaged::new(proofs.clone(), seed));
            let a = EsploraProofs::new("mempool.space", "https://mempool.space/api", t.clone());
            let b = EsploraProofs::new("blockstream.info", "https://blockstream.info/api", t);
            let s: [&dyn ProofSource; 2] = [&a, &b];
            let _ = verify_recording(&rec, None, &s, 0, &mut |_| {}).await;
        } else {
            let Ok(rec) = serde_json::from_str::<AccountRecording>(&harm(&account, &mut dice))
            else {
                return;
            };
            let (a, b) = tron(Arc::new(Damaged::new(facts.clone(), seed)));
            let s: [&dyn FactSource; 2] = [&a, &b];
            let _ = verify_account_recording(&rec, &s, 0, &mut |_| {}).await;
        }
    })
    .await;
}

/// The trace engines on damaged recordings, from any transaction they hold.
#[tokio::test(start_paused = true)]
async fn traces_survive_damaged_data() {
    let bitcoin = [
        golden("colonial-pipeline-2021.json"),
        golden("lazarus-2018-regather.json"),
        golden("silk-road-individual-x.json"),
    ];
    let accounts = [
        golden("account/exchange3-2019-eth-yee.json"),
        golden("account/exchange10-2019-eth-usdt.json"),
        golden("account/hamas-2025-tron-binance.json"),
    ];
    let way = |dice: &mut Dice| [Direction::Forward, Direction::Backward][dice.below(2)];
    survives(rounds(1_200), async |seed| {
        let mut dice = Dice::new(seed);
        if seed % 2 == 0 {
            let text = damaged(dice.pick(&bitcoin).unwrap(), &mut dice);
            let Ok(rec) = serde_json::from_str::<Recording>(&text) else {
                return;
            };
            let ids: Vec<String> = rec.txs.keys().cloned().collect();
            let Some(txid) = dice.pick(&ids).cloned() else {
                return;
            };
            let config = TraceConfig {
                direction: way(&mut dice),
                ..Default::default()
            };
            let replay = Replay::new(rec);
            let _ = trace_bitcoin(&replay, &NoLabels, Seed::Tx { txid }, config, &mut |_| {}).await;
        } else {
            let text = damaged(dice.pick(&accounts).unwrap(), &mut dice);
            let Ok(rec) = serde_json::from_str::<AccountRecording>(&text) else {
                return;
            };
            let moves: Vec<_> = rec.txs.values().flat_map(|t| &t.transfers).collect();
            let Some(t) = dice.pick(&moves) else {
                return;
            };
            let start = AccountSeed {
                tx_hash: t.tx_hash.clone(),
                to: t.to.clone(),
                token: t.asset.contract.clone(),
                more: Vec::new(),
            };
            let config = AccountTraceConfig {
                direction: way(&mut dice),
                ..Default::default()
            };
            let replay = AccountReplay::new(rec);
            let _ = trace_account(&replay, &NoLabels, start, config, &mut |_| {}).await;
        }
    })
    .await;
}
