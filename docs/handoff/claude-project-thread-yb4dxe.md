# A Bitcoin facts check reads earlier transactions from both sources at once

- **Branch:** `claude/project-thread-yb4dxe`
- **State:** in progress by Claude (waiting for live work to be allowed again)
- **Updated:** 2026-12-22
- **Asked for by:** the speed backlog (issues 94, 102, 105), the slow Bitcoin check on big traces first

## Done
Counted on the 161 recorded Bitcoin short traces, with no request sent: 936 transactions checked need 13,879
reads of an earlier transaction's bytes (for the amounts of inputs), against 318 spend lookups and 850
summaries. Every one of those reads went to the first source alone, one after another at its pace.
`Verifier::raw_ahead` in `crates/ct-verify/src/btc/check.rs` now reads the earlier transactions of one
transaction from every source at once, each asked for its share. Bytes are kept only where they hash to the
id asked for, so either source will do; anything else is asked again in the usual order, where failures are
reported as before. Three unit tests with made-up sources.

Second commit: what every source is asked alike (an address's history pages, a transaction's spends, an
address's activity counts, the block at a height) is asked of the sources at once, not one after the other.
The answers are judged in the sources' order as before, so the outcomes are the same; where one source fails,
the other has now been asked too. No new saved answers are needed for this part.

## Next step
1. Record the second source's answers the fixture tests now ask for:
   `CT_RECORD_FIXTURES=1 cargo test -p ct-verify --test btc_verify -- --test-threads=1`.
2. Time the full check of a big recorded trace before and after (same trace, same limits, one run after the
   other, never two at once), and put both numbers in an addendum to ADR-0093 and a CHANGELOG line.
3. Look at `ct-service/src/check_time.rs`: Bitcoin's seconds a unit (0.2 to 0.5) were measured on the old
   order of requests and will be too high.

## Checks
- `cargo test -p ct-verify --lib btc::check`: passed (18).
- `cargo clippy -p ct-verify --all-targets -- -D warnings`: passed.
- `cargo test -p ct-service -p ct-cli`: passed.
- `cargo test -p ct-verify`: `--test btc_verify` fails, 14 of 17, each with "no saved response" for the second
  source's copy of an earlier transaction. Everything else passed. With those answers served from the first
  source's saved bytes (tried locally, not committed) all 17 pass.
- Live timings: not run.

## Open questions
None for the owner. Whether history pages, the part seen slow at the end of one big check, can be read from
both sources at once too: needs a live look first.

## Do not
Do not copy the first source's saved bytes into fixtures under the second source's name: a fixture is a real
answer. Do not merge before the live timings.
