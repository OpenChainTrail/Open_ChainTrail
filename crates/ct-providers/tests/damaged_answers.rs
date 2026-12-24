//! Every reader against damaged answers (ADR-0118): saved real answers with a few values
//! wrong give an error or a result, never a panic. `CT_DAMAGE_ROUNDS=20000` searches longer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ct_core::{Address, Asset, Chain};
use ct_providers::damage::{Damaged, Dice, rounds, survives, words};
use ct_providers::{
    AccountProvider, Alchemy, BitcoinProvider, Esplora, PaymentsAsked, Side, Sourcify, ThorNode,
    TronGrid, Tronscan, network,
};

type Set = BTreeMap<String, String>;

/// 2026-12-23 18:40 UTC, the evening `between.index.json` holds.
const EVENING: u64 = 1_798_051_200;

/// Every saved set of a source.
fn sets(source: &str) -> Vec<Set> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(source);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".index.json"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no sets in {}", dir.display());
    files.iter().map(|p| Damaged::index(p)).collect()
}

fn hex_of(w: &str, digits: usize) -> bool {
    let w = w.strip_prefix("0x").unwrap_or(w);
    w.len() == digits && w.bytes().all(|b| b.is_ascii_hexdigit())
}

/// One call of an account reader with an address, token, hash or block of its set.
async fn ask(p: &dyn AccountProvider, chain: Chain, set: &Set, dice: &mut Dice) {
    let addresses: Vec<Address> = words(set, |w| Address::parse(chain, w).is_ok())
        .iter()
        .map(|w| Address::parse(chain, w).unwrap())
        .collect();
    let hashes = words(set, |w| hex_of(w, 64));
    if let Some(h) = dice.pick(&hashes) {
        let _ = p.tx(h).await;
    }
    let Some(a) = dice.pick(&addresses) else {
        let _ = p.tip_height().await;
        return;
    };
    let token = dice.pick(&addresses).filter(|t| *t != a);
    match dice.below(8) {
        0 => drop(p.account(a).await),
        1 => drop(p.recent(a, None).await),
        2 => drop(p.token_balances(a).await),
        3 => drop(p.balance_at(a, 20_000_000).await),
        4 => {
            for list in Asset::freeze_lists(chain) {
                let _ = p.freeze_state(&list, a).await;
            }
        }
        5 => {
            if let Some(t) = token {
                let _ = p.transfers_past(a, t, 2_100).await;
            }
        }
        6 => {
            // Between two times of the set (Tron's lists name them), or any two.
            let ms = words(set, |w| {
                w.len() == 13 && w.bytes().all(|b| b.is_ascii_digit())
            });
            let time = |d: &mut Dice| {
                let t = d.pick(&ms).and_then(|t| t.parse::<u64>().ok());
                t.map_or(1_798_113_600 + d.below(100_000) as u64, |t| t / 1000)
            };
            let (from, to) = (time(dice), time(dice));
            let asked = PaymentsAsked {
                address: a.clone(),
                side: [Side::In, Side::Out][dice.below(2)],
                other: dice.pick(&addresses).filter(|_| to % 2 == 0).cloned(),
                coins: vec![None, token.cloned()],
                from: from.min(to),
                to: from.max(to),
            };
            let _ = p.payments_between(&asked).await;
            let _ = p.prices_at(asked.to).await;
        }
        _ => {
            // On through the pages, as a trace reads them.
            let mut cursor = None;
            for _ in 0..3 {
                match p.history(a, token, cursor.as_deref()).await {
                    Ok(page) if page.next.is_some() => cursor = page.next,
                    _ => break,
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn tron_readers_survive_damaged_answers() {
    let (grid, scan) = (sets("trongrid"), sets("tronscan"));
    survives(rounds(1_500), async |seed| {
        let mut dice = Dice::new(seed);
        if dice.below(4) == 0 {
            let set = dice.pick(&scan).unwrap();
            let t = Arc::new(Damaged::new(set.clone(), seed));
            let p = Tronscan::with_transport(
                "apilist.tronscanapi.com",
                "https://apilist.tronscanapi.com",
                t,
            );
            ask(&p, Chain::Tron, set, &mut dice).await;
        } else {
            let set = dice.pick(&grid).unwrap();
            let t = Arc::new(Damaged::new(set.clone(), seed));
            let mut p = TronGrid::with_transport("api.trongrid.io", "https://api.trongrid.io", t)
                .with_page_rows(50);
            if dice.below(2) == 0 {
                p = p.with_tronscan_heights(
                    "apilist.tronscanapi.com",
                    "https://apilist.tronscanapi.com",
                );
            }
            ask(&p, Chain::Tron, set, &mut dice).await;
        }
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn ethereum_and_rollup_readers_survive_damaged_answers() {
    let sets = sets("alchemy");
    survives(rounds(1_500), async |seed| {
        let mut dice = Dice::new(seed);
        let set = dice.pick(&sets).unwrap();
        let first = set.keys().next().unwrap();
        let net = [network::ARBITRUM, network::OPTIMISM, network::BASE]
            .into_iter()
            .find(|n| first.contains(n.alchemy_host))
            .unwrap_or(network::ETHEREUM);
        let t = Arc::new(Damaged::new(set.clone(), seed));
        let key = Arc::new(|| Some("test-key".to_string()));
        let p = Alchemy::with_transport(net.alchemy_host, net.alchemy_url(), key, t)
            .network(net)
            .unpaced();
        ask(&p, net.chain, set, &mut dice).await;
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn name_and_swap_readers_survive_damaged_answers() {
    let (names, swaps) = (sets("sourcify"), sets("thornode"));
    survives(rounds(1_000), async |seed| {
        let mut dice = Dice::new(seed);
        let set = dice.pick(&swaps).unwrap();
        let ids = words(set, |w| hex_of(w, 64));
        let node = ThorNode::with_transport(Arc::new(Damaged::new(set.clone(), seed)));
        let _ = node.record(dice.pick(&ids).unwrap()).await;
        let set = dice.pick(&names).unwrap();
        let contracts = words(set, |w| Address::parse(Chain::Ethereum, w).is_ok());
        if let Some(a) = dice.pick(&contracts) {
            let a = Address::parse(Chain::Ethereum, a).unwrap();
            let s = Sourcify::with_transport(Arc::new(Damaged::new(set.clone(), seed)));
            let _ = s.contract_name(&a).await;
            for selector in words(set, |w| w.starts_with("0x") && hex_of(w, 8)) {
                let _ = s.method(&a, &selector).await;
            }
        }
    })
    .await;
}

/// Esplora's saved answers have no index: each is served where such an answer is asked for.
fn esplora() -> (Set, String, String) {
    let read = |f: &str| {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/esplora/");
        std::fs::read_to_string(format!("{dir}{f}")).unwrap()
    };
    let (base, a) = (
        "https://mempool.space/api",
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
    );
    let id = |n: usize| format!("{n:064x}");
    let mut set = Set::new();
    set.insert(format!("{base}/blocks/tip/height"), read("tip_height.txt"));
    set.insert(format!("{base}/address/{a}"), read("address_stats.json"));
    for page in ["txs", "txs/chain"] {
        let url = format!("{base}/address/{a}/{page}");
        set.insert(url, read("address_txs_page.json"));
    }
    for (n, f) in [
        "coinbase_block1",
        "p2pk_block170",
        "sale_34302e3b",
        "segwit_taproot",
    ]
    .iter()
    .enumerate()
    {
        set.insert(
            format!("{base}/tx/{}", id(n)),
            read(&format!("tx_{f}.json")),
        );
        let spends = read("outspends_segwit_taproot.json");
        set.insert(format!("{base}/tx/{}/outspends", id(n)), spends);
    }
    (set, base.to_string(), a.to_string())
}

#[tokio::test(start_paused = true)]
async fn bitcoin_readers_survive_damaged_answers() {
    let (set, base, address) = esplora();
    let a = Address::parse(Chain::Bitcoin, &address).unwrap();
    // One evening of a busy wallet: its blocks by their time, one raw block, its pages.
    let evening = sets("esplora").remove(0);
    let wallet = "bc1qns9f7yfx3ry9lj6yz7c9er0vwa0ye2eklpzqfw";
    let wallet = Address::parse(Chain::Bitcoin, wallet).unwrap();
    survives(rounds(2_000), async |seed| {
        let t = Arc::new(Damaged::new(evening.clone(), seed));
        let p = Esplora::with_transport("mempool.space", "https://mempool.space/api", t);
        let from = EVENING - seed % 3 * 600;
        let _ = p.address_txs_between(&wallet, from, EVENING + 3_600).await;
        let t = Arc::new(Damaged::new(set.clone(), seed));
        let p = Esplora::with_transport("mempool.space", &base, t);
        let id = format!("{:064x}", seed % 4);
        match seed % 6 {
            0 => drop(p.tip_height().await),
            1 => drop(p.address_summary(&a).await),
            2 => drop(p.address_start(&a).await),
            3 => drop(p.address_txs(&a, None).await),
            4 => drop(p.outspends(&id).await),
            _ => drop(p.tx(&id).await),
        }
    })
    .await;
}
