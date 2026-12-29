# Tests for the Bitcoin trace form checks

- **Branch:** `copilot/btc-form-checks`
- **State:** ready for review
- **Updated:** 2026-12-29
- **Asked for by:** issue 322

## Done
Added `app/ui/src/lib/btcFormChecks.test.ts` for transaction kinds, duplicate-style payment number boundaries,
minimum amounts, trace limits, explorer links, custom limit words, and parameter defaults.

## Next step
None. Ready for review.

## Checks
Passed: `npm ci`, `npm run licences`, `npm run lint`, `npm test` (2963 tests), and `npm run build`.

## Open questions
None.

## Do not
Change `app/ui/src/lib/btcForm.ts` or any code outside the issue's named test file.
