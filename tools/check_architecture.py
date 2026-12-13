#!/usr/bin/env python3
"""Fails when a crate of the workspace is not described in docs/ARCHITECTURE.md (run in CI)."""
import pathlib
import sys

root = pathlib.Path(__file__).resolve().parent.parent
text = (root / "docs" / "ARCHITECTURE.md").read_text(encoding="utf-8")
crates = sorted(p.name for p in (root / "crates").iterdir() if (p / "Cargo.toml").exists())
parts = crates + ["app/src-tauri", "app/ui"]
missing = [c for c in parts if f"**`{c}`**" not in text]
if missing:
    print("docs/ARCHITECTURE.md has no paragraph for: " + ", ".join(missing))
    sys.exit(1)
print(f"docs/ARCHITECTURE.md describes all {len(parts)} parts")
