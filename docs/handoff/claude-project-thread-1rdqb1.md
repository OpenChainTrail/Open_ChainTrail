# Nine screens drawn anew (ADR-0202)

- **Branch:** `claude/project-thread-1rdqb1`
- **State:** ready for review; merges only on the owner's yes, after they have seen the real screens
- **Updated:** 2027-01-01
- **Asked for by:** the owner: every page was drawn first, then "Build all nine"

## Done
Top bar, start, answer, graph, address, transaction, compare wallets, cases, labels and settings. Browser checks follow the new pages.

## Next step
Wait for the owner's answer. Then merge main in, run the UI checks again, delete this note and merge.

## Checks
`npm run lint`, `npm test`, `npm run build`, `npm run e2e` in `app/ui` and `tools/check_architecture.py`: passed. No Rust changed.

## Open questions
None. The report with one sentence on top (ADR-0192) is another branch; both touch the CHANGELOG.

## Do not
Put a page back into the first file: the first load has a size limit.
