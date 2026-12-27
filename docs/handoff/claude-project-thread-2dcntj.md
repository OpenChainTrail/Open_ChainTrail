# Names test, and installers opened by the build itself

- **Branch:** `claude/project-thread-2dcntj`
- **State:** in progress by Claude
- **Updated:** 2026-12-27
- **Asked for by:** the owner's yes of 2026-12-26 to four jobs before the first release

## Done
The names test's case list, rules and runner (ADR-0154), committed before any case was read.

## Next step
`cargo run --release -p ct-service --example names -- read bitcoin` (then `ethereum`, `tron`; resumable, one client per host, keys from the
environment), then `CT_WRITE_NAMES=1 cargo test --release -p ct-service --test names`. Then the check mode of the desktop app and its workflow steps.

## Checks
`cargo test -p ct-service --test names`: the list holds together; no case read yet.

## Open questions
None.

## Do not
Change the case list or how an answer is judged after a run without a decision record.
