## What and why

<!-- One or two sentences: what this changes for a user, and why. Link the issue or decision record. -->

## Checks

- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
- [ ] UI changed: `npm test`, `npm run build`, `npm run e2e` in `app/ui`
- [ ] A rule or threshold changed: TRACING.md and its exact page, `ct_trace::rules` (`lib/rules.json`), the glossary, and the
      short-trace reports refreshed; no error-rate row got worse without a decision record
- [ ] New API parsing has a saved real response as a fixture
- [ ] No inference or label shown as a fact; no personal data or keys in code, fixtures or commits
- [ ] Finished ROADMAP item removed, with one line in ROADMAP_DONE; CHANGELOG has one line if users will notice
