//! Request and response shapes shared by the desktop app and `chaintrail serve`.
//!
//! These are the UI contract: `app/ui/src/api/types.ts` mirrors them. Amounts are base
//! units (sats) as integers; times are Unix seconds.

use std::collections::BTreeMap;

use ct_core::{AddressSummary, BlockRef, Chain, Confidence, EntityCategory};
use ct_trace::{Direction, GraphView, TraceReport};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
pub struct StatusView {
    pub version: String,
    /// The commit this build was compiled from, short; `None`: its build did not know it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// The Bitcoin data source.
    pub provider: String,
    /// The data source of each account chain this build serves (Ethereum, Tron).
    pub account_sources: Vec<SourceView>,
    pub cache: Option<String>,
    pub labelled_addresses: usize,
    pub packs: usize,
    pub user_labels_dir: Option<String>,
    /// Problems found at startup that the app worked around (a damaged cache or label file).
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceView {
    pub chain: Chain,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolveRequest {
    pub query: String,
}

/// What the user pasted.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolveView {
    Address {
        chain: Chain,
        address: String,
        /// Lookups and traces are available for this chain.
        supported: bool,
    },
    Transaction {
        /// Normalised id: Ethereum `0x…`, Bitcoin and Tron 64 hex characters.
        txid: String,
        /// Bitcoin and Tron ids look alike: the chain where the transaction was found.
        chain: Chain,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelView {
    pub entity: String,
    pub category: EntityCategory,
    /// Human-readable category, e.g. "swap service".
    pub category_name: String,
    pub confidence: Confidence,
    pub pack: String,
    /// Where the label can be checked.
    pub source: String,
    pub as_of: Option<String>,
    pub note: Option<String>,
    /// Who stands behind the label (ADR-0044); `None` where the pack does not say.
    pub basis: Option<ct_labels::Basis>,
    /// What the source calls the address, e.g. "reserve wallet".
    pub role: Option<String>,
    /// First and last date the source listed the address. With `listed_to` set, the source
    /// lists it no more: the label holds for transfers in that time only.
    pub listed_from: Option<String>,
    pub listed_to: Option<String>,
    /// What the label does not establish, in the source's terms ("an allegation in a court
    /// filing, not a judgment"); the UI shows it as a warning beside the label.
    pub caution: Option<String>,
    /// Said where the name is a group's: addresses put into one wallet, the group named; absent for
    /// every other label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_by: Option<String>,
    /// Companies that have to do with the one named (ADR-0151): what to know when the money
    /// ended there, with its source. Empty for most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<CompanyLinkView>,
}

/// One connection between companies, as said at a label's name (`data/linked-services.toml`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyLinkView {
    pub kind: ct_labels::CompanyLinkKind,
    pub text: String,
    /// Who is to be asked where that is not the named company alone; empty otherwise.
    pub ask: Vec<String>,
    pub sources: Vec<String>,
    /// The day the sources were read.
    pub checked: String,
}

impl From<&ct_labels::CompanyLink> for CompanyLinkView {
    fn from(l: &ct_labels::CompanyLink) -> Self {
        Self {
            kind: l.kind,
            text: l.text.clone(),
            ask: l.ask.clone(),
            sources: l.sources.clone(),
            checked: l.checked.clone(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddressRequest {
    pub address: String,
    #[serde(default = "one")]
    pub pages: u32,
    /// Continue with the transactions older than this one (the last row already shown).
    #[serde(default)]
    pub after: Option<String>,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
pub struct TxBrief {
    pub txid: String,
    pub height: Option<u64>,
    pub time: Option<u64>,
    /// Net change for the address, sats (negative = sent).
    pub net: i64,
    pub fee: u64,
    pub inputs: usize,
    pub outputs: usize,
    /// Of a payment out: which outputs went to another address, for a trace of several payments out at once
    /// (ADR-0095). The change may be among them, where it went to a new address of the payer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paid_to: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AddressView {
    pub address: String,
    pub chain: Chain,
    pub summary: AddressSummary,
    /// Confirmed balance, sats.
    pub balance: u64,
    pub labels: Vec<LabelView>,
    /// The name its keys give it (ADR-0132), from a payment out of it among `transactions`;
    /// `None` too where a label of its own says as much.
    pub by_key: Option<KeyNameView>,
    /// Bitcoin: no label names it, and its own payments show a swap network's vault (ADR-0148).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swap_vault: Option<SwapVaultView>,
    /// The other addresses its key runs, on every chain (ADR-0133): a fact of how addresses are
    /// made. Empty until a payment out of it among `transactions` shows its one key.
    pub same_key: Vec<SameKeyView>,
    pub transactions: Vec<TxBrief>,
    /// More transactions exist than were fetched: older ones can be asked for with `after`.
    pub more: bool,
}

/// A name worked out from an address's keys (ADR-0132, TRACING.md §3.6): an inference.
#[derive(Debug, Clone, Serialize)]
pub struct KeyNameView {
    pub entity: String,
    pub category: EntityCategory,
    pub confidence: Confidence,
    /// The rule that gave it.
    pub rule: String,
    pub evidence: Vec<String>,
}

/// Another address of the same private key (ADR-0133, TRACING.md §3.7).
#[derive(Debug, Clone, Serialize)]
pub struct SameKeyView {
    pub chain: Chain,
    pub address: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TxRequest {
    pub txid: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShapeView {
    /// simple | coinbase | coinjoin | consolidation | batch_payout
    pub kind: String,
    pub description: String,
    /// Set when the shape suggests a service wallet.
    pub service_confidence: Option<Confidence>,
    /// Set for CoinJoins.
    pub coinjoin_confidence: Option<Confidence>,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChangeView {
    pub output: u32,
    pub confidence: Confidence,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InputView {
    pub address: Option<String>,
    pub value: u64,
    pub script_type: Option<String>,
    pub prev_txid: Option<String>,
    pub prev_vout: u32,
    pub coinbase: bool,
    pub label: Option<LabelView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputView {
    pub index: u32,
    pub address: Option<String>,
    pub value: u64,
    pub script_type: String,
    pub label: Option<LabelView>,
    /// False for data (OP_RETURN) outputs.
    pub spendable: bool,
    pub spent: bool,
    pub spent_by: Option<String>,
    pub spent_height: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TxView {
    pub txid: String,
    pub block: Option<BlockRef>,
    pub fee: u64,
    pub vsize: u32,
    pub total_in: u64,
    pub total_out: u64,
    pub shape: ShapeView,
    pub change: Option<ChangeView>,
    pub peel: bool,
    pub inputs: Vec<InputView>,
    pub outputs: Vec<OutputView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceRequest {
    pub txid: String,
    /// Start from this output only.
    pub vout: Option<u32>,
    /// Start from the outputs paying this address.
    pub to: Option<String>,
    /// More starts of the same trace (ADR-0095): with any, every start names one output or
    /// one recipient, and the trace has one accounting.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<TraceStart>,
    pub direction: Direction,
    pub max_hops: Option<u32>,
    pub max_txs: Option<u32>,
    /// Ignore branches below this many sats (default: 0.1% of the start amount).
    pub min_sats: Option<u64>,
    /// Look up address activity to detect busy service wallets (default true).
    pub check_addresses: Option<bool>,
    /// Continue an earlier trace: follow only this many sats of the seed (its share).
    #[serde(default)]
    pub share_sats: Option<u64>,
    /// Continue an earlier trace whose funds were mixed in this transaction.
    #[serde(default)]
    pub mixed_in: Option<String>,
    /// Continue an earlier trace: that trace's seed ("txid", "txid:vout" or
    /// "txid → address"), recorded in the report's settings. A continuation of a
    /// continuation gives the whole chain from the first trace, " > " between seeds.
    #[serde(default)]
    pub continued_from: Option<String>,
    /// Trace as the chain stood at this block (a saved trace re-run at its recorded tip):
    /// later spends are ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_height: Option<u64>,
    /// Go on past a service whose labels end the trace at its start ("Trace onward through this
    /// service", ADR-0162).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub past_start: bool,
}

/// One more start of a Bitcoin trace from several: an output, or the payment to an address.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceStart {
    pub txid: String,
    #[serde(default)]
    pub vout: Option<u32>,
    #[serde(default)]
    pub to: Option<String>,
}

/// One more start of an account trace from several: what a transaction paid an address.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTraceStart {
    pub hash: String,
    pub to: String,
    /// Continue an earlier trace from this start: follow only this much (base units,
    /// decimal string); the first start's is the request's `share_units`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_units: Option<String>,
    /// The earlier trace's funds at this start were mixed in this transaction; the first
    /// start's is the request's `mixed_in`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mixed_in: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceView {
    pub report: TraceReport,
    pub graph: GraphView,
    /// When the trace was run (unix seconds). Spend status is at most the cache's volatile
    /// lifetime (10 minutes) older.
    pub generated_at: u64,
    /// What the trace was made with (`None` in traces saved before it was recorded).
    #[serde(default)]
    pub data: Option<TraceData>,
    /// What the label data says of the start and of the sanctions labels' dates, beside the
    /// report ([`LabelNotesView`]). `None`: nothing to say, or a trace made before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_notes: Option<LabelNotesView>,
    /// Where a forward trace went on through what is possibly a service's automated payout
    /// chain (ADR-0098): said beside the trace, it changes no lead. Empty: none found, a
    /// backward trace, or a trace made before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payout_chains: Vec<PayoutChainView>,
    /// Payments whose likely change may be one of two shares instead (ADR-0144). Empty: none, or a
    /// trace made before.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<SplitView>,
    /// Busy ends whose own payments show that they are a swap network's vault (ADR-0148): beside the
    /// report, whose end stays "busy wallet". Missing: none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swap_vaults: Vec<SwapVaultView>,
    /// As [`AccountTraceView::pays_into`], on a forward Bitcoin trace (ADR-0100 addendum).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pays_into: Vec<PaysIntoView>,
    /// Payments of a forward trace into THORChain and what the network paid out for each
    /// (ADR-0104): beside the report. Empty: none found, or not looked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<SwapView>,
    /// Payments of a forward trace into FixedFloat or SideShift, and the payment out possibly
    /// made for each (ADR-0134): beside the report. Empty: none found, or not looked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payout_matches: Vec<PayoutMatchView>,
    /// Who paid the transactions the trace starts at ([`StartPayersView`]), one entry a
    /// transaction. Empty: a trace made before this was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_payers: Vec<StartPayersView>,
    /// For each of the report's flows (same order) the whole value of the output it paid, as an
    /// explorer shows it (sats); the flow's own amount is the traced part of it. `None`: the
    /// flow names no single output. Empty: a trace made before this was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output_values: Vec<Option<u64>>,
}

/// The addresses that paid one transaction a trace starts at, as the chain has them: a report
/// says the payment it traces with them. A Bitcoin transaction spends from as many addresses as
/// it has inputs, and does not say which paid which output: never read as "the" sender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartPayersView {
    pub tx: String,
    /// Each address once, in the transaction's order, the first 20.
    pub addresses: Vec<String>,
    /// How many different addresses there were.
    pub count: u32,
    /// Bitcoin: inputs that spent an output with no address form (an early pay-to-key output).
    pub unnamed_inputs: u32,
    /// Bitcoin: a block reward, paid by no address.
    pub newly_mined: bool,
}

/// A run of quick single-coin payments at one fee rate that a forward Bitcoin trace followed,
/// entered by a payment made at another fee rate (TRACING.md §3.4a, ADR-0098). The
/// transactions and counts are facts; `claim` is the reading "possibly a service paying its
/// customers", an inference that is never above Low.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayoutChainView {
    /// The address paid just before the run: its coin is the run's first input.
    pub address: String,
    /// The transaction that paid it.
    pub paid_in: String,
    /// The run's first transaction, or the first one before it by the same hand.
    pub first: String,
    /// Before the run the coin was gathered with coins of other addresses at the run's fee rate:
    /// of how many addresses, this one included. 0: not seen.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub joined: u32,
    /// Transactions in the run.
    pub steps: u32,
    /// The longest time between two of them (seconds).
    pub longest_gap: u64,
    /// The leads reached through the run (indexes into the report's leads).
    pub leads: Vec<u32>,
    /// Their amounts together (sats).
    pub amount: u64,
    pub claim: ct_core::Claim,
}

/// A payment that spends a labelled crime's money and gives one of its two outputs a round share of
/// it (TRACING.md §3.2, ADR-0144). The shares are a fact; that two parties were paid is only the other
/// reading of an output the change rule gives to the sender.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitView {
    pub txid: String,
    /// The two shares, the larger first.
    pub percent: [u8; 2],
}

/// What the label data a trace used says about its points beyond what the trace's record
/// carries, read when the trace ended. Display
/// only: the report, its leads and what they state are unchanged.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LabelNotesView {
    /// The label of an address the trace starts at, where the record has none for it: the
    /// engine never looks up a backward trace's start (it traces back from the payer). A
    /// label, with its claim: never a finding.
    #[serde(default)]
    pub start: Vec<ct_trace::LabelSeen>,
    /// For each sanctions label the trace shows, the dates its source lists the address
    /// from and to (ADR-0044), where the label data has them.
    #[serde(default)]
    pub listings: Vec<ListingView>,
    /// Each label the trace shows (its ends', the ones it passed and the start's), as the label
    /// data records it (ADR-0083): who stands behind it and what it does not establish, so that
    /// the lead's details, the Story and every export say what the label's own page says.
    #[serde(default)]
    pub labels: Vec<TraceLabelView>,
    /// The labels of the addresses that sent a forward trace's payment (Bitcoin: the addresses
    /// its start transactions spent from), where the label data names them. The engine never
    /// looks the payer up; traced back, those of them the report itself does not name. The UI
    /// reads this so that funds sent from a labelled perpetrator's address are never called "your"
    /// money. Labels, never findings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub senders: Vec<ct_trace::LabelSeen>,
    /// For each end a name was worked out for (a deposit address, a wallet spent together), the
    /// label that name rests on: it is on another address, so without this its namer, its caution
    /// and its source were lost on the way to the answer and every export.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<NameFromView>,
}

/// The label another address carries that an end's inferred name was taken from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NameFromView {
    /// The end that was named.
    pub of: String,
    /// The address that carries the label.
    pub address: String,
    pub label: LabelView,
}

/// A label a trace shows, with the label data's whole record of it (ADR-0083).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceLabelView {
    pub address: String,
    pub label: LabelView,
}

/// The dates a label's source lists an address (a sanctions list's designation date, as the
/// pack records it).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListingView {
    pub address: String,
    pub entity: String,
    /// The pack the label comes from.
    pub pack: String,
    pub listed_from: Option<String>,
    pub listed_to: Option<String>,
}

/// What a trace was made with, so it can be checked and repeated: the app, the data source,
/// how far the chain had got, and exactly which label data was used (TRACING.md §1).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceData {
    pub app_version: String,
    /// The commit that build was compiled from, short. `None`: not known, or a trace made
    /// before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    pub chain: Chain,
    /// The traced chain's data source (with its fallbacks).
    pub source: String,
    /// The chain tip when the trace finished: nothing the trace read is in a later block.
    /// `None`: the source did not say.
    pub tip_height: Option<u64>,
    /// Data came through the local cache (confirmed data is kept; spend status and address
    /// activity can be up to the cache's lifetime older than the trace).
    pub cached: bool,
    pub labels: LabelDataView,
    /// The trace was run as the chain stood at this block: later transactions were ignored
    /// (address activity counts and contract checks are still today's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_height: Option<u64>,
    /// The facts this trace read are kept under this id for "Verify facts" (ADR-0016), for
    /// this run of the app; a trace saved in a case keeps them in the case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// Every request this trace sent while it ran (ADR-0060): when, to which host, and the
    /// SHA-256 of the answer. Never an address of a request (a key can sit in one). Data
    /// answered from the local cache sent no request and is not listed. `None`: a trace made
    /// before ChainTrail kept the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requests: Option<ct_providers::RequestList>,
}

/// Check every fact a trace read against independent sources (ADR-0015/0016): a trace of
/// this app run (`evidence`, from its record), or a trace saved in a case (`case` + `trace`).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct VerifyRequest {
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub case: Option<String>,
    #[serde(default)]
    pub trace: Option<String>,
    /// `answer`: only the facts the trace's answer rests on (ADR-0093). Absent: every fact.
    #[serde(default)]
    pub scope: ct_verify::CheckScope,
}

/// How long a check of a trace's facts takes, said before it starts (ADR-0093): from the work
/// its facts need, no request sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckPlanView {
    /// Every fact the trace read.
    pub all: CheckBand,
    /// Only the facts its answer rests on. `None` where that is not much less work, or the
    /// trace's result is not held.
    pub answer: Option<CheckBand>,
    /// Only the payment and the address paid: where even the shortest of the two above may take
    /// minutes (a busy wallet on the way), and this is much less.
    pub payment: Option<CheckBand>,
    /// Every fact, with the free keys that raise the chain's limits (Tron's two): only where
    /// they are not both set and the check would take less than half as long with them.
    pub with_keys: Option<CheckBand>,
}

/// A time in seconds, from a quick to a slow run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CheckBand {
    pub low: u64,
    pub high: u64,
}

/// Progress of a running trace or facts check, as both shells send it: the desktop app in its
/// `trace_progress` events, `chaintrail serve` as the answer of its `trace_progress` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TraceProgress {
    /// Desktop events: the trace they belong to (a page may have started a newer one). The
    /// HTTP answer has none: the page asked by id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Bitcoin: transactions examined; account chains: address histories read (the one being
    /// read counts); a facts check: facts checked.
    pub txs_examined: u32,
    pub pending: usize,
    pub leads: usize,
    /// "Verify facts" only: the kind of fact checked now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checking: Option<ct_trace::CheckStep>,
    /// Account traces: what is being read now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading: Option<ct_trace::Reading>,
    /// "Verify facts" only: the time left in seconds, from the work done and the work left
    /// (ADR-0093); the last such time while the check waits for a source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds_left: Option<u64>,
    /// "Verify facts" only: how much of the work is done, 0 to 99.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percent: Option<u8>,
    /// The source a trace or a check waits for, when it has not answered for a while.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting: Option<ct_trace::Waiting>,
    /// Bitcoin traces only: the most transactions still to read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_read: Option<ct_trace::StillToRead>,
    /// Account traces only: the wallets reached so far, and how many of them are done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallets: Option<ct_trace::WalletsDone>,
}

impl TraceProgress {
    pub fn new(id: Option<String>, p: &ct_trace::Progress) -> Self {
        TraceProgress {
            id,
            txs_examined: p.txs_examined,
            pending: p.pending,
            leads: p.leads,
            checking: p.checking,
            reading: p.reading.clone(),
            seconds_left: p.seconds_left,
            percent: p.percent,
            waiting: p.waiting.clone(),
            to_read: p.to_read,
            wallets: p.wallets,
        }
    }
}

/// The facts kept for a trace, as the text of its evidence file (ADR-0060). `None`: none are
/// kept (a trace saved before ChainTrail kept them, or of an earlier run of the app).
#[derive(Debug, Clone, Serialize)]
pub struct EvidenceTextView {
    pub text: Option<String>,
}

/// Ask for the answers as received that name these transactions, of a trace of this run
/// (ADR-0072): the evidence bundle's "Include the answers as received".
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TraceAnswersRequest {
    /// The trace's evidence id ([`TraceData::evidence`]).
    pub evidence: String,
    /// Transaction ids (with or without `0x`; any case).
    #[serde(default)]
    pub txs: Vec<String>,
}

/// The answers held for a trace that name the transactions asked for (ADR-0072).
#[derive(Debug, Clone, Default, Serialize)]
pub struct TraceAnswersView {
    /// The trace's answers are held. `false`: a trace of an earlier run, from a case file, or
    /// older than the newest four of this run; none are written anywhere.
    pub held: bool,
    pub answers: Vec<AnswerView>,
    /// Answers the trace read but did not keep: too large, or past the limit in all.
    pub not_kept: u64,
    /// Answers not kept because they held a key, or answered a key's token request.
    pub withheld: u64,
}

/// One answer as received.
#[derive(Debug, Clone, Serialize)]
pub struct AnswerView {
    /// SHA-256 of the bytes, lowercase hex: the hash the request list holds for it.
    pub sha256: String,
    /// The host that sent it.
    pub host: String,
    /// The bytes, base64 (RFC 4648).
    pub base64: String,
    /// The transactions asked for that the answer names (lowercase hex, no `0x`).
    pub names: Vec<String>,
}

/// Send one SHA-256 digest to the public OpenTimestamps calendars (ADR-0072), only on the
/// user's press.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TimestampRequest {
    /// 64 hex digits: a hash of the bundle's fingerprint with a random value, never the
    /// fingerprint itself.
    pub digest: String,
}

/// What each calendar answered.
#[derive(Debug, Clone, Default, Serialize)]
pub struct TimestampView {
    pub calendars: Vec<CalendarAnswerView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarAnswerView {
    /// The calendar's address, as the `.ots` file names it.
    pub calendar: String,
    /// The answer's bytes, base64: a timestamp of the digest sent, still to be read by the UI.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// Why there is no answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// When the answer came (Unix seconds).
    pub at: u64,
}

/// The outcome of a verification (as `ct_verify` gives it).
pub type VerificationView = ct_verify::Verification;

/// The settings as the app shows them: never the key itself.
#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
    pub alchemy_key_set: bool,
    /// Its last two characters, to tell keys apart.
    pub alchemy_key_end: Option<String>,
    /// After a change: what Alchemy said when the key was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alchemy_check: Option<String>,
    pub infura_key_set: bool,
    pub infura_key_end: Option<String>,
    /// After a change: what Infura said when the key was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub infura_check: Option<String>,
    pub trongrid_key_set: bool,
    pub trongrid_key_end: Option<String>,
    /// After a change: what TronGrid said when the key was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trongrid_check: Option<String>,
    pub fastnear_key_set: bool,
    pub fastnear_key_end: Option<String>,
    /// After a change: what FastNEAR said when the key was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fastnear_check: Option<String>,
    pub blockscout_key_set: bool,
    pub blockscout_key_end: Option<String>,
    /// After a change: what Blockscout said when the key was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blockscout_check: Option<String>,
    /// The proxy saved in Settings, its password hidden (applies when the app starts).
    #[serde(default)]
    pub proxy: Option<String>,
    /// The proxy this run uses, its password hidden (`None`: direct connections, unless
    /// `proxy_unusable`).
    #[serde(default)]
    pub proxy_in_use: Option<String>,
    /// The proxy saved in Settings could not be read or used at start: this run sends nothing
    /// (never direct connections instead).
    #[serde(default)]
    pub proxy_unusable: bool,
    /// A proxy was set or changed since the start: it applies at the next start, and until
    /// then this run sends nothing (never around the proxy asked for).
    #[serde(default)]
    pub proxy_pending: bool,
    /// The settings file is there and cannot be read: the folder it is in. No setting can be saved
    /// until it is set aside or repaired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged_in: Option<String>,
    /// What this system calls its keychain (ADR-0172), as it reads inside a sentence.
    pub keychain_name: String,
    /// The saved keys are in the keychain, or go there when saved; `false`: in the settings
    /// file, as plain text.
    pub keys_in_keychain: bool,
    /// Keys are in the keychain and cannot be read now: why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keychain_problem: Option<String>,
    /// After setting such a file aside: the name it has now, in the same folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<String>,
}

/// Save (or, empty, remove) the proxy every request goes through.
#[derive(Debug, Clone, Deserialize)]
pub struct SetProxyRequest {
    pub proxy: String,
}

/// What "Forget my data" removed.
#[derive(Debug, Clone, Serialize)]
pub struct ForgetView {
    /// Cached rows deleted (`None`: this run has no cache).
    pub cache_rows: Option<u64>,
    /// Whether the log file was emptied (`false`: this run writes no log file).
    pub log_cleared: bool,
    /// Case files are kept: how many there are, and the folder they are in.
    pub cases_kept: usize,
    pub cases_folder: Option<String>,
}

/// Save (or, empty, remove) the Infura key.
#[derive(Debug, Clone, Deserialize)]
pub struct SetInfuraKeyRequest {
    pub key: String,
}

/// Save (or, empty, remove) the Alchemy key.
#[derive(Debug, Clone, Deserialize)]
pub struct SetAlchemyKeyRequest {
    pub key: String,
}

/// Save (or, empty, remove) the TronGrid key.
#[derive(Debug, Clone, Deserialize)]
pub struct SetTronKeyRequest {
    pub key: String,
}

/// Save (or, empty, remove) the FastNEAR key (ADR-0125).
#[derive(Debug, Clone, Deserialize)]
pub struct SetFastNearKeyRequest {
    pub key: String,
}

/// Save (or, empty, remove) the Blockscout key (ADR-0193).
#[derive(Debug, Clone, Deserialize)]
pub struct SetBlockscoutKeyRequest {
    pub key: String,
}

/// The label data in use: one digest for all of it and each pack's own.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelDataView {
    /// SHA3-256 over every pack's id and digest (`ct_labels::LabelIndex::digest`).
    pub digest: String,
    pub labelled_addresses: usize,
    pub packs: Vec<PackRef>,
    /// The fetched label file the packs marked "label file" come from (ADR-0130); `None`: the
    /// labels built into the version that made the trace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_file: Option<LabelFileRef>,
}

/// Which fetched label file a trace used: enough to find each pack's text again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelFileRef {
    /// When its labels are of, in Unix seconds.
    pub labels_of: u64,
    /// The commit of the project whose `data/labels` holds its packs.
    pub commit: String,
    /// The packs corrected since, and the commit that holds those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corrected: Option<CorrectedPacks>,
}

/// Packs of a label file taken from a later commit than the others, because a label in them was
/// found wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorrectedPacks {
    pub commit: String,
    /// The packs' ids.
    pub packs: Vec<String>,
}

/// One label pack as used by a trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackRef {
    pub id: String,
    pub title: String,
    pub as_of: Option<String>,
    pub labels: usize,
    /// "built-in", "label file" (fetched since, ADR-0130), "user" (the user's labels folder) or
    /// "extra" (a folder given at start).
    pub origin: String,
    /// The pack's file name (never its folder: case files and reports may be shared); for a
    /// built-in pack, its file in `data/labels`.
    pub file: Option<String>,
    /// SHA3-256 of the pack file.
    pub digest: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LabelLookupRequest {
    pub address: String,
    /// The chain the address is on. Needed for a rollup: one hex address is another party's
    /// on another EVM chain, and without it a `0x` address is read as Ethereum's.
    #[serde(default)]
    pub chain: Option<Chain>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackView {
    pub id: String,
    pub title: String,
    pub source: String,
    pub licence: String,
    pub as_of: Option<String>,
    pub labels: usize,
    /// Contract codes the pack lists (ADR-0127), each naming every contract that holds it.
    pub codes: usize,
    /// Company keys the pack lists (ADR-0132), each naming every address that holds it.
    pub keys: usize,
    /// Wallets the pack lists as paying a company's deposit addresses' fees (ADR-0150).
    pub lenders: usize,
    /// Addresses the pack says a wallet's change comes back to (ADR-0149); it names none.
    pub changes: usize,
    pub origin: String,
    pub category: EntityCategory,
    pub confidence: Confidence,
    /// SHA3-256 of the pack file.
    pub digest: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddLabelRequest {
    pub address: String,
    /// The chain the label is for. A `0x` address is used on Ethereum and each rollup, often by
    /// different parties: the Labels page always sends it; without it a `0x` address is
    /// Ethereum's, as before.
    #[serde(default)]
    pub chain: Option<Chain>,
    pub entity: String,
    pub category: EntityCategory,
    pub confidence: Confidence,
    pub note: Option<String>,
    pub source: Option<String>,
}

/// One of the user's own labels to remove: the address, its chain (as for [`AddLabelRequest`])
/// and the name the label gives it. Only the user's own pack is changed.
#[derive(Debug, Clone, Deserialize)]
pub struct RemoveLabelRequest {
    pub address: String,
    #[serde(default)]
    pub chain: Option<Chain>,
    pub entity: String,
}

/// "My own exchange withdrawal" (ADR-0050): the transaction, the address it arrived at and the
/// exchange the user withdrew from. With `save`, the wallets found become the user's labels.
#[derive(Debug, Clone, Deserialize)]
pub struct WithdrawalSeedRequest {
    pub chain: Chain,
    pub hash: String,
    /// The user's own address the withdrawal arrived at.
    pub to: String,
    pub exchange: String,
    #[serde(default)]
    pub save: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WithdrawalSeedView {
    pub chain: Chain,
    pub hash: String,
    /// Day of the transaction (UTC), when confirmed.
    pub day: Option<String>,
    pub exchange: String,
    pub to: String,
    pub wallets: Vec<SeedWalletView>,
    /// How many labels this call wrote (0 without `save`).
    pub saved: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SeedWalletView {
    pub address: String,
    /// `new`: no label yet (written with `save`); `known`: already labelled as this exchange;
    /// `conflict`: a label names someone else, so nothing is written for it.
    pub status: String,
    /// The labels the address already has.
    pub labels: Vec<LabelView>,
    /// The note the new label carries.
    pub note: String,
}

/// New labels between versions (ADR-0130): what is in use, and when the app looks for more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LabelUpdateView {
    /// This build can check a label file (it holds a public key); `false`: it asks for none.
    pub available: bool,
    /// The switch in Settings: look once a week without being asked.
    pub automatic: bool,
    /// Whether this program looks by itself while the switch is on: the desktop app does,
    /// `chaintrail serve` never.
    pub by_itself: bool,
    /// When the labels in use are of, in Unix seconds; `None`: this build does not know its own.
    pub labels_of: Option<u64>,
    /// The label file in use; `None`: the labels built into this version.
    pub in_use: Option<LabelFileView>,
    /// It is looking now.
    pub looking: bool,
    /// The last time it looked, and what came of it.
    pub last_look: Option<LabelLookView>,
    /// When it looks next by itself, in Unix seconds (now or earlier: at the next chance);
    /// `None`: it does not.
    pub next_look: Option<u64>,
    /// Nothing was fetched yet and the person has not decided anything: the start page says what
    /// the app is going to do by itself.
    pub to_say: bool,
    /// A version of ChainTrail newer than this one, when the last look found one named.
    pub newer_version: Option<NewerVersionView>,
}

/// The fetched label file in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LabelFileView {
    /// When it was made, in Unix seconds.
    pub edition: u64,
    /// When its labels are of, in Unix seconds.
    pub labels_of: u64,
    /// The commit its packs can be compared with.
    pub commit: String,
    pub packs: usize,
    /// Packs of it that differ from the ones built into this version.
    pub changed: usize,
    /// Packs of it this version could not use as they stand: the built-in ones stay in use.
    pub kept_built_in: usize,
}

/// One look for new labels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelLookView {
    /// When, in Unix seconds.
    pub at: u64,
    pub outcome: LabelLookOutcome,
    /// Why, where it failed.
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelLookOutcome {
    /// New labels were fetched and are in use.
    New,
    /// The labels in use are the newest there are.
    NoNewer,
    /// It could not be read, or did not pass its checks; the labels in use stay.
    Failed,
    /// Newer labels are written in a way only a newer version of ChainTrail reads.
    NeedsNewerVersion,
}

/// The newest published version of ChainTrail, as the label file names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewerVersionView {
    pub version: String,
    /// The day it was published (`YYYY-MM-DD`), when the file says.
    pub published: Option<String>,
    /// The releases page.
    pub page: String,
}

/// Turn the weekly look for new labels on or off (Settings, or the start page's line).
#[derive(Debug, Clone, Deserialize)]
pub struct SetLabelUpdatesRequest {
    pub automatic: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfacUpdateView {
    pub as_of: Option<String>,
    pub addresses: usize,
    pub entries: usize,
    pub unsupported: BTreeMap<String, usize>,
    pub reassigned: Vec<String>,
    pub invalid: Vec<String>,
    pub path: String,
}

// ---- Ethereum and Tron (account chains, ADR-0012) -------------------------------------------
//
// Amounts are base units of their asset as decimal strings (wei do not fit a JavaScript
// number); every asset says its symbol and decimals.

/// An asset as the UI shows it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetView {
    pub symbol: String,
    pub decimals: u8,
    /// Token contract; `None` for the native coin.
    pub contract: Option<String>,
}

impl From<&ct_core::Asset> for AssetView {
    fn from(a: &ct_core::Asset) -> Self {
        AssetView {
            symbol: a.symbol.clone(),
            decimals: a.decimals,
            contract: a.contract.as_ref().map(ToString::to_string),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountTxRequest {
    pub chain: Chain,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferView {
    /// Position in the transaction.
    pub index: u32,
    pub kind: ct_core::TransferKind,
    pub from: String,
    pub to: String,
    pub from_label: Option<LabelView>,
    pub to_label: Option<LabelView>,
    pub asset: AssetView,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountTxView {
    pub chain: Chain,
    pub hash: String,
    pub block: Option<ct_core::BlockRef>,
    pub success: bool,
    pub from: String,
    pub to: Option<String>,
    pub from_label: Option<LabelView>,
    pub to_label: Option<LabelView>,
    /// Fee in the native coin's base units.
    #[serde(with = "ct_trace::account::report::units")]
    pub fee: u128,
    pub fee_asset: AssetView,
    /// The selector or the name the source gave.
    pub method: Option<String>,
    /// The method decoded (Ethereum, ADR-0024): a fact only when `basis` is `verified_abi`.
    pub method_name: Option<MethodNameView>,
    pub transfers: Vec<TransferView>,
    /// The source lists no ether moved by contracts on this chain (ADR-0026): `transfers`
    /// lacks internal ones.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub internal_unlisted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MethodNameView {
    pub selector: String,
    /// The function's name, e.g. `transfer`.
    pub name: String,
    /// Its full signature, e.g. `transfer(address,uint256)`.
    pub signature: String,
    pub basis: ct_core::MethodBasis,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTraceRequest {
    pub chain: Chain,
    pub hash: String,
    /// The recipient whose funds are followed (forward) or traced back (backward).
    pub to: String,
    /// Token contract; `None` or empty for the native coin.
    #[serde(default)]
    pub token: Option<String>,
    /// More starts of the same trace, in the same asset (ADR-0095).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more: Vec<AccountTraceStart>,
    pub direction: ct_trace::Direction,
    #[serde(default)]
    pub max_hops: Option<u32>,
    /// Most addresses whose history is read.
    #[serde(default)]
    pub max_addresses: Option<u32>,
    /// Most movements read of one address's history.
    #[serde(default)]
    pub max_history: Option<u32>,
    /// Minimum branch in base units of the seed asset (decimal string).
    #[serde(default)]
    pub min_units: Option<String>,
    #[serde(default)]
    pub rule: Option<ct_trace::account::AllocationRule>,
    #[serde(default)]
    pub check_addresses: Option<bool>,
    /// Continue an earlier trace: follow only this much (base units, decimal string).
    #[serde(default)]
    pub share_units: Option<String>,
    #[serde(default)]
    pub mixed_in: Option<String>,
    #[serde(default)]
    pub continued_from: Option<String>,
    /// Trace as the chain stood at this block (a saved trace re-run at its recorded tip):
    /// later movements are ignored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub as_of_height: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountTraceView {
    pub report: ct_trace::account::AccountTraceReport,
    pub graph: ct_trace::account::AccountGraphView,
    pub generated_at: u64,
    #[serde(default)]
    pub data: Option<TraceData>,
    /// The address the trace starts at looks like another address its payer dealt with
    /// earlier (ADR-0059). `None`: no such pair among the movements read, or they could not
    /// be read; it never means the address was shown not to be a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookalike: Option<LookalikeView>,
    /// The address a forward trace starts at has a busy wallet's activity (ADR-0066): said
    /// beside the trace, it changes no lead. `None`: not busy by the trace's own rule, a
    /// contract, a backward trace, or the address was not checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy_start: Option<BusyStartView>,
    /// As [`TraceView::label_notes`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_notes: Option<LabelNotesView>,
    /// Busy ends no label names whose own first payments went to wallets one exchange lists
    /// as its own (ADR-0100): said beside the trace, they change no lead. Empty: none found
    /// among the ends looked at, or not looked for (another chain, a backward trace).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pays_into: Vec<PaysIntoView>,
    /// Ends no label names whose fees are paid by a wallet that serves one company's addresses
    /// only (Tron, ADR-0150): said beside the trace, they change no lead. Empty: none found among
    /// the ends looked at, or not looked for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fee_payer: Vec<FeePayerView>,
    /// Who got the other coin of the swaps the trace ends at (TRACING.md §4.3): facts of the
    /// transactions it read, said beside it. Empty: no such swap, or no one address.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swap_payees: Vec<SwapPayeeView>,
    /// As [`TraceView::swaps`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<SwapView>,
    /// As [`TraceView::payout_matches`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payout_matches: Vec<PayoutMatchView>,
    /// As [`TraceView::start_payers`], only for a start several addresses paid: otherwise the
    /// report's own sender is the one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_payers: Vec<StartPayersView>,
}

/// An address that swaps of a forward trace paid the other coin to, instead of the address that
/// gave the first one: read from the swaps' own transactions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapPayeeView {
    /// The contract the traced coins went into.
    pub contract: String,
    /// Who got the other coin, and the name the label data gives it.
    pub address: String,
    pub name: Option<String>,
    pub asset: AssetView,
    /// All it got in these swaps, whole transfers (base units of `asset`).
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
    pub paid: Vec<SwapPaidView>,
    /// The part of the traced money these swaps took in; other payments into the same end may
    /// have paid nobody else.
    #[serde(default, with = "ct_trace::account::report::units")]
    pub stands_for: u128,
    /// Indexes into the report's leads.
    pub leads: Vec<u32>,
}

/// One swap of [`SwapPayeeView`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapPaidView {
    pub tx_hash: String,
    pub time: Option<u64>,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
    /// The part of `amount` that stands for the traced share of what was swapped.
    #[serde(with = "ct_trace::account::report::units")]
    pub share: u128,
}

/// A payment of a forward trace into a service that swaps coins across chains, and what it paid
/// out for it: THORChain (ADR-0104), NEAR Intents (ADR-0125), Bridgers (ADR-0147) or Relay
/// (ADR-0180). Said beside
/// the trace: it changes no lead, no amount and no end.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapView {
    /// The service's name.
    pub service: String,
    /// A backward trace came to a payment the service made (Bridgers): `address` is the wallet it
    /// was paid from, `deposit_tx` that payment, and what `record` lists is the payment in on the
    /// other chain it was made for (`SwapOutView::recipient`: the address that paid in).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back: bool,
    /// The leads the payment ended in: at the address paid, or at the service's own wallet that
    /// gathered it from there.
    pub leads: Vec<u32>,
    /// The address paid on the trace's chain (THORChain: a vault of the network, or its router;
    /// NEAR Intents: the address made for the payment).
    pub address: String,
    pub deposit_tx: String,
    /// The coin paid in still lies unspent at that address, on Bitcoin, and the bridge that
    /// carries it for the service holds it (NEAR Intents).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unspent: bool,
    /// What was paid in: the whole payment and the traced part of it, base units of `asset`.
    pub asset: AssetView,
    pub amount: String,
    pub traced: String,
    /// What the service's own record says of the payment.
    pub record: SwapStatus,
}

/// What the service's own record says of the payment: for THORChain the network's, read from
/// one of its nodes; for NEAR Intents the NEAR ledger's, on which it keeps its balances; for
/// Bridgers the Bitcoin payment's own note (always `Recorded`, the note as `memo`), or on Tron the order the
/// payment wrote into the ledger (`memo`: the coin it asks for; an amount is the least it asks for);
/// for Relay the number the payment carries (`memo`), with nothing on what is to be paid out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SwapStatus {
    /// The payment is recorded. `memo`: the instruction it carried, as the network read it
    /// (THORChain). `pending`: the record says something is still to be done. `inside`:
    /// accounts within the service that got a part of it and gave nothing for it, where it is
    /// not followed. `tx`: the ledger's transaction that records the payment, to look it up by.
    Recorded {
        memo: String,
        pending: bool,
        outs: Vec<SwapOutView>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        inside: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tx: Option<String>,
    },
    /// The payment was credited to an account that held other money too, or that makes more
    /// payments than are read: which payment out is this one's is not known.
    Mixed { account: String, tx: String },
    /// The payment went to the service, by its labels or its bridge, and its record does not
    /// show it.
    NoRecord,
    /// The record could not be read.
    NotRead { reason: String },
    /// No record can be read: `out` is what the payer's own address got on another chain, a fact there. That it
    /// is this payment's is `claim`, an inference (ADR-0184); `percent`: its chance, rounded down.
    OwnAddress {
        percent: u8,
        out: Box<SwapOutView>,
        claim: Box<ct_core::Claim>,
    },
}

/// One payment out, as the service's record states it, and what the chain it names shows.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapOutView {
    /// The chain paid out on, where this app reads it.
    pub chain: Option<Chain>,
    pub chain_name: String,
    /// Empty where the record states the address in a form this app does not know.
    pub recipient: String,
    /// The paying transaction there; `None` for a payment on the service's own ledger, and
    /// where neither the record nor the chain shows which one it is.
    pub tx: Option<String>,
    /// The payment was given back to the address that sent it instead of being swapped.
    pub refund: bool,
    /// The coin and amount as the record states them; the amount is empty where it states none (a
    /// payment into Bridgers).
    pub symbol: String,
    pub recorded: String,
    /// The decimals `recorded` is written with: 8 at THORChain whatever the coin, the coin's own
    /// at NEAR Intents; `None` where they are not known.
    #[serde(default = "thor_decimals")]
    pub decimals: Option<u8>,
    /// The ledger's transaction that records the payment out, to look it up by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_tx: Option<String>,
    /// What the chain paid out on shows.
    pub shown: SwapSeen,
}

fn thor_decimals() -> Option<u8> {
    Some(ct_core::THOR_DECIMALS)
}

/// What this app's own reader of the chain paid out on shows for a payment out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "seen", rename_all = "snake_case")]
pub enum SwapSeen {
    /// A transaction there pays the recipient: a fact of that chain. `amount` in that chain's
    /// base units of `asset`; `traced`: the part that stands for the traced part of the payment
    /// in. `names_deposit`: whether the paying transaction's own memo names the payment it
    /// answers (`None`: not read on this chain). `matched`: how the transaction was found where
    /// the record does not name it; without it the record names it.
    Paid {
        asset: AssetView,
        amount: String,
        traced: String,
        time: Option<u64>,
        confirmed: bool,
        names_deposit: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        matched: Option<SwapMatch>,
    },
    /// Not read: a chain this app does not read, a missing key, a failed request, or a
    /// transaction the chain does not show yet.
    NotRead { reason: String },
    /// The chain was read, and which payment there is this one's is not known.
    Unclear { reason: String },
    /// The transaction is there and does not show what the record says.
    Differs { reason: String },
}

/// A payment of a forward trace into a swap service that joins no two payments on any ledger
/// (FixedFloat, SideShift), and which of its payments out was possibly made for it (ADR-0134).
/// Said beside the trace: it changes no lead, no amount and no end.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayoutMatchView {
    /// The service's name.
    pub service: String,
    /// The leads the payment into the service ends at.
    pub leads: Vec<u32>,
    /// The address the service gave its customer, the payment into it and its time (Unix
    /// seconds).
    pub address: String,
    pub deposit_tx: String,
    pub time: u64,
    /// What was paid in: the whole payment and the traced part of it, base units of `asset`.
    pub asset: AssetView,
    pub amount: String,
    pub traced: String,
    pub found: PayoutFound,
    /// Why the service's own list of swaps did not say what was paid out, where it was asked
    /// (ADR-0143): `found` then rests on amount and time alone. Missing: it said so, or was not
    /// asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_silent: Option<ListSilent>,
}

/// Why SideShift's saved list of swaps does not tell what was paid out for a payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListSilent {
    /// More than one swap of exactly that amount around that time.
    Several,
    /// No swap of exactly that amount, though none is missing for that time.
    Absent,
    /// The list was not saved without a gap at that time.
    Hole,
    /// The saved list could not be read.
    NotRead,
}

/// What the service's payments out say about a payment into it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PayoutFound {
    /// One stands out. That it was made is a fact of its chain; that it was made for this
    /// payment is `claim`, an inference. `traced`: the part that stands for the traced part of
    /// the payment in. `after`: seconds after the payment in (a few below 0 where the clocks of
    /// two chains disagree). `percent`: the chance, rounded down.
    Named {
        chain: Chain,
        tx: String,
        recipient: String,
        asset: AssetView,
        amount: String,
        traced: String,
        time: u64,
        after: i64,
        percent: u8,
        claim: Box<ct_core::Claim>,
    },
    /// The service's own public list of swaps has one of exactly this amount at that time
    /// (ADR-0143). What the list says is the service's statement; that the row is this
    /// payment's is `claim`, an inference. `coin`, `network` and `amount` (whole coins) are what
    /// was paid out, in the list's words; `created`: when the swap was ordered.
    Listed {
        coin: String,
        network: String,
        amount: String,
        created: u64,
        /// Base units the amount paid in lies above the payment, by the list: on Tron a unit or
        /// two that lay at the address before. Missing: it is exactly the payment.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        over: Option<String>,
        paid: ListedPaid,
        claim: Box<ct_core::Claim>,
    },
    /// None fits well enough to be named, or the payment was too small to look.
    Nothing,
    /// A coin only the service's list could tell about, and the list does not
    /// (`PayoutMatchView::list_silent` says why).
    NotListed,
    /// Made too short a time ago: the service may still pay. `from`: when to look (Unix
    /// seconds).
    TooSoon { from: u64 },
    /// None was named, and a chain it may have been paid on could not be read.
    NotRead { reason: String },
}

/// The payment out that a row of the service's list speaks of.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "seen", rename_all = "snake_case")]
pub enum ListedPaid {
    /// The one payment of exactly the listed amount from the service's wallet in the hours
    /// after, a fact of its chain. The fields are those of [`PayoutFound::Named`].
    Found {
        chain: Chain,
        tx: String,
        recipient: String,
        asset: AssetView,
        amount: String,
        traced: String,
        time: u64,
        after: i64,
    },
    /// This many payments of exactly that amount (0: none).
    Unclear { chain: Chain, payments: u32 },
    /// Not looked for: a chain or coin this app does not read, or one the service pays from no
    /// wallet known here.
    NotLookedFor,
    /// The chain could not be read.
    NotRead { reason: String },
}

/// How a payment out was found that the record states without its transaction (Bridgers; NEAR
/// Intents, except on Bitcoin). For NEAR Intents: the first payment of the service's published wallet to that address in
/// that coin that fits the amount stated, with no later one as near to it. An inference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapMatch {
    /// The service's wallet that paid.
    pub payer: String,
    /// Seconds between the record's withdrawal and the payment (Bridgers: between the
    /// payment's block and the payment on the other chain).
    pub seconds: u64,
    /// The payment on the other chain came first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub before: bool,
    /// Backward: the address of the service that was paid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee: Option<String>,
}

/// A Bitcoin address that is likely a vault of THORChain, or of a network built like it, by the notes in
/// its own payments (ADR-0148, TRACING.md §3.8): an inference, never a label.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapVaultView {
    pub address: String,
    /// "Likely THORChain (bridge): vault".
    pub title: String,
    /// The network, where its payments say which.
    pub network: Option<String>,
    pub claim: ct_core::Claim,
    /// The trace's leads at it (indexes into the report's leads); none on an address page.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leads: Vec<u32>,
}

/// A busy wallet a forward trace ended at whose first payments out went to wallets one
/// exchange lists as its own (TRACING.md §4.7, ADR-0100). The payments and counts are facts
/// read from one page of its history and the label data; `claim` is the reading "possibly an
/// address at that exchange", an inference that is never above Low.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaysIntoView {
    /// The busy wallet.
    pub address: String,
    /// The exchange whose listed wallets it paid.
    pub entity: String,
    pub asset: AssetView,
    /// Payments out on the page, and how many went to the exchange's listed wallets.
    pub payments: u32,
    pub payments_to: u32,
    /// Distinct listed wallets paid.
    pub wallets: u32,
    /// Paid out in all, and to the exchange's listed wallets.
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount_to: u128,
    /// Time of the first and the last payment out counted (Unix seconds).
    pub first_time: Option<u64>,
    pub last_time: Option<u64>,
    /// The page read was the newest of the wallet's history (Bitcoin), not the first (Tron).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub newest: bool,
    /// The wallet's history goes on after the page read.
    pub more: bool,
    /// The trace's leads at this wallet (indexes into the report's leads).
    pub leads: Vec<u32>,
    pub claim: ct_core::Claim,
}

/// An end of a forward Tron trace that a wallet lent energy to which lends to the deposit
/// addresses of one company only (TRACING.md §4.13, ADR-0150). The loan and the counts are facts
/// read from the ledger; `claim` is the reading "possibly a deposit address of that company", an
/// inference never surer than the lender's own label.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeePayerView {
    pub address: String,
    /// The company the lender's label names, and what kind it is.
    pub entity: String,
    pub category: ct_core::EntityCategory,
    /// The wallet that lent, and the loan shown ("Verify facts" reads it again).
    pub lender: String,
    pub loan_tx: String,
    pub loan_time: u64,
    /// Loans by that company's lenders on the page read, and the addresses paid USDT there.
    pub loans: u32,
    pub payees: u32,
    /// What the list says of the lender: the periods it was seen in, how many addresses it
    /// served there, its first and last day (Unix seconds), and the list's id.
    pub periods: u32,
    pub served: u64,
    pub first_time: u64,
    pub last_time: u64,
    pub list: String,
    /// The trace's leads at this address (indexes into the report's leads).
    pub leads: Vec<u32>,
    pub claim: ct_core::Claim,
}

/// The start address of a forward account trace, when its activity counts meet the trace's
/// busy-wallet rule (TRACING.md §4 rule 14; ADR-0066). The counts are what the source gave;
/// `claim` is the reading "behaves like a service", an inference.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusyStartView {
    pub address: String,
    pub tx_count: u64,
    pub token_transfer_count: u64,
    /// The source counted only this far: there are at least so many.
    #[serde(default)]
    pub tx_count_at_least: bool,
    #[serde(default)]
    pub token_transfer_count_at_least: bool,
    pub claim: ct_core::Claim,
}

/// Two addresses among one wallet's counterparties that begin and end alike (ADR-0059,
/// TRACING.md §4.6). The shared characters and the movements are facts; `claim` is the
/// reading "possibly address poisoning", an inference that is never above Low.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookalikeView {
    /// The wallet whose movements were compared.
    pub wallet: String,
    /// The address that appears later among the movements read.
    pub address: String,
    /// The address it looks like: the wallet itself or an earlier counterparty.
    pub like: String,
    pub like_is_wallet: bool,
    /// Shared characters after `0x` or `T`.
    pub shared_start: u32,
    pub shared_end: u32,
    /// The first movement between the wallet and `address` among those read.
    pub first_seen: LookalikeSeenView,
    /// The first movement between the wallet and `like`; `None` when `like` is the wallet.
    pub like_first_seen: Option<LookalikeSeenView>,
    /// Transfers from the wallet to `address` among the movements read, and the first.
    pub paid: u32,
    pub first_paid: Option<LookalikeSeenView>,
    pub claim: ct_core::Claim,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookalikeSeenView {
    pub tx_hash: String,
    pub time: u64,
    /// `true`: the wallet received it; `false`: its history shows it leaving the wallet.
    pub incoming: bool,
    pub asset: AssetView,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AccountAddressRequest {
    pub chain: Chain,
    pub address: String,
    /// Continue from an earlier page (`next` of the previous view).
    #[serde(default)]
    pub cursor: Option<String>,
}

/// What a trace's coin was worth when the traced payment was made (ADR-0164).
#[derive(Debug, Clone, Deserialize)]
pub struct WorthRequest {
    pub chain: Chain,
    /// The token's contract; `None`: the chain's own coin.
    #[serde(default)]
    pub contract: Option<String>,
    /// The payment's time, unix seconds.
    pub time: u64,
    /// The hosts the trace was read from: no other one is asked for a bitcoin's price.
    #[serde(default)]
    pub hosts: Vec<String>,
}

/// An estimate to read amounts by; never part of a trace's amounts or facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorthView {
    /// Millionths of a dollar for one whole coin.
    pub usd_micros: u64,
    pub how: WorthHow,
    /// Who the price is from; empty where it is an assumption.
    pub source: String,
}

/// How a price is known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorthHow {
    /// USDT and USDC, counted as one dollar each: not looked up.
    Assumed,
    /// The price of the hour, kept at this time.
    Hour { time: u64 },
    /// Worked out between the weekly prices of these two times.
    Between { from: u64, to: u64 },
    /// What a trading pool on the chain stood at, at the payment's time.
    Pool { time: u64 },
}

/// A wallet to watch, or to watch no more (ADR-0199).
#[derive(Debug, Clone, Deserialize)]
pub struct WatchPlace {
    pub chain: Chain,
    pub address: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct WatchCheckRequest {
    /// Every wallet, also one checked a moment ago.
    #[serde(default)]
    pub now: bool,
}

/// A payment a watched wallet made after it was put on the list.
#[derive(Debug, Clone, Serialize)]
pub struct WatchedMove {
    pub tx_hash: String,
    pub time: u64,
    /// `None` where a Bitcoin payment has several receivers.
    pub to: Option<String>,
    pub to_label: Option<LabelView>,
    pub receivers: u32,
    pub asset: AssetView,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchedView {
    pub chain: Chain,
    pub address: String,
    pub label: Option<LabelView>,
    /// The coins whose payments are read.
    pub coins: Vec<String>,
    pub since: u64,
    /// The last check that got an answer.
    pub checked: Option<u64>,
    /// Why the last check got none.
    pub problem: Option<String>,
    /// It pays out more often than one check reads: payments are missing.
    pub busy: bool,
    /// Payments out since it was put on the list, and how many of them are not seen yet.
    pub moved: u64,
    pub new: u64,
    /// The newest of them, newest first.
    pub moves: Vec<WatchedMove>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchView {
    pub wallets: Vec<WatchedView>,
    /// Payments this check found that no check had found before.
    pub new: u64,
    /// Wallets there can be at most.
    pub most: usize,
}

/// An address on an account chain.
#[derive(Debug, Clone, Deserialize)]
pub struct AccountPlaceRequest {
    pub chain: Chain,
    pub address: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountSummaryView {
    pub is_contract: bool,
    pub contract_name: Option<String>,
    /// Where the name comes from (`sourcify.dev`); `None`: the data source gave it.
    pub contract_name_source: Option<String>,
    pub tx_count: u64,
    pub token_transfer_count: u64,
    /// The counts are lower bounds: the source counted only this far.
    pub tx_count_at_least: bool,
    pub token_transfer_count_at_least: bool,
    /// Native balance in base units.
    #[serde(with = "ct_trace::account::report::units")]
    pub balance: u128,
    pub first_seen: Option<u64>,
    pub last_seen: Option<u64>,
    /// A contract made with the code of a service's deposit contracts (ADR-0127).
    pub deposit_code: Option<DepositCodeView>,
    /// The name a label on another chain's address of the same key gives it (ADR-0133), once a
    /// transaction shows that its own key runs it; `None` too where a label of its own says as much.
    pub by_key: Option<KeyNameView>,
    /// The address the same key has on Tron or Ethereum. Empty for a contract, which has no key.
    pub same_key: Vec<SameKeyView>,
}

/// What an account without a name likely is to the company named for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhoseKind {
    /// A customer's deposit address.
    Deposit,
    /// The company's own wallet.
    Wallet,
    /// One of the two, and which is not known.
    Address,
}

/// Whose an account without a name likely is, by its own payments (ADR-0190, ADR-0197).
#[derive(Debug, Clone, Serialize)]
pub struct WhoseView {
    pub entity: String,
    pub kind: WhoseKind,
    pub category: EntityCategory,
    /// Low is said as "possibly".
    pub confidence: Confidence,
}

/// Whose deposit address a contract likely is, by its code (ADR-0127, TRACING.md §4.1a): an
/// inference from what contracts with the same code were counted doing.
#[derive(Debug, Clone, Serialize)]
pub struct DepositCodeView {
    /// The label of the wallet these contracts pay, which names the service; `None`: no
    /// label does.
    pub label: Option<LabelView>,
    /// How sure the name is: the lower of what was counted and that label.
    pub confidence: Confidence,
    /// The wallet most of them paid.
    pub pays: String,
    /// Contracts with this code when they were counted, and how many were seen paying.
    pub contracts: u64,
    pub paying: u64,
    /// The day they were counted.
    pub as_of: Option<String>,
}

/// One movement of the address, as its activity list shows it.
#[derive(Debug, Clone, Serialize)]
pub struct AddressTransferView {
    pub tx_hash: String,
    pub block_height: u64,
    pub time: u64,
    /// "in", "out" or "self" (the address paid itself) for this address.
    pub direction: String,
    pub counterparty: String,
    pub counterparty_label: Option<LabelView>,
    pub kind: ct_core::TransferKind,
    pub asset: AssetView,
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountAddressView {
    pub chain: Chain,
    pub address: String,
    pub native: AssetView,
    pub labels: Vec<LabelView>,
    /// Most recent movements of every asset, newest first.
    pub transfers: Vec<AddressTransferView>,
    /// Cursor for older movements; `None` when there are no more.
    pub next: Option<String>,
    /// Counterparties on this page that begin and end like the address itself or like an
    /// earlier counterparty on the page (ADR-0059). Only this page is compared.
    pub lookalikes: Vec<LookalikeView>,
}

/// What an address holds now (ADR-0124: asked for on its own, after the page shows).
#[derive(Debug, Clone, Serialize)]
pub struct AccountHoldingsView {
    /// Current token balances. Spam tokens are included: look-alikes of known tokens must be flagged where they are shown.
    pub tokens: Option<Vec<TokenBalanceView>>,
    /// It holds more tokens than `tokens` lists, none of them an official one.
    pub tokens_more: bool,
    /// Why the token balances could not be listed, when they could not.
    pub tokens_error: Option<String>,
    /// Whether the address is on the freeze lists of the official tokens on its chain, read
    /// now (ADR-0051). `None`: the chain keeps none, or they were not read.
    pub freezes: Option<Vec<FreezeView>>,
    /// Why the freeze lists could not be read, when they could not.
    pub freezes_error: Option<String>,
}

/// One issuer's freeze list in an official token contract, as read now (ADR-0051). A fact
/// about the contract: it says nothing about who holds the address.
#[derive(Debug, Clone, Serialize)]
pub struct FreezeView {
    pub asset: AssetView,
    /// "Tether", "Circle".
    pub issuer: String,
    pub listed: bool,
    /// The block the answer is for; `None`: the node's latest state (Tron).
    pub block: Option<u64>,
    /// Unix time it was read.
    pub read_at: u64,
    /// Who answered (the chain's reader).
    pub source: String,
    /// Where it was put on the list (Ethereum and the rollups): a listing, not necessarily
    /// the latest one.
    pub listing: Option<FreezeListingView>,
    /// "agrees", "disagrees" (no answer then), "not_checked".
    pub check: String,
    pub checked_by: Option<String>,
    /// Why it was not checked.
    pub check_note: Option<String>,
    /// Whether the second source confirmed the listing (`None`: not asked or not possible).
    pub listing_checked: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FreezeListingView {
    pub block: u64,
    /// Unix time of the block.
    pub time: Option<i64>,
    pub tx_hash: Option<String>,
}

/// One current token balance.
#[derive(Debug, Clone, Serialize)]
pub struct TokenBalanceView {
    pub asset: AssetView,
    /// Base units (decimal string in JSON).
    #[serde(with = "ct_trace::account::report::units")]
    pub amount: u128,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}
