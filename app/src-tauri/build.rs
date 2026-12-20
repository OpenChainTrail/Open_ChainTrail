//! The desktop shell's build: the address-set file ct-labels' build wrote (ADR-0092) is put
//! where `tauri.conf.json` names it among the installer's resources, `gen/address-sets/`, then
//! Tauri's own build runs (it copies the resources beside the program for `cargo run`).

use std::path::Path;

fn main() {
    let from = std::env::var("DEP_CT_LABELS_SETS_FILE")
        .expect("ct-labels' build script names the address-set file (links = \"ct_labels\")");
    println!("cargo:rerun-if-env-changed=DEP_CT_LABELS_SETS_FILE");
    println!("cargo:rerun-if-changed={from}");
    let name = Path::new(&from).file_name().expect("a file name");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("gen/address-sets");
    std::fs::create_dir_all(&dir).expect("gen/address-sets can be made");
    let to = dir.join(name);
    place(Path::new(&from), &to);
    tauri_build::build()
}

/// `to` made the same file as `from`: a link where the system allows one (no copy of a few
/// hundred megabytes), else a copy. Whatever was there before goes first.
fn place(from: &Path, to: &Path) {
    match std::fs::remove_file(to) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!("{} could not be replaced: {e}", to.display()),
    }
    #[cfg(unix)]
    if std::os::unix::fs::symlink(from, to).is_ok() {
        return;
    }
    if std::fs::hard_link(from, to).is_ok() {
        return;
    }
    std::fs::copy(from, to).unwrap_or_else(|e| {
        panic!(
            "{} could not be copied to {}: {e}",
            from.display(),
            to.display()
        )
    });
}
