# A faster facts check on Tron (and wherever two sources list a history)

- **Branch:** `claude/project-thread-yb4dxe`
- **State:** in progress by Claude
- **Updated:** 2026-12-22, first commit of the branch
- **Asked for by:** issue 105 ("The Tron facts check: shorter in the service itself")

## Done
`list_history` in `crates/ct-verify/src/account/check.rs` asks every source for a history at the same
time (each source is another host with its own pace in the shared HTTP client).

## Next step
Measure live, before and after, on the same Tron payment (the al-Qassam demo trace, keyless): the
check of the answer's facts and the full check, with the request log's time per host. Only when no
other session is live on TronGrid and Tronscan. No merge to `main` without that measurement.

## Checks
`cargo test -p ct-verify`: passed. `cargo fmt --all --check`, `cargo clippy -p ct-verify --all-targets`: passed.
Workspace tests, UI checks: not run (no other crate or UI file changed).

## Open questions
Whether the other loops over sources in `check.rs` (`is_contract`, activity bands) are worth the same change:
decide from the measurement.

## Do not
Do not raise a host's request rate or add a second client for one host.
