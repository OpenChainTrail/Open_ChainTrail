# Tests for lead grouping

- **Branch:** `copilot/lead-groups-tests`
- **State:** ready for review
- **Updated:** 2026-12-29
- **Asked for by:** issue 325

## Done
Extended lead-group coverage for grouping keys, member preservation, address/title/asset separation,
first-lead order, number sums, exact bigint sums and empty lists.

## Next step
None. Ready for review.

## Checks
Passed: `npm run licences`, `npm run lint`, `npm test` (2961 tests), and `npm run build`.

## Open questions
None.

## Do not
Change `app/ui/src/lib/leadGroups.ts` or any code outside the issue's named test file.
