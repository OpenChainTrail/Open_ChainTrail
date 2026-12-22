# Name more of the services payments end at

- **Branch:** `claude/project-thread-n9qv6q` (pull request 132)
- **State:** in progress by Claude
- **Updated:** 2026-12-22, after the Tron pack and the Ethereum change
- **Asked for by:** the owner (issues 102 and 105, "names at the ends"); the measure is
  `cargo run --release -p ct-verify --example named_ends -- --list`

## Done
- `named_ends --list` prints where each listed end is.
- `tronscan-tags` built in (`tools/import_tronscan_tags.py`, ADR-0099): Tron 0 of 8 named, now 2 of 8.
- `gs-etherscan-exchanges`: the exchange wallet tags are Medium (`tools/import_graphsense.py`,
  ADR-0099 point 6): Ethereum 4 of 11 named, now 5 of 12.

## Next step
Bitcoin (20 of 39): the ends without a name are busy wallets; ADR-0052's co-spend rule at scale, each
group named from a confirmed address, measured on addresses the rule was not built from. On Ethereum
the listed ends without a name are newer hot wallets no built-in pack has.

## Checks
fmt, clippy, `cargo test --workspace` and the tools' tests, on the branch's last commit.

## Open questions
None.

## Do not
Merge before pull request 129 is in (its before-and-after measurement). Delete this note in the
branch's last commit.
