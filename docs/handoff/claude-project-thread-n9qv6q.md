# Name more of the services payments end at, Tron first

- **Branch:** `claude/project-thread-n9qv6q`
- **State:** in progress by Claude
- **Updated:** 2026-12-22, at the branch's first commit
- **Asked for by:** the owner (issues 102 and 105, "names at the ends"); the measure is
  `cargo run --release -p ct-verify --example named_ends -- --list`

## Done
- `named_ends --list` prints where each listed end is.

## Next step
A pack of Tron exchange wallets from Tronscan's holder lists (ADR-0063 names the tags as approved,
"where a route exists"), its confidence set by how often the tag agrees with the wallets exchanges
publish themselves. Files: `tools/`, `data/labels/`, `docs/LABEL_SOURCES.md`, a decision record.

## Checks
Not run yet.

## Open questions
None.

## Do not
Merge before pull request 129 is in (its before-and-after measurement).
