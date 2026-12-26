# An end on Tron named by who pays its fees (ADR-0150)

- **Branch:** `claude/project-thread-ebi91i`
- **State:** in progress by Claude; ready for review after the live traces are written down
- **Updated:** 2026-12-26
- **Asked for by:** the owner's yes to the linking study's fee-payer rule

## Done
The rule, its list, the note on screen and in reports, the check of the loan by "Verify facts", the tests and the documents.

## Next step
A few whole live traces (TronGrid is shared: ask the other threads for a turn), their result into ADR-0150 "Measured". Merge only when the
coordinator says main is open; bring in PR 260 first (it touches the Tron screens, the pack format and TRACING.md).

## Checks
`cargo fmt`, clippy, `cargo test --workspace`, `npm run lint`, `npm test`, `npm run build`, `npm run e2e -- names`: passed.
The other browser checks: not run yet.

## Open questions
None.

## Do not
Add the wallets that send TRX for fees: an exchange's paying wallet looks the same on one page.
