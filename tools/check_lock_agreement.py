#!/usr/bin/env python3
"""Fail if the desktop shell's lockfile builds ChainTrail's own crates with a dependency version
the workspace's lockfile does not test (audit DEP-2).

The shell is its own Cargo workspace (ADR-0009), so it has its own Cargo.lock: tests and the
accuracy gate run on the root lock, the installers on the shell's. A package the ct-* crates pull
in, held by both locks at the same version, must depend on the same versions in both. Packages
only the shell's Tauri side uses, and dependencies a Tauri feature adds, are not compared.

Usage: python3 -B tools/check_lock_agreement.py [ROOT_LOCK SHELL_LOCK]
"""

import os
import sys
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)


def read_lock(path):
    with open(path, "rb") as f:
        return tomllib.load(f).get("package", [])


def resolve(packages):
    """(name, version) of each package, and a dependency entry ("name" or "name version …")
    resolved to one of them."""
    by_name = {}
    for p in packages:
        by_name.setdefault(p["name"], []).append(p["version"])

    def dep(entry):
        parts = entry.split(" ")
        name = parts[0]
        if len(parts) > 1:
            return (name, parts[1])
        versions = by_name.get(name, [])
        if len(versions) != 1:
            raise ValueError(f"dependency {entry!r} does not name one package")
        return (name, versions[0])

    return dep


def ct_tree(packages):
    """Every (name, version) the ct-* crates depend on, directly or not, in this lock."""
    dep = resolve(packages)
    deps = {(p["name"], p["version"]): [dep(d) for d in p.get("dependencies", [])] for p in packages}
    todo = [k for k in deps if k[0].startswith("ct-")]
    seen = set()
    while todo:
        k = todo.pop()
        if k in seen:
            continue
        seen.add(k)
        todo.extend(deps.get(k, []))
    return {k for k in seen if not k[0].startswith("ct-")}


def edges(packages):
    """{(name, version): {dependency name: [dependency versions]}} of a lock."""
    dep = resolve(packages)
    out = {}
    for p in packages:
        by = {}
        for d in p.get("dependencies", []):
            name, version = dep(d)
            by.setdefault(name, []).append(version)
        out[(p["name"], p["version"])] = {k: sorted(v) for k, v in by.items()}
    return out


def disagreements(root, shell):
    """Where the two locks build the same package against different versions of a dependency:
    for each package of the shell's ct-* tree (the ct-* crates included) that the root lock
    holds at the same version, each dependency both locks list for it must resolve to the same
    versions. A dependency only one lock lists (a feature the shell's Tauri side turns on) is
    not compared. Returns (package, dependency, root versions, shell versions), sorted."""
    root_edges = edges(root)
    shell_edges = edges(shell)
    tree = ct_tree(shell) | {k for k in shell_edges if k[0].startswith("ct-")}
    out = []
    for key in sorted(tree):
        if key not in root_edges:
            continue
        for name, versions in sorted(shell_edges[key].items()):
            theirs = root_edges[key].get(name)
            if theirs is not None and theirs != versions:
                out.append((f"{key[0]} {key[1]}", name, theirs, versions))
    return out


def main():
    args = sys.argv[1:]
    if args and len(args) != 2:
        sys.exit(__doc__)
    root_path, shell_path = args or (os.path.join(REPO, "Cargo.lock"),
                                      os.path.join(REPO, "app", "src-tauri", "Cargo.lock"))
    shell = read_lock(shell_path)
    if not ct_tree(shell):
        sys.exit(f"{shell_path}: no ct-* crate found: is this the shell's lockfile?")
    bad = disagreements(read_lock(root_path), shell)
    for package, name, root_versions, shell_versions in bad:
        print(f"{package} uses {name} {', '.join(shell_versions)} in the shell's lock, "
              f"{', '.join(root_versions)} in the root lock")
    if bad:
        print("Align the two lockfiles (cargo update -p <crate> --precise <version> in either workspace) "
              "so the installers build what the tests ran.")
        sys.exit(1)
    print(f"Lockfiles agree on the {len(ct_tree(shell))} packages ChainTrail's crates use.")


if __name__ == "__main__":
    main()
