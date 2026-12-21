# The privacy sentence, fact checker tests in both directions, the check's time left and findings

- **Branch:** `claude/project-thread-woh8om`
- **State:** in progress by Claude
- **Updated:** 2026-12-21, at the commit that adds this note
- **Asked for by:** the owner (findings of an outside read of the app)

## Done
- PRIVACY.md and `components/Privacy.tsx` name both lookups that start by themselves.
- `ct-verify` tests: a value, a history's fee and a transfer's amount one unit under the truth
  (`tests/btc_verify.rs`, `tests/account_compare.rs`); each planted fault was seen to fail them.
- `ct-service/src/verify.rs` `Pace`: the time left from the recent pace; `lib/verification.ts`
  `findingGroups` and `components/VerifyPanel.tsx`: findings by reason; a Tron check's likely length.
- Reports say why a trace ran past its hop limit; `serve` warns on `--token`; every workflow checkout has
  `persist-credentials: false`.

## Next step
Merge once the checks pass (delete this note in the last commit).

## Checks
`cargo fmt --all`; `cargo clippy -p ct-service -p ct-verify -p ct-cli --all-targets -- -D warnings`;
`cargo test -p ct-verify --test btc_verify --test account_compare`; `cargo test -p ct-service --lib the_time_left`:
passed. `npm run lint`, `npm test` (1438), `npm run build`, e2e `cases`, `privacy`: passed. The whole
workspace test run and the other e2e scripts: not run here.

## Open questions
None.

## Do not
Nothing to note.
