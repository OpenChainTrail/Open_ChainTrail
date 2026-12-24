# Name the payout FixedFloat or SideShift possibly made for a traced payment (ADR-0134)

- **Branch:** `claude/project-thread-cuf243`
- **State:** in progress by Claude
- **Updated:** 2026-12-24, at the branch's newest commit but one
- **Asked for by:** the owner ("all others are approved go with build"); the owner's word is needed before it merges

## Done
The rule and its measurement, the readers, the note after a trace, the screen, the reports, the demo trace, the
documents.

## Next step
A before and after on real payments, live, once no other work reads the chains; a recorded answer of Alchemy's for
`alchemy/prices.rs` (its test uses a made-up one); how long the note takes, for ADR-0134's "Consequences". Then the
owner's word, this note deleted, merge.

## Checks
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run lint`, `npm test`,
`npm run build`, damaged answers over 30,000 seeds: passed. `npm run e2e`: see the pull request.

## Open questions
None but the owner's word.

## Do not
Put a customer's address or transaction id into test data, or the services' paying wallets into label packs.
