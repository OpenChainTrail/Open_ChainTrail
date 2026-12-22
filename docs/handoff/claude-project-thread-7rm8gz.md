# Link wallets by how they move money (ADR-0105)

- **Branch:** `claude/project-thread-7rm8gz`
- **State:** in progress by Claude
- **Updated:** 2026-12-22
- **Asked for by:** the owner, 2026-12-22: link wallets by their behaviour, build what holds

## Done
The start's own sweep ends a forward Bitcoin trace at a service when three or more of the other
swept addresses carry that service's label (`start_wallet_named`, ADR-0105, TRACING.md §2, rules
list regenerated). `same_wallet_eval` measures it; `named_ends` counts `label.same_wallet` ends.

## Next step
Live reads once the Bitcoin hosts are free (ask the thread timing facts checks first): the spends
of labelled deposit addresses, to name the wallets their sweeps pay (ROADMAP item under ADR-0105).

## Checks
`cargo test -p ct-trace`, `cargo fmt`, `cargo clippy`: see the pull request.

## Open questions
None for the owner.

## Do not
Tron first payer and energy lenders as naming links: measured, they carry no name (ADR-0105).
