# Name Undo after re-gathering points

- **Branch:** `copilot/undo-name-gather`
- **State:** ready for review
- **Updated:** 2026-12-29
- **Asked for by:** issue 331

## Done
Added re-gather/ungather Undo word coverage and changed `stepWords` to detect a newly present
group instead of using the total gathered-point count.

## Next step
None. Ready for review.

## Checks
Passed: `npm run licences`, `npm run lint`, `npm test` (2962 tests), and `npm run build`.

## Open questions
None.

## Do not
Change another function or file beyond `app/ui/src/lib/workspace.ts`, `app/ui/src/lib/stepWords.test.ts`, and this handover note.
