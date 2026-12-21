# What the sweep look concludes, the deposit address in a records request, page-one details per trace

- **Branch:** `claude/project-thread-woh8om`
- **State:** in progress by Claude
- **Updated:** 2026-12-21, at the commit that adds this note
- **Asked for by:** the owner (findings of an outside read of the app)

## Done
- `lib/nextSteps.ts`: "Look one step past the sweep" names a holder only where one labelled exchange took
  at least 90% (`SWEEP_HOLDER_PERCENT`); otherwise who was paid (ADR-0077 addendum). `lib/autoLook.ts` says it.
- `lib/routeTable.ts` `paidFrom`: the address one step before a service's wallet, in "What to give them"
  and both reports' records request.
- `lib/reportAbout.ts`: details for page one are kept by trace; `components/board/Side.tsx` shows a saved
  trace's recorded check.

## Next step
Merge once the checks pass (delete this note in the last commit). Then: the privacy sentence about the
freeze read on an opened saved trace (`components/FreezeRoute.tsx`, PRIVACY.md, `lib/privacy.ts`).

## Checks
`npm run lint`, `npm test` (1437), `npm run build`: passed. e2e `story`, `cases`, `starts`, `board`,
`follow`: passed. The other e2e scripts and the Rust checks: not run here (no Rust change).

## Open questions
None.

## Do not
Nothing to note.
