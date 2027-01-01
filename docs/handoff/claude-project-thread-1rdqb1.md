# Nine screens drawn anew (ADR-0202)

- **Branch:** `claude/project-thread-1rdqb1`
- **State:** ready for review; merges only on the owner's yes, after they have seen the real screens
- **Updated:** 2027-01-01
- **Asked for by:** the owner: every page was drawn first, then "Build all nine"

## Done
Top bar, start, answer, graph, address, transaction, compare wallets, cases, labels and settings. Browser checks follow the new pages.
Second round, from the owner's remarks: white under the graph, cautions in one short line, the compare page cut to its answer and a
picture with arrows, explanations taken out everywhere, no "we" or "our".

## Next step
Wait for the owner's answer. Then merge main in, run the UI checks again, delete this note and merge.

## Checks
`npm run lint`, `npm test`, `npm run build`, `npm run e2e` in `app/ui` and `tools/check_architecture.py`: passed.
Rust: a link of a comparison says who paid (`payer`); clippy and the tests of ct-heuristics, ct-service and ct-cli passed.

## Open questions
None. The report with one sentence on top (ADR-0192) is another branch; both touch the CHANGELOG.

## Do not
Put a page back into the first file: the first load has a size limit.
