# Tron without Tronscan (ADR-0179)

- **Branch:** `claude/project-thread-eazle8`
- **State:** in progress by Claude
- **Updated:** 2026-12-31
- **Asked for by:** the owner: one key less, a full replacement of Tronscan

## Done
Readers, fact checker, service, command line, settings, screens, jobs and documents.

## Next step
Time real Tron traces and their checks (`cargo run -p ct-cli -- tron trace … --verify`), with and without keys; then the numbers
in `ct-service/src/check_time.rs` and `tronReadOnWait` in `app/ui/src/lib/goOn.ts`. Merge main once ADR-0178's pull request is in (keep its
`TokenBalances`).

## Checks
UI types, unit tests, lint, architecture and code-shape checks: passed. Not run: `npm run e2e`, the shell's clippy.

## Open questions
None.
