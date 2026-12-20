#!/usr/bin/env python3
"""Checks that the docs say what the code does (run in CI).

- Every crate of the workspace has its paragraph in docs/ARCHITECTURE.md.
- The tabs each level of the trace board shows are written into the docs from
  app/ui/src/lib/boardView.ts, between <!-- tabs:standard --> and <!-- /tabs --> (and the same
  for standard-more, the Standard level's "More views", and advanced). `--write` rewrites them;
  without it a difference fails.
"""
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent.parent
failed = False

text = (root / "docs" / "ARCHITECTURE.md").read_text(encoding="utf-8")
crates = sorted(p.name for p in (root / "crates").iterdir() if (p / "Cargo.toml").exists())
parts = crates + ["app/src-tauri", "app/ui"]
missing = [c for c in parts if f"**`{c}`**" not in text]
if missing:
    print("docs/ARCHITECTURE.md has no paragraph for: " + ", ".join(missing))
    failed = True
else:
    print(f"docs/ARCHITECTURE.md describes all {len(parts)} parts")

# The tab names the board shows (app/ui components/board/Tabs.tsx), by view id.
TAB_NAMES = {"story": "Story", "river": "River", "space": "3D", "graph": "Graph", "route": "Route", "timeline": "Timeline"}
board = (root / "app" / "ui" / "src" / "lib" / "boardView.ts").read_text(encoding="utf-8")


def views(level: str) -> list[str]:
    name = level.upper().replace("-", "_")
    m = re.search(rf"export const {name}_VIEWS[^=]*=\s*\[([^\]]*)\]", board)
    if not m:
        sys.exit(f"boardView.ts has no {name}_VIEWS list")
    return [TAB_NAMES[v] for v in re.findall(r'"([a-z]+)"', m.group(1))]


def words(names: list[str]) -> str:
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


tabs = {level: words(views(level)) for level in ("standard", "standard-more", "advanced")}
DOCS = ["docs/ARCHITECTURE.md", "CLAUDE.md"]
write = "--write" in sys.argv[1:]
for rel in DOCS:
    path = root / rel
    doc = path.read_text(encoding="utf-8")
    pattern = re.compile(r"(<!-- tabs:(standard|standard-more|advanced) -->)(.*?)(<!-- /tabs -->)", re.S)
    found = {m.group(2) for m in pattern.finditer(doc)}
    if "standard" not in found:
        print(f"{rel}: no <!-- tabs:standard --> list of the Standard level's tabs")
        failed = True
    new = pattern.sub(lambda m: m.group(1) + tabs[m.group(2)] + m.group(4), doc)
    if new != doc:
        if write:
            path.write_text(new, encoding="utf-8")
            print(f"{rel}: tab lists rewritten")
        else:
            print(f"{rel}: the tabs it lists differ from boardView.ts (run tools/check_architecture.py --write)")
            failed = True
if not failed:
    print(f"tab lists match boardView.ts (Standard: {tabs['standard']}; under More views: {tabs['standard-more']})")
sys.exit(1 if failed else 0)
