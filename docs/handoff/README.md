# Handover notes

One note per branch in progress, so that another agent (or a person) can continue it without the
chat it was written in (ADR-0097, [AGENTS.md](../../AGENTS.md)). `main` holds only this file: a
note lives on its own branch and is deleted in the branch's last commit before it merges. What
should last goes in `docs/ROADMAP.md`, a decision record or the code.

The file is `docs/handoff/<branch name with / as ->.md`, for example
`docs/handoff/copilot-route-table-tests.md`. Keep it under a page. No keys, no personal data, no
addresses or hashes that are not already in the repository.

```markdown
# <the task in one line>

- **Branch:** `copilot/route-table-tests`
- **State:** in progress by Copilot | released (anyone may continue) | ready for review
- **Updated:** 2026-12-21, at commit `abc1234`
- **Asked for by:** the ROADMAP item, issue or the owner's words

## Done
What is finished and committed, in a few lines.

## Next step
The one thing to do next, exactly: the file, the function, the command.

## Checks
Each check run on the last commit and its result, e.g. `cargo test --workspace`: passed.
A check not run is listed as not run.

## Open questions
What is undecided, and for whom (the owner, the other agent).

## Do not
Anything tried that does not work, so it is not tried again.
```
