//! Generates the list of built-in label packs from `data/labels/*.toml`, so adding a pack
//! file is enough to ship it, and writes every address set the packs name in its compact form.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

#[path = "src/compact/encode.rs"]
mod encode;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/labels");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=src/compact/encode.rs");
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
    // they are; each is embedded in its compact form (ADR-0087), written here to OUT_DIR.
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
    let compact = Path::new(&out_dir).join("sets");
    std::fs::create_dir_all(&compact).unwrap();
    let mut out = String::from("&[\n");
    for n in &files {
        let path = sets.join(n);
        println!("cargo:rerun-if-changed={}", path.display());
        let record = *records.get(n.as_str()).unwrap_or_else(|| {
            panic!("data/labels/sets/{n} is named by no pack's [[set]]: name it or remove it")
        });
        let bytes = std::fs::read(&path).unwrap();
        let encoded =
            encode::encode(&bytes, record).unwrap_or_else(|e| panic!("data/labels/sets/{n}: {e}"));
        let dest = compact.join(n);
        std::fs::write(&dest, encoded).unwrap();
        writeln!(
            out,
            "    ({n:?}, include_bytes!({:?}).as_slice()),",
            dest.display().to_string()
        )
        .unwrap();
    }
    out.push(']');
    std::fs::write(Path::new(&out_dir).join("builtin_sets.rs"), out).unwrap();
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
