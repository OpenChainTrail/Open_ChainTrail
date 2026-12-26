# Follow Bridgers swaps and name THORChain and Maya vaults

- **Branch:** `claude/project-thread-9t754t`
- **State:** in progress by Claude; the merge is held
- **Updated:** 2026-12-26
- **Asked for by:** the owner's yes to both rules (ADR-0147, ADR-0148)

## Done
Both rules in the code, the app, the reports, TRACING.md §3.8 and §4.12, the reference implementation and the demo.

## Next step
Once `main` is open after the independent review: merge `main` in, read both live on fresh payments, and test the Bridgers price line
(10% below to 2.5% above) on days it was not made from. Merge only when that test has passed. Delete this note in the last commit.

## Checks
See the pull request. No live check was run.

## Do not
Lower the line of 10 noted payments. Put a customer's address or transaction id from the study's data into the repository.
