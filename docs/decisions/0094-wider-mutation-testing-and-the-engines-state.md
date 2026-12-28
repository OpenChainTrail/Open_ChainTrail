# 0094: Mutation testing on the checker, parsers, labels and UI; coverage as a report; the account engine's typed state

**Status:** Accepted (2026-12-20)

## Context
ADR-0079 put the inference rules and the trace engines under weekly mutation testing. An outside
review planted bugs by hand elsewhere and found three that no test noticed:

- **A topic word read as an address without its 12 zero high bytes** (`ct-providers/src/evm.rs`,
  `word_address`). The code checks them, but no test held the check: deleting it passed every test,
  and a malformed log would then name a made-up address. The verifier's own decoder checks the
  padding, so "Verify facts" would still have flagged it.
- **Two backup guards in the UI** (`lib/model.ts`, `isAllocated`): an amount in another asset than the
  seed (after a swap), and any amount of a Poison trace, are allocations even when the lead has no
  recorded mixing point. Every recorded fixture has `mixed_in` set on such leads, so removing either
  guard passed all unit tests.

The fact checker (`ct-verify/src`), the readers' parsers, the label index and the UI were outside the
weekly runs, and nothing reported which lines the tests run at all. Separately, the account engine
(`ct-trace/src/account/engine.rs`, 3,414 lines in one module) kept its per-key state in a map keyed by
(address, asset) and read it through 17 `.expect("known")` calls and 38 map indexings: a slip in an
invariant would panic the trace rather than fail to compile.

## Decision
1. **A test for each survivor.** `evm.rs` refuses a word with any non-zero high byte (a test with the
   first and the twelfth byte set; a `Transfer` log with such a word is reported malformed and a
   WETH log is not read). Two vitest tests in `model.test.ts` fail when either `isAllocated` guard is
   removed (checked by planting each by hand). The same check in the arrivals and finalizations
   readers (`alchemy/arrivals.rs`, `alchemy/finalizations.rs`, `word_hex`) and in the verifier
   (`account/facts.rs`, `word_address`) now refuses a non-ASCII word before slicing it, which could
   panic; it changes no answer for a well-formed word.
2. **What is mutated, where.** `.github/workflows/mutants.yml`, weekly (Sundays) and from the
   Actions tab, never on a push or a pull request, each part under GitHub's 6-hour job limit
   (`timeout-minutes: 350`) by `--shard`, sized from local runs (seconds per mutant: parsers about
   10, the fact checker about 20 with the tests below, the labels about 40):
   - `ct-heuristics` (2 parts), the Bitcoin engine (3, with `sums.rs`, the check that a result adds up), the account engine (4: `account/*.rs` and
     `account/engine/*.rs`, `testing.rs` left out), as in ADR-0079;
   - the parsers (3): `ct-providers/src/{evm,esplora,trongrid,alchemy}.rs` and `alchemy/*.rs`
     (`alchemy/tests.rs` left out), with ct-providers' tests;
   - `ct-labels` (4), with its tests;
   - `ct-verify` (8), with its unit tests and its fact-check tests (`account_compare`,
     `account_logic`, `account_verify`, `alchemy_verify`, `btc_verify`, `eth_verify`,
     `freeze_verify`, `infura_verify`, `rollup_verify`, `short_traces`, `tron_history`, `tron_trc10`,
     `replay_time`). The reference comparisons and the error-rate corpus (about five minutes a run)
     test the engines, which have parts of their own; with them one mutant would cost minutes.
   - StrykerJS with its vitest runner on `app/ui/src/lib/{format,model,routeTable,report}.ts`, one
     file a job (`app/ui/stryker.config.mjs`; `npm run mutants` locally; no score breaks the run).
   Results are kept 30 days as artifacts and the missed mutants listed in the run's summary, as in
   ADR-0079. A survivor is read, planted by hand against the other tests, and gets a test when it is
   a real gap; equivalent mutants (a `BigInt` that throws the same `RangeError` as the check before
   it, an error message's words) are left.
3. **The tools' licences.** cargo-mutants and cargo-llvm-cov run in CI only (MIT; Apache-2.0 OR MIT),
   pinned by version. StrykerJS (`@stryker-mutator/core`, `@stryker-mutator/vitest-runner`) is
   Apache-2.0 and `@vitest/coverage-v8` MIT, dev dependencies (not in the built app, so not in
   `THIRD_PARTY_NOTICES.md`). Stryker's Babel reads `caniuse-lite`, a table of browser versions under
   CC BY 4.0: an attribution licence with no condition on the software that reads it. The licence
   check allows that one package under that one licence by name (`DEV_DATA` in
   `app/ui/scripts/check-licences.mjs`); any other package or licence outside the list still fails.
4. **Coverage as a report, not a gate.** `.github/workflows/coverage.yml`, weekly and by hand:
   `cargo llvm-cov` over the workspace's offline tests and `vitest run --coverage` (v8; settings in
   `vite.config.ts`, `npm run coverage`), HTML, lcov and a summary kept 30 days as artifacts, the
   totals in the run's summary. No number fails it: there is no `--fail-under` and no vitest
   threshold, and a failing test still leaves its report (`--ignore-run-fail`; ci.yml checks the
   tests). A low figure is a place to look, as U4 and U5 were, never a target to raise for itself.
5. **The account engine's typed state.** `Keys` (in `account/engine/state.rs`) holds one `KeyState`
   per key in the order first reached; a key the trace reached is a `Held`: only `Keys::hold` makes
   one and a state is never dropped, so `keys[&held]` cannot miss, and a `Held` reads as its `Key`
   (address, asset). A state has its asset from the start. `Keys::get` takes a plain `Key` and answers
   `Option` for the one place that asks about a key the trace may not hold (a history's progress
   text). The deposit probe (ADR-0053) passes the history it read to the deposit check instead of
   planting a state without an asset. Other `expect`s inside the engine state facts about the data
   just built (a list found non-empty, a target just found), not lookups by key; they are left.
6. **The engine by concern.** `account/engine.rs` becomes `account/engine/`: `mod.rs` (the tracer,
   `trace_account`, `deposit_probe`, the queue, the claims), `state.rs` (colours, history events,
   `KeyState`, `Keys`), `reads.rs` (transactions, facts, histories, unlisted ether placed by
   balance, labels), `leads.rs` (classify and terminate), `forward.rs` (`forward`, `park`,
   `replay_forward`, `emit_out`), `deposit.rs` (rule 15), `backward.rs` (`backward`,
   `replay_backward`, swaps, credits), `finish.rs` (`bridge_exits`, `finish`) and `replay.rs` (route
   order, sure bounds, equivalents, `BackwardReplay`); none over 660 lines. `rules.rs` reads every
   file for the heuristic ids it checks. This is a refactor: ct-trace's tests (the golden cases
   included), the short-trace set, the blind account reference and the error-rate corpus pass with
   no stored report rewritten.

## Consequences
- About 30 jobs every Sunday, each a few hours: free on GitHub's runners for a public repository,
  CI time only. The shard counts come from local timings and may need changing after the first
  runs; a part that hits the limit loses only its own results.
- The samples run while writing this found survivors that are now tested (a word with non-zero high
  bytes accepted by `word_hex` when `&&` became `||`, a hex number of exactly 128 bits, the checker's
  sources that cannot read balances answering zero, and in `format.ts` 63 of its 116, among them a
  signature database's method name that could be marked a fact). What is left is listed in the
  ROADMAP: the rest of `format.ts` (mostly equivalent), the `esplora.rs` mutants that need a test
  server (`name`, `tip_height`), and the first full runs to read.
- Found while reading, not changed: the verifier's `facts::hex_u128` reads `0x0` (and any all-zero
  word) as no number, so a zero token balance at a block is reported as an error ("too large") and a
  bridge event at log index 0 is not decoded. Both fail safe (a check that cannot confirm, never a
  wrong fact), and the same function skips zero-value transfers on purpose, so changing it needs its
  own look at what the checker compares; it is a ROADMAP item.
  Correction, 2026-12-20: this reading was wrong. `hex_u128` answered zero for `0x0` and for an all-zero
  word then as now; the saved answers show it (a token balance of 32 zero bytes in `inf_token.json`, logs
  at index `0x0` in the Optimism receipts) and tests now hold it: the parser's own, a zero balance read
  from the saved answer, the first log of a saved receipt, a delivery of zero. A transfer of zero is read
  as a move of zero and the checker asks no history for it (`check.rs` compares amounts above zero), as
  the app's reader keeps none; that is on purpose and tested too. What did change: the parser was looser
  than a node's quantity. A text without a digit (`0x`, empty) read as zero and a sign or a second `0x`
  was accepted; these are now no number, so a malformed answer is an error, never a zero.
- The mutation and coverage reports need someone to read them; no list of known survivors is kept
  in the repository yet (ADR-0079).

## Addendum (2026-12-28): parts that finish
On 2026-12-27 seven of the 28 parts reached their 350 minutes and left no list (four of the fact checker's, one of the labels', the UI's `model.ts` and
`report.ts`), and others lost their machine after hours. The fact checker now has 16 parts, the labels 8, and those two files run in halves by line: 42 in
all, the number `tools/report_mutants.py` is given. Two bugs an outside reader planted by hand, and no test noticed, have a test each: one wrap of ether
answering for two claimed ones in an old recording (`account_compare.rs`), and which of two lists answers for a wallet that pays fees (`lenders_tests.rs`).
