# Follow a payment through a THORChain swap to the other chain (ADR-0104)

- **Branch:** `claude/project-thread-93ts2n`
- **State:** in progress by Claude
- **Updated:** 2026-12-22, at commit `5eefb6c`
- **Asked for by:** the owner: follow money across bridges and swaps as the paid tools do

## Done
- `ct-core/src/swap.rs`: a swap record's types, memo reading, the asset names.
- `ct-providers/src/thornode.rs`: THORChain's own record of a payment into it, read from one node
  (`gateway.liquify.com`), tested on five saved answers.
- `ct-service/src/swaps.rs`: beside a forward trace, each payment into THORChain with the network's record and
  what the other chain itself shows for the payment out (`TraceView::swaps`, `AccountTraceView::swaps`); a note,
  never a lead, an amount or an end. Tests on real saved transactions of Bitcoin, Ethereum and Tron.
- `app/ui/src/api/types.ts` mirrors the views.

## Next step
The screen: `app/ui/src/lib/swaps.ts` (words) and `components/Swaps.tsx` with "Continue on <chain>", then reports,
the privacy lists (`lib/privacy.ts`, PRIVACY.md, README), `docs/decisions/0104-*.md`, DATA_SOURCES, ROADMAP.

## Checks
- `cargo test -p ct-core swap`, `-p ct-providers thornode`, `-p ct-service swaps`, `--test ui_contract`: passed.
- `cargo clippy -p ct-core -p ct-providers -p ct-service --all-targets -- -D warnings`: passed.
- Whole workspace tests, the UI's lint, tests and build: not run yet.

## Open questions
- The Story's line and the lead details wait for the pull request that reworks the graph and the Story.

## Do not
- A Bitcoin rule that ends a trace where a coin is spent together with a labelled service's coin: measured on the
  73 sampled Bitcoin short traces it fired once and named nothing new. Not built.
