//! The last finished traces, kept so that opening a trace's link again (a reload, a new
//! window, the app started again) shows the result as it was traced instead of reading every
//! address again: a Tron trace of some minutes is not lost because it was not saved to a case.
//!
//! Only what the same request gave is returned, with the time it was traced
//! (`generated_at`), and the UI says so beside a "Trace again" button. A trace stopped by the
//! user is not kept.
//!
//! Each kept result is also written to the `recent` folder of the app's data folder, with the
//! facts it read, so "Verify facts" still has them after a restart. They are lookups like the
//! cache's: kept only where a cache is kept, in files only their owner can read, and removed by
//! "Forget my data". A file is shown again only if this version of the app wrote it and its
//! result still hangs together (the checks a saved trace gets on opening); any other is deleted.
//! A check of the facts is held in memory only: after a restart the result reads as unchecked.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::evidence::{Evidence, EvidenceStore};
use crate::views::{AccountTraceView, TraceView};

const RECENT_FORMAT: &str = "chaintrail-recent-trace";
const RECENT_VERSION: u32 = 1;

/// How many finished traces are kept: as many as the evidence store holds the facts of
/// (`evidence.rs`), so a result shown again still has its facts to check. A result is small
/// beside those facts: the recorded traces the UI's tests use are 4 kB to 750 kB as JSON, half
/// of them under 45 kB, so sixteen cost some megabytes at most.
pub const MAX_RECENT: usize = 16;

#[derive(Clone)]
enum Kept {
    Bitcoin(Box<TraceView>),
    Account(Box<AccountTraceView>),
}

impl Kept {
    /// The facts its answer rests on, for a check of those only (ADR-0093); `None`: `facts`
    /// are another chain's.
    fn answer(&self, facts: &Evidence) -> Option<ct_verify::AnswerFacts> {
        match (self, facts) {
            (Kept::Bitcoin(v), Evidence::Bitcoin { recording }) => {
                Some(crate::verify::bitcoin_answer_facts(&v.report, recording))
            }
            (Kept::Account(v), Evidence::Account { .. }) => {
                Some(crate::verify::answer_facts(&v.report))
            }
            _ => None,
        }
    }

    /// The id of the facts it read, in the evidence store.
    fn evidence(&self) -> Option<&str> {
        match self {
            Kept::Bitcoin(v) => v.data.as_ref()?.evidence.as_deref(),
            Kept::Account(v) => v.data.as_ref()?.evidence.as_deref(),
        }
    }

    fn app_version(&self) -> Option<&str> {
        match self {
            Kept::Bitcoin(v) => Some(&v.data.as_ref()?.app_version),
            Kept::Account(v) => Some(&v.data.as_ref()?.app_version),
        }
    }

    /// What is wrong with it as a result, as a saved trace is asked on opening; `None`: nothing.
    fn fault(&self) -> Option<String> {
        use crate::cases::integrity::damage;
        let (value, sums) = match self {
            Kept::Bitcoin(v) => (
                serde_json::to_value(v).ok()?,
                ct_trace::sums::bitcoin_fault(&v.report, &v.graph),
            ),
            Kept::Account(v) => (
                serde_json::to_value(v).ok()?,
                ct_trace::sums::account_fault(&v.report, &v.graph),
            ),
        };
        damage(&value).map(str::to_string).or(sums)
    }
}

/// A kept result's file: one plain field per kind, as the evidence file has (a tagged layout
/// would make serde buffer the content).
#[derive(Serialize)]
struct FileRef<'a> {
    format: &'a str,
    version: u32,
    key: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    bitcoin: Option<&'a TraceView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<&'a AccountTraceView>,
}

#[derive(Deserialize)]
struct File {
    format: String,
    version: u32,
    key: String,
    #[serde(default)]
    bitcoin: Option<Box<TraceView>>,
    #[serde(default)]
    account: Option<Box<AccountTraceView>>,
}

#[derive(Default)]
pub struct RecentTraces {
    items: Mutex<VecDeque<(String, Kept)>>,
    /// Where the results are also written; `None`: kept in memory only.
    dir: Option<PathBuf>,
}

/// The file names of a key's result and of its facts: a digest, so no address is in a name.
fn names(dir: &Path, key: &str) -> (PathBuf, PathBuf) {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(key.as_bytes());
    let name: String = digest.iter().take(16).map(|b| format!("{b:02x}")).collect();
    (
        dir.join(format!("{name}.json")),
        dir.join(format!("{name}.facts.json")),
    )
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    let done = ct_store::owner_only(&mut o)
        .open(&tmp)
        .and_then(|mut f| f.write_all(bytes).and_then(|_| f.sync_all()))
        .and_then(|_| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

fn remove(dir: &Path, key: &str) {
    let (result, facts) = names(dir, key);
    let _ = std::fs::remove_file(result);
    let _ = std::fs::remove_file(facts);
}

/// The request as the service reads it, so that two spellings of one request (a field left
/// out or given as null) are the same trace. `None` if it cannot be written, which keeps
/// nothing.
pub fn key<R: Serialize>(kind: &str, request: &R) -> Option<String> {
    serde_json::to_string(request)
        .ok()
        .map(|r| format!("{kind}:{r}"))
}

impl RecentTraces {
    /// The results kept in `dir` by an earlier run of this version of the app, oldest first,
    /// their facts handed back to `evidence` under the ids the results carry. A file that
    /// cannot be read, was written by another version, or holds a result that does not hang
    /// together is deleted: never shown, never met again.
    pub fn open(dir: PathBuf, evidence: &EvidenceStore) -> Self {
        let mut found: Vec<(std::time::SystemTime, String, Kept)> = Vec::new();
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".json") || name.ends_with(".facts.json") {
                if !name.ends_with(".facts.json") {
                    let _ = std::fs::remove_file(&path); // a write that never finished
                }
                continue;
            }
            let kept = std::fs::read(&path).ok().and_then(|bytes| {
                let f: File = serde_json::from_slice(&bytes).ok()?;
                if f.format != RECENT_FORMAT || f.version != RECENT_VERSION {
                    return None;
                }
                let kept = match (f.bitcoin, f.account) {
                    (Some(v), None) => Kept::Bitcoin(v),
                    (None, Some(v)) => Kept::Account(v),
                    _ => return None,
                };
                let ours = kept.app_version() == Some(crate::app_version().as_str());
                (ours && names(&dir, &f.key).0 == path && kept.fault().is_none())
                    .then_some((f.key, kept))
            });
            let time = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            match kept {
                Some((key, kept)) => found.push((time, key, kept)),
                None => {
                    let _ = std::fs::remove_file(&path);
                    let _ = std::fs::remove_file(path.with_extension("facts.json"));
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        while found.len() > MAX_RECENT {
            let (_, key, _) = found.remove(0);
            remove(&dir, &key);
        }
        let mut items = VecDeque::new();
        for (_, key, kept) in found {
            let facts = std::fs::read(names(&dir, &key).1)
                .ok()
                .and_then(|bytes| Evidence::from_file(&bytes).ok());
            if let (Some(id), Some(facts)) = (kept.evidence(), facts) {
                let answer = kept.answer(&facts);
                evidence.restore(id, facts);
                if let Some(answer) = answer {
                    evidence.set_answer(id, answer);
                }
            }
            items.push_back((key, kept));
        }
        // Facts whose result is gone (a crash between the two writes) are of no use.
        let wanted: Vec<PathBuf> = items.iter().map(|(k, _)| names(&dir, k).1).collect();
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.to_string_lossy().ends_with(".facts.json") && !wanted.contains(&path) {
                let _ = std::fs::remove_file(path);
            }
        }
        RecentTraces {
            items: Mutex::new(items),
            dir: Some(dir),
        }
    }

    /// Write a kept result and the facts it read. A failure is logged and leaves the result
    /// in memory only: the trace itself is never failed by it.
    fn write(&self, key: &str, kept: &Kept, evidence: &EvidenceStore) {
        let Some(dir) = &self.dir else { return };
        let (result, facts) = names(dir, key);
        let (bitcoin, account) = match kept {
            Kept::Bitcoin(v) => (Some(v.as_ref()), None),
            Kept::Account(v) => (None, Some(v.as_ref())),
        };
        let file = FileRef {
            format: RECENT_FORMAT,
            version: RECENT_VERSION,
            key,
            bitcoin,
            account,
        };
        let done = (|| -> std::io::Result<()> {
            if !dir.is_dir() {
                std::fs::create_dir_all(dir.parent().unwrap_or(dir))?;
                match ct_store::create_private_dir_new(dir) {
                    Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e),
                    _ => {}
                }
            }
            // The facts first: a result on disk always has its facts beside it.
            match kept.evidence().and_then(|id| evidence.get(id)) {
                Some(e) => write_private(&facts, &e.to_file())?,
                None => {
                    let _ = std::fs::remove_file(&facts);
                }
            }
            write_private(&result, &serde_json::to_vec(&file)?)
        })();
        if let Err(e) = done {
            let _ = std::fs::remove_file(&result);
            let _ = std::fs::remove_file(&facts);
            tracing::warn!("a finished trace could not be kept on disk: {}", e.kind());
        }
    }

    /// `checked`: whether the facts with this evidence id have a check attached. When the
    /// list is full the oldest result without one goes first: a checked result is never
    /// dropped before an unchecked one (the newest, just put, always stays).
    fn put(&self, key: Option<String>, kept: Kept, evidence: &EvidenceStore) {
        let Some(key) = key else { return };
        let checked = |id: &str| evidence.has_check(id);
        self.write(&key, &kept, evidence);
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.retain(|(k, _)| *k != key);
        items.push_back((key, kept));
        while items.len() > MAX_RECENT {
            let older = items.len() - 1;
            let unchecked = items
                .iter()
                .take(older)
                .position(|(_, k)| !k.evidence().is_some_and(checked));
            if let (Some((gone, _)), Some(dir)) = (items.remove(unchecked.unwrap_or(0)), &self.dir)
            {
                remove(dir, &gone);
            }
        }
    }

    fn get(&self, key: Option<String>) -> Option<Kept> {
        let key = key?;
        let items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    }

    /// Whether `view`, a result handed back by the page, is the one this app made and kept under
    /// this evidence id, unchanged.
    pub(crate) fn made(&self, evidence: &str, view: &serde_json::Value) -> bool {
        let items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_, kept)) = items.iter().find(|(_, k)| k.evidence() == Some(evidence)) else {
            return false;
        };
        // Both read as the same type first: a page may write 1.0 as 1, or leave out a null.
        let (made, given) = match kept {
            Kept::Bitcoin(v) => (
                serde_json::to_value(v).ok(),
                TraceView::deserialize(view)
                    .ok()
                    .and_then(|g| serde_json::to_value(g).ok()),
            ),
            Kept::Account(v) => (
                serde_json::to_value(v).ok(),
                AccountTraceView::deserialize(view)
                    .ok()
                    .and_then(|g| serde_json::to_value(g).ok()),
            ),
        };
        made.is_some() && made == given
    }

    pub fn put_bitcoin(&self, key: Option<String>, view: &TraceView, evidence: &EvidenceStore) {
        self.put(key, Kept::Bitcoin(Box::new(view.clone())), evidence);
    }

    pub fn put_account(
        &self,
        key: Option<String>,
        view: &AccountTraceView,
        evidence: &EvidenceStore,
    ) {
        self.put(key, Kept::Account(Box::new(view.clone())), evidence);
    }

    pub fn bitcoin(&self, key: Option<String>) -> Option<TraceView> {
        match self.get(key)? {
            Kept::Bitcoin(v) => Some(*v),
            Kept::Account(_) => None,
        }
    }

    pub fn account(&self, key: Option<String>) -> Option<AccountTraceView> {
        match self.get(key)? {
            Kept::Account(v) => Some(*v),
            Kept::Bitcoin(_) => None,
        }
    }

    /// Forget one kept result, its files too.
    pub(crate) fn remove(&self, key: Option<String>) {
        let Some(key) = key else { return };
        let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.retain(|(k, _)| *k != key);
        if let Some(dir) = &self.dir {
            remove(dir, &key);
        }
    }

    /// Forget every kept result, the files too. An error: a file could not be deleted.
    pub fn clear(&self) -> std::io::Result<()> {
        self.items.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let Some(dir) = &self.dir else { return Ok(()) };
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        for entry in entries {
            std::fs::remove_file(entry?.path())?;
        }
        Ok(())
    }
}
