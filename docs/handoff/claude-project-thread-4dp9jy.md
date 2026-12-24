# Follow money through NEAR Intents swaps

- **Branch:** `claude/project-thread-4dp9jy` (draft pull request 203, ADR-0125)
- **State:** in progress by Claude, paused on 2026-12-24 at 19:31 UTC: the owner approves each job before it goes on
- **Updated:** 2026-12-24
- **Asked for by:** the owner's project: traces carry on through NEAR Intents as they do through THORChain (ADR-0104)

## Done
- Which record to read (ADR-0125, first draft): NEAR's own public ledger through FastNEAR's index, not the service's own
  lookup (its terms allow business use only and forbid keeping answers for a day).
- `ct-core/src/intents.rs`: the ledger's types and the rule that follows one payment through it (12 tests).
- `ct-providers/src/near.rs`: the reader (`record`, and `waiting`: which coins still lie unspent at the bridge), on real
  saved answers, forged records and damaged answers.
- `payments_between` (the commit of `claude/project-thread-cuf243`, which sends the same commit in its own pull request:
  whoever merges second merges main and keeps both).
- `ct-service/src/swaps/intents.rs`: the note beside a trace. It finds the payments into the service (gathered into its
  wallet, ended at its address, or a coin at rest the bridge holds), asks the ledger, and reads the payout on its own
  chain. Tests on real payments to Tron and Bitcoin, one coin at rest among them.

## Fails now, and why
- `cargo test -p ct-service --test ui_contract`: `app/ui/src/api/types.ts` does not have the new fields yet
  (`SwapView.unspent`, `SwapStatus` `mixed`, `inside`, `tx`, `SwapOutView.decimals`, `record_tx`, `SwapSeen` `matched`,
  `unclear`).
- Clippy: `choose` in `swaps/intents.rs` returns a large error (give it the reason as text, the callers make the
  `SwapSeen::Unclear`), and one needless `clone` in its tests.
- `app/src-tauri/Cargo.lock` lacks `base64` for `ct-providers` (`tools/check_lock_agreement.py`).

## Next step
1. The three points above.
2. `on_bitcoin` in `swaps/intents.rs` takes a page of history as whole when it found any payment; it is whole only when
   it reaches back to the withdrawal or is the address's whole history (fewer than 25 confirmed). Fix with a test.
3. `payout_of`: decide by measurement whether a second payment that fits, paid within minutes of the first, must also
   mean "either could be it" (an earlier withdrawal of slightly more to the same address could be taken for this one).
4. The UI's words (`lib/swaps.ts`, `components/Swaps.tsx`, reports, `lib/carryOn.ts`), the privacy lists (three FastNEAR
   hosts), a demo trace.
5. The Bitcoin rule in `ct-trace/src/btc/forward.rs`: a coin spent together with an output to the bridge's change address
   was in the service's wallet, so the trace ends there and does not follow a stranger's payout. It needs the
   change address's label from the labels thread's pack.
6. Measure on about 40 real payments taken in order from a fixed time (tools and samples: `swaps/near-intents/` in the
   project's shared files), then ADR-0125 in full, TRACING.md 4.8, DATA_SOURCES, LEGAL_REVIEW.

## Checks
Passed on this commit: `ct-service --lib swaps` (20), `ct-providers --lib near::` (14), `ct-core intents` (12). The whole
workspace, the UI and the live checks were not run.

## Open questions
None for the owner. The names of the service's wallets come from the labels thread's pack, not from this branch.

## Do not
- Do not read `1click.chaindefuser.com`: see ADR-0125, "Why not the service's own lookup".
- Do not ask FastNEAR more than two requests a second a host: it refuses after about 25 at four a second.
- Do not commit whole answers: they carry people's refund addresses and Merkle proofs. Trim them to what the reader reads.
