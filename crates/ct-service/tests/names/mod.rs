//! The names test (ADR-0154, docs/tracing/NAMES.md): what the app says of payments whose
//! receiver a document names, traced whole with the labels on, those documents' own labels off.
//!
//! The case list (`cases.json`), which labels are off ([`labels`]) and how an answer is judged
//! ([`judge`]) were written down before the first run. Change one only with an ADR.

#![allow(dead_code)] // each user takes its part: the test, and `examples/names.rs`

pub mod judge;
pub mod tape;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ct_core::{Address, Chain};
use ct_labels::{LabelIndex, LabelRecord};
use ct_providers::{AccountProvider, BitcoinProvider};
use ct_service::views::{AccountTraceRequest, AccountTraceView, TraceRequest, TraceView};
use ct_service::{AppService, ServiceConfig};
use ct_trace::Direction;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tape::{Kept, Tape, TapedAccount, TapedBitcoin};

/// Packs that are off whole: the three that hold the documents' own rows, and the one made
/// from them.
pub const PACKS_OFF: [&str; 4] = ["list-023", "list-025", "list-024", "list-018"];

/// One service's labels in a list made by this project that may rest on a case's own document, also
/// where they rest on other things beside it: a name the document may have given is not used to
/// measure it. The lists do not say so themselves (ADR-0171): `data/labels/names-test-off.json`
/// does, which arrives with them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Off {
    pub list: String,
    pub entity: String,
    /// Only these addresses, where the rest of the service's labels in that list stand on their
    /// own; they are hidden whichever list has them, because a long list is on or off as a whole.
    #[serde(default)]
    pub only: Vec<String>,
}

/// The rows of that file, read once.
pub fn also_off() -> &'static [Off] {
    static ROWS: std::sync::OnceLock<Vec<Off>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../data/labels/names-test-off.json"))
            .expect("readable rows")
    })
}

impl Off {
    pub fn is(&self, l: &LabelRecord) -> bool {
        self.only.is_empty() && self.list == l.pack_id && self.entity == l.entity
    }
}

/// Whether a label is off in the names test, whatever address it is for.
pub fn off(l: &LabelRecord) -> bool {
    PACKS_OFF.contains(&l.pack_id.as_str()) || also_off().iter().any(|o| o.is(l))
}

/// The built-in labels as the names test uses them: without [`off`], and with nothing known of
/// any case's address, whichever pack lists it.
pub fn labels(cases: &[Case]) -> LabelIndex {
    let only = also_off().iter().flat_map(|o| &o.only).map(|a| {
        [Chain::Bitcoin, Chain::Tron, Chain::Ethereum]
            .iter()
            .find_map(|c| Address::parse(*c, a).ok())
            .expect("an address")
    });
    LabelIndex::with_builtin()
        .expect("the built-in labels")
        .without(cases.iter().map(Case::address).chain(only), off)
}

/// Where a case's truth comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// A customer's deposit address at an exchange, in a complaint or warrant that rests on
    /// the exchange's records or states it outright.
    Stated,
    /// As a court order lists it, on a tracing firm's word, and kept in the label pack only
    /// because the ledger agreed: those cases were chosen by something a trace also uses, so
    /// their result flatters.
    OrderedAgreed,
    /// As a court order lists it, where the ledger did not confirm it.
    OrderedOther,
    /// A wallet a document describes as a person's own: no service is there.
    OwnWallet,
}

impl Group {
    pub const ALL: [Group; 4] = [
        Group::Stated,
        Group::OrderedAgreed,
        Group::OrderedOther,
        Group::OwnWallet,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Group::Stated => "Deposit addresses a court paper states from the exchange's records",
            Group::OrderedAgreed => "Deposit addresses in court orders, the ledger agreeing",
            Group::OrderedOther => "Deposit addresses in court orders, not confirmed",
            Group::OwnWallet => "People's own wallets",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Case {
    /// "stated-07": its group and place in the list.
    pub id: String,
    pub group: Group,
    pub chain: Chain,
    /// The address D the document speaks of.
    pub address: String,
    /// The service the document names; `None` for a person's own wallet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
    /// The document, as the label pack or the corpus names it.
    pub source: String,
    /// The transaction the document gives as a payment into D, or the one an earlier corpus
    /// chose: tried before the oldest receipts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<String>,
}

impl Case {
    pub fn address(&self) -> Address {
        Address::parse(self.chain, &self.address).expect("a case's address")
    }
}

/// Where a case's trace starts, and how it was found.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Start {
    /// The coin the receipt spends that is its largest input.
    Bitcoin {
        txid: String,
        vout: u32,
        receipt: String,
    },
    /// The last transfer of the same asset into the receipt's sender before it.
    Account {
        hash: String,
        to: String,
        token: Option<String>,
        receipt: String,
    },
}

impl Start {
    pub fn receipt(&self) -> &str {
        match self {
            Start::Bitcoin { receipt, .. } | Start::Account { receipt, .. } => receipt,
        }
    }
}

/// One case as it was read: where it starts and everything the app read, or why it could not
/// be judged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Read {
    pub id: String,
    /// The day it was read.
    pub read: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Start>,
    /// Why there is nothing to judge: the address was never paid, no trace reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_out: Option<String>,
    #[serde(default)]
    pub kept: Kept,
}

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/names")
}

pub fn cases() -> Vec<Case> {
    let text = std::fs::read_to_string(folder().join("cases.json")).expect("the case list");
    serde_json::from_str(&text).expect("a readable case list")
}

/// The largest reading that is kept in the repository, in bytes. A trace through an exchange's
/// wallets holds up to 15 MB of other people's payments: those stay where they were read, in
/// the build folder, and `results.json` keeps what they gave.
pub const IN_REPOSITORY: u64 = 150_000;

/// Where a case's reading is: in the repository, or in the build folder.
fn read_paths(id: &str) -> [PathBuf; 2] {
    let built = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/names-read");
    [folder().join("read"), built].map(|d| d.join(format!("{id}.json.gz")))
}

pub fn load(id: &str) -> Option<Read> {
    fn gz<T: DeserializeOwned>(path: &std::path::Path) -> Option<T> {
        let file = std::fs::File::open(path).ok()?;
        let r = std::io::BufReader::new(flate2::read::GzDecoder::new(file));
        Some(
            serde_json::from_reader(r)
                .unwrap_or_else(|e| panic!("{} is damaged: {e}", path.display())),
        )
    }
    read_paths(id).iter().find_map(|p| gz(p))
}

pub fn save(r: &Read) -> u64 {
    let mut gz = flate2::GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), flate2::Compression::best());
    serde_json::to_writer(&mut gz, r).expect("written");
    let bytes = gz.finish().expect("written");
    let size = bytes.len() as u64;
    let [small, large] = read_paths(&r.id);
    let (path, other) = match size <= IN_REPOSITORY {
        true => (small, large),
        false => (large, small),
    };
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, bytes).expect("written");
    let _ = std::fs::remove_file(other);
    size
}

/// The live sources behind the tape while cases are read.
#[derive(Clone, Default)]
pub struct Live {
    pub bitcoin: Option<Arc<dyn BitcoinProvider>>,
    pub accounts: Vec<(Chain, Arc<dyn AccountProvider>)>,
}

/// The app itself, on a tape.
pub struct App {
    service: AppService,
    pub tape: Tape,
}

/// What the app answered.
pub enum View {
    Bitcoin(Box<TraceView>),
    Account(Box<AccountTraceView>),
}

impl App {
    /// The app with `index` as its labels, its files under `dir`. Not joined to it: the swap
    /// networks' own records (THORChain, NEAR Intents) and arrivals on other chains.
    pub fn new(dir: &std::path::Path, index: LabelIndex, live: Live) -> Self {
        let tape = Tape::default();
        let bitcoin = TapedBitcoin {
            tape: tape.clone(),
            live: live.bitcoin.clone(),
        };
        let config = ServiceConfig::in_folder(dir);
        let mut service = AppService::with_provider(Box::new(bitcoin), config, None)
            .expect("the app")
            .with_label_index(index);
        for chain in [Chain::Ethereum, Chain::Tron] {
            service = service.with_account_provider(Box::new(TapedAccount {
                chain,
                tape: tape.clone(),
                live: live
                    .accounts
                    .iter()
                    .find(|(c, _)| *c == chain)
                    .map(|(_, p)| p.clone()),
            }));
        }
        App { service, tape }
    }

    /// Traces forward from `start` with the app's own settings.
    pub async fn trace(&self, chain: Chain, start: &Start) -> Result<View, String> {
        let stop = AtomicBool::new(false);
        let mut quiet = |_: ct_trace::Progress| {};
        match start {
            Start::Bitcoin { txid, vout, .. } => {
                let req = TraceRequest {
                    txid: txid.clone(),
                    vout: Some(*vout),
                    to: None,
                    more: Vec::new(),
                    direction: Direction::Forward,
                    max_hops: None,
                    max_txs: None,
                    min_sats: None,
                    check_addresses: None,
                    share_sats: None,
                    mixed_in: None,
                    continued_from: None,
                    as_of_height: None,
                    past_start: false,
                };
                let run = self.service.btc_trace_stoppable(req, &mut quiet, &stop);
                run.await
                    .map(|v| View::Bitcoin(Box::new(v)))
                    .map_err(|e| e.to_string())
            }
            Start::Account {
                hash, to, token, ..
            } => {
                let req = AccountTraceRequest {
                    chain,
                    hash: hash.clone(),
                    to: to.clone(),
                    token: token.clone(),
                    more: Vec::new(),
                    direction: Direction::Forward,
                    max_hops: None,
                    max_addresses: None,
                    max_history: None,
                    min_units: None,
                    rule: None,
                    check_addresses: None,
                    share_units: None,
                    mixed_in: None,
                    continued_from: None,
                    as_of_height: None,
                };
                let run = self.service.account_trace_stoppable(req, &mut quiet, &stop);
                run.await
                    .map(|v| View::Account(Box::new(v)))
                    .map_err(|e| e.to_string())
            }
        }
    }
}
