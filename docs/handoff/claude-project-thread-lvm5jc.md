# The change card in the Bitcoin traces (ADR-0123)

- **Branch:** `claude/project-thread-lvm5jc`
- **State:** paused on 2026-12-24 until the owner gives the word to go on; only the last tests and the merge are open (Next step)
- **Updated:** 2026-12-24
- **Asked for by:** the owner's wish for better maths of wallet relationships; ROADMAP "Are these wallets connected?", next

## Done
The rule (`with_card` in `ct-heuristics/src/btc/change_card.rs`), its reading (`ct-trace/src/btc/change.rs`), on in the app and the
command line, off in old recordings. Measured on 913 payments with known change and on all 166 stored traces, and 59 at the app's own limits. The short-trace set runs with the card
on (ADR-0035 A.15); the blind reference has its own card. Error-rate rows,
TRACING.md §3.2, rules, thresholds and the decision record say it.

## Next step
The owner said yes to the merge on 2026-12-24, and then asked to approve each job before it goes on.
1. Merge the newest main into the branch.
2. `cargo fmt --all`, clippy, `cargo test --workspace`; in `app/ui` `npm run lint && npm test && npm run build`. The trace sets are
   done (all 161 with the card on, no wrong fact) and pass `short_traces` and `reference_btc`.
3. Bring the pull request's text up to date, delete this note, push, wait for the checks, mark it ready, merge.

## Checks
See the pull request.

## Open questions
None. The transaction page still shows the signals' guess alone (ROADMAP).

## Do not
- Give up every guess the card is silent on: it cost a stored trace 23 steps of a plain peel chain.
- Ask blockstream.info in bulk: it limited `card_eval` after 302 payments.
