# Names test, and installers opened by the build itself

- **Branch:** `claude/project-thread-2dcntj`
- **State:** in progress by Claude
- **Updated:** 2026-12-27
- **Asked for by:** the owner's yes of 2026-12-26 to four jobs before the first release

## Done
- ADR-0154: the names test; Bitcoin read and written into `docs/tracing/NAMES.md`, every wrong name there explained.
- ADR-0155: installers opened by the build; green on Windows, Linux and both kinds of Mac (runs 52039921223 and 52039923590).
- An Ethereum transaction charged less than 21,000 gas is read.

## Next step
The rest of Ethereum and Tron: `cargo run --release -p ct-service --example names -- read ethereum` (and `tron`; resumable, one client per
host), then `CT_WRITE_NAMES=1 cargo test --release -p ct-service --test names`, explain new wrong names, merge.

## Checks
`cargo test -p ct-service --test names` passes; the whole suite runs in CI.

## Open questions
None.

## Do not
Change the case list or how an answer is judged after a run without a decision record.
