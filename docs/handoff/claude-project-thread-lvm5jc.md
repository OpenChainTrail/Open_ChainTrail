# The change card in the Bitcoin traces (ADR-0123)

- **Branch:** `claude/project-thread-lvm5jc`
- **State:** the owner said yes to the merge on 2026-12-24; one run and the last tests are still open (Next step)
- **Updated:** 2026-12-24
- **Asked for by:** the owner's wish for better maths of wallet relationships; ROADMAP "Are these wallets connected?", next

## Done
The rule (`with_card` in `ct-heuristics/src/btc/change_card.rs`), its reading (`ct-trace/src/btc/change.rs`), on in the app and the
command line, off in old recordings. Measured on 913 payments with known change and on all 166 stored traces, and 59 at the app's own limits. The short-trace set runs with the card
on (ADR-0035 A.15); the blind reference has its own card. Error-rate rows,
TRACING.md §3.2, rules, thresholds and the decision record say it.

## Next step
1. The Bitcoin trace sets are being run again with the card on, live (ADR-0035 A.15):
   `cargo run --release -p ct-verify --example short_traces -- card bitcoin <cache.sqlite>`, then `card bitcoin-scenarios`.
   It writes each trace and the manifest as it goes and goes on where it stopped; run it once more at the end for what a source
   did not answer. Not while another client of ours asks mempool.space or blockstream.info.
2. In `tests/short_traces.rs` take out the lines that let a set pass that was not run again (`m.carded.is_empty()`).
3. `CT_WRITE_FACT_CHECKS=1 cargo test -p ct-verify --test short_traces` (the app's copy of the counts), then all tests.
4. Write in ADR-0123 how many traces changed and which stayed without the card. Push, wait for the checks, delete this note, merge.

## Checks
See the pull request.

## Open questions
None. The transaction page still shows the signals' guess alone (ROADMAP).

## Do not
- Give up every guess the card is silent on: it cost a stored trace 23 steps of a plain peel chain.
- Ask blockstream.info in bulk: it limited `card_eval` after 302 payments.
