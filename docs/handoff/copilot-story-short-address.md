# Keep shortened Story addresses on one line

- **Branch:** `copilot/story-short-address`
- **State:** ready for review
- **Updated:** 2026-12-20
- **Asked for by:** issue 93

## Done
Changed Story text containers from `overflow-wrap: anywhere` to `break-word`, so shortened addresses keep their pieces together while ordinary words continue to wrap. Added a 360 px Story e2e assertion that measures a shortened address's rendered line boxes.
Draft PR #95 is open for issue 93.

## Next step
Review the CSS/e2e diff and run the Story browser check in an environment with Playwright Chromium installed.

## Checks
`npm run lint`: passed.
`npx vitest run src/lib/names.test.ts src/lib/story.test.ts`: passed, 60 tests.
`npx vitest run src/lib/graph.test.ts`: passed, 71 tests.
`npm run build`: passed.
`npm test`: 1429 passed, 2 failed: the known CRLF theme test and one large-fan-out timeout; the graph suite passed in isolation.
`node --check e2e/story.e2e.mjs`: passed.
`node e2e/story.e2e.mjs`: not run successfully because Playwright Chromium is not installed in this environment.
Rust checks: not run, because this is an UI-only change.

## Open questions
None.

## Do not
Do not change address naming rules unless a test shows the implementation needs more than display styling.
