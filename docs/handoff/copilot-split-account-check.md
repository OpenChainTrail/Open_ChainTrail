# Handover to Claude

- **Branch:** `copilot/split-account-check`
- **State:** released
- **Updated:** 2026-12-21
- **Asked for by:** owner handover

## Done
This Copilot handover leaves no speculative changes on the branch. Claude should review the remaining items, especially:

- PR 126: tagged PDF is blocked by pdf-lib 1.17.1 lacking structure tags.
- PR 127: split the account fact checker only with a behavior-preserving module plan.
- PR 124: own-payment wording; review the route/form/report propagation.
- PR 121: older Bitcoin payments; review browser behavior and stop/result handling.
- PR 125: short report; review PDF pagination and callout text.

## Next step
Continue with issue 105 and issue 102, then review the remaining Copilot draft PRs for correctness and merge readiness.

## Checks
No code change was made on this branch.

## Open questions
Tagged PDF needs a dependency/design decision. The fact-checker split needs module boundaries from Claude or the owner.

## Do not
Pretend pdf-lib metadata is a PDF structure tag, or split the fact checker by guesswork.
