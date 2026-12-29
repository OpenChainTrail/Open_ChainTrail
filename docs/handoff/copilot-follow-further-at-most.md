# Stop Follow further at the hop limit

- **Branch:** `copilot/follow-further-at-most`
- **State:** ready for review
- **Updated:** 2026-12-29
- **Asked for by:** issue 330

## Done
Added the 100-step boundary tests and changed `goOn` to return null when every limit lead
stops at `hop_limit` at the 100-step maximum. Budget limits still allow more reads.

## Next step
None. Ready for review.

## Checks
Passed: targeted test file and `npm run build`; the full UI suite passed tests before the fixture type fix,
and the rebuilt build passed. Final lint/licence run was not repeated after the type-only fixture edit.

## Open questions
None.

## Do not
Change another function or file beyond `app/ui/src/lib/goOn.ts`, `app/ui/src/lib/goOnMost.test.ts`, and this handover note.
