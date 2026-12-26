//! The label file in use, kept on this computer (`label-update` in the app's data folder) with
//! what the program remembers of its looks. Nothing in it is about the person or their lookups.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::file::{DESCRIPTION, MAX_DESCRIPTION, MAX_FILE, NewestVersion};
use crate::error::{Result, ServiceError};
use crate::fsutil::{FileLock, write_atomic_no_backup};
use crate::views::{LabelLookOutcome, LabelLookView};

/// What is remembered between two looks (`state.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct State {
    /// The first start of a program that looks by itself.
    pub first_start: Option<u64>,
    /// A look that has begun and not ended.
    pub started: Option<u64>,
    pub last_look: Option<LabelLookView>,
    /// The person has decided: pressed the button, or set the switch.
    pub answered: bool,
    /// The newest version of ChainTrail the last description named.
    pub newest_version: Option<NewestVersion>,
}

/// From one look to the next.
pub(super) const EVERY: u64 = 7 * 86_400;
/// From a look that failed to the next.
pub(super) const AFTER_A_FAILURE: u64 = 6 * 3_600;
/// From the first start to the first look: what the start page says about it has been there.
pub(super) const AFTER_THE_FIRST_START: u64 = 3_600;

impl State {
    /// The last look, one that was cut off (the program closed meanwhile) included.
    pub fn last(&self) -> Option<LabelLookView> {
        match (self.started, &self.last_look) {
            (Some(at), last) if last.as_ref().is_none_or(|l| l.at <= at) => Some(LabelLookView {
                at,
                outcome: LabelLookOutcome::Failed,
                detail: Some("OpenChainTrail was closed before it was done".into()),
            }),
            (_, last) => last.clone(),
        }
    }

    /// When the next look is due. A time in the future (the clock was set back since) says
    /// nothing: the look is due now.
    pub fn next_look(&self, now: u64) -> u64 {
        let (from, wait) = match self.last() {
            Some(l) if l.outcome == LabelLookOutcome::Failed => (l.at, AFTER_A_FAILURE),
            Some(l) => (l.at, EVERY),
            None => match self.first_start {
                Some(at) => (at, AFTER_THE_FIRST_START),
                None => (now, AFTER_THE_FIRST_START),
            },
        };
        if from > now { now } else { from + wait }
    }
}

/// The folder; `None` where the computer has no place for one.
#[derive(Debug, Clone)]
pub(super) struct Kept {
    pub folder: Option<PathBuf>,
}

const STATE: &str = "state.json";

impl Kept {
    fn folder(&self) -> Result<&Path> {
        self.folder
            .as_deref()
            .ok_or_else(|| ServiceError::internal("no user data folder found"))
    }

    fn lock(folder: &Path) -> Result<FileLock> {
        FileLock::acquire(
            folder.join("label-update.lock"),
            "another OpenChainTrail window is saving new labels; try again",
        )
    }

    /// What is remembered; nothing where there is no file, or one that cannot be read.
    pub fn state(&self) -> State {
        self.folder
            .as_ref()
            .and_then(|f| std::fs::read(f.join(STATE)).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Changes what is remembered, under the folder's lock.
    pub fn remember(&self, change: impl FnOnce(&mut State)) -> Result<()> {
        let folder = self.folder()?;
        ct_store::create_private_dir(folder)?;
        let _lock = Self::lock(folder)?;
        let mut state = self.state();
        change(&mut state);
        let json =
            serde_json::to_vec_pretty(&state).map_err(|e| ServiceError::internal(e.to_string()))?;
        write_atomic_no_backup(&folder.join(STATE), json)?;
        Ok(())
    }

    /// The description kept, as it was received; `None` where there is none.
    pub fn description(&self) -> Option<Vec<u8>> {
        read_up_to(&self.folder.as_ref()?.join(DESCRIPTION), MAX_DESCRIPTION)
    }

    /// The label file `name` kept beside it.
    pub fn file(&self, name: &str) -> Option<Vec<u8>> {
        read_up_to(&self.folder.as_ref()?.join(name), MAX_FILE)
    }

    /// Keeps a label file and its description in place of the ones before. The file goes first
    /// and the description after it, so that a description never names a file that is not there.
    pub fn store(&self, description: &[u8], name: &str, data: &[u8]) -> Result<()> {
        let folder = self.folder()?;
        ct_store::create_private_dir(folder)?;
        let _lock = Self::lock(folder)?;
        write_atomic_no_backup(&folder.join(name), data)?;
        write_atomic_no_backup(&folder.join(DESCRIPTION), description)?;
        // The files before it: only names a label file has, and a file that cannot be removed
        // (another window reads it) goes the next time.
        for entry in std::fs::read_dir(folder)?.flatten() {
            let other = entry.file_name();
            let is_label_file = other
                .to_str()
                .is_some_and(|n| n.starts_with("labels-") && n.ends_with(".json.gz") && n != name);
            if is_label_file {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        Ok(())
    }
}

/// The file's bytes, where it is there and no larger than `max`.
fn read_up_to(path: &Path, max: usize) -> Option<Vec<u8>> {
    let size = std::fs::metadata(path).ok()?.len();
    (size <= max as u64).then(|| std::fs::read(path).ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(at: u64, outcome: LabelLookOutcome) -> LabelLookView {
        LabelLookView {
            at,
            outcome,
            detail: None,
        }
    }

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn the_next_look_is_a_week_on_and_sooner_after_a_failure() {
        // Never looked: an hour after the first start.
        let new = State {
            first_start: Some(NOW - 600),
            ..State::default()
        };
        assert_eq!(new.next_look(NOW), NOW + 3_000);
        // The first start could not be kept: not due, whenever it is asked.
        assert!(State::default().next_look(NOW) > NOW);
        for (outcome, wait) in [
            (LabelLookOutcome::New, EVERY),
            (LabelLookOutcome::NoNewer, EVERY),
            (LabelLookOutcome::NeedsNewerVersion, EVERY),
            (LabelLookOutcome::Failed, AFTER_A_FAILURE),
        ] {
            let s = State {
                last_look: Some(look(NOW - 60, outcome)),
                ..new.clone()
            };
            assert_eq!(s.next_look(NOW), NOW - 60 + wait, "{outcome:?}");
        }
    }

    /// The clock was set back: what was remembered lies in the future, and the look is due.
    #[test]
    fn a_look_in_the_future_does_not_put_the_next_one_off() {
        let ahead = NOW + 400 * 86_400;
        let s = State {
            last_look: Some(look(ahead, LabelLookOutcome::NoNewer)),
            ..State::default()
        };
        assert_eq!(s.next_look(NOW), NOW);
        let s = State {
            first_start: Some(ahead),
            ..State::default()
        };
        assert_eq!(s.next_look(NOW), NOW);
    }

    /// The program was closed in the middle of a look: said as such, and tried again after the
    /// time a failure waits, not at once and not only after a week.
    #[test]
    fn a_look_that_was_cut_off_counts_as_failed() {
        let s = State {
            started: Some(NOW - 60),
            last_look: Some(look(NOW - EVERY, LabelLookOutcome::New)),
            ..State::default()
        };
        let last = s.last().unwrap();
        assert_eq!(
            (last.at, last.outcome),
            (NOW - 60, LabelLookOutcome::Failed)
        );
        assert_eq!(s.next_look(NOW), NOW - 60 + AFTER_A_FAILURE);
        // One that ended since is the last one.
        let s = State {
            last_look: Some(look(NOW, LabelLookOutcome::New)),
            started: Some(NOW - 60),
            ..State::default()
        };
        assert_eq!(s.last().unwrap().outcome, LabelLookOutcome::New);
    }

    #[test]
    fn what_is_remembered_is_kept_and_a_damaged_file_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept {
            folder: Some(dir.path().join("label-update")),
        };
        assert_eq!(kept.state(), State::default());
        kept.remember(|s| s.first_start = Some(7)).unwrap();
        kept.remember(|s| s.answered = true).unwrap();
        let s = kept.state();
        assert_eq!((s.first_start, s.answered), (Some(7), true));
        let file = dir.path().join("label-update").join(STATE);
        std::fs::write(&file, "{\"first_start\":").unwrap();
        assert_eq!(kept.state(), State::default());
        // One with fields of a later version is read for what it says.
        std::fs::write(&file, "{\"first_start\":9,\"later\":true}").unwrap();
        assert_eq!(kept.state().first_start, Some(9));
        // No folder: nothing is remembered, and saying so is an error, not a fault.
        let none = Kept { folder: None };
        assert_eq!(none.state(), State::default());
        assert!(none.remember(|s| s.answered = true).is_err());
        assert!(none.store(b"", "labels-1.json.gz", b"").is_err());
    }

    /// One label file is kept, with its description; what is not one is left alone.
    #[test]
    fn a_new_file_takes_the_place_of_the_one_before() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept {
            folder: Some(dir.path().to_path_buf()),
        };
        assert!(kept.description().is_none());
        std::fs::write(dir.path().join("notes.json.gz"), "mine").unwrap();
        kept.store(b"first", "labels-20261227-000000.json.gz", b"1")
            .unwrap();
        kept.store(b"second", "labels-20270103-000000.json.gz", b"22")
            .unwrap();
        assert_eq!(kept.description().unwrap(), b"second");
        assert_eq!(kept.file("labels-20270103-000000.json.gz").unwrap(), b"22");
        assert!(kept.file("labels-20261227-000000.json.gz").is_none());
        assert!(dir.path().join("notes.json.gz").exists());
        // A description far larger than one can be is not read.
        std::fs::write(
            dir.path().join(DESCRIPTION),
            vec![b' '; MAX_DESCRIPTION + 1],
        )
        .unwrap();
        assert!(kept.description().is_none());
    }
}
