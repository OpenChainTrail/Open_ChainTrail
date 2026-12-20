//! Times label lookups against the built-in address sets (ADR-0062, ADR-0087), in release mode:
//! `cargo run --release -p ct-labels --example set_lookup`. Addresses are made up at random
//! (almost all outside every set) or from a set's own file in `data/labels/sets` (inside it), so
//! the times are those of the searches a trace makes for every address it meets. No request.
//! `-- --check` times the check of the address-set file alone (ADR-0092) before the index.

use std::path::Path;
use std::time::Instant;

use ct_core::{Address, BitcoinAddressKind, Chain};
use ct_labels::LabelIndex;

/// splitmix64: random enough for made-up addresses, and the same every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

fn account(chain: Chain, bytes: &[u8]) -> Address {
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    match chain {
        Chain::Tron => Address::tron_from_hex(&format!("41{hex}")).unwrap(),
        _ => Address::parse(chain, &format!("0x{hex}")).unwrap(),
    }
}

/// Addresses whose first bytes are records of a set file (`record` bytes each), the rest random.
fn members(
    rng: &mut Rng,
    file: &str,
    record: usize,
    n: usize,
    make: impl Fn(&[u8]) -> Address,
) -> Vec<Address> {
    let sets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/labels/sets");
    let bytes = std::fs::read(sets.join(file)).unwrap();
    let count = bytes.len() / record;
    (0..n)
        .map(|_| {
            let i = (rng.next() % count as u64) as usize;
            let mut full = bytes[i * record..(i + 1) * record].to_vec();
            full.extend(rng.bytes(20 - record));
            make(&full)
        })
        .collect()
}

fn time(index: &LabelIndex, what: &str, addresses: &[Address], expect_found: bool) {
    // One pass to bring the pages in, then the timed passes.
    let mut found = 0;
    for a in addresses {
        found += usize::from(!index.all(a).is_empty());
    }
    let passes = 3;
    let start = Instant::now();
    for _ in 0..passes {
        for a in addresses {
            std::hint::black_box(index.all(std::hint::black_box(a)));
        }
    }
    let per = start.elapsed().as_nanos() as f64 / (passes * addresses.len()) as f64;
    println!(
        "{what:<34} {:>8.0} ns per lookup  ({found} of {} labelled)",
        per,
        addresses.len()
    );
    if expect_found {
        assert_eq!(found, addresses.len(), "{what}: every member is found");
    }
}

fn main() {
    if std::env::args().any(|a| a == "--check") {
        let start = Instant::now();
        let sets = ct_labels::builtin_sets().unwrap();
        println!(
            "{} checked ({} sets) in {:.0} ms",
            ct_labels::sets_file_path().unwrap().display(),
            sets.len(),
            start.elapsed().as_secs_f64() * 1e3
        );
    }
    let start = Instant::now();
    let index = LabelIndex::with_builtin().unwrap();
    println!(
        "built-in index: {} labelled addresses, read in {:.0} ms",
        index.len(),
        start.elapsed().as_secs_f64() * 1e3
    );
    let mut rng = Rng(0x5eed);
    let n = 20_000;
    let p2pkh = |b: &[u8]| Address::bitcoin_from_program(BitcoinAddressKind::P2pkh, b).unwrap();
    let p2sh = |b: &[u8]| Address::bitcoin_from_program(BitcoinAddressKind::P2sh, b).unwrap();
    let random = |rng: &mut Rng, make: &dyn Fn(&[u8]) -> Address| -> Vec<Address> {
        (0..n).map(|_| make(&rng.bytes(20))).collect()
    };
    let cases: Vec<(&str, Vec<Address>, bool)> = vec![
        ("bitcoin p2pkh, random", random(&mut rng, &p2pkh), false),
        (
            "bitcoin p2pkh, in a key_bytes set",
            members(
                &mut rng,
                "walletexplorer-wallets.bittrex.p2pkh.bin",
                8,
                n,
                p2pkh,
            ),
            true,
        ),
        ("bitcoin p2sh, random", random(&mut rng, &p2sh), false),
        (
            "bitcoin p2sh, in a whole-address set",
            members(&mut rng, "bitmex-reserves.p2sh.bin", 20, n, p2sh),
            true,
        ),
        (
            "tron, random",
            random(&mut rng, &|b: &[u8]| account(Chain::Tron, b)),
            false,
        ),
        (
            "tron, in a whole-address set",
            members(&mut rng, "okx-deposits.tron.bin", 20, n, |b| {
                account(Chain::Tron, b)
            }),
            true,
        ),
        (
            "ethereum, random",
            random(&mut rng, &|b: &[u8]| account(Chain::Ethereum, b)),
            false,
        ),
    ];
    for (what, addresses, expect_found) in &cases {
        time(&index, what, addresses, *expect_found);
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status.lines().filter(|l| l.starts_with("VmRSS")) {
            println!("{line}");
        }
    }
}
