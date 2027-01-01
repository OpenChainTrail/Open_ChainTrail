//! Reads the names test's cases live (ADR-0154), one after another, and prints what it finds.
//!
//! - `names cases` writes `tests/names/cases.json` from the label packs and the two corpora
//!   that hold people's own wallets, by the fixed rules below; done once, before the first run;
//! - `names read <bitcoin|ethereum|tron> [ID…]` reads the cases of a chain that are not read
//!   yet (named: those, again) and keeps everything the app asked for in `tests/names/read`.
//!   Keys as everywhere: `CT_ALCHEMY_KEY`, `CT_TRONGRID_KEY`;
//! - `names show ID…` prints what the app answered in those cases, end by end, from what was
//!   read: for reading a wrong name by hand. No request;
//! - `names app ID…` is `show` with the lists that rest on documents left on, and only the cases'
//!   own addresses hidden: closer to what the app says of a neighbour of theirs. It measures
//!   nothing, since the same documents may stand behind both sides.
//!
//! Where a case starts: one payment before the address D. The payments into D that are tried
//! are the one the document gives, then the oldest, up to [`TRIES`]; the first whose trace
//! reaches D is the case. Whether a trace reaches D is settled before D, so it says nothing of
//! what the app then says there.

#[path = "../tests/names/mod.rs"]
mod names;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use ct_core::{Address, Chain, UtxoTx};
use ct_labels::PackFile;
use ct_providers::allowance::{self, Source};
use ct_providers::{AccountProvider, BitcoinProvider};
use names::judge::{Verdict, judge};
use names::tape::Kept;
use names::{App, Case, Group, Live, Read, Start};
use serde_json::Value;

/// Payments into D whose trace is tried.
const TRIES: usize = 5;
/// Pages of D's history that are read to find its oldest payments (Bitcoin gives the newest
/// first); an address with more is left out.
const MAX_PAGES: usize = 500;
/// Pages of the sender's history read for the payment before (as many as a trace reads).
const SENDER_PAGES: usize = 10;
/// Share of its transaction's outputs a Bitcoin payment into D must hold, in hundredths: the
/// trace follows every output, and drops small ones.
const MIN_PART: u64 = 1;

/// Of the Bitcoin addresses in court orders that the ledger agreed with, every so-many-th by its
/// number is a case: a trace reads them for a minute or more each, and they flatter anyway.
const EVERY: usize = 5;

/// The *stated* cases of the first list. Of those added after it, an address the pack holds at Low
/// (a document that quotes a tracing tool, not the exchange) keeps its number and is no case.
const FIRST_LIST: usize = 30;

/// Compute units an Ethereum case took at Alchemy in the run of 2026-12-27: about 8.5 million, by
/// the time it ran at the reader's pace, for 45 cases. A busy address is read payment by payment.
const ETHEREUM_CASE: u64 = 190_000;

const USDT_ETH: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const USDC_ETH: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
const USDT_TRON: &str = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";

/// The coins looked for on an account chain, each with the least amount that is a payment and
/// not the change sent along to pay a fee (base units).
fn coins(chain: Chain) -> Vec<(Option<&'static str>, u128)> {
    match chain {
        Chain::Tron => vec![(Some(USDT_TRON), 1_000_000), (None, 200_000_000)],
        _ => vec![
            (Some(USDT_ETH), 1_000_000),
            (Some(USDC_ETH), 1_000_000),
            (None, 20_000_000_000_000_000),
        ],
    }
}

fn repo(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

fn gz_json(path: &str) -> Value {
    let file = std::fs::File::open(repo(path)).expect("the corpus");
    serde_json::from_reader(flate2::read::GzDecoder::new(file)).expect("a readable corpus")
}

/// A transaction id a note prints (64 hex digits on their own).
fn printed_hash(note: &str) -> Option<String> {
    note.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|w| w.len() == 64 && w.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_lowercase)
}

/// The case list. Deposit addresses: every address of the three court packs whose role says it
/// is one (so not an exchange's own wallet, nor the address a withdrawal was sent from), on
/// Bitcoin, Ethereum or Tron; of `list-023` only what a document itself states
/// (`official_act`), never what was found beside it, and since the list grew
/// (2026-12-27) not where only a tracing tool says so ([`FIRST_LIST`]). Own wallets: the Bitcoin addresses the
/// court corpus of the error rates calls the defendants' own, and the Tron ones the
/// measurement of ADR-0100 used as addresses at no exchange.
fn list() -> Vec<Case> {
    let mut out: Vec<Case> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut weak = BTreeSet::new();
    let mut add = |group: Group, name: &str, c: Case| {
        if seen.insert((c.chain, c.address.clone())) {
            let n = out.iter().filter(|x: &&Case| x.group == group).count() + 1;
            out.push(Case {
                id: format!("{name}-{n:03}"),
                ..c
            });
        }
    };
    for (pack, group, name) in [
        ("list-023", Group::Stated, "stated"),
        ("list-025", Group::OrderedAgreed, "agreed"),
        ("list-024", Group::OrderedOther, "ordered"),
    ] {
        let text = std::fs::read_to_string(repo(&format!("data/labels/{pack}.toml")));
        let p = PackFile::parse(&text.expect("the pack"), pack).expect("a valid pack");
        for (g, addresses) in p.group_addresses().expect("valid addresses") {
            let basis = g.basis.or(p.pack.basis);
            let role = g.role.as_deref().unwrap_or_default();
            if !role.starts_with("deposit address")
                || (group == Group::Stated && basis != Some(ct_labels::Basis::OfficialAct))
            {
                continue;
            }
            for a in addresses {
                if !matches!(a.chain(), Chain::Bitcoin | Chain::Ethereum | Chain::Tron) {
                    continue;
                }
                if g.confidence == Some(ct_core::Confidence::Low) {
                    weak.insert(a.as_str().to_string());
                }
                let receipt = (group == Group::Stated)
                    .then(|| g.note.as_deref().and_then(printed_hash))
                    .flatten();
                add(
                    group,
                    name,
                    Case {
                        id: String::new(),
                        group,
                        chain: a.chain(),
                        address: a.as_str().to_string(),
                        entity: Some(g.entity.clone()),
                        source: g.source.clone().unwrap_or_else(|| p.pack.source.clone()),
                        receipt,
                    },
                );
            }
        }
    }
    let own = |chain, address: &str, source: String, receipt| Case {
        id: String::new(),
        group: Group::OwnWallet,
        chain,
        address: address.to_string(),
        entity: None,
        source,
        receipt,
    };
    let court = gz_json("crates/ct-verify/tests/error_rates/court.json.gz");
    let said_own: BTreeSet<(String, u64)> = court["population"]
        .as_array()
        .expect("the population")
        .iter()
        .filter(|p| p["class"] == "own")
        .map(|p| {
            (
                p["doc"].as_str().unwrap().to_string(),
                p["dp"].as_u64().unwrap(),
            )
        })
        .collect();
    for c in court["cases"].as_array().expect("the cases") {
        let key = (
            c["doc"].as_str().unwrap().to_string(),
            c["dp"].as_u64().unwrap(),
        );
        if said_own.contains(&key) {
            let source = format!("{}, property {} of its list", key.0, key.1);
            let receipt = c["receipt"].as_str().map(str::to_string);
            let a = c["address"].as_str().unwrap();
            add(
                Group::OwnWallet,
                "own",
                own(Chain::Bitcoin, a, source, receipt),
            );
        }
    }
    let tron = gz_json("crates/ct-verify/tests/named_service/tron.json.gz");
    for w in tron["wallets"].as_array().expect("the wallets") {
        let set = w["set"].as_str().or(w["sample"].as_str()).unwrap_or("");
        let documents = ["list-021", "list-137"];
        if let Some(pack) = documents.iter().find(|p| set.contains(**p)) {
            let a = w["address"].as_str().unwrap();
            add(
                Group::OwnWallet,
                "own",
                own(Chain::Tron, a, format!("the pack {pack}"), None),
            );
        }
    }
    out.retain(|c| {
        let n: usize = c.id.rsplit('-').next().unwrap().parse().unwrap();
        match c.group {
            Group::OrderedAgreed => c.chain != Chain::Bitcoin || n % EVERY == 1,
            Group::Stated => n <= FIRST_LIST || !weak.contains(&c.address),
            _ => true,
        }
    });
    out
}

fn today() -> String {
    let s = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock");
    ct_core::time::format_utc(s.as_secs())[..10].to_string()
}

fn live(chain: Chain) -> Live {
    let key = |name: &str| std::env::var(name).ok().filter(|k| !k.is_empty());
    let keys = ct_providers::HostKeys::default();
    ct_providers::set_tron_keys(&keys, key("CT_TRONGRID_KEY"), key("CT_ALCHEMY_KEY"));
    let http = ct_providers::http_client_with_keys(keys).expect("a client");
    let mut out = Live::default();
    match chain {
        Chain::Bitcoin => {
            let p = ct_providers::default_bitcoin_provider().expect("a client");
            out.bitcoin = Some(Arc::new(p));
            // A payment can go on through a swap to another chain, whose prices the app then asks for.
            let tron = ct_providers::tron_provider(http.clone());
            out.accounts.push((Chain::Tron, Arc::new(tron)));
            let source: ct_providers::KeySource = Arc::new(move || key("CT_ALCHEMY_KEY"));
            let p = ct_providers::ethereum_provider(http, source);
            out.accounts.push((Chain::Ethereum, Arc::new(p)));
        }
        Chain::Tron => {
            let p = ct_providers::tron_provider(http);
            out.accounts.push((chain, Arc::new(p)));
        }
        _ => {
            let source: ct_providers::KeySource = Arc::new(move || key("CT_ALCHEMY_KEY"));
            let p = ct_providers::ethereum_provider(http, source);
            out.accounts.push((chain, Arc::new(p)));
        }
    }
    out
}

/// The payments into D that are tried, in their order: each with where its trace starts.
async fn bitcoin_starts(p: &dyn BitcoinProvider, case: &Case) -> Result<Vec<Start>, String> {
    let d = case.address();
    let mut all: Vec<UtxoTx> = Vec::new();
    let mut after: Option<String> = None;
    for page in 0.. {
        if page == MAX_PAGES {
            return Err("its history is too long to find the oldest payment".into());
        }
        let txs = p
            .address_txs(&d, after.as_deref())
            .await
            .map_err(|e| format!("! {e}"))?;
        let Some(last) = txs.last() else { break };
        after = Some(last.txid.clone());
        all.extend(txs);
    }
    all.retain(|t| t.block.is_some());
    all.reverse();
    let pays = |t: &UtxoTx| -> u64 {
        t.outputs
            .iter()
            .filter(|o| o.address.as_ref() == Some(&d))
            .map(|o| o.value)
            .sum()
    };
    let start = |t: &UtxoTx| -> Option<Start> {
        let whole: u64 = t.outputs.iter().map(|o| o.value).sum();
        if pays(t) == 0
            || pays(t) * 100 < whole * MIN_PART
            || t.inputs.iter().any(|i| i.address.as_ref() == Some(&d))
        {
            return None;
        }
        let i = t
            .inputs
            .iter()
            .filter(|i| i.prev_txid.is_some())
            .rev()
            .max_by_key(|i| i.value)?;
        Some(Start::Bitcoin {
            txid: i.prev_txid.clone()?,
            vout: i.prev_vout,
            receipt: t.txid.clone(),
        })
    };
    let first = all
        .iter()
        .filter(|t| Some(&t.txid) == case.receipt.as_ref())
        .chain(
            all.iter()
                .filter(|t| Some(&t.txid) != case.receipt.as_ref()),
        );
    Ok(first.filter_map(start).take(TRIES).collect())
}

async fn account_starts(p: &dyn AccountProvider, case: &Case) -> Result<Vec<Start>, String> {
    let d = case.address();
    let mut receipts = Vec::new();
    for (coin, least) in coins(case.chain) {
        let token = coin.map(|c| Address::parse(case.chain, c).expect("a token"));
        let page = p
            .history(&d, token.as_ref(), None)
            .await
            .map_err(|e| format!("! {e}"))?;
        for t in page.transfers {
            let from_chain = t.from != t.to && t.to == d && t.amount.raw >= least;
            if from_chain {
                receipts.push((t, token.clone()));
            }
        }
    }
    receipts.sort_by_key(|(t, _)| t.time);
    if let Some(r) = &case.receipt {
        receipts.sort_by_key(|(t, _)| t.tx_hash != *r);
    }
    let mut out = Vec::new();
    for (r, token) in receipts.into_iter().take(TRIES * 2) {
        if out.len() == TRIES {
            break;
        }
        let mut before = None;
        let mut cursor: Option<String> = None;
        for page in 0..=SENDER_PAGES {
            if page == SENDER_PAGES {
                before = None;
                break;
            }
            let h = p
                .history(&r.from, token.as_ref(), cursor.as_deref())
                .await
                .map_err(|e| format!("! {e}"))?;
            let mut past = false;
            for t in h.transfers {
                past |= t.time >= r.time;
                if !past && t.to == r.from && t.from != t.to && t.amount.raw > 0 {
                    before = Some(t.tx_hash);
                }
            }
            cursor = h.next;
            if past || cursor.is_none() {
                break;
            }
        }
        if let Some(hash) = before {
            out.push(Start::Account {
                hash,
                to: r.from.as_str().to_string(),
                token: token.as_ref().map(|t| t.as_str().to_string()),
                receipt: r.tx_hash,
            });
        }
    }
    Ok(out)
}

/// Runs the trace until everything it asks is on the tape: the app reads ahead, so a run with
/// other timings asks a little more. `Err` starting with "!" is a source's failure: try later.
/// Answers read for this case earlier the same day are used again.
async fn read(app: &App, case: &Case, start: &Start) -> Result<(Kept, names::View), String> {
    let earlier = names::load(&case.id)
        .filter(|r| r.read == today() && r.start.as_ref() == Some(start))
        .map(|r| r.kept);
    app.tape.put(earlier.unwrap_or_default());
    app.trace(case.chain, start).await?;
    for _ in 0..4 {
        let kept = app.tape.used();
        let had = kept.answers.len();
        app.tape.put(kept);
        let view = app.trace(case.chain, start).await?;
        let failed = app.tape.misses();
        let kept = app.tape.used();
        if failed.is_empty() && kept.answers.len() <= had {
            return Ok((kept, view));
        }
        if let Some((k, why)) = failed.iter().next() {
            eprintln!("    asked again: {k}: {why}");
        }
    }
    Err("! a source did not answer everything".into())
}

async fn one(app: &App, live: &Live, case: &Case) -> Result<Read, String> {
    let starts = match (&live.bitcoin, live.accounts.first()) {
        (Some(p), _) => bitcoin_starts(p.as_ref(), case).await,
        (_, Some((_, p))) => account_starts(p.as_ref(), case).await,
        _ => unreachable!("a live source"),
    };
    let mut out = Read {
        id: case.id.clone(),
        read: today(),
        start: None,
        left_out: None,
        kept: Kept::default(),
    };
    let starts = match starts {
        Ok(s) => s,
        Err(e) if e.starts_with('!') => return Err(e),
        Err(e) => {
            out.left_out = Some(e);
            return Ok(out);
        }
    };
    if starts.is_empty() {
        out.left_out = Some("no payment into it that a trace can start before".into());
        return Ok(out);
    }
    for start in &starts {
        let (kept, view) = match read(app, case, start).await {
            Ok(r) => r,
            Err(e) if e.starts_with('!') => return Err(e),
            Err(e) => {
                eprintln!("    {e}");
                continue;
            }
        };
        let j = judge(case, start.receipt(), &view);
        let missed = j.verdict == Verdict::NotDecided && j.why.contains("did not reach");
        if !missed {
            println!("    {j:?}");
            out.start = Some(start.clone());
            out.kept = kept;
            return Ok(out);
        }
    }
    out.left_out = Some(format!(
        "none of the {} payments tried is followed as far as the address",
        starts.len()
    ));
    Ok(out)
}

/// Every end of a saved case, the largest first, with the way to it.
async fn show(app: &App, case: &Case) {
    let Some((start, kept)) = names::load(&case.id).and_then(|r| Some((r.start?, r.kept))) else {
        return println!("{}: nothing read", case.id);
    };
    app.tape.put(kept);
    let view = match app.trace(case.chain, &start).await {
        Ok(v) => v,
        Err(e) => return println!("{}: {e}", case.id),
    };
    println!("{} {:?} {}", case.id, case.entity, case.address);
    println!("  {start:?}");
    println!("  {:?}", judge(case, start.receipt(), &view));
    let mut ends: Vec<(u128, String)> = match &view {
        names::View::Bitcoin(v) => (v.report.leads.iter())
            .map(|l| {
                let place = (&l.address, &l.via, &l.path);
                let what = format!("{:?} {} {place:?}", l.kind, l.title);
                (u128::from(l.amount), what)
            })
            .collect(),
        names::View::Account(v) => (v.report.leads.iter())
            .map(|l| {
                let place = (&l.address, &l.via, &l.path);
                let what = format!("{:?} {} {place:?}", l.kind, l.title);
                (l.seed_equivalent, what)
            })
            .collect(),
    };
    ends.sort_by_key(|(amount, _)| std::cmp::Reverse(*amount));
    for (amount, what) in ends.iter().take(25) {
        println!("  {amount} {what}");
    }
    // What the end at the case's own address rests on.
    let d = case.address();
    let claim = match &view {
        names::View::Bitcoin(v) => (v.report.leads.iter())
            .find(|l| l.address.as_ref() == Some(&d))
            .map(|l| &l.claim),
        names::View::Account(v) => (v.report.leads.iter())
            .find(|l| l.address.as_ref() == Some(&d))
            .map(|l| &l.claim),
    };
    if let Some(claim) = claim {
        println!("  at the address: {claim:?}");
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "cases") {
        let cases = list();
        for g in Group::ALL {
            for c in [Chain::Bitcoin, Chain::Ethereum, Chain::Tron] {
                let n = cases.iter().filter(|x| x.group == g && x.chain == c);
                println!("{g:?} {c}: {}", n.count());
            }
        }
        let mut text = serde_json::to_string_pretty(&cases).expect("JSON");
        text.push('\n');
        std::fs::write(names::folder().join("cases.json"), text).expect("written");
        return;
    }
    if let Some(what) = args.first().filter(|a| *a == "show" || *a == "app") {
        let cases = names::cases();
        let index = match what.as_str() {
            "app" => ct_labels::LabelIndex::with_builtin()
                .expect("the built-in labels")
                .without(cases.iter().map(Case::address), |_| false),
            _ => names::labels(&cases),
        };
        let dir = std::env::temp_dir().join(format!("names-{}", std::process::id()));
        let app = App::new(&dir, index, Live::default());
        for case in cases.iter().filter(|c| args.contains(&c.id)) {
            show(&app, case).await;
        }
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let (Some("read"), Some(chain)) = (args.first().map(String::as_str), args.get(1)) else {
        eprintln!("names cases | names read <bitcoin|ethereum|tron> [ID…]");
        std::process::exit(2);
    };
    let chain: Chain = serde_json::from_value(Value::String(chain.clone())).expect("a chain");
    let cases = names::cases();
    let live = live(chain);
    let dir = std::env::temp_dir().join(format!("names-{}", std::process::id()));
    let app = App::new(&dir, names::labels(&cases), live.clone());
    let named = &args[2..];
    let wanted: Vec<&Case> = (cases.iter().filter(|c| c.chain == chain))
        .filter(|c| match named.is_empty() {
            true => names::load(&c.id).is_none(),
            false => named.contains(&c.id),
        })
        .collect();
    let expected = [(Source::Alchemy, wanted.len() as u64 * ETHEREUM_CASE)];
    let expected = match chain {
        Chain::Ethereum => &expected[..],
        _ => &[],
    };
    let what = format!("names test: {} {chain} cases to read", wanted.len());
    let mut units = allowance::watch(&what, expected);
    let mut failed = 0;
    for case in &wanted {
        let at = Instant::now();
        println!("{} {:?}", case.id, case.entity);
        match one(&app, &live, case).await {
            Ok(r) => {
                if let Some(why) = &r.left_out {
                    println!("    left out: {why}");
                }
                let bytes = names::save(&r);
                println!("    {} s, {} kB", at.elapsed().as_secs(), bytes / 1024);
            }
            Err(e) => {
                failed += 1;
                println!("    not read, run again: {e}");
            }
        }
        units.case_done(wanted.len());
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("done, {failed} not read");
}
