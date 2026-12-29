//! New labels between versions (ADR-0130): once a week the desktop app looks on this project's
//! releases page for a newer label file, checks who signed it and uses it in place of the labels
//! built in. `chaintrail serve` and the command line look only when told to.
//!
//! What goes out is one or two downloads from github.com that say nothing about the person or
//! their lookups (PRIVACY.md). A label file counts only while its description carries a signature
//! of a key this build holds, checked after every download and at every start.

mod file;
mod kept;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use ct_labels::{FROM_LABEL_FILE, LabelIndex};

use crate::error::{Result, ServiceError, short_reason};
use crate::views::{
    LabelFileRef, LabelFileView, LabelLookOutcome, LabelLookView, LabelUpdateView,
    NewerVersionView, SetLabelUpdatesRequest,
};
use crate::{AppService, now_secs, off_the_async_workers, update};

pub use file::PublicKey;
use file::{DESCRIPTION, Described, Description, MAX_DESCRIPTION, MAX_FILE};
use kept::Kept;

/// Where the label file is: the assets of the release tagged `labels`, which is not a version.
const RELEASE_FILES: &str =
    "https://github.com/OpenChainTrail/Open_ChainTrail/releases/download/labels/";

/// The keys a label file may be signed with, as the publishing job prints them (64 hex digits).
/// A build with an empty list asks for nothing (ADR-0130 point 5).
const PUBLIC_KEYS: &[&str] = &["60bf44b0a062906c7463a996f86caeb9b74322abb1b69dd6c156ad153d55df8a"];

/// A label file with fewer than one label for this many of the built-in ones is not used.
const FEWEST: usize = 2;

/// How often a program that looks by itself asks whether a look is due. By the clock on the wall,
/// not by one long timer: a computer sleeps, and the program is closed in between.
const ASKED_EVERY: std::time::Duration = std::time::Duration::from_secs(600);

/// Who is asked, as messages name it.
const ASKED: &str = "GitHub";

/// Where new labels come from, and whose signature is trusted.
#[derive(Debug, Clone)]
pub struct LabelSource {
    /// The address of the folder that holds the two files, with a slash at its end.
    pub address: String,
    pub keys: Vec<PublicKey>,
    /// Pass over the system's proxy variables: for a test's server on this computer.
    pub direct: bool,
}

impl Default for LabelSource {
    /// This project's releases page and this build's keys.
    fn default() -> Self {
        LabelSource {
            address: RELEASE_FILES.to_string(),
            keys: PUBLIC_KEYS.iter().filter_map(|k| public_key(k)).collect(),
            direct: false,
        }
    }
}

/// A public key from its 64 hex digits.
pub fn public_key(hex: &str) -> Option<PublicKey> {
    crate::timestamp::digest_bytes(hex).ok()?.try_into().ok()
}

/// A label file in use: its packs in place of the built-in ones.
pub(crate) struct LabelFile {
    pub index: LabelIndex,
    file: Description,
    /// Packs of it that are not the built-in ones as they stand.
    changed: usize,
    /// Packs of it this version could not use.
    kept_built_in: usize,
}

impl LabelFile {
    /// What a trace that uses it records.
    pub fn reference(&self) -> LabelFileRef {
        LabelFileRef {
            labels_of: self.file.labels_of,
            commit: self.file.commit.clone(),
            corrected: self.file.corrected.clone(),
        }
    }

    /// The label file `file` describes, from its bytes.
    fn read(file: Description, data: &[u8]) -> Result<Self, String> {
        let packs = file.packs(data)?;
        let (index, passed_over) = LabelIndex::with_label_file(&packs).map_err(short_reason)?;
        for p in &passed_over {
            tracing::info!("label file: {} not used: {}", p.file, short_reason(&p.why));
        }
        Ok(LabelFile {
            changed: index
                .packs()
                .iter()
                .filter(|p| p.origin == FROM_LABEL_FILE)
                .count(),
            kept_built_in: passed_over.len(),
            index,
            file,
        })
    }
}

/// When the labels built into this version are of, in Unix seconds: the time of the commit it was
/// compiled from, else (a copy of the source without its history) the newest date a pack names.
pub(crate) fn built_in_of() -> Option<u64> {
    env!("CT_COMMIT_TIME").parse().ok().or_else(|| {
        ct_labels::builtin_packs()
            .iter()
            .filter_map(|(_, text)| {
                let line = text.lines().find(|l| l.starts_with("as_of = \""))?;
                ct_core::time::parse_day(line.split('"').nth(1)?)
            })
            .max()
    })
}

/// The label file of this computer, and the looks for a newer one.
pub struct LabelUpdates {
    kept: Kept,
    source: LabelSource,
    /// This program looks once a week without being asked.
    by_itself: bool,
    /// When the built-in labels are of ([`built_in_of`]).
    built_in_of: Option<u64>,
    /// The label file in use; `None`: the built-in labels.
    in_use: RwLock<Option<Arc<LabelFile>>>,
    /// One look at a time.
    one: tokio::sync::Mutex<()>,
    looking: AtomicBool,
}

/// What a look found.
enum Found {
    /// A newer label file, stored and read.
    New(Box<LabelFile>),
    NoNewer,
    NeedsNewerVersion,
}

/// Says that a look runs, until it ends in whatever way: finished, dropped halfway or by a fault.
struct Looking<'a>(&'a AtomicBool);

impl<'a> Looking<'a> {
    fn start(flag: &'a AtomicBool) -> Self {
        flag.store(true, Ordering::Relaxed);
        Looking(flag)
    }
}

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

impl LabelUpdates {
    /// The label file kept in `folder`, read and in use where it passes its checks.
    pub fn open(folder: Option<PathBuf>, source: LabelSource, by_itself: bool) -> Self {
        let updates = LabelUpdates {
            kept: Kept { folder },
            source,
            by_itself,
            built_in_of: built_in_of(),
            in_use: RwLock::new(None),
            one: tokio::sync::Mutex::new(()),
            looking: AtomicBool::new(false),
        };
        if updates.available() {
            updates.start();
        }
        updates
    }

    /// For the command line: this user's folder and this build's keys.
    pub fn of_this_user() -> Self {
        Self::open(default_folder(), LabelSource::default(), false)
    }

    /// This build can check a label file.
    pub fn available(&self) -> bool {
        !self.source.keys.is_empty()
    }

    fn start(&self) {
        match self.read_kept() {
            Ok(file) => self.use_file(file),
            // A file that no longer passes (damaged, or signed with a key this version does not
            // trust any more) is not used: the built-in labels are, and the next look replaces it.
            Err(why) => {
                tracing::warn!("the label file kept here is not used: {why}");
                self.say_failed(format!("the labels fetched before cannot be used: {why}"));
            }
        }
        if self.by_itself && self.kept.state().first_start.is_none() {
            let first = |s: &mut kept::State| {
                s.first_start.get_or_insert(now_secs());
            };
            if let Err(e) = self.kept.remember(first) {
                tracing::warn!("the first start could not be kept for the label updates: {e}");
            }
        }
    }

    /// The kept file failed at the start: said as a failed look, so that the next one comes six
    /// hours later. One said already stays as it is, or a program started often and never open
    /// that long would put the look off for ever.
    fn say_failed(&self, detail: String) {
        let said = |s: &kept::State| {
            s.last()
                .is_some_and(|l| l.outcome == LabelLookOutcome::Failed)
        };
        if said(&self.kept.state()) {
            return;
        }
        let look = LabelLookView {
            at: now_secs(),
            outcome: LabelLookOutcome::Failed,
            detail: Some(detail),
        };
        let _ = self.kept.remember(|s| s.last_look = Some(look));
    }

    /// The label file in use; `None`: the built-in labels.
    pub(crate) fn in_use(&self) -> Option<Arc<LabelFile>> {
        self.in_use
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn use_file(&self, file: Option<LabelFile>) {
        *self.in_use.write().unwrap_or_else(|e| e.into_inner()) = file.map(Arc::new);
    }

    /// A label file older than the labels built into this version adds nothing to them (a newer
    /// version was installed since).
    fn older_than_built_in(&self, file: &Description) -> bool {
        self.built_in_of.is_some_and(|b| file.labels_of < b)
    }

    /// The label file kept in the folder; `None` where there is none, or one older than the
    /// built-in labels.
    fn read_kept(&self) -> Result<Option<LabelFile>, String> {
        // Twice at most: another window may put a newer file in its place between the reading of
        // the description and of the file it names.
        for last in [false, true] {
            let Some(description) = self.kept.description() else {
                return Ok(None);
            };
            let Some(file) = file::describe(&description, &self.source.keys)?.file else {
                return Ok(None);
            };
            if self.older_than_built_in(&file) {
                return Ok(None);
            }
            match self.kept.file(&file.file) {
                Some(data) => return LabelFile::read(file, &data).map(Some),
                None if last => return Err("the file its description names is not there".into()),
                None => {}
            }
        }
        Ok(None)
    }

    /// Looks for a newer label file and takes it into use: at the source, or in `folder` (its two
    /// files brought there by hand). A second look asked for meanwhile waits for the first.
    pub async fn look(&self, folder: Option<&Path>) -> LabelLookView {
        let _one = self.one.lock().await;
        let _looking = Looking::start(&self.looking);
        self.look_once(folder).await
    }

    async fn look_once(&self, folder: Option<&Path>) -> LabelLookView {
        let done = |outcome, detail| LabelLookView {
            at: now_secs(),
            outcome,
            detail,
        };
        if !self.available() {
            let why = "this build of OpenChainTrail holds no key to check new labels with";
            return done(LabelLookOutcome::Failed, Some(why.into()));
        }
        // Written before anything is sent: a folder that cannot be written to fetches nothing
        // again and again, and a program closed meanwhile is told apart from one never asked.
        let began = now_secs();
        if let Err(e) = self.kept.remember(|s| s.started = Some(began)) {
            return done(LabelLookOutcome::Failed, Some(e.to_string()));
        }
        let look = match self.find(folder).await {
            Ok(Found::New(file)) => {
                self.use_file(Some(*file));
                done(LabelLookOutcome::New, None)
            }
            Ok(Found::NoNewer) => done(LabelLookOutcome::NoNewer, None),
            Ok(Found::NeedsNewerVersion) => done(LabelLookOutcome::NeedsNewerVersion, None),
            Err(why) => done(LabelLookOutcome::Failed, Some(why)),
        };
        match &look.detail {
            Some(why) => tracing::warn!("no new labels: {why}"),
            None => tracing::info!("looked for new labels: {:?}", look.outcome),
        }
        let kept = look.clone();
        if let Err(e) = self.kept.remember(|s| {
            s.started = None;
            s.last_look = Some(kept);
        }) {
            tracing::warn!("the look for new labels could not be kept: {e}");
        }
        look
    }

    async fn find(&self, folder: Option<&Path>) -> Result<Found, String> {
        let from = Place::new(&self.source, folder)?;
        let description = from.read(DESCRIPTION, MAX_DESCRIPTION).await?;
        let Described {
            newest_version,
            file,
        } = file::describe(&description, &self.source.keys)?;
        if let Some(v) = newest_version {
            let _ = self.kept.remember(|s| s.newest_version = Some(v));
        }
        let Some(file) = file else {
            return Ok(Found::NeedsNewerVersion);
        };
        let in_use = self.in_use().map(|f| f.file.edition);
        if self.older_than_built_in(&file) || in_use.is_some_and(|e| e >= file.edition) {
            return Ok(Found::NoNewer);
        }
        // Another window may have fetched it already.
        if let Ok(Some(kept)) = off_the_async_workers(|| self.read_kept())
            && kept.file.edition >= file.edition
        {
            return Ok(Found::New(Box::new(kept)));
        }
        let data = from.read(&file.file, file.bytes.min(MAX_FILE)).await?;
        // Unpacking and reading every pack: not on a worker the other requests need.
        off_the_async_workers(|| {
            let name = file.file.clone();
            let read = LabelFile::read(file, &data)?;
            let built_in = LabelIndex::builtin_listed().map_err(short_reason)?;
            if read.index.listed() < built_in / FEWEST {
                return Err(format!(
                    "it holds {} labels where this version was built with {built_in}: too few to be right",
                    read.index.listed()
                ));
            }
            self.kept
                .store(&description, &name, &data)
                .map_err(|e| e.to_string())?;
            Ok(Found::New(Box::new(read)))
        })
    }

    /// When this program looks next by itself; `None`: it does not.
    fn next_look(&self, automatic: bool, now: u64) -> Option<u64> {
        (self.available() && self.by_itself && automatic).then(|| self.kept.state().next_look(now))
    }

    /// The labels in use, when they are of, and what the looks for newer ones came to.
    /// `automatic`: the weekly look is switched on.
    pub fn view(&self, automatic: bool) -> LabelUpdateView {
        let state = self.kept.state();
        let in_use = self.in_use();
        let looking = self.looking.load(Ordering::Relaxed);
        let available = self.available();
        let current = crate::app_version();
        LabelUpdateView {
            available,
            automatic,
            by_itself: self.by_itself,
            labels_of: in_use
                .as_ref()
                .map(|f| f.file.labels_of)
                .or(self.built_in_of),
            in_use: in_use.map(|f| LabelFileView {
                edition: f.file.edition,
                labels_of: f.file.labels_of,
                commit: f.file.commit.clone(),
                packs: f.file.packs,
                changed: f.changed,
                kept_built_in: f.kept_built_in,
            }),
            looking,
            to_say: available
                && self.by_itself
                && automatic
                && !state.answered
                && state.last().is_none(),
            next_look: self.next_look(automatic, now_secs()),
            // One under way is not one that was cut off.
            last_look: if looking {
                state.last_look.clone()
            } else {
                state.last()
            },
            newer_version: state
                .newest_version
                .filter(|v| update::is_newer(&v.version, &current))
                .map(|v| NewerVersionView {
                    version: v.version,
                    published: v.published,
                    page: update::RELEASES_PAGE.to_string(),
                }),
        }
    }
}

/// What a signed label file comes to in this version ([`check_label_file`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CheckedLabelFile {
    pub labels_of: u64,
    pub commit: String,
    pub packs: usize,
    /// Addresses its packs list.
    pub labels: usize,
    /// Packs that differ from this version's own.
    pub changed: usize,
    /// Packs of it this version could not use.
    pub kept_built_in: usize,
}

/// Reads the label file in `folder` as a look does, with `keys` for this build's own. Nothing is
/// kept or taken into use: the publishing job asks before it publishes one, with a key made for
/// that question (`examples/check_label_file.rs`).
pub async fn check_label_file(
    folder: &Path,
    keys: &[PublicKey],
) -> Result<CheckedLabelFile, String> {
    let from = Place::Folder(folder);
    let description = from.read(DESCRIPTION, MAX_DESCRIPTION).await?;
    let file = file::describe(&description, keys)?
        .file
        .ok_or("it is in a format this version does not read")?;
    let data = from.read(&file.file, file.bytes.min(MAX_FILE)).await?;
    let read = LabelFile::read(file, &data)?;
    Ok(CheckedLabelFile {
        labels_of: read.file.labels_of,
        commit: read.file.commit,
        packs: read.file.packs,
        labels: read.index.listed(),
        changed: read.changed,
        kept_built_in: read.kept_built_in,
    })
}

/// `label-update` in the app's data folder.
pub(crate) fn default_folder() -> Option<PathBuf> {
    Some(ct_store::app_data_dir()?.join("label-update"))
}

/// Where a look reads the two files.
enum Place<'a> {
    Web(ct_providers::HttpClient, &'a str),
    Folder(&'a Path),
}

impl<'a> Place<'a> {
    fn new(source: &'a LabelSource, folder: Option<&'a Path>) -> Result<Self, String> {
        Ok(match folder {
            Some(folder) => Place::Folder(folder),
            None => Place::Web(
                ct_providers::HttpClient::new(ct_providers::HttpConfig {
                    // The whole file on a slow line.
                    timeout: std::time::Duration::from_secs(300),
                    direct: source.direct,
                    ..Default::default()
                })
                .map_err(|e| e.to_string())?,
                &source.address,
            ),
        })
    }

    /// One of the two files, at most `max` bytes of it.
    async fn read(&self, name: &str, max: usize) -> Result<Vec<u8>, String> {
        match self {
            Place::Web(http, address) => http
                .get_bytes(ASKED, &format!("{address}{name}"), max)
                .await
                .map_err(|e| match e {
                    ct_providers::ProviderError::NotFound(_) => {
                        format!("{ASKED} has no file {name} there")
                    }
                    other => short_reason(other),
                }),
            Place::Folder(folder) => {
                let path = folder.join(name);
                let size = std::fs::metadata(&path)
                    .map_err(|_| format!("there is no file {name} in the folder given"))?
                    .len();
                if size > max as u64 {
                    return Err(format!("{name} is larger than such a file can be"));
                }
                std::fs::read(&path)
                    .map_err(|e| format!("{name}: {}", ServiceError::from(e).message))
            }
        }
    }
}

impl AppService {
    /// Whether the weekly look is switched on: unless the person switched it off. Settings that
    /// cannot be read may say so, and then nothing is asked for.
    fn label_updates_automatic(&self) -> bool {
        self.settings
            .try_load()
            .is_ok_and(|s| s.label_updates.unwrap_or(true))
    }

    /// The labels in use, when they are of, and when the app looks for newer ones.
    pub fn label_update_status(&self) -> LabelUpdateView {
        self.label_updates.view(self.label_updates_automatic())
    }

    /// Look for new labels now: the button in Settings and on the start page.
    pub async fn label_update_now(&self) -> Result<LabelUpdateView> {
        self.look_for_labels().await?;
        Ok(self.label_update_status())
    }

    /// Looks for new labels once a week for as long as the program runs: the desktop app starts
    /// it. What a look finds, or why it failed, is in Settings; nothing pops up.
    pub async fn keep_labels_new(&self) {
        loop {
            // First of all a wait: starting up comes before it.
            tokio::time::sleep(ASKED_EVERY).await;
            if let Err(e) = crate::fault::caught(self.label_update_if_due()).await {
                tracing::warn!("the weekly look for new labels failed: {}", e.message);
            }
        }
    }

    /// The weekly look, where one is due.
    pub async fn label_update_if_due(&self) -> Result<()> {
        let now = now_secs();
        let next = self
            .label_updates
            .next_look(self.label_updates_automatic(), now);
        if next.is_some_and(|at| at <= now) {
            self.look_for_labels().await?;
        }
        Ok(())
    }

    /// One look, and what it found taken into use by every trace that starts after it.
    async fn look_for_labels(&self) -> Result<()> {
        if self.label_updates.look(None).await.outcome == LabelLookOutcome::New {
            off_the_async_workers(|| self.reload_labels())?;
        }
        Ok(())
    }

    /// Switch the weekly look on or off.
    pub fn settings_label_updates(&self, req: SetLabelUpdatesRequest) -> Result<LabelUpdateView> {
        self.settings
            .update(|s| s.label_updates = Some(req.automatic))?;
        self.label_updates.kept.remember(|s| s.answered = true)?;
        Ok(self.label_update_status())
    }
}

#[cfg(test)]
mod tests;
