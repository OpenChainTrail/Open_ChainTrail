# Every built-in limit gone through: which ones hold results back

- **Branch:** `claude/project-thread-3tdy4x`
- **State:** in progress by Claude
- **Updated:** 2026-12-31, at commit `29f166b`
- **Asked for by:** the owner: nothing in the program should hold it back; limits change where the evidence supports it

## Done
- An Ethereum address with over 100 different tokens shows its balances again, the official ones always.
- Three lists that left something out now say so.
- "Possibly at an exchange" and "who pays its fees" look at every end of 5% or more (before: the three largest).
- A trace from several payments may read more for each one. The Bitcoin number (25) waits for a measurement.

## Next step
Score the running measurement of 8, 12, 16 and 24 steps on Bitcoin (200 wallets) by its protocol, then set `TraceConfig::max_hops` and
`max_txs`, a Bitcoin constant of its own in `app/ui/src/lib/route.ts`, the documents and record 0178.

## Checks
On `29f166b`: clippy, the UI's tests, `ui_contract`, the tests of the changed files: passed. Not run: `cargo test --workspace`, the browser tests, the live tests.

## Open questions
None for the owner. Before merging: a real answer of the balances asked for by contract, saved as a fixture (from the evening of 2026-12-31).

## Do not
Raise the 8 steps on Tron or the stop at 1,000 payments on this branch: both were measured and stay (`docs/tracing/MEASURED.md`, §4).
