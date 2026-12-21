# Fixes after an outside read of main at 3cdbbbe

- **Branch:** `claude/project-thread-ktidz0`
- **State:** in progress by Claude
- **Updated:** 2026-12-21, at the branch's first commit
- **Asked for by:** the owner, through the project's coordinator; issues 94 and 102 hold the older leftovers

## Done
Nothing yet: this note claims the work.

## Next step
One pull request at a time from this branch, in this order:
1. Small ones together: a test for each side of the "or" in `crates/ct-trace/src/sums.rs` (the flows check) and
   `sums.rs` in `.github/workflows/mutants.yml`; a `ct-heuristics` test at exactly `DEPOSIT_SWEPT_WITHIN_DAYS` in
   `crates/ct-heuristics/src/btc/deposit.rs`; decision records' statuses; a short summary on top of `CHANGELOG.md`'s
   "Unreleased"; a finished trace kept across a restart (`crates/ct-service/src/recent.rs`).
2. ADR-0098 (claimed here): the Bitcoin trace stops at an automated payout chain (a rule: TRACING.md, `ct_trace::rules`,
   the glossary, the short-trace reports refreshed).
3. The busy-wallet answer on screen said as the report's page one says it; the Tron facts check's progress as counts
   and a range.

## Checks
None run yet.

## Open questions
None.

## Do not
Nothing yet.
