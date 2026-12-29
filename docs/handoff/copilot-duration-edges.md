# Fix duration unit boundaries

- **Branch:** `copilot/duration-edges`
- **State:** ready for review
- **Updated:** 2026-12-28
- **Asked for by:** issue #320

## Done
Claimed issue #320, started the branch from today's `origin/main`, and fixed
`duration()` to choose its unit after rounding. Added the 13 boundary cases in
`app/ui/src/lib/duration.test.ts`.

## Next step
The draft pull request is ready for owner review.

## Checks
`npm ci`: passed. `npm run licences`: passed (362 packages).
`npm run lint`: passed. `npm test`: passed (2957 tests).
`npm run build`: passed. Focused test: 13 passed.
Rust checks: not run (UI-only change).

## Open questions
None.

## Do not
No live requests or keys are needed.
