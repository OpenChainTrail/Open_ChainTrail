//! The data file of the built-in address sets (ADR-0092): found beside the program, checked
//! against the digests the program was built with, and mapped into memory, where the sets are
//! searched in place. The file ships with the program (in its installer, never as a download);
//! a program that cannot find it, or finds another file, says so and labels nothing from it.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::compact::file::{self, Expected, FILE_NAME, Part};

/// What this program was built with (`build.rs`).
pub(crate) static EXPECTED: Expected = include!(concat!(env!("OUT_DIR"), "/builtin_sets.rs"));

/// A folder the program knows holds the file (the desktop app's resource folder), set before
/// the built-in labels are first read.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// The file, opened, checked and mapped once per process.
static OPENED: OnceLock<Result<SetsFile, String>> = OnceLock::new();

/// Tells the program where it is installed with its resources: the folder that holds
/// `chaintrail-address-sets.bin` (the desktop app's resource folder). Looked at first; call it
/// before the built-in labels are first read. Returns false when it was set already or the
/// file has been opened.
pub fn set_sets_folder(folder: impl Into<PathBuf>) -> bool {
    OPENED.get().is_none() && FOLDER.set(folder.into()).is_ok()
}

/// The file's name.
pub fn sets_file_name() -> &'static str {
    FILE_NAME
}

/// SHA-256 of the file this program was built with, as hex (`sha256sum` gives the same).
pub fn sets_file_sha256() -> &'static str {
    EXPECTED.sha256
}

/// Where the file in use lies, once the built-in labels have been read.
pub fn sets_file_path() -> Option<&'static Path> {
    OPENED
        .get()
        .and_then(|r| r.as_ref().ok())
        .map(|f| f.path.as_path())
}

/// The places looked in, in order: the folder the program set, the program's own folder, and
/// the build's output folder (tests and `cargo run`, which use the file where it was made).
pub(crate) fn candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(folder) = FOLDER.get() {
        out.push(folder.join(FILE_NAME));
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        out.push(dir.join(FILE_NAME));
    }
    out.push(PathBuf::from(EXPECTED.built));
    out.dedup();
    out
}

/// The built-in file, opened and checked on the first call (every set's digest, read in
/// parallel). An error says where it was looked for, or how it differs.
pub(crate) fn opened() -> Result<&'static SetsFile, String> {
    OPENED
        .get_or_init(|| {
            let looked = candidates();
            let Some(path) = looked.iter().find(|p| p.is_file()) else {
                let places: Vec<String> = looked.iter().map(|p| p.display().to_string()).collect();
                return Err(format!(
                    "the file of address sets that ships with OpenChainTrail, {FILE_NAME}, is missing: \
                     reinstall OpenChainTrail. It is installed with the program; a program built from \
                     source uses the one in its build folder, and a copy of the program needs that \
                     file beside it. Looked in: {}",
                    places.join("; ")
                ));
            };
            SetsFile::open(path, &EXPECTED)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The data file, mapped, with what its index names.
pub(crate) struct SetsFile {
    path: PathBuf,
    map: memmap2::Mmap,
    sets: &'static [Part],
    /// Kept open while the map is in use (on Windows, so that no one can write to it).
    _file: File,
}

impl SetsFile {
    /// Opens the file at `path` and checks it is `expected`: its length, then the SHA-256 of
    /// its head and of every set, read from the file (not through the map, so the check adds
    /// nothing to the memory the program holds), several sets at a time. Only then is the map
    /// handed out.
    pub(crate) fn open(path: &Path, expected: &'static Expected) -> Result<Self, String> {
        let shown = path.display();
        let file = open_read_only(path).map_err(|e| format!("{shown}: {e}"))?;
        let len = file.metadata().map_err(|e| format!("{shown}: {e}"))?.len();
        let other = |what: String| {
            format!(
                "{shown} is not the file of address sets this program was built with ({what}): \
                 reinstall OpenChainTrail"
            )
        };
        if len != expected.bytes {
            return Err(other(format!("{len} bytes, not {} bytes", expected.bytes)));
        }
        let map = map_read_only(&file).map_err(|e| format!("{shown}: {e}"))?;
        if map.len() as u64 != len {
            return Err(other("its map is not the whole file".into()));
        }
        let mut parts = Vec::with_capacity(expected.sets.len() + 1);
        parts.push(expected.head);
        parts.extend_from_slice(expected.sets);
        if let Some(bad) = check_parts(&file, &parts).map_err(|e| format!("{shown}: {e}"))? {
            return Err(other(match bad.name {
                "" => "its index differs".into(),
                name => format!("set {name} differs"),
            }));
        }
        // The head checked, its index is the one built: the sets lie where the program says.
        let index = file::read_index(&map[..expected.head.len as usize], len).map_err(other)?;
        let listed = index.len() == expected.sets.len()
            && index
                .iter()
                .zip(expected.sets)
                .all(|(e, p)| e.name == p.name && e.offset == p.offset && e.len == p.len);
        if !listed {
            return Err(other("its index names other sets".into()));
        }
        // A search reads a few places of a set: no read-ahead around them.
        #[cfg(unix)]
        let _ = map.advise(memmap2::Advice::Random);
        Ok(Self {
            path: path.to_path_buf(),
            map,
            sets: expected.sets,
            _file: file,
        })
    }

    /// `(name, bytes)` of every set, in the index's order.
    pub(crate) fn sets(&'static self) -> Vec<(&'static str, &'static [u8])> {
        self.sets
            .iter()
            .map(|p| {
                let (at, len) = (p.offset as usize, p.len as usize);
                (p.name, &self.map[at..at + len])
            })
            .collect()
    }
}

/// Opens the file for reading. On Windows others may read or delete (rename) it while it is
/// open, never write to it.
fn open_read_only(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ | FILE_SHARE_DELETE: no FILE_SHARE_WRITE.
        options.share_mode(0x1 | 0x4);
    }
    options.open(path)
}

/// The one memory map of the program (ADR-0092).
#[allow(unsafe_code)]
fn map_read_only(file: &File) -> std::io::Result<memmap2::Mmap> {
    // SAFETY: a map is undefined behaviour if the file under it changes while it is in use.
    // The file is the program's own, installed with it and opened read-only; on Windows it is
    // held open without letting anyone write to it. Its bytes are checked against the digests
    // built into the program before any set is read from the map. Replacing the file (an
    // update writes a new file and renames it into place) leaves this map on the old one.
    // What is left is someone who may write to the program's own folder writing into the file
    // in place while the program runs; that person could replace the program as well.
    unsafe { memmap2::Mmap::map(file) }
}

/// Reads `len` bytes of `file` from `offset` into `buf` (its first `len`), wherever the
/// file's cursor is, so that threads read one file at once.
fn read_at(file: &File, buf: &mut [u8], offset: u64) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_exact_at(file, buf, offset)
    }
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < buf.len() {
            let n = std::os::windows::fs::FileExt::seek_read(
                file,
                &mut buf[done..],
                offset + done as u64,
            )?;
            if n == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
            }
            done += n;
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (file, buf, offset);
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// The SHA-256 of one part of the file, read a piece at a time.
fn part_sha256(file: &File, part: &Part, buf: &mut [u8]) -> std::io::Result<[u8; 32]> {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    let mut at = part.offset;
    let end = part.offset + part.len;
    while at < end {
        let n = buf.len().min((end - at) as usize);
        read_at(file, &mut buf[..n], at)?;
        hasher.update(&buf[..n]);
        at += n as u64;
    }
    Ok(hasher.finalize().into())
}

/// The first part whose digest differs, or none: the parts shared among a few threads by
/// their bytes, the largest first.
fn check_parts(file: &File, parts: &[Part]) -> std::io::Result<Option<Part>> {
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .clamp(1, 8);
    let mut order: Vec<&Part> = parts.iter().collect();
    order.sort_by_key(|p| std::cmp::Reverse(p.len));
    let mut shares: Vec<(u64, Vec<&Part>)> = vec![(0, Vec::new()); threads];
    for part in order {
        let least = shares
            .iter_mut()
            .min_by_key(|(bytes, _)| *bytes)
            .expect("one thread at least");
        least.0 += part.len;
        least.1.push(part);
    }
    std::thread::scope(|s| {
        let workers: Vec<_> = shares
            .into_iter()
            .filter(|(_, share)| !share.is_empty())
            .map(|(_, share)| {
                s.spawn(move || -> std::io::Result<Option<Part>> {
                    let mut buf = vec![0u8; 1 << 20];
                    for part in share {
                        if part_sha256(file, part, &mut buf)? != part.sha256 {
                            return Ok(Some(*part));
                        }
                    }
                    Ok(None)
                })
            })
            .collect();
        let mut first = None;
        for w in workers {
            let found = w.join().expect("a digest thread does not panic")?;
            first = first.or(found);
        }
        Ok(first)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A data file made in a test from sets of records, and what a program built with it holds.
    fn made(sets: &[(&'static str, Vec<u8>)]) -> (Vec<u8>, Expected) {
        let sizes: Vec<(&str, u64)> = sets.iter().map(|(n, b)| (*n, b.len() as u64)).collect();
        let head = file::head(&sizes).unwrap();
        let mut bytes = head.clone();
        let mut parts = Vec::new();
        for (name, b) in sets {
            parts.push(Part {
                name,
                offset: bytes.len() as u64,
                len: b.len() as u64,
                sha256: file::sha256(b),
            });
            bytes.extend_from_slice(b);
        }
        let expected = Expected {
            built: "",
            bytes: bytes.len() as u64,
            sha256: Box::leak(file::hex(&file::sha256(&bytes)).into_boxed_str()),
            head: Part {
                name: "",
                offset: 0,
                len: head.len() as u64,
                sha256: file::sha256(&head),
            },
            sets: Box::leak(parts.into_boxed_slice()),
        };
        (bytes, expected)
    }

    fn sample() -> (Vec<u8>, &'static Expected) {
        let a = crate::compact::encode::encode(&[[1u8; 8], [2u8; 8]].concat(), 8).unwrap();
        let b = crate::compact::encode::encode(&[[3u8; 20], [4u8; 20]].concat(), 20).unwrap();
        let (bytes, expected) = made(&[("a.bin", a), ("b.bin", b)]);
        (bytes, Box::leak(Box::new(expected)))
    }

    fn written(dir: &tempfile::TempDir, bytes: &[u8]) -> PathBuf {
        let path = dir.path().join(FILE_NAME);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// The file as built opens, and its sets are the bytes written, found by their index.
    #[test]
    fn a_file_as_built_is_opened_and_its_sets_read() {
        let (bytes, expected) = sample();
        let dir = tempfile::tempdir().unwrap();
        let opened = SetsFile::open(&written(&dir, &bytes), expected).unwrap();
        let opened: &'static SetsFile = Box::leak(Box::new(opened));
        let sets = opened.sets();
        assert_eq!(sets.len(), 2);
        for ((name, got), part) in sets.iter().zip(expected.sets) {
            assert_eq!(*name, part.name);
            assert_eq!(file::sha256(got), part.sha256);
            let set = crate::compact::CompactSet::parse(got).unwrap();
            assert_eq!(set.len(), 2);
        }
        let index = file::read_index(&bytes, bytes.len() as u64).unwrap();
        assert_eq!(index[1].name, "b.bin");
        assert_eq!(index[1].offset, expected.sets[1].offset);
    }

    /// A file changed anywhere, cut short, made longer or of another index is refused, and the
    /// words say which part differs; a file that is not there is an error, not an empty set.
    #[test]
    fn a_changed_file_is_refused() {
        let (bytes, expected) = sample();
        let dir = tempfile::tempdir().unwrap();
        for at in [
            0,
            5,
            20,
            expected.sets[0].offset as usize + 3,
            bytes.len() - 1,
        ] {
            let mut changed = bytes.clone();
            changed[at] ^= 0x10;
            let e = SetsFile::open(&written(&dir, &changed), expected)
                .err()
                .unwrap();
            assert!(e.contains("not the file of address sets"), "{e}");
            let part = if at < expected.head.len as usize {
                "its index differs"
            } else if at < expected.sets[1].offset as usize {
                "set a.bin differs"
            } else {
                "set b.bin differs"
            };
            assert!(e.contains(part), "byte {at}: {e}");
        }
        for len in [0, bytes.len() - 1, bytes.len() + 1] {
            let mut other = bytes.clone();
            other.resize(len, 0);
            let e = SetsFile::open(&written(&dir, &other), expected)
                .err()
                .unwrap();
            assert!(e.contains(&format!("{len} bytes, not")), "{e}");
        }
        let e = SetsFile::open(&dir.path().join("missing.bin"), expected)
            .err()
            .unwrap();
        assert!(e.contains("missing.bin"), "{e}");
    }

    /// The index tiles the file: a set that does not start where the one before ends, or a
    /// file longer than its sets, is not read.
    #[test]
    fn an_index_that_does_not_tile_the_file_is_refused() {
        let (bytes, _) = sample();
        assert!(file::read_index(&bytes, bytes.len() as u64 + 1).is_err());
        assert!(file::read_index(&bytes[..10], bytes.len() as u64).is_err());
        let mut moved = bytes.clone();
        // The second entry's offset, one up.
        let at = file::HEADER + 2 + "a.bin".len() + 16 + 2 + "b.bin".len();
        moved[at] += 1;
        assert!(file::read_index(&moved, bytes.len() as u64).is_err());
        let mut other = bytes;
        other[0] = b'X';
        assert!(file::read_head_len(&other).is_err());
    }

    /// The parts are shared among threads by size; any one of them that differs is found.
    #[test]
    fn every_part_is_checked() {
        let sets: Vec<(&'static str, Vec<u8>)> = (0..40)
            .map(|i| {
                let name: &'static str = Box::leak(format!("s{i}.bin").into_boxed_str());
                (name, vec![i as u8; 1000 + i * 37])
            })
            .collect();
        let (bytes, expected) = made(&sets);
        let dir = tempfile::tempdir().unwrap();
        let path = written(&dir, &bytes);
        let file = File::open(&path).unwrap();
        let mut parts = vec![expected.head];
        parts.extend_from_slice(expected.sets);
        assert_eq!(check_parts(&file, &parts).unwrap(), None);
        for i in [0, 17, 39] {
            let mut wrong = parts.clone();
            wrong[i + 1].sha256[0] ^= 1;
            assert_eq!(
                check_parts(&file, &wrong).unwrap().map(|p| p.name),
                Some(sets[i].0)
            );
        }
    }

    /// The places looked in: the build's output folder last, where tests find the file.
    #[test]
    fn the_file_is_looked_for_beside_the_program_then_where_it_was_built() {
        let looked = candidates();
        assert_eq!(looked.last().unwrap(), Path::new(EXPECTED.built));
        let exe = std::env::current_exe().unwrap();
        assert!(looked.contains(&exe.parent().unwrap().join(FILE_NAME)));
        assert!(Path::new(EXPECTED.built).is_file());
    }

    /// The whole file's SHA-256, as `sha256sum` prints it, is the one built in, and its parts
    /// tile it: the digests of the parts cover every byte.
    #[test]
    fn the_built_file_is_what_the_program_holds() {
        let bytes = std::fs::read(EXPECTED.built).unwrap();
        assert_eq!(bytes.len() as u64, EXPECTED.bytes);
        assert_eq!(file::hex(&file::sha256(&bytes)), EXPECTED.sha256);
        let mut at = EXPECTED.head.len;
        for part in EXPECTED.sets {
            assert_eq!(part.offset, at);
            at += part.len;
        }
        assert_eq!(at, EXPECTED.bytes);
        assert!(opened().is_ok());
        assert_eq!(sets_file_path().unwrap(), Path::new(EXPECTED.built));
    }
}
