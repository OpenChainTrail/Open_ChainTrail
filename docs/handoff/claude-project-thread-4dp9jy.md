# Follow money through NEAR Intents swaps

- **Branch:** `claude/project-thread-4dp9jy` (draft pull request 203, ADR-0125)
- **State:** paused on 2026-12-25 at 00:35 UTC, waiting its turn (three jobs run at a time); the job itself is approved
- **Updated:** 2026-12-25, 00:35 UTC
- **Asked for by:** the owner's project: traces carry on through NEAR Intents as they do through THORChain (ADR-0104)

## Done
- The ledger's rule (`ct-core/src/intents.rs`), its reader (`ct-providers/src/near.rs`), the note beside a trace
  (`ct-service/src/swaps/intents.rs`), the words, reports, demo traces and browser checks.
- The Bitcoin engine's rule `label.change_address`, both directions, with the real payment 0e81a89e as a test.
- An optional free FastNEAR key in Settings; without one a refusal ends the lookup at once.
- ADR-0125 but for "Measured"; TRACING.md 4.9, DATA_SOURCES, LEGAL_REVIEW, ARCHITECTURE, PRIVACY.

## Next step
1. "Measured" in ADR-0125. The ledger's part is done for 46 of 52 payments: `swaps/near-intents/records.jsonl` in the
   project's shared files (the 6 left are the rows of `all_in.jsonl` beside it that it lacks; 4 at a time, 11 minutes
   apart). Then the chains' part (`CT_INTENTS_PAYMENTS=<records.jsonl> CT_ALCHEMY_KEY=… cargo test -p ct-service --lib
   intents::measure -- --ignored --nocapture`), **only once review 15's live part is done**, and a larger sample of the
   change address's transactions, to count strangers who pay it.
2. The whole checks, merge main, then CLAUDE.md, ROADMAP, CHANGELOG; delete this note; merge on green.

## Checks
CI passed on 5a627b7; the two commits after it (the FastNEAR key, the documents) had started no CI run when looked at.
A keyless refusal had ended after 16 quiet minutes and not after 7 (DATA_SOURCES says more than 7).

## Open questions
None for the owner. The names of the service's wallets come from the labels thread's pack, not from this branch.

## Do not
- Do not read `1click.chaindefuser.com`: see ADR-0125, "Why not the service's own lookup".
- Do not ask FastNEAR for more than 10 requests a host in ten minutes without a key.
- Do not commit whole answers: they carry people's refund addresses and Merkle proofs. Trim them to what the reader reads.
