# Follow money through NEAR Intents swaps

- **Branch:** `claude/project-thread-4dp9jy`
- **State:** in progress by Claude
- **Updated:** 2026-12-24
- **Asked for by:** the owner's project: traces carry on through NEAR Intents as they do through THORChain (ADR-0104)

## Done
- Which record to read (ADR-0125, first draft): NEAR's own public ledger through FastNEAR's index, not the
  service's own lookup (its terms allow business use only and forbid keeping answers for a day).
- Checked by hand on 21 payouts of 2026-12-16 and 2026-12-24 (Tron, Ethereum, Base, Bitcoin): each was on the chain it
  names, to the stated address, less only the bridge's flat fee.

## Next step
Build in this order: `ct-core/src/intents.rs` (types, asset names), `ct-providers/src/near.rs` (reader, saved answers),
the note in `ct-service/src/swaps/`, the Bitcoin rule in `ct-trace/src/btc/forward.rs`, then the UI words.

## Checks
None run yet: no code changed.

## Open questions
None for the owner. The names of the service's wallets come from the labels thread's pack, not from this branch.

## Do not
- Do not read `1click.chaindefuser.com`: see ADR-0125, "Why not the service's own lookup".
- Do not commit whole answers: they carry people's refund addresses and Merkle proofs. Trim them to what the reader reads.
