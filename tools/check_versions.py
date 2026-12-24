#!/usr/bin/env python3
"""Every place that writes the app's version says the same version (ADR-0034).

The release tag comes from app/src-tauri/tauri.conf.json, while the app writes the workspace
version (Cargo.toml) into every trace it records. A bump that misses one file would ship an
installer whose traces name another version, so CI compares them all.

No workflow names a Rust version of its own either (ADR-0126): they all take the one in
rust-toolchain.toml through .github/actions/rust, except the job that builds on the oldest
version the manifests state.

Usage: python3 tools/check_versions.py   (from the repository root; exits 1 on a mismatch)
"""
import glob
import json
import re
import sys
import tomllib


def cargo_lock_version(path, package):
    with open(path, "rb") as f:
        lock = tomllib.load(f)
    found = {p["version"] for p in lock.get("package", []) if p["name"] == package}
    return ", ".join(sorted(found)) or "(missing)"


def own_rust(text):
    """The Rust versions a workflow's text installs by itself, without the oldest ones stated."""
    found = re.findall(r"uses: dtolnay/rust-toolchain@.*\n(?: +with:\n +toolchain: (.*)\n)?", text)
    return [version or "(none named)" for version in found if not version.startswith("${{ steps.oldest.outputs.")]


def main():
    with open("Cargo.toml", "rb") as f:
        workspace = tomllib.load(f)["workspace"]["package"]["version"]
    with open("app/src-tauri/Cargo.toml", "rb") as f:
        shell = tomllib.load(f)["package"]["version"]
    with open("app/src-tauri/tauri.conf.json") as f:
        tauri = json.load(f)["version"]
    with open("app/ui/package.json") as f:
        ui = json.load(f)["version"]
    with open("app/ui/package-lock.json") as f:
        lock = json.load(f)
    found = {
        "Cargo.toml [workspace.package]": workspace,
        "app/src-tauri/Cargo.toml": shell,
        "app/src-tauri/tauri.conf.json (names the tag)": tauri,
        "app/ui/package.json": ui,
        "app/ui/package-lock.json": lock.get("version", "(missing)"),
        "app/ui/package-lock.json packages['']": lock.get("packages", {}).get("", {}).get("version", "(missing)"),
        "Cargo.lock ct-service": cargo_lock_version("Cargo.lock", "ct-service"),
        "app/src-tauri/Cargo.lock ct-service": cargo_lock_version("app/src-tauri/Cargo.lock", "ct-service"),
        "app/src-tauri/Cargo.lock chaintrail-app": cargo_lock_version("app/src-tauri/Cargo.lock", "chaintrail-app"),
    }
    width = max(len(k) for k in found)
    for where, version in found.items():
        print(f"{where:<{width}}  {version}")
    if len(set(found.values())) != 1:
        print("error: the version differs between files; bump every one of them (ADR-0034)", file=sys.stderr)
        return 1
    with open("rust-toolchain.toml", "rb") as f:
        rust = tomllib.load(f)["toolchain"]["channel"]
    print(f"Rust {rust} (rust-toolchain.toml)")
    if not re.fullmatch(r"\d+\.\d+\.\d+", rust):
        print("error: rust-toolchain.toml has to name one exact version (ADR-0126)", file=sys.stderr)
        return 1
    others = 0
    for path in sorted(glob.glob(".github/workflows/*.yml")):
        with open(path, encoding="utf-8") as f:
            for version in own_rust(f.read()):
                print(f"error: {path} installs Rust {version}: use ./.github/actions/rust (ADR-0126)", file=sys.stderr)
                others += 1
    return 1 if others else 0


if __name__ == "__main__":
    sys.exit(main())
