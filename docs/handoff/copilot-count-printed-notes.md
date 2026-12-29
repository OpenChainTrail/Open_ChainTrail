# Count only printed report notes

- **Branch:** `copilot/count-printed-notes`
- **State:** ready for review
- **Updated:** 2026-12-29, at the first commit
- **Asked for by:** issue #333

## Done
Claimed issue #333 from `origin/main` after pull request #328 merged. Added `reportNotes.ts` with
`notesFor` and a shared report note count, and wired the export menu to count only notes printed
by the trace report. Added a focused test for the address, off-trace address and other-chain cases.

## Next step
No implementation step remains. The branch is ready for review.

## Checks
- `npm ci`: passed
- `npm run licences`: passed, 362 packages
- `npm run lint`: passed
- `npm test`: passed, 178 files and 2957 tests
- `npm run build`: passed; bundle-size check passed
- Rust checks: not run; no Rust changes
- `npm run e2e`: not run

## Open questions
None.

## Do not
No further implementation is needed.
