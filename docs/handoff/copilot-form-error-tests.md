# Tests for lib/formError.ts

- **Branch:** `copilot/form-error-tests`
- **State:** ready for review
- **Updated:** 2026-12-20
- **Asked for by:** issue 85

## Done
Added `app/ui/src/lib/formError.test.ts` with Vitest coverage for `invalidProps` and `showFieldError`.
The three new tests pass. Draft PR #88 is open for issue 85.

## Next step
Review the test coverage and decide whether the unrelated Windows line-ending failure in `theme.test.ts` needs a separate fix.

## Checks
`npm run lint`: passed.
`npx vitest run src/lib/formError.test.ts`: passed, 3 tests.
`npm test`: 1365 passed, 1 failed in `theme.test.ts` because it searches for LF in `styles.css`, which this Windows checkout also stores with CRLF.
Rust checks: not run, because this is a tests-only UI change.

## Open questions
None.

## Do not
Do not change `app/ui/src/lib/formError.ts`; if a test exposes incorrect behavior, report it in the pull request.
