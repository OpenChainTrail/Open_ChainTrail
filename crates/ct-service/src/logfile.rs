//! The desktop app's log file (`chaintrail.log` in the app's data folder): warnings and errors,
//! kept small. When the file passes [`MAX_LOG_BYTES`] it is moved to `chaintrail.log.1`
//! (replacing the older one) and a new file is started, so at most two files of that size are
//! ever kept. "Forget my data" in Settings empties both ([`forget`]).

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Size at which the log file is moved aside and a new one started.
pub const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

/// A log file that moves itself aside at `max` bytes.
pub struct RotatingLog {
    path: PathBuf,
    max: u64,
    file: File,
    len: u64,
}

impl RotatingLog {
    /// Opens (or creates) the log at `path` for appending; a file already past `max` is moved
    /// aside first.
    pub fn open(path: &Path, max: u64) -> io::Result<Self> {
        if std::fs::metadata(path).is_ok_and(|m| m.len() >= max) {
            std::fs::rename(path, older(path))?;
        }
        let file = open_private(path)?;
        let len = file.metadata()?.len();
        Ok(RotatingLog {
            path: path.to_path_buf(),
            max,
            file,
            len,
        })
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        std::fs::rename(&self.path, older(&self.path))?;
        self.file = open_private(&self.path)?;
        self.len = 0;
        Ok(())
    }
}

/// Open `path` for appending, created readable by its owner only (0600 on Unix).
fn open_private(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

impl Write for RotatingLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.len > 0 && self.len + buf.len() as u64 > self.max {
            // A failed move keeps writing to the same file rather than losing the line.
            let _ = self.rotate();
        }
        let n = self.file.write(buf)?;
        self.len += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// The older file next to `path` (`chaintrail.log.1`).
pub fn older(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    PathBuf::from(name)
}

/// Empties the log at `path` and removes the older one. The file itself stays (the running
/// app keeps writing to it), so it is cut to nothing rather than deleted.
pub fn forget(path: &Path) -> io::Result<()> {
    match OpenOptions::new().write(true).truncate(true).open(path) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    match std::fs::remove_file(older(path)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_moves_aside_at_its_size_and_can_be_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("chaintrail.log");
        let mut log = RotatingLog::open(&path, 100).unwrap();
        for _ in 0..3 {
            log.write_all(&[b'a'; 60]).unwrap();
        }
        log.flush().unwrap();
        // 60 bytes, then 60 more would pass 100: moved aside; again for the third.
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 60);
        assert_eq!(std::fs::metadata(older(&path)).unwrap().len(), 60);
        // A file already past the size is moved aside when opened.
        std::fs::write(&path, [b'b'; 150]).unwrap();
        let _log = RotatingLog::open(&path, 100).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert_eq!(std::fs::metadata(older(&path)).unwrap().len(), 150);
        // Other users of the computer cannot read it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }

        forget(&path).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        assert!(!older(&path).exists());
        // Nothing there is not an error.
        forget(&dir.path().join("none.log")).unwrap();
    }
}
