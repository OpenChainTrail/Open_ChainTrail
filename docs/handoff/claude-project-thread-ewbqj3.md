# One key, one name, on every chain (ADR-0133, rule 2 of the linking study's round two)

- **Branch:** `claude/project-thread-ewbqj3`
- **State:** in progress by Claude, paused on 2026-12-25 until the coordinator says to go on (usage limit)
- **Updated:** 2026-12-25, in the commit that holds this note
- **Asked for by:** the owner, 2026-12-24; closes the two ROADMAP items on names carried between Ethereum, Tron and the rollups

## Done
- The rule, `label.same_key`: `crates/ct-trace/src/same_key.rs`. A label of a service on one address of a key names the
  key's other addresses. Bitcoin: proved by the key a payment out shows, no request (`btc/keys.rs`). Accounts: asked only
  where the same digits have a label on another chain, one request for a transaction the account's own key signed
  (`AccountProvider::own_signature`). A name from Tron counts for Medium at most. Never for a key everybody knows.
- In account traces: an unnamed end, and the wallet a deposit address pays (`engine/{reads,leads,deposit}.rs`).
- Recordings keep `twins` and `own_keys`; a replay gives the same result; old recordings replay as they did.
- Tests: `ct-trace/tests/same_key.rs`, and in `same_key.rs` and `one_key.rs`.

## Next step
1. `label.same_key` in `named_by_others()` of `ct-trace/src/rules.rs`, then `CT_UPDATE_RULES=1`; glossary; TRACING.md §3.7; ADR-0133.
2. "Verify facts": `AccountRecording::own_keys` checked by `ct-verify` with its own code (sender on Infura; on Tron the key
   recovered from the signature), after the pattern of `account/check/long.rs`; `twins` need no check (labels).
3. Address pages: `by_key` for this rule and a fold "The same key also runs …" (`ct_trace::same_key::{account_twins, bitcoin_twins}`);
   the words of `lib/keyName.ts` are the company key's. "Connected?": `LinkKind::OneKey` for two forms of one Bitcoin key.
4. A test of `Alchemy::own_signature` on a saved answer, and before/after on real payments: both live, so only once review 15's live part is done.

## Checks
- `cargo test -p ct-heuristics -p ct-trace`: passed. Clippy on the workspace: clean.
- Not run: the workspace's other tests, the UI's, anything live.
- Offline count over the built-in labels: of 46 addresses labelled on both Tron and an EVM chain, all 46 names agree.

## Open questions
None for the owner.

## Do not
Look up a key's other addresses through `LabelLookup::lookup`: recordings made before would count a miss (`of_twin` is for it).
