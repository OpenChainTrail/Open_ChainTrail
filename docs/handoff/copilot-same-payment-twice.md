# Refuse one Bitcoin payment entered twice

- **Branch:** `copilot/same-payment-twice`
- **State:** ready for review
- **Updated:** 2026-12-29, at final commit
- **Asked for by:** issue #321

## Done

Claimed issue #321 and normalized Bitcoin payment numbers in duplicate keys in `app/ui/src/lib/btcForm.ts`.
Added focused coverage in `app/ui/src/lib/btcForm.test.ts`.

## Next step

No implementation step remains; review draft PR #342.

## Checks

- `npm ci`: passed
- `npm run licences`: passed
- `npm run lint`: passed
- `npm test`: passed, 178 files and 2960 tests
- `npm run build`: passed
- `npm run e2e`: not run

## Open questions

None.

## Do not

Do not change the existing validation message or add duplicate handling outside the named form function.
