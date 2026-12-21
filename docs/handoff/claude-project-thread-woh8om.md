# The app's own trace buttons start the trace

- **Branch:** `claude/project-thread-woh8om`
- **State:** in progress by Claude
- **Updated:** 2026-12-21, at the commit that adds this note
- **Asked for by:** the owner (a trace button in the app showed "press Trace" instead of tracing)

## Done
`views/TraceView.tsx` and `views/AccountTraceView.tsx` read whether the trace was asked for in this
window before they write the trace's full link into the address bar, and the page's own buttons
count as asked. `e2e/starts.e2e.mjs` checks "Follow it", the start page's "Run trace" and Bitcoin's
"Trace the payment to" with `&ask=1`.

## Next step
Merge once the checks pass (delete this note in the last commit).

## Checks
`npm run lint`: passed. `npm test`: passed (1434). `npm run build`: passed.
`node e2e/starts.e2e.mjs`: passed (the three new checks fail without the fix). The other e2e
scripts and the Rust checks: not run here (no Rust change).

## Open questions
None.

## Do not
Nothing to note.
