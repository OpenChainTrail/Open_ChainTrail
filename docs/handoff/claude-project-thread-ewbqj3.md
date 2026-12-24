# Name an Ethereum deposit contract by its code

- **Branch:** `claude/project-thread-ewbqj3`
- **State:** in progress by Claude
- **Updated:** 2026-12-24, at the first commit
- **Asked for by:** the owner's ask of 2026-12-24 to build what the second linking study proved (rule 1 of three)

## Done
- Nothing yet: this commit claims ADR-0127.

## Next step
- `data/labels/deposit-contracts.toml` (code families), `[[code]]` rows in `ct-labels`, `LabelLookup::by_code` in `ct-core`,
  the end in `classify` (`crates/ct-trace/src/account/engine/leads.rs`), the address page's line, then ADR-0127 and the documents.

## Checks
- None run yet.

## Open questions
- None.

## Do not
- Do not add code that pays several companies (BitGo's shared forwarder): it names nobody.
