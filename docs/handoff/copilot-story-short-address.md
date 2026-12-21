# Keep shortened Story addresses on one line

- **Branch:** `copilot/story-short-address`
- **State:** ready for review
- **Updated:** 2026-12-20
- **Asked for by:** issue 93

## Done
Added `shortAddressPieces` in `names.ts` and a unit test for splitting Story text around shortened Bitcoin/EVM addresses.
`StoryView` renders those pieces in `.nowrap` spans across headlines, step lines and text, outcomes, route ways and end headings.
Kept `break-word` wrapping on the Story containers as a fallback. Added a 360 px Story e2e assertion that measures a shortened address's rendered line boxes.
Draft PR #95 is open for issue 93.

## Next step
Run the Story browser check in an environment with Playwright Chromium installed, then review whether the `.nowrap` wrapping result is accepted at 360 px.

## Checks
`npm run lint`: passed.
`npx vitest run src/lib/names.test.ts src/lib/story.test.ts`: passed, 61 tests.
`npx vitest run src/lib/graph.test.ts`: passed, 71 tests.
`npm run build`: passed.
`npm test`: 1433 passed, 2 failed: the theme test still reads CRLF `styles.css` as LF text, and the large-fan-out graph test exceeds 5 seconds under the full parallel suite; both were not reproduced in isolation for graph, and theme remains an environment/checkout issue.
`node --check e2e/story.e2e.mjs`: passed.
`node e2e/story.e2e.mjs`: not run successfully because Playwright Chromium is not installed in this environment.
Rust checks: not run, because this is an UI-only change.

## Open questions
None.

## Do not
Do not change address naming rules unless a test shows the implementation needs more than display styling.
