# Compare a handful of Bitcoin addresses: "Are these wallets connected?" (ADR-0115)

- **Branch:** `claude/project-thread-5zl6hi`
- **State:** in progress by Claude
- **Updated:** 2026-12-23
- **Asked for by:** the owner, 2026-12-23: paste several addresses, see how they connect

## Done
The rules (`crates/ct-heuristics/src/btc/connect.rs`), the reading (`crates/ct-service/src/connect.rs`), the command
`btc_connect` and `chaintrail btc connect`.

## Next step
The page `#/connect` in `app/ui`, then the rule texts, TRACING.md §3.6, the thresholds table and ADR-0115.

## Checks
Unit tests of the rules: passed. The rest not run yet.
