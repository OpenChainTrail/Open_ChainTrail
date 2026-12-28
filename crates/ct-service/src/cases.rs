//! Case files: an investigation kept on this computer, with the traces saved into it and the
//! investigator's notes (ADR-0013).
//!
//! Each case is a folder in the cases folder (`<app data>/cases/<case id>/`):
//!
//! - `case.json`: title, notes, a summary of every saved trace and the notes on addresses and
//!   transactions. Rewritten atomically, with no copy of the previous version left behind.
//! - `traces/<trace id>.json`: one saved trace exactly as the engine produced it (the request,
//!   the result with its data record, and what was on screen). Written once.
//! - `traces/<trace id>.evidence.json`: the facts that trace read, for "Verify facts"
//!   (ADR-0016), when the app still held them when the trace was saved. Written once.
//!
//! - `traces/<trace id>.check.json`: the latest "Verify facts" of exactly these two files, made
//!   on this computer (`kept_check`). Not part of an export, never taken from an import.
//!
//! - `workspace.json`: where the investigator was in the case (the saved trace last opened and
//!   what was on screen), so the case can be resumed (ADR-0036). UI state only: never read by
//!   the trace engine, not part of an export, and safe to lose.
//!
//! - `activity.jsonl`: the case's activity log, with what each edit replaced (`activity`).
//!
//! `case.json` also holds the findings and bookmarks (ADR-0036, `memory`).
//!
//! - `pictures/<picture id>.png` (or `.jpg`): a snip of a saved trace's view, or a picture the
//!   investigator supplied, listed in `case.json` with its fingerprint (ADR-0075, `pictures`).
//!   Written once; checked against its fingerprint whenever it is read.
//!
//! Every change holds the case's lock file, so two windows (or the app and `chaintrail serve`)
//! never lose each other's changes. An edit of a note says what text it replaces and is
//! refused when that text changed meanwhile ([`ErrorKind::Conflict`]): nothing is overwritten
//! unseen. A saved trace is a record of what was found then; it is never re-run in place.

use std::path::{Path, PathBuf};

use ct_core::{Address, Chain};
use ct_providers::account::normalize_tx_hash;
use ct_providers::bitcoin::normalize_txid;
use ct_trace::Direction;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::error::{ErrorKind, Result, ServiceError, short_reason};
use crate::fsutil::{FileLock, write_atomic, write_atomic_no_backup};
use crate::views::{AccountTraceRequest, AccountTraceView, TraceRequest, TraceView};

mod activity;
mod imported_text;
pub(crate) mod integrity;
pub(crate) mod kept_check;
mod memory;
pub(crate) mod pictures;
mod search;
pub use activity::*;
pub use memory::*;
pub use pictures::*;
pub use search::*;

/// `format` of `case.json`.
pub const CASE_FORMAT: &str = "chaintrail-case";
/// `format` of a saved trace file.
pub const TRACE_FORMAT: &str = "chaintrail-case-trace";
/// `format` of an exported case (one file with the case and all its traces).
pub const EXPORT_FORMAT: &str = "chaintrail-case-export";
/// `format` of `workspace.json`.
pub const WORKSPACE_FORMAT: &str = "chaintrail-case-workspace";
/// Version of saved trace and workspace files. A file with a higher version was written by a
/// newer ChainTrail and is not read (or changed).
pub const FORMAT_VERSION: u32 = 1;
/// Version of `case.json` and of exports: 2 added findings and bookmarks (ADR-0036), 3 the
/// details for a report's first page (`CaseFile::about`, ADR-0068). An older ChainTrail would
/// drop them when it rewrote the case, so it refuses the file instead. A case is written with
/// the lowest version that holds what it has ([`written_version`]): one without those details
/// stays version 2, which the ChainTrail before them still opens. 4 added pictures
/// (`CaseFile::pictures`, ADR-0075), 5 each trace's own details (`CaseTraceEntry::about`,
/// ADR-0068 addendum of 2026-12-22).
pub const CASE_VERSION: u32 = 5;

/// Longest case or trace title (characters).
pub const MAX_TITLE: usize = 200;
/// Longest case notes (characters).
pub const MAX_CASE_NOTES: usize = 200_000;
/// Longest line of the details for a report's first page (characters).
pub const MAX_ABOUT_LINE: usize = 300;
/// Longest "what happened" of those details (characters).
pub const MAX_ABOUT_TEXT: usize = 5_000;
/// Longest note on a saved trace (characters).
pub const MAX_TRACE_NOTE: usize = 50_000;
/// Longest note on an address or transaction (characters).
pub const MAX_ANNOTATION: usize = 10_000;
/// Most traces in one case.
pub const MAX_TRACES: usize = 500;
/// Most notes on addresses and transactions in one case.
pub const MAX_ANNOTATIONS: usize = 20_000;
/// Largest saved screen state (bytes of JSON).
pub const MAX_VIEW_STATE: usize = 256 * 1024;

/// Which trace engine made a saved trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceKind {
    /// `btc_trace`: a [`TraceRequest`] and a [`TraceView`].
    Bitcoin,
    /// `account_trace` (Ethereum, Tron): an [`AccountTraceRequest`] and an [`AccountTraceView`].
    Account,
}

/// `case.json`: the case without its traces' contents. This is also what the UI gets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseFile {
    pub format: String,
    pub version: u32,
    /// Folder name: `YYYY-MM-DD-xxxxxx` (lowercase letters, digits and `-`).
    pub id: String,
    pub title: String,
    pub notes: String,
    pub created_at: u64,
    pub updated_at: u64,
    /// Number of the next saved trace (`t<n>`); numbers are never reused in a case.
    pub next_trace: u32,
    /// In the order they were saved.
    pub traces: Vec<CaseTraceEntry>,
    /// Notes on addresses and transactions, in the order they were first written.
    #[serde(default)]
    pub annotations: Vec<Annotation>,
    /// Number of the next finding (`f<n>`); never reused.
    #[serde(default = "one")]
    pub next_finding: u32,
    /// Structured findings, in the order they were added (ADR-0036).
    #[serde(default)]
    pub findings: Vec<Finding>,
    /// Number of the next bookmark (`b<n>`); never reused.
    #[serde(default = "one")]
    pub next_bookmark: u32,
    #[serde(default)]
    pub bookmarks: Vec<Bookmark>,
    /// The details the person making a report gives for its first page: kept
    /// here only, never sent anywhere; printed as their own words, never as a finding.
    #[serde(default, skip_serializing_if = "CaseAbout::is_empty")]
    pub about: CaseAbout,
    /// Number of the next picture (`p<n>`); never reused.
    #[serde(default = "one")]
    pub next_picture: u32,
    /// Snips of the saved traces' views and pictures the investigator supplied (ADR-0075), in
    /// the order they were kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<CasePicture>,
}

fn one() -> u32 {
    1
}

/// What the person making a report says about it, for its first page (ADR-0068): every field
/// optional, plain text, as they give it. ChainTrail checks none of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaseAbout {
    /// The name of the person the report is for or from (the victim, the complainant).
    #[serde(default)]
    pub name: String,
    /// A case reference.
    #[serde(default)]
    pub reference: String,
    /// Their own address the funds left from, as they give it.
    #[serde(default)]
    pub own_address: String,
    /// What happened, in their words.
    #[serde(default)]
    pub what_happened: String,
}

impl CaseAbout {
    pub fn is_empty(&self) -> bool {
        self.name.trim().is_empty()
            && self.reference.trim().is_empty()
            && self.own_address.trim().is_empty()
            && self.what_happened.trim().is_empty()
    }

    /// Each field checked as plain text of its length, without spaces at its ends.
    fn checked(&self) -> Result<CaseAbout> {
        let line = |what: &str, s: &str| check_text(what, s.trim(), MAX_ABOUT_LINE, false);
        Ok(CaseAbout {
            name: line("name", &self.name)?,
            reference: line("reference", &self.reference)?,
            own_address: line("own address", &self.own_address)?,
            what_happened: check_text(
                "account of what happened",
                self.what_happened.trim(),
                MAX_ABOUT_TEXT,
                true,
            )?,
        })
    }
}

/// The part of those details that is about one payment: kept with the saved trace it belongs to,
/// so another trace's report never prints it. The name and the reference are the case's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceAbout {
    /// Their own address the traced funds left from, as they give it.
    #[serde(default)]
    pub own_address: String,
    /// What happened with this payment, in their words.
    #[serde(default)]
    pub what_happened: String,
}

impl TraceAbout {
    pub fn is_empty(&self) -> bool {
        self.own_address.trim().is_empty() && self.what_happened.trim().is_empty()
    }

    fn checked(&self) -> Result<TraceAbout> {
        let whole = CaseAbout {
            own_address: self.own_address.clone(),
            what_happened: self.what_happened.clone(),
            ..CaseAbout::default()
        }
        .checked()?;
        Ok(whole.split().1)
    }
}

impl CaseAbout {
    /// The case's part (name, reference) and the traced payment's part.
    fn split(self) -> ((String, String), TraceAbout) {
        (
            (self.name, self.reference),
            TraceAbout {
                own_address: self.own_address,
                what_happened: self.what_happened,
            },
        )
    }
}

/// The version a case is written with: the lowest that holds what it has (see [`CASE_VERSION`]).
pub fn written_version(case: &CaseFile) -> u32 {
    if case.traces.iter().any(|t| !t.about.is_empty()) {
        5
    } else if !case.pictures.is_empty() {
        4
    } else if !case.about.is_empty() {
        3
    } else {
        2
    }
}

/// A saved trace as the case lists it: enough to tell traces apart without opening them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseTraceEntry {
    /// `t1`, `t2`, …: the file `traces/<id>.json`.
    pub id: String,
    pub kind: TraceKind,
    pub title: String,
    pub note: String,
    /// When it was saved into the case (the trace itself ran at `generated_at`).
    pub saved_at: u64,
    pub chain: Chain,
    pub direction: Direction,
    /// The report's seed ("txid:vout", "hash → address (USDT)").
    pub seed: String,
    /// Traced amount in base units of `symbol` (a decimal string).
    pub seed_amount: String,
    pub symbol: String,
    pub decimals: u8,
    pub leads: usize,
    pub endpoints: usize,
    /// Stopped early or branches lost to data errors (the trace shows which); a wallet too busy to
    /// read whole is neither.
    pub partial: bool,
    pub generated_at: u64,
    /// From the trace's data record (absent in traces made before it existed).
    pub tip_height: Option<u64>,
    pub label_digest: Option<String>,
    pub app_version: Option<String>,
    /// The trail of earlier traces this one continues ("first > … > previous").
    pub continued_from: Option<String>,
    /// The request that made it (as in the trace file), to run it again from the list.
    pub request: Value,
    /// Came in with an imported case file and has not passed "Verify facts" on this computer
    /// since: what it shows is what the file said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
    /// Came in with an imported case file and its facts have since passed "Verify facts" on
    /// this computer: the facts were checked here, but the result shown (leads, amounts, ends)
    /// is still the file's, never re-made here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported_checked: bool,
    /// What the person making a report said about this payment, for its first page.
    #[serde(default, skip_serializing_if = "TraceAbout::is_empty")]
    pub about: TraceAbout,
}

/// What a note is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationTarget {
    Address,
    Transaction,
}

/// The investigator's note on an address or a transaction. It is their own text, shown as
/// theirs: never a label and never used by the trace engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub chain: Chain,
    pub target: AnnotationTarget,
    /// The address or transaction id, normalised as trace reports write it.
    pub item: String,
    pub note: String,
    pub updated_at: u64,
}

/// `traces/<id>.json`: one saved trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTrace {
    pub format: String,
    pub version: u32,
    pub id: String,
    pub kind: TraceKind,
    pub saved_at: u64,
    /// The request that made it (`btc_trace` or `account_trace`), to run it again.
    pub request: Value,
    /// The result as the engine returned it, with its data record.
    pub view: Value,
    /// What was on screen (selected lead, hidden flows, open groups): the UI's own record.
    #[serde(default)]
    pub view_state: Option<Value>,
}

/// One case in a single file, to move it to another computer or keep it with other records.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseExport {
    pub format: String,
    pub version: u32,
    pub exported_at: u64,
    pub app_version: String,
    pub case: CaseFile,
    pub traces: Vec<SavedTrace>,
    /// The facts each saved trace read, by trace id, as the evidence file's text kept
    /// verbatim (a JSON value would round amounts above 64 bits). Traces saved before they
    /// were kept have none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub evidence: std::collections::BTreeMap<String, String>,
    /// Each picture's file, by picture id, base64 (ADR-0075).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub pictures: std::collections::BTreeMap<String, String>,
}

/// A case as the list of cases shows it.
#[derive(Debug, Clone, Serialize)]
pub struct CaseSummary {
    pub id: String,
    pub title: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub traces: usize,
    pub annotations: usize,
    pub findings: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaseListView {
    /// Most recently changed first.
    pub cases: Vec<CaseSummary>,
    /// Case folders that could not be read (damaged, or written by a newer version): listed
    /// so a case never disappears without a word.
    pub problems: Vec<String>,
    /// Where the cases are kept.
    pub folder: String,
}

// ---- Requests --------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct CaseIdRequest {
    pub id: String,
}

/// A case to export. `without_about`: without what was given for a report's first page (the
/// name, the reference, their own addresses and what happened); notes and findings go along.
#[derive(Debug, Clone, Deserialize)]
pub struct CaseExportRequest {
    pub id: String,
    #[serde(default)]
    pub without_about: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CaseCreateRequest {
    pub title: String,
    #[serde(default)]
    pub notes: Option<String>,
}

/// Change a case's title or notes. `previous_notes`: the notes the editor started from; the
/// change is refused if the stored notes differ (changed in another window).
#[derive(Debug, Clone, Deserialize)]
pub struct CaseUpdateRequest {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub previous_notes: Option<String>,
    /// The details for a report's first page, all of them (empty fields clear them).
    #[serde(default)]
    pub about: Option<CaseAbout>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CaseAddTraceRequest {
    pub id: String,
    pub kind: TraceKind,
    pub request: Value,
    pub view: Value,
    #[serde(default)]
    pub view_state: Option<Value>,
    /// Defaults to "Forward/Backward from <seed>".
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CaseTraceRequest {
    pub id: String,
    pub trace: String,
}

/// Change a saved trace's title, note or screen state (never its result).
#[derive(Debug, Clone, Deserialize)]
pub struct CaseUpdateTraceRequest {
    pub id: String,
    pub trace: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub previous_note: Option<String>,
    #[serde(default)]
    pub view_state: Option<Value>,
    /// The details for the first page of this trace's reports, all of them (empty fields clear
    /// them): the name and the reference are kept for the case, the rest with this trace.
    #[serde(default)]
    pub about: Option<CaseAbout>,
}

/// Write (or, with an empty note, remove) a note on an address or transaction.
#[derive(Debug, Clone, Deserialize)]
pub struct CaseAnnotateRequest {
    pub id: String,
    pub chain: Chain,
    pub target: AnnotationTarget,
    pub item: String,
    pub note: String,
    /// The note the editor started from ("" for a new one); refused if the stored one differs.
    #[serde(default)]
    pub previous: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CaseImportRequest {
    /// The exported case: the file's text as one string (what the app sends), or the file's JSON
    /// itself. Kept as text, never as a generic tree: it is read straight into its typed parts
    /// (ADR-0090).
    pub bundle: Box<RawValue>,
}

/// An exported case as an import reads it: the file's JSON text.
#[derive(Debug, Clone)]
pub struct ImportText(String);

impl ImportText {
    /// The text a request carries: a JSON string holds the file's text, anything else is the
    /// file's JSON itself.
    pub fn from_request(bundle: Box<RawValue>) -> Result<Self> {
        if bundle.get().starts_with('"') {
            let text: String = serde_json::from_str(bundle.get())
                .map_err(|e| ServiceError::invalid(format!("bad request: {}", short_reason(e))))?;
            Ok(ImportText(text))
        } else {
            Ok(ImportText(String::from(Box::<str>::from(bundle))))
        }
    }
}

impl From<String> for ImportText {
    fn from(text: String) -> Self {
        ImportText(text)
    }
}

impl From<&str> for ImportText {
    fn from(text: &str) -> Self {
        ImportText(text.to_string())
    }
}

impl From<Value> for ImportText {
    fn from(v: Value) -> Self {
        ImportText(v.to_string())
    }
}

/// What an import reads first: whether the file says it is a case export, of a version this
/// ChainTrail reads. Every other field is skipped unread.
#[derive(Deserialize)]
struct ImportHead<'a> {
    #[serde(default, borrow)]
    format: Option<std::borrow::Cow<'a, str>>,
    #[serde(default)]
    version: Option<u64>,
}

/// The case's own list of traces as far as an import checks it before reading it: each one's
/// request, still the file's text.
#[derive(Deserialize)]
struct ListedRequests<'a> {
    #[serde(default, borrow)]
    traces: Vec<ListedRequest<'a>>,
}

#[derive(Deserialize)]
struct ListedRequest<'a> {
    #[serde(default, borrow)]
    request: Option<&'a RawValue>,
}

/// An exported case read into its typed parts: each saved trace's request and result stay the
/// file's own text until they are checked one by one, so a large file is never held as a
/// generic tree at once (which took 9 to 19 times the file's size).
#[derive(Deserialize)]
struct ImportBody<'a> {
    exported_at: u64,
    app_version: String,
    /// Read with `listed_requests` before it is read whole.
    #[serde(borrow)]
    case: &'a RawValue,
    #[serde(borrow)]
    traces: Vec<ImportTrace<'a>>,
    #[serde(default)]
    evidence: std::collections::BTreeMap<String, String>,
    #[serde(default, borrow)]
    pictures: std::collections::BTreeMap<String, std::borrow::Cow<'a, str>>,
}

#[derive(Deserialize)]
struct ImportTrace<'a> {
    id: String,
    kind: TraceKind,
    #[serde(borrow)]
    request: &'a RawValue,
    #[serde(borrow)]
    view: &'a RawValue,
    #[serde(default, borrow)]
    view_state: Option<&'a RawValue>,
}

/// A saved trace's file as an import writes it: the fields of [`SavedTrace`], in its order, with
/// the request and the result written as the case file gave them.
#[derive(Serialize)]
struct ImportedTraceFile<'a> {
    format: &'static str,
    version: u32,
    id: String,
    kind: TraceKind,
    saved_at: u64,
    request: &'a RawValue,
    view: &'a RawValue,
    view_state: Option<Value>,
}

/// Where the investigator was in a case: `workspace.json` (ADR-0036). What the UI had on
/// screen, kept so the case can be resumed; never read by the trace engine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CaseWorkspace {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub version: u32,
    /// When it was last written (0: never).
    #[serde(default)]
    pub updated_at: u64,
    /// The saved trace last opened, if it is still in the case.
    #[serde(default)]
    pub last_trace: Option<String>,
    /// What was on screen in that trace (the UI's own record, like a saved trace's).
    #[serde(default)]
    pub view_state: Option<Value>,
}

/// Remember the saved trace open in a case and what is on screen in it.
#[derive(Debug, Clone, Deserialize)]
pub struct CaseWorkspaceRequest {
    pub id: String,
    pub last_trace: String,
    #[serde(default)]
    pub view_state: Option<Value>,
}

/// A saved trace with the case's entry for it.
#[derive(Debug, Clone, Serialize)]
pub struct CaseTraceView {
    pub case_id: String,
    pub case_title: String,
    pub entry: CaseTraceEntry,
    pub request: Value,
    pub view: Value,
    pub view_state: Option<Value>,
}

// ---- The store -------------------------------------------------------------------------

/// The cases folder.
#[derive(Debug, Clone)]
pub struct CaseStore {
    dir: PathBuf,
    /// Tests: the next write of a `case.json` fails (a full disk, a folder gone read-only).
    #[cfg(test)]
    fail_next_write: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Seconds since 1970 (tests set their own clock through the requests' results only).
fn now() -> u64 {
    crate::now_secs()
}

fn conflict(what: &str) -> ServiceError {
    ServiceError::new(
        ErrorKind::Conflict,
        format!(
            "The {what} changed in another window since you opened it, so your change was not saved. Reload to see the other change (copy your text first)."
        ),
    )
}

/// Bounded plain text: no control characters other than tab and line breaks (and none at all
/// in a title). Returned with line breaks as `\n`.
fn check_text(what: &str, s: &str, max: usize, multiline: bool) -> Result<String> {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    if s.chars().count() > max {
        return Err(ServiceError::invalid(format!(
            "The {what} is too long (at most {max} characters)."
        )));
    }
    // A person's own words may need the invisible joiners and marks of their script; no text may
    // reorder what is shown around it (the one check, `ct_core::text`, ADR-0090).
    if let Some(c) = ct_core::text::reordering_char(&s) {
        return Err(ServiceError::invalid(format!(
            "{} Remove it.",
            ct_core::text::refusal(&format!("The {what}"), c)
        )));
    }
    if s.chars()
        .any(|c| c.is_control() && !(multiline && (c == '\n' || c == '\t')))
    {
        return Err(ServiceError::invalid(format!(
            "The {what} contains control characters; remove them."
        )));
    }
    Ok(s)
}

fn check_title(what: &str, s: &str) -> Result<String> {
    let t = check_text(what, s.trim(), MAX_TITLE, false)?;
    if t.is_empty() {
        return Err(ServiceError::invalid(format!("The {what} is empty.")));
    }
    Ok(t)
}

/// Case ids are folder names: refuse anything else (no `..`, no separators).
fn check_case_id(id: &str) -> Result<&str> {
    let ok = !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if ok {
        Ok(id)
    } else {
        Err(ServiceError::invalid(format!("not a case id: {id:?}")))
    }
}

fn check_trace_id(id: &str) -> Result<&str> {
    let ok = id.len() >= 2
        && id.len() <= 10
        && id.starts_with('t')
        && id[1..].bytes().all(|b| b.is_ascii_digit())
        && !id[1..].starts_with('0');
    if ok {
        Ok(id)
    } else {
        Err(ServiceError::invalid(format!(
            "not a saved trace id: {id:?}"
        )))
    }
}

/// The highest number an id (`t12`, `f3`, `b7`) carries: the id checks accept nine digits.
pub(crate) const MAX_ID_NUMBER: u32 = 999_999_999;

/// The number in a checked id like `t12`; 0 for anything else.
pub(crate) fn id_number(id: &str) -> u32 {
    id.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// The next number for a new trace, finding or bookmark, taken from the case's counter: never
/// one an id in `present` already has or is below (a counter a damaged file set too low), and
/// refused past the highest an id can carry instead of wrapping round to numbers in use.
pub(crate) fn take_number<'a>(
    counter: &mut u32,
    present: impl Iterator<Item = &'a str>,
    what: &str,
) -> Result<u32> {
    let highest = present.map(id_number).max().unwrap_or(0);
    let n = (*counter).max(highest.saturating_add(1)).max(1);
    if n > MAX_ID_NUMBER {
        return Err(ServiceError::invalid(format!(
            "This case has used all its {what} numbers; start another case."
        )));
    }
    *counter = n + 1;
    Ok(n)
}

/// A case's counters are at most one past the highest id: anything above is not a counter
/// this app wrote (a damaged or made-up file).
fn counters_in_range(case: &CaseFile) -> bool {
    [
        case.next_trace,
        case.next_finding,
        case.next_bookmark,
        case.next_picture,
    ]
    .iter()
    .all(|n| *n <= MAX_ID_NUMBER + 1)
}

fn not_found(id: &str) -> ServiceError {
    ServiceError::new(
        ErrorKind::NotFound,
        format!("There is no case {id} on this computer (it may have been deleted)."),
    )
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path, format: &str) -> Result<T> {
    let bytes = std::fs::read(path)?;
    let damaged = |e: serde_json::Error| {
        ServiceError::internal(format!(
            "{} is damaged ({})",
            crate::error::short_path(path),
            short_reason(e)
        ))
    };
    let value: Value = serde_json::from_slice(&bytes).map_err(damaged)?;
    check_format(&value, format, &crate::error::short_path(path))?;
    T::deserialize(&value).map_err(damaged)
}

/// What the page says of a saved trace that cannot be opened, with what the user can do.
fn damaged_trace_text(trace: &str, what: &str) -> String {
    format!(
        "The saved trace {trace} cannot be opened: its file is damaged or was changed outside \
         OpenChainTrail ({what}). Run it again from the case page (“Run again with current data”), or \
         remove it there; the rest of the case is not affected."
    )
}

/// The file says what it is, and a version this ChainTrail can read.
fn check_format(value: &Value, format: &str, name: &str) -> Result<()> {
    let f = value.get("format").and_then(Value::as_str);
    let v = value.get("version").and_then(Value::as_u64).unwrap_or(0);
    check_head(f, v, format, name)
}

/// [`check_format`] on what the file says it is (`f`) and its version (`v`).
fn check_head(f: Option<&str>, v: u64, format: &str, name: &str) -> Result<()> {
    if f != Some(format) {
        return Err(ServiceError::invalid(format!(
            "{name} is not an OpenChainTrail {} file",
            match format {
                CASE_FORMAT => "case",
                TRACE_FORMAT => "saved trace",
                WORKSPACE_FORMAT => "case workspace",
                _ => "case export",
            }
        )));
    }
    let max = match format {
        CASE_FORMAT | EXPORT_FORMAT => CASE_VERSION,
        _ => FORMAT_VERSION,
    };
    if v > u64::from(max) {
        return Err(ServiceError::invalid(format!(
            "{name} was written by a newer version of OpenChainTrail (format version {v}); update OpenChainTrail to open it"
        )));
    }
    Ok(())
}

/// Checks a trace before it is saved: the request and the result read as the engine's own,
/// and the result is the trace the request asks for. Returns the entry the case lists.
fn summarize(id: String, kind: TraceKind, request: &Value, view: &Value) -> Result<CaseTraceEntry> {
    let bad = |what: &str, e: serde_json::Error| {
        ServiceError::invalid(format!(
            "its {what} cannot be read as an OpenChainTrail trace's ({})",
            short_reason(e)
        ))
    };
    if let Some(what) = integrity::damage(view) {
        return Err(ServiceError::invalid(format!(
            "its result is damaged: {what}"
        )));
    }
    let entry = |chain,
                 direction,
                 seed: String,
                 seed_amount: String,
                 symbol: String,
                 decimals,
                 leads: Vec<(bool, bool)>,
                 generated_at,
                 data: Option<&crate::views::TraceData>,
                 continued_from: Option<String>| CaseTraceEntry {
        id,
        kind,
        title: String::new(),
        note: String::new(),
        saved_at: now(),
        chain,
        direction,
        seed,
        seed_amount,
        symbol,
        decimals,
        endpoints: leads.iter().filter(|(e, _)| *e).count(),
        partial: leads.iter().any(|(_, p)| *p),
        leads: leads.len(),
        generated_at,
        tip_height: data.and_then(|d| d.tip_height),
        label_digest: data.map(|d| d.labels.digest.clone()),
        app_version: data.map(|d| d.app_version.clone()),
        continued_from,
        request: request.clone(),
        imported: false,
        imported_checked: false,
        about: TraceAbout::default(),
    };
    use ct_trace::{LeadKind, StopReason};
    let lead = |k: &LeadKind| {
        (
            matches!(k, LeadKind::Endpoint),
            matches!(
                k,
                LeadKind::Unexplored {
                    stop: stop @ (StopReason::Stopped | StopReason::Error(_))
                } if !stop.is_history_limit()
            ),
        )
    };
    match kind {
        TraceKind::Bitcoin => {
            let req = TraceRequest::deserialize(request).map_err(|e| bad("request", e))?;
            let v = TraceView::deserialize(view).map_err(|e| bad("result", e))?;
            if let Some(fault) = ct_trace::sums::bitcoin_fault(&v.report, &v.graph) {
                return Err(ServiceError::invalid(integrity::sums_text(&fault)));
            }
            let r = &v.report;
            // The first start's transaction, from the seed's text (a trace from several
            // starts writes "N starts: first; …", ADR-0095).
            let first = r
                .seed
                .split_once(" starts: ")
                .map_or(r.seed.as_str(), |(_, starts)| starts);
            let seed_tx = first.split([':', ' ', ';']).next().unwrap_or_default();
            if normalize_txid(&req.txid)? != seed_tx || req.direction != r.direction {
                return Err(ServiceError::invalid(
                    "its result is not the trace its request asks for",
                ));
            }
            Ok(entry(
                Chain::Bitcoin,
                r.direction,
                r.seed.clone(),
                r.seed_amount.to_string(),
                "BTC".into(),
                8,
                r.leads.iter().map(|l| lead(&l.kind)).collect(),
                v.generated_at,
                v.data.as_ref(),
                r.config.continued_from.clone(),
            ))
        }
        TraceKind::Account => {
            let req = AccountTraceRequest::deserialize(request).map_err(|e| bad("request", e))?;
            let v = AccountTraceView::deserialize(view).map_err(|e| bad("result", e))?;
            if let Some(fault) = ct_trace::sums::account_fault(&v.report, &v.graph) {
                return Err(ServiceError::invalid(integrity::sums_text(&fault)));
            }
            let r = &v.report;
            if req.chain != r.chain
                || normalize_tx_hash(r.chain, &req.hash)? != r.seed_tx
                || req.direction != r.direction
            {
                return Err(ServiceError::invalid(
                    "its result is not the trace its request asks for",
                ));
            }
            Ok(entry(
                r.chain,
                r.direction,
                r.seed.clone(),
                r.seed_amount.to_string(),
                r.seed_asset.symbol.clone(),
                r.seed_asset.decimals,
                r.leads.iter().map(|l| lead(&l.kind)).collect(),
                v.generated_at,
                v.data.as_ref(),
                r.config.continued_from.clone(),
            ))
        }
    }
}

/// "Forward from 1a2b3c4d…:0" (the seed shortened as the UI shows it).
fn default_title(e: &CaseTraceEntry) -> String {
    let dir = match e.direction {
        Direction::Forward => "Forward",
        Direction::Backward => "Backward",
    };
    let short = |s: &str| {
        if s.len() > 16 && s.is_ascii() {
            format!("{}…{}", &s[..8], &s[s.len() - 6..])
        } else {
            s.to_string()
        }
    };
    let seed: Vec<String> = e
        .seed
        .split(' ')
        .map(|part| match part.split_once(':') {
            Some((tx, vout)) => format!("{}:{vout}", short(tx)),
            None => short(part),
        })
        .collect();
    let chain = match e.chain {
        Chain::Bitcoin => String::new(),
        c => format!(" on {}", c.display_name()),
    };
    format!("{dir}{chain} from {}", seed.join(" "))
}

fn check_view_state(v: Option<Value>) -> Result<Option<Value>> {
    match v {
        Some(Value::Null) | None => Ok(None),
        Some(v) => {
            if serde_json::to_vec(&v)
                .map(|b| b.len())
                .unwrap_or(usize::MAX)
                > MAX_VIEW_STATE
            {
                return Err(ServiceError::invalid("the saved screen state is too large"));
            }
            Ok(Some(v))
        }
    }
}

/// The address or transaction id as trace reports write it.
fn normalize_item(chain: Chain, target: AnnotationTarget, item: &str) -> Result<String> {
    let item = item.trim();
    Ok(match target {
        AnnotationTarget::Address => Address::parse(chain, item)?.to_string(),
        AnnotationTarget::Transaction => match chain {
            Chain::Bitcoin => normalize_txid(item)?,
            c => normalize_tx_hash(c, item)?,
        },
    })
}

impl CaseStore {
    pub fn new(dir: PathBuf) -> Self {
        CaseStore {
            dir,
            #[cfg(test)]
            fail_next_write: Default::default(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn case_dir(&self, id: &str) -> Result<PathBuf> {
        Ok(self.dir.join(check_case_id(id)?))
    }

    fn lock(&self, id: &str) -> Result<FileLock> {
        let dir = self.case_dir(id)?;
        if !dir.join("case.json").exists() {
            return Err(not_found(id));
        }
        FileLock::acquire(
            dir.join("case.lock"),
            "the case is busy (another OpenChainTrail window is saving it); try again",
        )
    }

    fn read(&self, id: &str) -> Result<CaseFile> {
        let path = self.case_dir(id)?.join("case.json");
        if !path.exists() {
            return Err(not_found(id));
        }
        let case: CaseFile = read_json(&path, CASE_FORMAT)?;
        if !counters_in_range(&case) {
            return Err(ServiceError::internal(format!(
                "{} is damaged (its counters are out of range)",
                crate::error::short_path(&path)
            )));
        }
        Ok(case)
    }

    fn write(&self, case: &mut CaseFile) -> Result<()> {
        case.updated_at = now().max(case.updated_at);
        case.version = written_version(case);
        let path = self.case_dir(&case.id)?.join("case.json");
        #[cfg(test)]
        if self
            .fail_next_write
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Err(ServiceError::internal("the case could not be written"));
        }
        let json =
            serde_json::to_vec_pretty(case).map_err(|e| ServiceError::internal(e.to_string()))?;
        write_atomic_no_backup(&path, json)?;
        // A copy an earlier version of the program kept: the notes in it are ones the person
        // has since changed or removed.
        let _ = std::fs::remove_file(path.with_extension("json.bak"));
        Ok(())
    }

    /// Read, change and write one case under its lock; then log what the change says it did.
    fn change(
        &self,
        id: &str,
        f: impl FnOnce(&mut CaseFile, &mut Vec<ActivityEntry>) -> Result<()>,
    ) -> Result<CaseFile> {
        let _lock = self.lock(id)?;
        let mut case = self.read(id)?;
        let mut log = Vec::new();
        f(&mut case, &mut log)?;
        self.write(&mut case)?;
        self.log_after(&case.id, &log);
        Ok(case)
    }

    pub fn list(&self) -> CaseListView {
        let (cases, problems) = self.all_cases();
        CaseListView {
            cases: cases
                .into_iter()
                .map(|c| CaseSummary {
                    traces: c.traces.len(),
                    annotations: c.annotations.len(),
                    findings: c.findings.len(),
                    id: c.id,
                    title: c.title,
                    created_at: c.created_at,
                    updated_at: c.updated_at,
                })
                .collect(),
            problems,
            folder: crate::home_path(&self.dir),
        }
    }

    /// Every case that can be read, most recently changed first, and what could not be read.
    fn all_cases(&self) -> (Vec<CaseFile>, Vec<String>) {
        let mut cases = Vec::new();
        let mut problems = Vec::new();
        // No folder yet is no cases; a folder that cannot be read is said, never shown as
        // "no cases".
        let unreadable = |err: std::io::Error| format!("The cases folder could not be read: {err}");
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => Some(entries),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => {
                problems.push(unreadable(err));
                None
            }
        };
        for e in entries.into_iter().flatten() {
            let e = match e {
                Ok(e) => e,
                Err(err) => {
                    problems.push(unreadable(err));
                    continue;
                }
            };
            let name = e.file_name().to_string_lossy().into_owned();
            if !e.path().is_dir() || check_case_id(&name).is_err() {
                continue;
            }
            match e.path().join("case.json").try_exists() {
                Ok(true) => {}
                // A folder still being created, or left by a failed import.
                Ok(false) => continue,
                Err(err) => {
                    problems.push(format!("Case {name} could not be read: {err}"));
                    continue;
                }
            }
            match self.read(&name) {
                Ok(c) => cases.push(c),
                Err(err) => problems.push(format!("Case {name} could not be read: {err}")),
            }
        }
        cases.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        problems.sort();
        (cases, problems)
    }

    /// A new, empty case folder with a fresh id.
    fn new_folder(&self) -> Result<String> {
        ct_store::create_private_dir(&self.dir)?;
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let day = &ct_core::time::format_utc(t.as_secs())[..10];
        let mut seed = t.as_nanos() as u64 ^ (u64::from(std::process::id()) << 32);
        for _ in 0..64 {
            // splitmix64: spreads the clock over the six hex digits.
            seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = seed;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            let id = format!("{day}-{:06x}", z & 0xFF_FFFF);
            match ct_store::create_private_dir_new(&self.dir.join(&id)) {
                Ok(()) => return Ok(id),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(ServiceError::internal("could not find a free case id"))
    }

    pub fn create(&self, req: CaseCreateRequest) -> Result<CaseFile> {
        let title = check_title("case's name", &req.title)?;
        let notes = check_text(
            "case notes",
            req.notes.as_deref().unwrap_or(""),
            MAX_CASE_NOTES,
            true,
        )?;
        let id = self.new_folder()?;
        let t = now();
        let mut case = CaseFile {
            format: CASE_FORMAT.into(),
            version: CASE_VERSION,
            id,
            title,
            notes,
            created_at: t,
            updated_at: t,
            next_trace: 1,
            traces: Vec::new(),
            annotations: Vec::new(),
            next_finding: 1,
            findings: Vec::new(),
            next_bookmark: 1,
            bookmarks: Vec::new(),
            about: CaseAbout::default(),
            next_picture: 1,
            pictures: Vec::new(),
        };
        if let Err(e) = self.write(&mut case) {
            let _ = std::fs::remove_dir_all(self.dir.join(&case.id));
            return Err(e);
        }
        self.log_after(
            &case.id,
            &[ActivityEntry::new(
                ActivityKind::CaseCreated,
                "case",
                format!("Case started: {}", case.title),
            )],
        );
        Ok(case)
    }

    pub fn get(&self, id: &str) -> Result<CaseFile> {
        self.read(id)
    }

    pub fn update(&self, req: CaseUpdateRequest) -> Result<CaseFile> {
        let title = req
            .title
            .as_deref()
            .map(|t| check_title("case's name", t))
            .transpose()?;
        let notes = req
            .notes
            .as_deref()
            .map(|n| check_text("case notes", n, MAX_CASE_NOTES, true))
            .transpose()?;
        let previous = req
            .previous_notes
            .as_deref()
            .map(|n| n.replace("\r\n", "\n").replace('\r', "\n"));
        let about = req.about.as_ref().map(CaseAbout::checked).transpose()?;
        self.change(&req.id, |c, log| {
            // Said in the log without the details themselves: they stay in the case file only.
            if let Some(a) = about
                && a != c.about
            {
                c.about = a;
                log.push(ActivityEntry::new(
                    ActivityKind::ReportDetailsChanged,
                    "about",
                    "Details for the report's first page changed",
                ));
            }
            if let Some(n) = notes {
                if previous.as_ref().is_some_and(|p| *p != c.notes) {
                    return Err(conflict("case notes"));
                }
                if n != c.notes {
                    let old = std::mem::replace(&mut c.notes, n);
                    log.push(
                        ActivityEntry::new(
                            ActivityKind::CaseNotesChanged,
                            "notes",
                            "Case notes changed",
                        )
                        .with_previous(old),
                    );
                }
            }
            if let Some(t) = title
                && t != c.title
            {
                let old = std::mem::replace(&mut c.title, t);
                log.push(
                    ActivityEntry::new(
                        ActivityKind::CaseRenamed,
                        "case",
                        format!("Case renamed from “{old}” to “{}”", c.title),
                    )
                    .with_previous(old),
                );
            }
            Ok(())
        })
    }

    /// Deletes the case folder and everything in it.
    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.case_dir(id)?;
        if !dir.join("case.json").exists() {
            return Err(not_found(id));
        }
        let lock = self.lock(id)?;
        // Windows does not move a folder while a file in it is open, and the held lock is
        // one: there it is released just before the move (a writer arriving in that moment
        // makes the move fail, and the deletion is tried again by the user).
        #[cfg(windows)]
        drop(lock);
        // Moved out of the cases folder first, so a half-deleted case is never listed.
        let gone = self.dir.join(format!(".deleting-{id}"));
        let _ = std::fs::remove_dir_all(&gone);
        std::fs::rename(&dir, &gone)?;
        #[cfg(not(windows))]
        drop(lock);
        std::fs::remove_dir_all(&gone)?;
        Ok(())
    }

    /// Save a trace without an evidence file (tests only; the app saves through `add_trace_with`).
    #[cfg(test)]
    pub fn add_trace(&self, req: CaseAddTraceRequest) -> Result<CaseFile> {
        self.add_trace_with(req, None, None)
    }

    /// Save a trace with the facts it read (an evidence file, [`crate::evidence`]).
    pub fn add_trace_with(
        &self,
        req: CaseAddTraceRequest,
        evidence: Option<Vec<u8>>,
        checked: Option<crate::evidence::CheckTally>,
    ) -> Result<CaseFile> {
        let title = req
            .title
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(|t| check_title("trace's name", t))
            .transpose()?;
        let note = check_text(
            "trace note",
            req.note.as_deref().unwrap_or(""),
            MAX_TRACE_NOTE,
            true,
        )?;
        let view_state = check_view_state(req.view_state)?;
        // Checked before the lock: reading a large result takes a moment.
        let mut entry =
            summarize(String::new(), req.kind, &req.request, &req.view).map_err(|e| {
                ServiceError::invalid(format!("This trace was not saved: {}.", e.message))
            })?;
        let mut saved = SavedTrace {
            format: TRACE_FORMAT.into(),
            version: FORMAT_VERSION,
            id: String::new(),
            kind: req.kind,
            saved_at: entry.saved_at,
            request: req.request,
            view: req.view,
            view_state,
        };
        self.change(&req.id, |c, log| {
            if c.traces.len() >= MAX_TRACES {
                return Err(ServiceError::invalid(format!(
                    "A case holds at most {MAX_TRACES} traces; start another case."
                )));
            }
            let present = c.traces.iter().map(|t| t.id.as_str());
            let id = format!("t{}", take_number(&mut c.next_trace, present, "trace")?);
            entry.id = id.clone();
            entry.title = title.unwrap_or_else(|| default_title(&entry));
            entry.note = note;
            saved.id = id.clone();
            let dir = self.case_dir(&c.id)?.join("traces");
            ct_store::create_private_dir(&dir)?;
            let json =
                serde_json::to_vec(&saved).map_err(|e| ServiceError::internal(e.to_string()))?;
            write_atomic(&dir.join(format!("{id}.json")), json)?;
            if let Some(e) = &evidence {
                write_atomic(&dir.join(format!("{id}.evidence.json")), e)?;
            }
            log.push(ActivityEntry::new(
                ActivityKind::TraceSaved,
                format!("trace:{id}"),
                format!("Trace saved as {id}: {}", entry.title),
            ));
            // "Verify facts" ran on this trace before it was saved: the case report reads a
            // trace's latest check from this log. Only with the facts checked kept beside it.
            if let (Some(t), Some(_)) = (&checked, &evidence) {
                log.push(crate::verify::facts_checked_entry(
                    &id,
                    crate::verify::facts_checked_text(&id, t, true),
                    t,
                ));
            }
            c.traces.push(entry);
            Ok(())
        })
    }

    /// The facts a saved trace read, if they were kept with it.
    pub fn read_evidence(&self, id: &str, trace: &str) -> Result<Option<Vec<u8>>> {
        let path = self
            .case_dir(id)?
            .join("traces")
            .join(format!("{}.evidence.json", check_trace_id(trace)?));
        match std::fs::read(&path) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// A saved trace as its file holds it. A file that cannot be read as one, or whose result
    /// does not hang together ([`integrity::damage`]), is refused in plain words with what to
    /// do, never handed to the page to fail there.
    fn read_trace(&self, id: &str, trace: &str) -> Result<SavedTrace> {
        let path = self
            .case_dir(id)?
            .join("traces")
            .join(format!("{}.json", check_trace_id(trace)?));
        if !path.exists() {
            return Err(ServiceError::new(
                ErrorKind::NotFound,
                format!("The saved trace {trace} is missing from case {id}."),
            ));
        }
        let damaged = |what: String| ServiceError::invalid(damaged_trace_text(trace, &what));
        let bytes = std::fs::read(&path)?;
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|e| damaged(format!("it is not a readable file: {}", short_reason(e))))?;
        if value.get("format").and_then(Value::as_str) != Some(TRACE_FORMAT) {
            return Err(damaged("it is not a saved trace".into()));
        }
        // A newer version's file keeps its own words: update ChainTrail to open it.
        check_format(&value, TRACE_FORMAT, &format!("The saved trace {trace}"))?;
        let saved = SavedTrace::deserialize(&value).map_err(|e| damaged(short_reason(e)))?;
        if let Some(what) = integrity::damage(&saved.view) {
            return Err(damaged(what.to_string()));
        }
        if let Some(fault) = integrity::sums(saved.kind, &saved.view) {
            return Err(damaged(integrity::sums_text(&fault)));
        }
        Ok(saved)
    }

    /// Where the investigator was in the case. A case never opened (or whose workspace file
    /// was lost) has an empty one; a trace removed since is forgotten. A damaged or newer file
    /// reads as empty: it is UI state only, and the case itself is untouched.
    pub fn workspace(&self, id: &str) -> Result<CaseWorkspace> {
        let case = self.read(id)?;
        let path = self.case_dir(id)?.join("workspace.json");
        let mut w = if path.exists() {
            read_json::<CaseWorkspace>(&path, WORKSPACE_FORMAT).unwrap_or_default()
        } else {
            CaseWorkspace::default()
        };
        if w.last_trace
            .as_ref()
            .is_some_and(|t| !case.traces.iter().any(|e| &e.id == t))
        {
            w.last_trace = None;
            w.view_state = None;
        }
        w.format = WORKSPACE_FORMAT.into();
        w.version = FORMAT_VERSION;
        Ok(w)
    }

    /// Remembers the saved trace open in the case and what is on screen. Written atomically
    /// without the case lock: it never changes `case.json`, and the last writer wins.
    pub fn set_workspace(&self, req: CaseWorkspaceRequest) -> Result<CaseWorkspace> {
        let trace = check_trace_id(&req.last_trace)?.to_string();
        let view_state = check_view_state(req.view_state)?;
        let case = self.read(&req.id)?;
        if !case.traces.iter().any(|e| e.id == trace) {
            return Err(ServiceError::new(
                ErrorKind::NotFound,
                format!("Case {} has no saved trace {trace}.", case.id),
            ));
        }
        let w = CaseWorkspace {
            format: WORKSPACE_FORMAT.into(),
            version: FORMAT_VERSION,
            updated_at: now(),
            last_trace: Some(trace),
            view_state,
        };
        let json =
            serde_json::to_vec_pretty(&w).map_err(|e| ServiceError::internal(e.to_string()))?;
        let path = self.case_dir(&case.id)?.join("workspace.json");
        write_atomic_no_backup(&path, json)?;
        // A copy an earlier version kept.
        let _ = std::fs::remove_file(path.with_extension("json.bak"));
        Ok(w)
    }

    pub fn trace(&self, id: &str, trace: &str) -> Result<CaseTraceView> {
        check_trace_id(trace)?;
        let case = self.read(id)?;
        let entry = case
            .traces
            .iter()
            .find(|t| t.id == trace)
            .cloned()
            .ok_or_else(|| {
                ServiceError::new(
                    ErrorKind::NotFound,
                    format!("Case {id} has no saved trace {trace} (it may have been removed)."),
                )
            })?;
        let saved = self.read_trace(id, trace)?;
        Ok(CaseTraceView {
            case_id: case.id,
            case_title: case.title,
            entry,
            request: saved.request,
            view: saved.view,
            view_state: saved.view_state,
        })
    }

    /// A saved trace's facts passed "Verify facts" on this computer: an imported one is no
    /// longer marked as unchecked, but as checked here with the file's result.
    /// Nothing changes for any other trace.
    pub(crate) fn mark_checked(&self, id: &str, trace: &str) -> Result<()> {
        let trace = check_trace_id(trace)?.to_string();
        if !self
            .get(id)?
            .traces
            .iter()
            .any(|t| t.id == trace && t.imported)
        {
            return Ok(());
        }
        self.change(id, |c, _| {
            if let Some(e) = c.traces.iter_mut().find(|t| t.id == trace) {
                e.imported = false;
                e.imported_checked = true;
            }
            Ok(())
        })
        .map(|_| ())
    }

    pub fn update_trace(&self, req: CaseUpdateTraceRequest) -> Result<CaseFile> {
        let trace = check_trace_id(&req.trace)?.to_string();
        let title = req
            .title
            .as_deref()
            .map(|t| check_title("trace's name", t))
            .transpose()?;
        let note = req
            .note
            .as_deref()
            .map(|n| check_text("trace note", n, MAX_TRACE_NOTE, true))
            .transpose()?;
        let previous = req
            .previous_note
            .as_deref()
            .map(|n| n.replace("\r\n", "\n").replace('\r', "\n"));
        let view_state = match req.view_state {
            Some(v) => Some(check_view_state(Some(v))?),
            None => None,
        };
        let about = req.about.as_ref().map(CaseAbout::checked).transpose()?;
        self.change(&req.id, |c, log| {
            let e = c.traces.iter_mut().find(|t| t.id == trace).ok_or_else(|| {
                ServiceError::new(ErrorKind::NotFound, format!("no saved trace {trace}"))
            })?;
            if let Some(n) = note {
                if previous.as_ref().is_some_and(|p| *p != e.note) {
                    return Err(conflict("trace note"));
                }
                if n != e.note {
                    let old = std::mem::replace(&mut e.note, n);
                    log.push(
                        ActivityEntry::new(
                            ActivityKind::TraceNoteChanged,
                            format!("trace:{trace}"),
                            format!("Note on saved trace {trace} changed"),
                        )
                        .with_previous(old),
                    );
                }
            }
            if let Some(t) = title
                && t != e.title
            {
                let old = std::mem::replace(&mut e.title, t);
                log.push(
                    ActivityEntry::new(
                        ActivityKind::TraceRenamed,
                        format!("trace:{trace}"),
                        format!("Saved trace {trace} renamed to “{}”", e.title),
                    )
                    .with_previous(old),
                );
            }
            if let Some(a) = about {
                let ((name, reference), own) = a.split();
                let changed =
                    own != e.about || name != c.about.name || reference != c.about.reference;
                e.about = own;
                c.about.name = name;
                c.about.reference = reference;
                // Said in the log without the details themselves, as for the case's.
                if changed {
                    log.push(ActivityEntry::new(
                        ActivityKind::ReportDetailsChanged,
                        format!("trace:{trace}"),
                        format!(
                            "Details for the first page of saved trace {trace}'s reports changed"
                        ),
                    ));
                }
            }
            if let Some(state) = view_state {
                let mut saved = self.read_trace(&c.id, &trace)?;
                saved.view_state = state;
                let json = serde_json::to_vec(&saved)
                    .map_err(|e| ServiceError::internal(e.to_string()))?;
                let path = self
                    .case_dir(&c.id)?
                    .join("traces")
                    .join(format!("{trace}.json"));
                // Only the newest copy of a large trace is kept (no backup copied first; one
                // an earlier version kept is removed).
                write_atomic_no_backup(&path, json)?;
                let _ = std::fs::remove_file(path.with_extension("json.bak"));
            }
            Ok(())
        })
    }

    pub fn remove_trace(&self, id: &str, trace: &str) -> Result<CaseFile> {
        let trace = check_trace_id(trace)?.to_string();
        // The files go only once the case no longer lists the trace: a case that could not
        // be written still has every trace it lists (it would not export otherwise).
        let _lock = self.lock(id)?;
        let mut case = self.read(id)?;
        let Some(at) = case.traces.iter().position(|t| t.id == trace) else {
            return Err(ServiceError::new(
                ErrorKind::NotFound,
                format!("no saved trace {trace}"),
            ));
        };
        let gone = case.traces.remove(at);
        // Its pictures go with it: they show a trace the case no longer has (ADR-0075).
        let (pictures, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut case.pictures)
            .into_iter()
            .partition(|p| p.trace.as_deref() == Some(trace.as_str()));
        case.pictures = kept;
        self.write(&mut case)?;
        let dir = self.case_dir(&case.id)?.join("traces");
        // With the copies kept of their earlier versions: a removed trace leaves nothing.
        for name in [
            "json",
            "json.bak",
            "evidence.json",
            "evidence.json.bak",
            "check.json",
        ] {
            let _ = std::fs::remove_file(dir.join(format!("{trace}.{name}")));
        }
        self.remove_picture_files(&case.id, &pictures);
        let mut log = vec![
            ActivityEntry::new(
                ActivityKind::TraceRemoved,
                format!("trace:{trace}"),
                format!("Saved trace {trace} removed: {}", gone.title),
            )
            .with_previous(&gone),
        ];
        for p in &pictures {
            log.push(
                ActivityEntry::new(
                    ActivityKind::PictureRemoved,
                    format!("picture:{}", p.id),
                    format!("Picture {} of saved trace {trace} removed with it", p.id),
                )
                .with_previous(p),
            );
        }
        self.log_after(&case.id, &log);
        Ok(case)
    }

    pub fn annotate(&self, req: CaseAnnotateRequest) -> Result<CaseFile> {
        let item = normalize_item(req.chain, req.target, &req.item)?;
        let note = check_text("note", req.note.trim_end(), MAX_ANNOTATION, true)?;
        let previous = req
            .previous
            .as_deref()
            .map(|n| n.replace("\r\n", "\n").replace('\r', "\n"));
        self.change(&req.id, |c, log| {
            let subject = format!(
                "note:{}:{}:{item}",
                req.chain.as_str(),
                match req.target {
                    AnnotationTarget::Address => "address",
                    AnnotationTarget::Transaction => "transaction",
                }
            );
            let what = memory::record_text(&match req.target {
                AnnotationTarget::Address => RecordRef::Address {
                    chain: req.chain,
                    address: item.clone(),
                },
                AnnotationTarget::Transaction => RecordRef::Transaction {
                    chain: req.chain,
                    txid: item.clone(),
                },
            });
            let at = c
                .annotations
                .iter()
                .position(|a| a.chain == req.chain && a.target == req.target && a.item == item);
            let current = at.map(|i| c.annotations[i].note.as_str()).unwrap_or("");
            if previous.as_deref().is_some_and(|p| p.trim_end() != current) {
                return Err(conflict("note"));
            }
            match (at, note.trim().is_empty()) {
                (Some(i), true) => {
                    let gone = c.annotations.remove(i);
                    log.push(
                        ActivityEntry::new(ActivityKind::NoteRemoved, subject, format!("Note on {what} removed"))
                            .with_previous(gone.note),
                    );
                }
                (Some(i), false) => {
                    if c.annotations[i].note != note {
                        let old = std::mem::replace(&mut c.annotations[i].note, note);
                        c.annotations[i].updated_at = now();
                        log.push(
                            ActivityEntry::new(ActivityKind::NoteChanged, subject, format!("Note on {what} changed"))
                                .with_previous(old),
                        );
                    }
                }
                (None, true) => {}
                (None, false) => {
                    if c.annotations.len() >= MAX_ANNOTATIONS {
                        return Err(ServiceError::invalid(format!(
                            "A case holds at most {MAX_ANNOTATIONS} notes on addresses and transactions."
                        )));
                    }
                    c.annotations.push(Annotation {
                        chain: req.chain,
                        target: req.target,
                        item,
                        note,
                        updated_at: now(),
                    });
                    log.push(ActivityEntry::new(
                        ActivityKind::NoteWritten,
                        subject,
                        format!("Note on {what} written"),
                    ));
                }
            }
            Ok(())
        })
    }

    pub fn export(&self, id: &str, without_about: bool) -> Result<CaseExport> {
        // Under the lock, so the traces listed are the traces included.
        let _lock = self.lock(id)?;
        let mut case = self.read(id)?;
        if without_about {
            case.about = CaseAbout::default();
            for t in &mut case.traces {
                t.about = TraceAbout::default();
            }
        }
        let traces = case
            .traces
            .iter()
            .map(|t| self.read_trace(id, &t.id))
            .collect::<Result<Vec<_>>>()?;
        let mut evidence = std::collections::BTreeMap::new();
        for t in &case.traces {
            if let Some(b) = self.read_evidence(id, &t.id)?
                && let Ok(text) = String::from_utf8(b)
            {
                evidence.insert(t.id.clone(), text);
            }
        }
        // A picture whose file is gone or changed goes without it: the importing ChainTrail
        // then leaves it out and says so, as this one does.
        let mut pictures = std::collections::BTreeMap::new();
        for p in &case.pictures {
            if let Ok(bytes) = self.read_picture(id, p) {
                pictures.insert(p.id.clone(), crate::answers::base64(&bytes));
            }
        }
        self.log_after(
            id,
            &[ActivityEntry::new(
                ActivityKind::CaseExported,
                "case",
                if without_about {
                    "Case exported to a case file, without the name, address and account given for reports"
                } else {
                    "Case exported to a case file"
                },
            )],
        );
        Ok(CaseExport {
            format: EXPORT_FORMAT.into(),
            version: written_version(&case),
            exported_at: now(),
            app_version: crate::app_version(),
            case,
            traces,
            evidence,
            pictures,
        })
    }

    /// Adds an exported case as a new case (a new id: an import never replaces a case). Every
    /// trace and note is checked as if it were saved here, and every string it brings as text
    /// typed here is (ADR-0090). The file is read straight into its typed parts; each trace's
    /// result is read whole only while it is checked.
    pub fn import(&self, bundle: impl Into<ImportText>) -> Result<CaseFile> {
        let text = bundle.into();
        let (export, listed) = read_import(text.0.as_str())?;
        let src = &listed;
        let mut case = CaseFile {
            format: CASE_FORMAT.into(),
            version: CASE_VERSION,
            id: String::new(),
            title: check_title("case's name", &src.title)?,
            notes: check_text("case notes", &src.notes, MAX_CASE_NOTES, true)?,
            created_at: src.created_at,
            updated_at: now(),
            next_trace: 1,
            traces: Vec::new(),
            annotations: Vec::new(),
            next_finding: 1,
            findings: Vec::new(),
            next_bookmark: 1,
            bookmarks: Vec::new(),
            // The case's own details come with it, checked as if typed here.
            about: src.about.checked()?,
            next_picture: 1,
            pictures: Vec::new(),
        };
        let mut files = Vec::new();
        // Traces whose record of facts could not be kept (damaged, or a newer version's).
        let mut dropped: Vec<String> = Vec::new();
        for entry in &src.traces {
            files.push(import_trace(&mut case, &export, src, entry, &mut dropped)?);
        }
        for a in &src.annotations {
            case.annotations.push(Annotation {
                chain: a.chain,
                target: a.target,
                item: normalize_item(a.chain, a.target, &a.item)?,
                note: check_text("note", &a.note, MAX_ANNOTATION, true)?,
                updated_at: a.updated_at,
            });
        }
        memory::import_memory(&mut case, src)?;
        let pictures = import_pictures(&mut case, &export, src)?;
        case.id = self.new_folder()?;
        let written = (|| -> Result<()> {
            let dir = self.dir.join(&case.id).join("traces");
            ct_store::create_private_dir(&dir)?;
            for (f, ev) in &files {
                let json =
                    serde_json::to_vec(f).map_err(|e| ServiceError::internal(e.to_string()))?;
                write_atomic(&dir.join(format!("{}.json", f.id)), json)?;
                if let Some(ev) = ev {
                    write_atomic(&dir.join(format!("{}.evidence.json", f.id)), ev)?;
                }
            }
            self.write_picture_files(&case.id, &pictures.files)?;
            // Last: the case appears in the list only once all its traces are written.
            self.write(&mut case)
        })();
        if let Err(e) = written {
            let _ = std::fs::remove_dir_all(self.dir.join(&case.id));
            return Err(e);
        }
        self.log_after(
            &case.id,
            &[ActivityEntry::new(
                ActivityKind::CaseImported,
                "case",
                format!(
                    "Case imported from a case file exported {} (OpenChainTrail {}){}{}{}",
                    ct_core::time::format_utc(export.exported_at),
                    export
                        .app_version
                        .chars()
                        .filter(|&c| !c.is_control()
                            && !ct_core::text::reorders(c)
                            && !ct_core::text::invisible(c))
                        .take(40)
                        .collect::<String>(),
                    dropped_evidence_note(&dropped),
                    dropped_pictures_note(&pictures.dropped),
                    cleaned_pictures_note(&pictures.cleaned)
                ),
            )],
        );
        Ok(case)
    }
}

/// An exported case read into its typed parts, refused where it is not one, of a newer version,
/// or larger than a case can be.
fn read_import(text: &str) -> Result<(ImportBody<'_>, CaseFile)> {
    // What it is, and its version, before anything else is read into memory.
    let head: ImportHead = serde_json::from_str(text).map_err(|e| {
        ServiceError::invalid(if e.is_syntax() || e.is_eof() {
            "This file is not an OpenChainTrail case file (it is not JSON)."
        } else {
            "This file is not an OpenChainTrail case export file"
        })
    })?;
    check_head(
        head.format.as_deref(),
        head.version.unwrap_or(0),
        EXPORT_FORMAT,
        "This file",
    )?;
    let damaged = |e: serde_json::Error| {
        ServiceError::invalid(format!("This case file is damaged: {}", short_reason(e)))
    };
    let export: ImportBody = serde_json::from_str(text).map_err(damaged)?;
    // The list repeats each trace's request: as large a one as a trace may not carry either is
    // refused before it is held in memory (about 18 times its size in the file).
    let listed: ListedRequests = serde_json::from_str(export.case.get()).map_err(damaged)?;
    if listed
        .traces
        .iter()
        .any(|t| t.request.is_some_and(integrity::request_is_large))
    {
        return Err(ServiceError::invalid(
            "This case file is unusually large, so nothing was imported: its list of traces carries \
             megabytes of something that is no part of a trace.",
        ));
    }
    let src: CaseFile = serde_json::from_str(export.case.get()).map_err(damaged)?;
    if !counters_in_range(&src) {
        return Err(ServiceError::invalid(
            "This case file is damaged: its counters are out of range.",
        ));
    }
    if src.traces.len() > MAX_TRACES
        || src.annotations.len() > MAX_ANNOTATIONS
        || src.findings.len() > MAX_FINDINGS
        || src.bookmarks.len() > MAX_BOOKMARKS
        || src.pictures.len() > MAX_PICTURES
    {
        return Err(ServiceError::invalid(
            "This case file holds too many traces, notes, findings, bookmarks or pictures.",
        ));
    }
    Ok((export, src))
}

/// A trace's file as an import writes it, and its evidence file's bytes, if it has one.
type ImportedTrace<'a> = (ImportedTraceFile<'a>, Option<Vec<u8>>);

/// One trace of an exported case, checked as if it were saved here and added to `case`. `dropped`
/// takes its id where its record of facts could not be kept.
fn import_trace<'a>(
    case: &mut CaseFile,
    export: &ImportBody<'a>,
    src: &CaseFile,
    entry: &CaseTraceEntry,
    dropped: &mut Vec<String>,
) -> Result<ImportedTrace<'a>> {
    let saved = export
        .traces
        .iter()
        .find(|t| t.id == entry.id)
        .ok_or_else(|| {
            ServiceError::invalid(format!("This case file lacks its trace {}.", entry.id))
        })?;
    // Trace ids are kept (findings and bookmarks point to them); numbers are never
    // reused, so the new case continues after the highest one the old case used.
    let id = check_trace_id(&entry.id)?.to_string();
    if case.traces.iter().any(|t| t.id == id) {
        return Err(ServiceError::invalid(format!(
            "This case file lists its trace {id} twice."
        )));
    }
    case.next_trace = case.next_trace.max(src.next_trace).max(id_number(&id) + 1);
    let damaged = |what: String| {
        ServiceError::invalid(format!(
            "This case file is damaged or was changed after it was exported, so \
             nothing was imported: its trace {id}: {what}."
        ))
    };
    let unreadable = |e: serde_json::Error| damaged(short_reason(e));
    // Said before the whole of it is held in memory.
    if integrity::carries_more(saved.kind, saved.request, saved.view) {
        return Err(ServiceError::invalid(format!(
            "This case file is unusually large, so nothing was imported: its trace {id} carries \
             megabytes of something that is no part of a trace."
        )));
    }
    // One trace's request and result read whole at a time, and let go once checked.
    let request: Value = serde_json::from_str(saved.request.get()).map_err(unreadable)?;
    let view: Value = serde_json::from_str(saved.view.get()).map_err(unreadable)?;
    for (part, v) in [("request", &request), ("result", &view)] {
        if let Some((at, c)) = imported_text::hidden_in_result(v) {
            return Err(hidden_text_refused(&id, part, &at, c));
        }
    }
    let mut e =
        summarize(id.clone(), saved.kind, &request, &view).map_err(|e| damaged(e.message))?;
    drop(view);
    e.title = check_title("trace's name", &entry.title)?;
    e.note = check_text("trace note", &entry.note, MAX_TRACE_NOTE, true)?;
    e.saved_at = entry.saved_at;
    e.about = entry.about.checked()?;
    // Shown as the file's, not this computer's, until its facts are checked here.
    e.imported = true;
    let view_state = import_view_state(saved.view_state)?;
    if let Some((at, c)) = view_state
        .as_ref()
        .and_then(imported_text::hidden_in_screen)
    {
        return Err(hidden_text_refused(&id, "screen state", &at, c));
    }
    let file = ImportedTraceFile {
        format: TRACE_FORMAT,
        version: FORMAT_VERSION,
        id: id.clone(),
        kind: saved.kind,
        saved_at: entry.saved_at,
        request: saved.request,
        view: saved.view,
        view_state,
    };
    case.traces.push(e);
    // Its evidence comes along when it is a well-formed evidence file.
    let ev = match export.evidence.get(&entry.id) {
        None => None,
        Some(text) => match crate::evidence::Evidence::from_file(text.as_bytes()) {
            Ok(_) => Some(text.as_bytes().to_vec()),
            Err(_) => {
                dropped.push(id.clone());
                None
            }
        },
    };
    Ok((file, ev))
}

/// The pictures an import keeps, with the ids of those it could not and of those whose hidden
/// details were taken out here (ADR-0090).
#[derive(Default)]
struct ImportedPictures {
    files: Vec<pictures::ImportedPicture>,
    dropped: Vec<String>,
    cleaned: Vec<String>,
}

/// The pictures of an exported case, added to `case`. Those whose file does not give their
/// fingerprint are not kept (ADR-0075).
fn import_pictures(
    case: &mut CaseFile,
    export: &ImportBody<'_>,
    src: &CaseFile,
) -> Result<ImportedPictures> {
    let mut out = ImportedPictures::default();
    for p in &src.pictures {
        let data = export.pictures.get(&p.id).map(|d| d.as_ref());
        match pictures::import_picture(case, p, data)? {
            Some(f) => {
                if f.cleaned_here {
                    out.cleaned.push(f.record.id.clone());
                }
                case.pictures.push(f.record.clone());
                out.files.push(f);
            }
            None => out.dropped.push(p.id.clone()),
        }
        case.next_picture = case
            .next_picture
            .max(src.next_picture)
            .max(id_number(&p.id) + 1);
    }
    Ok(out)
}

/// An import refused for a string with a hidden character (ADR-0090), in plain words.
fn hidden_text_refused(id: &str, part: &str, at: &str, c: char) -> ServiceError {
    ServiceError::invalid(format!(
        "This case file was not imported: {} Run that trace again on this computer instead, or ask for the file again without it.",
        ct_core::text::refusal(&format!("the {part} of its trace {id} (at {at})"), c)
    ))
}

/// An imported trace's screen state, checked as one saved here is: refused unread when its text
/// is far larger than a screen state can be.
fn import_view_state(raw: Option<&RawValue>) -> Result<Option<Value>> {
    match raw {
        None => Ok(None),
        Some(r) if r.get().len() > 8 * MAX_VIEW_STATE => {
            Err(ServiceError::invalid("the saved screen state is too large"))
        }
        Some(r) => check_view_state(Some(serde_json::from_str(r.get()).map_err(|e| {
            ServiceError::invalid(format!(
                "This case file is damaged: a saved screen state cannot be read ({})",
                short_reason(e)
            ))
        })?)),
    }
}

/// What the import's log entry says of traces whose record of facts was not kept.
fn dropped_evidence_note(dropped: &[String]) -> String {
    match dropped {
        [] => String::new(),
        [one] => format!(
            "; the record of facts of trace {one} was damaged or written by a newer OpenChainTrail and was not kept: run it again to check it"
        ),
        many => format!(
            "; the records of facts of traces {} were damaged or written by a newer OpenChainTrail and were not kept: run them again to check them",
            many.join(", ")
        ),
    }
}

/// What the import's log entry says of pictures whose hidden details were taken out on import:
/// their fingerprints are those of the files as kept here, not as the case file gave them.
fn cleaned_pictures_note(cleaned: &[String]) -> String {
    match cleaned {
        [] => String::new(),
        [one] => format!(
            "; the details a camera or phone hides in a file were taken out of picture {one}, so its fingerprint here is of the file as kept (the case file's is in its record)"
        ),
        many => format!(
            "; the details a camera or phone hides in a file were taken out of pictures {}, so their fingerprints here are of the files as kept (the case file's are in their records)",
            many.join(", ")
        ),
    }
}

/// What the import's log entry says of pictures not kept.
fn dropped_pictures_note(dropped: &[String]) -> String {
    match dropped {
        [] => String::new(),
        [one] => format!(
            "; picture {one} was not kept: its file was missing or did not give its fingerprint"
        ),
        many => format!(
            "; pictures {} were not kept: their files were missing or did not give their fingerprints",
            many.join(", ")
        ),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_import;
