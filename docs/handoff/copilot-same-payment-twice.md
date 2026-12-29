# Refuse one Bitcoin payment entered twice

- **Branch:** `copilot/same-payment-twice`
- **State:** in progress by Copilot
- **Updated:** 2026-12-29, at first commit
- **Asked for by:** issue #321

## Done

Claimed the issue and started the branch from today's `origin/main`.

## Next step

Compare Bitcoin payment numbers numerically in `app/ui/src/lib/btcForm.ts`, with focused tests in `app/ui/src/lib/btcForm.test.ts`.

## Checks

No checks run yet.

## Open questions

None.

## Do not

Do not change the existing validation message or add duplicate handling outside the named form function.
