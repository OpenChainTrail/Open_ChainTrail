# A Bitcoin wallet that pays many people in batches ends the trace, without a name

- **Branch:** `claude/project-thread-pt57dd`
- **State:** ready for review; not to be merged before the owner's yes
- **Updated:** 2026-12-27, with the commit that adds this note
- **Asked for by:** the coordinator (ADR-0156); the owner has not approved the rule yet

## Done
The rule and its guard, the wording, TRACING.md §3.4b, the second implementation, tests, the demo trace.

## Next step
Once independent review 21 is over: read 21 cases of the names test live (listed in ADR-0156), before and after the rule, and the
short-trace set's Bitcoin seeds with `batch_runs` on; count the requests added; write the result into ADR-0156. Then ask the owner.

## Checks
Workspace tests, clippy, fmt, UI lint, unit tests, build: passed. Browser checks: see the pull request.

## Do not
Call it a service or an exchange, or offer the public name form at such an end.
