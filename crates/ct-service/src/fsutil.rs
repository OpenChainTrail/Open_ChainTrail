//! Safe writes of the user's own files (labels, case files): atomic replacement with a
//! backup, and a lock file so two writers (two windows, the app and the CLI) never lose each
//! other's changes.

use std::path::{Path, PathBuf};

use crate::error::{Result, ServiceError};

/// Write `contents` to `path` so that readers see the old file or the new one, never half
/// of one: a temporary file in the same folder, synced, then renamed over it. The previous
/// version is kept as `<name>.bak`.
pub fn write_atomic(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    replace_atomic(path, contents.as_ref(), true)
}

/// [`write_atomic`] without the `<name>.bak` copy: for large files only their newest version
/// is kept of (a saved trace, its workspace), so the earlier one is not copied first.
pub fn write_atomic_no_backup(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    replace_atomic(path, contents.as_ref(), false)
}

fn replace_atomic(path: &Path, contents: &[u8], backup: bool) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    // Unique per write, not only per process: two threads never share a temporary file.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    {
        let mut f = ct_store::owner_only(
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true),
        )
        .open(&tmp)?;
        if let Err(e) = f.write_all(contents).and_then(|_| f.sync_all()) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if backup && path.exists() {
        let _ = std::fs::copy(path, dir.join(format!("{name}.bak")));
    }
    retry_denied(|| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    // The rename itself is kept through a power cut only once the folder is synced (Unix;
    // Windows has no handle for it and makes renames durable by itself).
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Write a file the user chose a place for (an export, a recording) so that a file already
/// there is replaced whole or not at all: a temporary file beside it, synced, then renamed over
/// it. A write that fails half-way (a full disk) leaves the earlier file as it was. No backup
/// copy is kept: the folder is the user's. Where the folder takes no second file (so no
/// temporary one), the file is written in place, as it would be without this.
pub fn write_export(path: &Path, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = temp_beside(path);
    let mut f = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
    {
        Ok(f) => f,
        Err(_) => return std::fs::write(path, contents),
    };
    if let Err(e) = f.write_all(contents.as_ref()).and_then(|_| f.sync_all()) {
        drop(f);
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    drop(f);
    retry_denied(|| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    #[cfg(unix)]
    if let Ok(d) = std::fs::File::open(dir_of(path)) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// The folder a file is in (the current one for a bare name).
fn dir_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// A name for a temporary file beside `path`: unique per write, not only per process, so two
/// threads never share one.
fn temp_beside(path: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    dir_of(path).join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// How often, and how far apart, a step Windows refused is tried again: one second in all.
const DENIED_TRIES: u32 = 20;
const DENIED_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// Windows refuses to replace, create or delete a file that another program holds open at
/// that moment ("Access is denied", or a sharing violation): a virus scanner or indexer
/// reading what was just written, or a file just deleted whose last handle is not closed yet.
/// It is free a moment later, so such a step is tried again for up to a second before the
/// refusal is reported. Elsewhere "permission denied" means what it says and is reported at
/// once.
fn retry_denied<T>(step: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    retry_while(step, held_by_another, DENIED_TRIES, DENIED_WAIT)
}

/// Runs `step` until it succeeds, fails with an error `again` does not accept, or has been
/// tried `tries` more times after the first; the last error is the one returned.
fn retry_while<T>(
    mut step: impl FnMut() -> std::io::Result<T>,
    again: impl Fn(&std::io::Error) -> bool,
    tries: u32,
    wait: std::time::Duration,
) -> std::io::Result<T> {
    let mut tried = 0;
    loop {
        match step() {
            Err(e) if tried < tries && again(&e) => {
                tried += 1;
                std::thread::sleep(wait);
            }
            done => return done,
        }
    }
}

/// Whether an error is Windows' refusal of a file in use (see `retry_denied`).
fn held_by_another(e: &std::io::Error) -> bool {
    /// `ERROR_SHARING_VIOLATION`: Windows' other answer for a file another program has open.
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows)
        && (e.kind() == std::io::ErrorKind::PermissionDenied
            || e.raw_os_error() == Some(SHARING_VIOLATION))
}

/// Holds a lock file while a file is read, changed and written: an operating-system lock on
/// the open file, which the system itself releases when the holder ends, however it ends. So
/// a lock is never "stale" and never taken from a holder that is only slow (audit LA-10, ST-6:
/// it used to be taken over after 30 seconds by the file's age).
#[derive(Debug)]
pub(crate) struct FileLock {
    /// Keeps the lock for as long as it is open.
    file: std::fs::File,
    /// Read only where the lock file is removed on release (`Drop`, Unix).
    #[cfg_attr(not(unix), allow(dead_code))]
    path: PathBuf,
}

/// How long a taken lock is waited for: 100 tries, 5 seconds in all.
const LOCK_TRIES: u32 = 100;
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

impl FileLock {
    /// Takes `lock` (waiting up to 5 seconds); `busy` is the message when it stays taken.
    pub(crate) fn acquire(lock: PathBuf, busy: &str) -> Result<Self> {
        for _ in 0..LOCK_TRIES {
            // A lock file just removed can still be on its way out on Windows: opening it is
            // then refused for a moment (`retry_denied`).
            let file = retry_denied(|| {
                ct_store::owner_only(
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(false),
                )
                .open(&lock)
            })?;
            match file.try_lock() {
                // The file locked must still be the one at the path: its last holder may
                // have removed it between our opening it and locking it, and then another
                // writer can hold the lock on a new file of that name.
                Ok(()) if same_file(&file, &lock) => return Ok(FileLock { file, path: lock }),
                Ok(()) => {}
                Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(LOCK_WAIT),
                // A folder whose file system has no locks (some network shares): the write
                // goes on without one, as it must (each file is still replaced whole).
                Err(std::fs::TryLockError::Error(e)) => {
                    tracing::warn!(
                        "files cannot be locked in the data folder ({e}); writing without a lock"
                    );
                    return Ok(FileLock { file, path: lock });
                }
            }
        }
        Err(ServiceError::internal(busy))
    }
}

/// Whether the open `file` is the one `path` names now.
#[cfg(unix)]
fn same_file(file: &std::fs::File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
        _ => false,
    }
}

/// Elsewhere the lock file is never removed (see `Drop`), so it is always the same file.
#[cfg(not(unix))]
fn same_file(_file: &std::fs::File, _path: &Path) -> bool {
    true
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // The lock file is removed while its lock is still held, and only when the name
        // still leads to this file: never another holder's. Where that cannot be told
        // (Windows) the empty file stays; the lock itself ends with the handle either way.
        #[cfg(unix)]
        if same_file(&self.file, &self.path) {
            let _ = std::fs::remove_file(&self.path);
        }
        let _ = self.file.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};
    use std::time::Duration;

    fn denied() -> Error {
        Error::from(ErrorKind::PermissionDenied)
    }

    fn is_denied(e: &Error) -> bool {
        e.kind() == ErrorKind::PermissionDenied
    }

    #[test]
    fn a_backup_is_kept_only_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.json");
        let bak = dir.path().join("a.json.bak");
        write_atomic(&path, b"1").unwrap();
        write_atomic(&path, b"2").unwrap();
        assert_eq!(std::fs::read(&bak).unwrap(), b"1");
        std::fs::remove_file(&bak).unwrap();
        write_atomic_no_backup(&path, b"3").unwrap();
        assert!(!bak.exists());
        assert_eq!(std::fs::read(&path).unwrap(), b"3");
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
        assert_eq!(left.len(), 1, "no temporary file left");
    }

    #[test]
    fn a_refused_step_is_tried_again_until_it_goes_through() {
        let mut calls = 0;
        let out = retry_while(
            || {
                calls += 1;
                if calls < 3 { Err(denied()) } else { Ok(calls) }
            },
            is_denied,
            20,
            Duration::ZERO,
        );
        assert_eq!(out.unwrap(), 3);
    }

    #[test]
    fn a_step_refused_every_time_reports_the_refusal() {
        let mut calls = 0;
        let out: std::io::Result<()> = retry_while(
            || {
                calls += 1;
                Err(denied())
            },
            is_denied,
            20,
            Duration::ZERO,
        );
        assert_eq!(out.unwrap_err().kind(), ErrorKind::PermissionDenied);
        // The first try and twenty more: it ends.
        assert_eq!(calls, 21);
    }

    #[test]
    fn any_other_error_is_reported_at_once() {
        let mut calls = 0;
        let out: std::io::Result<()> = retry_while(
            || {
                calls += 1;
                Err(Error::from(ErrorKind::NotFound))
            },
            is_denied,
            20,
            Duration::ZERO,
        );
        assert_eq!(out.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(calls, 1);
    }

    /// Only Windows refuses a file in use this way: elsewhere "permission denied" is a real
    /// lack of permission (a read-only folder) and must not be waited on.
    #[test]
    fn only_windows_refusals_of_a_file_in_use_are_waited_on() {
        assert_eq!(held_by_another(&denied()), cfg!(windows));
        assert_eq!(
            held_by_another(&Error::from_raw_os_error(32)),
            cfg!(windows)
        );
        assert!(!held_by_another(&Error::from(ErrorKind::NotFound)));
        assert!(!held_by_another(&Error::from(ErrorKind::AlreadyExists)));
    }

    #[test]
    fn a_write_replaces_the_file_and_keeps_the_previous_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("case.json");
        write_atomic(&path, "one").unwrap();
        write_atomic(&path, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("case.json.bak")).unwrap(),
            "one"
        );
        // No temporary file is left behind.
        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// An export replaces a file whole and leaves nothing else behind; one that cannot take
    /// its place leaves what is there untouched (audit ST-10).
    #[test]
    fn an_export_replaces_the_file_whole_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("report.pdf");
        std::fs::write(&path, "earlier").unwrap();
        write_export(&path, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        // The place is taken by a folder: the write fails, and nothing is left or changed.
        let taken = dir.path().join("taken");
        std::fs::create_dir(&taken).unwrap();
        std::fs::write(taken.join("inside"), "kept").unwrap();
        assert!(write_export(&taken, "x").is_err());
        assert_eq!(
            std::fs::read_to_string(taken.join("inside")).unwrap(),
            "kept"
        );
        let mut names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["report.pdf", "taken"]);
        // A bare file name is written in the current folder's terms.
        assert_eq!(dir_of(Path::new("recording.json")), Path::new("."));
    }

    #[test]
    fn a_lock_is_exclusive_and_free_again_once_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("case.lock");
        let held = FileLock::acquire(lock.clone(), "busy").unwrap();
        assert!(lock.exists());
        drop(held);
        assert_eq!(lock.exists(), cfg!(not(unix)));
        // Many writers at once: each gets it in turn, none is refused, never two together.
        let holders = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let lock = lock.clone();
                let holders = holders.clone();
                std::thread::spawn(move || {
                    use std::sync::atomic::Ordering::SeqCst;
                    for _ in 0..5 {
                        let held = FileLock::acquire(lock.clone(), "busy").unwrap();
                        assert_eq!(holders.fetch_add(1, SeqCst), 0);
                        std::thread::yield_now();
                        assert_eq!(holders.fetch_sub(1, SeqCst), 1);
                        drop(held);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(lock.exists(), cfg!(not(unix)));
    }

    /// A lock file left by a program that ended without releasing it holds nobody off,
    /// whatever its age (also one dated in the future, which never counted as stale): the
    /// system released the lock itself. And a held lock is never taken over, however old.
    #[test]
    fn a_left_lock_file_is_taken_at_once_and_a_held_one_never() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("case.lock");
        let left = std::fs::File::create(&lock).unwrap();
        left.set_modified(std::time::SystemTime::now() + Duration::from_secs(3600))
            .unwrap();
        drop(left);
        let started = std::time::Instant::now();
        let held = FileLock::acquire(lock.clone(), "busy").unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        // Held and old: the file's age no longer lets a waiter in.
        held.file
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
            .unwrap();
        let e = FileLock::acquire(lock.clone(), "busy").unwrap_err();
        assert_eq!(e.to_string(), "busy");
        assert!(lock.exists());
        drop(held);
        drop(FileLock::acquire(lock, "busy").unwrap());
    }

    /// A holder never removes a lock file that is not its own (its name given to another
    /// file meanwhile).
    #[cfg(unix)]
    #[test]
    fn dropping_a_lock_leaves_another_holders_file() {
        let dir = tempfile::tempdir().unwrap();
        let lock = dir.path().join("case.lock");
        let first = FileLock::acquire(lock.clone(), "busy").unwrap();
        std::fs::remove_file(&lock).unwrap();
        let second = FileLock::acquire(lock.clone(), "busy").unwrap();
        drop(first);
        assert!(lock.exists());
        assert!(FileLock::acquire(lock.clone(), "busy").is_err());
        drop(second);
        assert!(!lock.exists());
    }
}
