# Tron traces in fewer requests, and faults kept apart (ADR-0118)

- **Branch:** `claude/project-thread-xqe6uj`
- **State:** in progress by Claude; merges only after the commit for the next review is named
- **Updated:** 2026-12-24
- **Asked for by:** the coordinator's overnight plan, item 3 (performance and reliability)

## Done
Everything in ADR-0118: slot heights, the one-request busy proof with its check, the fault boundary, the
body time limit, the damaged-answer tests with the six faults they found, the weekly workflow.

## Next step
Watch CI on the draft pull request. Before merging: delete this note, run `git fetch origin main` and merge it.

## Checks
See the pull request's description.

## Do not
Read past a busy address in every trace: tried and withdrawn (ADR-0114).
