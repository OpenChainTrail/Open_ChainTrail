# A Bitcoin wallet that pays many people in batches ends the trace, without a name

- **Branch:** `claude/project-thread-pt57dd`
- **State:** ready for review; not to be merged before the owner's yes
- **Updated:** 2026-12-27, with the commit that adds this note
- **Asked for by:** the coordinator (ADR-0156); the owner has not approved the rule yet

## Done
The rule and its guard, the wording, TRACING.md §3.4b, the second implementation, tests, the demo trace.

## Next step
The readings are done (ADR-0156, "Measured"). The maths thread measures whether the payment that ends a run may name its wallet
(`stated-003`). After PR 270 merges: merge main, add the 21 readings, `results.json` and `NAMES.md`, say why the three new wrong cases are
wrong, and set ADR-0154's "not built yet" to 0156. Then ask the owner.

## Checks
Workspace tests, clippy, fmt, UI lint, unit tests, build: passed. Browser checks: see the pull request.

## Do not
Call it a service or an exchange, or offer the public name form at such an end.
