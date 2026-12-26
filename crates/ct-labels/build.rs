//! Generates the list of built-in label packs from `data/labels/*.toml`, so adding a pack
//! file is enough to ship it, and writes every address set the packs name, each in its compact
//! form (ADR-0087), into one data file in the build's output folder (ADR-0092). The program
//! holds that file's digests, not its bytes: it is installed beside the program.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

#[path = "src/compact/encode.rs"]
mod encode;
#[path = "src/compact/file.rs"]
#[allow(dead_code)]
mod file;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/labels");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=src/compact/encode.rs");
    println!("cargo:rerun-if-changed=src/compact/file.rs");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("data/labels exists")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".toml"))
        .collect();
    names.sort();
    let mut out = String::from("&[\n");
    for n in &names {
        let path = dir.join(n);
        println!("cargo:rerun-if-changed={}", path.display());
        writeln!(
            out,
            "    ({n:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    out.push(']');
    let out_dir = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out_dir).join("builtin_packs.rs"), out).unwrap();

    // The address sets the packs refer to (ADR-0062). The files in data/labels/sets stay as
    // they are; each goes into the data file in its compact form (ADR-0087).
    let records = set_records(&dir, &names);
    let sets = dir.join("sets");
    println!("cargo:rerun-if-changed={}", sets.display());
    let mut files: Vec<String> = std::fs::read_dir(&sets)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".bin"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let dest = Path::new(&out_dir).join(file::FILE_NAME);
    let expected = write_sets_file(&sets, &files, &records, &dest);
    std::fs::write(Path::new(&out_dir).join("builtin_sets.rs"), expected).unwrap();
    // For the desktop shell's build script, which puts the file among the installer's
    // resources (`links` in Cargo.toml makes these `DEP_CT_LABELS_*` there).
    println!("cargo:sets_file={}", dest.display());
}

/// Writes every set into the data file at `dest` (unless the file there already holds exactly
/// these bytes: a running program may have it mapped) and returns the Rust text of what the
/// program checks it against (`file::Expected`).
fn write_sets_file(
    sets: &Path,
    files: &[String],
    records: &HashMap<String, usize>,
    dest: &Path,
) -> String {
    let head_len = file::head_len(files.iter().map(String::as_str)) as u64;
    let new = dest.with_extension("bin.new");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&new).unwrap());
    out.write_all(&vec![0u8; head_len as usize]).unwrap();
    let mut parts = Vec::new();
    let mut offset = head_len;
    for n in files {
        let path = sets.join(n);
        println!("cargo:rerun-if-changed={}", path.display());
        let record = *records.get(n.as_str()).unwrap_or_else(|| {
            panic!("data/labels/sets/{n} is named by no pack's [[set]]: name it or remove it")
        });
        let bytes = std::fs::read(&path).unwrap();
        let encoded =
            encode::encode(&bytes, record).unwrap_or_else(|e| panic!("data/labels/sets/{n}: {e}"));
        out.write_all(&encoded).unwrap();
        let len = encoded.len() as u64;
        parts.push((n.as_str(), offset, len, file::sha256(&encoded)));
        offset += len;
    }
    let sizes: Vec<(&str, u64)> = parts.iter().map(|(n, _, l, _)| (*n, *l)).collect();
    let head = file::head(&sizes).unwrap();
    assert_eq!(head.len() as u64, head_len);
    let mut out = out.into_inner().unwrap();
    out.seek(SeekFrom::Start(0)).unwrap();
    out.write_all(&head).unwrap();
    out.sync_all().unwrap();
    drop(out);
    let whole = file_sha256(&new);
    if same_bytes(&new, dest) {
        std::fs::remove_file(&new).unwrap();
    } else {
        std::fs::rename(&new, dest).unwrap_or_else(|e| {
            panic!(
                "{} could not be replaced ({e}): close every OpenChainTrail program and test run that uses it",
                dest.display()
            )
        });
    }
    let mut text = String::from("Expected {\n");
    writeln!(text, "    built: {:?},", dest.display().to_string()).unwrap();
    writeln!(text, "    bytes: {offset},").unwrap();
    writeln!(text, "    sha256: {:?},", file::hex(&whole)).unwrap();
    let part = |name: &str, offset: u64, len: u64, sha: &[u8; 32]| {
        format!("Part {{ name: {name:?}, offset: {offset}, len: {len}, sha256: {sha:?} }}")
    };
    writeln!(
        text,
        "    head: {},",
        part("", 0, head_len, &file::sha256(&head))
    )
    .unwrap();
    text.push_str("    sets: &[\n");
    for (n, offset, len, sha) in &parts {
        writeln!(text, "        {},", part(n, *offset, *len, sha)).unwrap();
    }
    text.push_str("    ],\n}");
    text
}

/// SHA-256 of a whole file, read a piece at a time.
fn file_sha256(path: &Path) -> [u8; 32] {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    let mut f = std::fs::File::open(path).unwrap();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    hasher.finalize().into()
}

/// Whether two files hold the same bytes (false when `b` is missing).
fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }
    let (mut fa, mut fb) = (
        std::io::BufReader::new(std::fs::File::open(a).unwrap()),
        std::io::BufReader::new(std::fs::File::open(b).unwrap()),
    );
    let (mut ba, mut bb) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = fa.read(&mut ba).unwrap();
        if n == 0 {
            return true;
        }
        if fb.read_exact(&mut bb[..n]).is_err() || ba[..n] != bb[..n] {
            return false;
        }
    }
}

/// Each set file's record bytes, from the `[[set]]` entries of the packs: `key_bytes` where
/// given, else 32 for the forms that are a 32-byte program and 20 for the rest, as
/// `AddressSet::record` says (a set whose stored width differs from its pack's is refused when
/// the index is read).
fn set_records(dir: &Path, packs: &[String]) -> HashMap<String, usize> {
    let mut out: HashMap<String, usize> = HashMap::new();
    for name in packs {
        let text = std::fs::read_to_string(dir.join(name)).unwrap();
        if !text.contains("[[set]]") {
            continue;
        }
        let table: toml::Table = text
            .parse()
            .unwrap_or_else(|e| panic!("data/labels/{name}: {e}"));
        let Some(sets) = table.get("set").and_then(|s| s.as_array()) else {
            continue;
        };
        for set in sets {
            let Some(file) = set.get("file").and_then(|f| f.as_str()) else {
                continue;
            };
            let form = set.get("form").and_then(|f| f.as_str());
            let record = match set.get("key_bytes").and_then(|k| k.as_integer()) {
                Some(k) => usize::try_from(k)
                    .unwrap_or_else(|_| panic!("data/labels/{name}: key_bytes {k}")),
                None if matches!(form, Some("p2wsh" | "p2tr")) => 32,
                None => 20,
            };
            if let Some(other) = out.insert(file.to_string(), record)
                && other != record
            {
                panic!("data/labels/sets/{file} is named with {other} and {record} bytes a record");
            }
        }
    }
    out
}
