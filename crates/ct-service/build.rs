//! Which build this is (`ct_service::app_version`, `app_build`): the version traces record, and
//! the commit it was compiled from, which reports print. The commit is git's, of this workspace
//! only (a source archive unpacked inside another repository must not take that one's), else the
//! build machine's `GITHUB_SHA`, else nothing: the same commit always gives the same build.
//! With git's commit goes the time it was made, which is when the built-in labels are of
//! (ADR-0130).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Characters of a commit reports print, as GitHub shows it.
const SHORT: usize = 7;

fn main() {
    // Rebuild when the build id changes: it is part of the version traces record.
    println!("cargo:rerun-if-env-changed=CT_BUILD_ID");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    println!("cargo:rerun-if-changed=build.rs");
    let commit = git_commit().or_else(|| {
        std::env::var("GITHUB_SHA")
            .ok()
            .filter(|s| is_commit(s))
            .map(|s| s[..SHORT].to_string())
    });
    println!("cargo:rustc-env=CT_COMMIT={}", commit.unwrap_or_default());
    println!(
        "cargo:rustc-env=CT_COMMIT_TIME={}",
        in_this_workspace()
            .and_then(|_| git(&["show", "-s", "--format=%ct", "HEAD"]))
            .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .unwrap_or_default()
    );
}

fn is_commit(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The workspace's folder, where the git repository here is its own and not one it lies in.
fn in_this_workspace() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .ok()?;
    let top = Path::new(&git(&["rev-parse", "--show-toplevel"])?)
        .canonicalize()
        .ok()?;
    (top == root).then_some(root)
}

/// The commit checked out in this workspace; "-changed" after it where files git tracks were
/// changed since (a build at a person's own desk, never a build machine's).
fn git_commit() -> Option<String> {
    let root = in_this_workspace()?;
    // Read again when another commit is checked out or made, or the Rust sources change.
    for name in ["HEAD", "logs/HEAD"] {
        if let Some(path) = git(&["rev-parse", "--path-format=absolute", "--git-path", name])
            && Path::new(&path).exists()
        {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rerun-if-changed={}", root.join("crates").display());
    let head = git(&["rev-parse", "HEAD"]).filter(|s| is_commit(s))?;
    // From the workspace's folder: cargo runs this in the package's own.
    let changed = git(&[
        "-C",
        root.to_str()?,
        "status",
        "--porcelain",
        "--untracked-files=no",
        "--",
        "crates",
    ])
    .is_some_and(|s| !s.is_empty());
    Some(format!(
        "{}{}",
        &head[..SHORT],
        if changed { "-changed" } else { "" }
    ))
}
