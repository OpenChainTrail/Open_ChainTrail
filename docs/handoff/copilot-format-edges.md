# Tests for planted bugs in format.ts

- **Branch:** `copilot/format-edges`
- **State:** ready for review
- **Updated:** 2026-12-29
- **Asked for by:** issue 323

## Done
Added `app/ui/src/lib/formatEdges.test.ts` for negative share boundaries, distinct id grouping,
trace seed forms, CSV separator formulas and extraction boundaries. Existing format tests already
cover the `parseUnits` cases and repeated CSV/share cases.

## Next step
None. Ready for review.

## Checks
Passed: `npm ci`, `npm run licences`, `npm run lint`, `npm test` (2961 tests), and `npm run build`.

## Open questions
None.

## Do not
Change `app/ui/src/lib/format.ts` or any code outside the issue's named test file.
