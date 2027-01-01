#!/usr/bin/env python3
"""Checks that the docs say what the code does (run in CI).

- Every crate of the workspace has its paragraph in docs/ARCHITECTURE.md, every rule file of ct-heuristics its
  name there, and every .rs file named there exists.
- The tabs each level of the trace board shows are written into the docs from
  app/ui/src/lib/boardView.ts, between <!-- tabs:standard --> and <!-- /tabs --> (and the same
  for standard-more, the Standard level's "More views", and advanced). `--write` rewrites them;
  without it a difference fails.
- Every relative link and #anchor of the documents leads to a file and a heading that exist.
- Every file the two code maps (crates/CLAUDE.md, app/ui/CLAUDE.md) and CLAUDE.md name is there.
- The documents meant to be read whole stay short enough for that.
"""
import os
import pathlib
import re
import sys
import urllib.parse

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

# Every rule has its place on the map (before: the page fell behind the newest ones and nothing said so), and
# every file the map names is there.
heuristics = root / "crates" / "ct-heuristics" / "src"
rules = sorted({p.name for p in [*heuristics.glob("*.rs"), *(heuristics / "btc").glob("*.rs"), *(heuristics / "account").glob("*.rs")]} - {"lib.rs", "mod.rs", "account.rs"})
# `{a,b}.rs` names a.rs and b.rs; a comma beside them stands for the next name in the same folder.
named = {f"{n}.rs" for group in re.findall(r"\{([a-z_,]+)\}\.rs", text) for n in group.split(",")} | {m.split("/")[-1] for m in re.findall(r"[\w/-]+\.rs", text)}
unmapped = [r for r in rules if r not in named]
sources = {p.name for part in ("crates", "app/src-tauri/src") for p in (root / part).rglob("*.rs") if "target" not in p.parts}
gone = sorted(n for n in named if n not in sources)
if unmapped or gone:
    print("docs/ARCHITECTURE.md " + "; ".join([f"does not name the rule in {r}" for r in unmapped] + [f"names {n}, which is not there" for n in gone]))
    failed = True
else:
    print(f"docs/ARCHITECTURE.md names all {len(rules)} rule files, and every file it names is there")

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
    if not names:
        return "none"
    return names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]


tabs = {level: words(views(level)) for level in ("standard", "standard-more", "advanced")}
DOCS = ["docs/ARCHITECTURE.md", "app/ui/CLAUDE.md"]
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
    print(f"tab lists match boardView.ts (Standard: {tabs['standard']}; Advanced: {tabs['advanced']})")

# ---- Links and anchors ----

LINKED = sorted(
    p
    for pattern in ("*.md", "docs/**/*.md", ".github/*.md", "crates/CLAUDE.md", "app/ui/CLAUDE.md")
    for p in root.glob(pattern)
)


def prose(text: str) -> str:
    """The document without its code blocks, code spans and comments, whose brackets are no links."""
    text = re.sub(r"^(```|~~~).*?^\1", "", text, flags=re.S | re.M)
    text = re.sub(r"<!--.*?-->", "", text, flags=re.S)
    return re.sub(r"(`+)(?!`).+?(?<!`)\1(?!`)", "code", text)


def anchors(path: pathlib.Path) -> set[str]:
    """The anchors GitHub gives a document's headings: lower case, punctuation dropped, spaces to
    dashes, a repeated heading numbered."""
    text = re.sub(r"^(```|~~~).*?^\1", "", path.read_text(encoding="utf-8"), flags=re.S | re.M)
    found: set[str] = set()
    counts: dict[str, int] = {}
    for m in re.finditer(r"^#{1,6} +(.+?) *#*$", text, re.M):
        title = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", m.group(1))
        slug = re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")
        seen = counts.get(slug, 0)
        counts[slug] = seen + 1
        found.add(f"{slug}-{seen}" if seen else slug)
    found.update(re.findall(r"""<a +(?:id|name)=["']([^"']+)""", text))
    return found


def broken_links(path: pathlib.Path) -> list[str]:
    out = []
    text = prose(path.read_text(encoding="utf-8"))
    targets = re.findall(r"\]\(\s*<?([^)\s>]+)", text) + re.findall(r"^ {0,3}\[[^\]]+\]:\s*<?([^\s>]+)", text, re.M)
    for target in targets:
        if re.match(r"[a-z][a-z0-9+.-]*:|//", target, re.I):
            continue
        name, _, anchor = urllib.parse.unquote(target).partition("#")
        file = (path.parent / name).resolve() if name else path
        # GitHub's own pages (releases, workflow runs) are reached by leaving the repository.
        if root != file and root not in file.parents:
            if not re.search(r"(^|/)\.\./(releases|actions)(/|$)", name):
                out.append(f"{target} (outside the repository)")
        elif not file.exists():
            out.append(f"{target} (no such file)")
        elif anchor and file.suffix == ".md" and anchor not in anchors(file):
            out.append(f"{target} (no such heading)")
    return out


links_ok = True
for path in LINKED:
    for problem in broken_links(path):
        print(f"{path.relative_to(root).as_posix()}: broken link {problem}")
        failed = True
        links_ok = False
if links_ok:
    print(f"every relative link of {len(LINKED)} documents leads somewhere")

# ---- Files the code maps name ----

MAPS = ["CLAUDE.md", "crates/CLAUDE.md", "app/ui/CLAUDE.md"]
FOLDERS = ("crates", "app", "tools", ".github", "data", "docs")
SKIPPED = {"node_modules", "target", "dist", "gen"}


def every_file() -> set[str]:
    """Each file by its path and by every end of it (`a/b/c.rs`, `b/c.rs`, `c.rs`): a map may name any."""
    found: set[str] = set()
    paths = [p.relative_to(root).parts for p in root.iterdir() if p.is_file()]
    for folder in FOLDERS:
        for path, folders, files in os.walk(root / folder):
            folders[:] = [f for f in folders if f not in SKIPPED]
            paths += [(*pathlib.Path(path).relative_to(root).parts, f) for f in files]
    for parts in paths:
        found.update("/".join(parts[i:]) for i in range(len(parts)))
    return found


there = every_file()
maps_ok = True
for rel in MAPS:
    if not (root / rel).exists():
        continue
    doc = re.sub(r"^```.*?^```", "", (root / rel).read_text(encoding="utf-8"), flags=re.S | re.M)
    for name in sorted(set(re.findall(r"`([\w./-]+\.(?:rs|tsx?|mjs|py|yml|json|md|toml|css))`", doc)) - there):
        print(f"{rel} names {name}, which is not there")
        failed = True
        maps_ok = False
if maps_ok:
    print("every file the code maps name is there")

# ---- Length ----

# These pages are read whole, by a person or at the start of an AI session. What no longer fits belongs in a
# decision record, docs/INSTALL.md or another page of docs/, and a finished item in docs/ROADMAP_DONE.md.
MAX_LINES = {"README.md": 150, "docs/ROADMAP.md": 280, "CLAUDE.md": 150, "crates/CLAUDE.md": 180, "app/ui/CLAUDE.md": 140}
for rel, most in MAX_LINES.items():
    if not (root / rel).exists():
        continue
    lines = len((root / rel).read_text(encoding="utf-8").splitlines())
    if lines > most:
        print(f"{rel} has {lines} lines, at most {most} are allowed: move the detail to another page of docs/")
        failed = True
    else:
        print(f"{rel} has {lines} of at most {most} lines")
sys.exit(1 if failed else 0)
