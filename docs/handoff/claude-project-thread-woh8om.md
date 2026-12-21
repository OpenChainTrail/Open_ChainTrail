# Details panel at full height, the tab row, Timeline names, names read once, the report in the evidence bundle

- **Branch:** `claude/project-thread-woh8om`
- **State:** in progress by Claude
- **Updated:** 2026-12-21, at the commit that adds this note
- **Asked for by:** the owner (findings of an outside read of the app)

## Done
- `lib/layout.ts` `detailsFull` is on by default and applies when an end is chosen on a view, not from the
  list (`components/TraceBoard.tsx`); `.view-bar` wraps (`styles.css`).
- `lib/timeline.ts` + `components/TimelineView.tsx`: lanes named by `traceNames`.
- `components/RiverView.tsx`, `components/TransitMap.tsx`: drawn words hidden from screen readers where the
  control already has the name.
- `lib/htmlExport.ts` `traceReportHtml`; `lib/bundle.ts`, `lib/bundleExport.ts`: `report.html` in the ZIP.

## Next step
Merge once the checks pass (delete this note in the last commit).

## Checks
`npm run lint`, `npm test` (1440), `npm run build`, e2e `layout`, `cases`, `board`, `graph`: passed on this
tree. Before the commits were joined here, on their own branch: `tools/check_architecture.py` and e2e `story`,
`keys`, `follow`, `snips`, `starts`, `workspace`, `space`, `fp`, `accuracy`, `glossary`, `privacy`: passed.
No Rust file changed; cargo not run.

## Open questions
None.

## Do not
Nothing to note.
