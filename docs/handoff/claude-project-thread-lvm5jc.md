# The change card in the Bitcoin traces (ADR-0122)

- **Branch:** `claude/project-thread-lvm5jc`
- **State:** ready for review; not to be merged before the owner has seen the before and after examples
- **Updated:** 2026-12-24
- **Asked for by:** the owner's wish for better maths of wallet relationships; ROADMAP "Are these wallets connected?", next

## Done
The rule (`with_card` in `ct-heuristics/src/btc/change_card.rs`), its reading (`ct-trace/src/btc/change.rs`), on in the app and the
command line, off in old recordings. Measured on 913 payments with known change and on all 166 stored traces. Error-rate rows,
TRACING.md §3.2, rules, thresholds and the decision record say it.

## Next step
The owner's answer. After a yes: delete this note and merge.

## Checks
See the pull request.

## Open questions
Before the next release the Bitcoin short-trace set needs a new version with the card on, and the blind reference its own card
(ROADMAP). Until then the gate tests the old rule.

## Do not
- Give up every guess the card is silent on: it cost a stored trace 23 steps of a plain peel chain.
- Ask blockstream.info in bulk: it limited `card_eval` after 302 payments.
