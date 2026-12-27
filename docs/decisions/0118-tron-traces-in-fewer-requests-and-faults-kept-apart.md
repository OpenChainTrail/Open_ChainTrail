# 0118: Tron traces in fewer requests, and faults kept apart

**Status:** Accepted (2026-12-24)

## Context
- A person's first Tron trace without keys took about 90 seconds, and "Verify facts" of it about 20
  minutes, to say that the address paid is too busy to follow. Nearly all of both was reading a history
  that the trace then gives up on at 2,000 movements (ADR-0114), and looking up block numbers.
- Nothing stood between a programming mistake and the whole app: a panic in one command ended the request
  without an answer. No test fed the readers anything but good answers. The local server waited for ever
  for a request body that never came.

## Decision
1. **Block numbers follow from block times on Tron.** TronGrid's token lists give a time and no block number. Tron has
   one slot every 3 seconds and leaves out two after each six-hourly maintenance. Between two blocks of
   known height with every slot filled, each height follows; with any other slot missing nothing is
   said and the block is looked up as before (`trongrid/slots.rs`). This is arithmetic on the chain's
   rule, never an estimate, and the fact checker still reads each block on its own.
2. **A history known to be too long is not read.** Where an address's own count is past the limit, one request asks a source
   for the transfer after the 2,100 newest (`AccountProvider::transfers_past`, Tronscan's list from an offset). If there is
   one, the trace stops there as it would have. The 100 more (`SELF_TRANSFER_ROOM`) leave room for transfers an address makes to
   itself, which a list may count twice. No such transfer, an error, or a trace as of an earlier block: the history is read as before.
3. **That stop is a fact like any other.** The transfer listed is kept in the recording (`long_histories`), and "Verify
   facts" counts the token's transfers at TronGrid until they pass the number stated (`check/long.rs`).
   A saved trace is made again from it.
4. **A fault ends its own command only.** Every command of the desktop app and the local server runs
   inside `ct_service::fault::caught`: a panic is answered in plain words, its place goes to the log
   (never what it was handling), and the next command runs. Sums that run over stop the command in a
   released build too (`overflow-checks`) instead of giving a wrong amount.
5. **The local server waits 120 seconds for a request's body**, then answers 408.
6. **Damaged answers are part of the tests.** `ct_providers::damage` takes saved real answers and cuts,
   swaps, blows up or removes a few values, following from a seed. Every reader, every checker, the
   trace engines and case import must give an error or a result, never a panic. A few hundred to a few
   thousand seeds run with the tests; `.github/workflows/damaged-answers.yml` runs many more each week.

## What the damaged answers found
Six ways to stop the program, all fixed: an answer that is a bare string (the Alchemy reader and the
checker's Tronscan and TronGrid lists), a time and a movement count near the largest number, a transaction whose outputs add
up past it (an output of more bitcoin than exist is now refused), and a case file with such amounts.

## Measured
The Tron payment of ADR-0114's table (USDT, ends at a wallet too busy to read), 2026-12-24, no keys, no cache, five
runs of each build turn about, the same result in every one:

| | Before (main e770c412) | Now |
|---|---|---|
| The trace | 78, 83, 85, 86, 87 seconds, 12 requests | 6, 7, 9, 13, 13 seconds, 2 requests |
| "Verify facts", every fact | 1,228 and 1,324 seconds (ADR-0114's runs, not made again) | 57, 59, 59, 59, 63 seconds |

Three pages of a busy history on their own: 28 seconds and 18 requests before, 15 and 15 now (one run each). A trace that
has to read its histories gains only from the block numbers; how much was not measured on a whole trace.
Overflow checks in a released build: 0.73 seconds against 0.71 for replaying the short-trace set, and about
0.03 to 0.05 microseconds more on a label lookup of 0.3 to 1.

## Not done
- Reading past a busy address (ADR-0114) stays a button.
- The one-request test is for Tron's tokens: TRX has no list with an offset that a second source counts, and
  Ethereum's histories are read at a keyed pace that leaves little to win.
- cargo-fuzz: it needs a nightly compiler and finds broken bytes, which the JSON parser already refuses;
  values wrong in shape or size are what reaches our code.

## How it stays true
- `slots.rs`'s tests; `a_history_known_to_be_too_long_is_not_read` and
  `a_history_said_to_be_too_long_replays_from_its_recording` in `ct-trace/tests/account_trace.rs`;
  `a_history_said_to_be_too_long_is_counted_at_another_source` in `ct-verify/tests/tron_history.rs`.
- `a_fault_is_answered_and_the_server_goes_on`, `a_body_that_never_arrives_is_not_waited_for` in
  `ct-cli/src/serve.rs`.
- `tests/damaged_answers.rs` in `ct-providers` and `ct-verify`; `damaged_case_files_are_refused_or_taken_never_a_fault`
  in `ct-service`. A failure names its seeds: `CT_DAMAGE_FROM=<seed> CT_DAMAGE_ROUNDS=1` runs one again.

## Addendum (2026-12-26): a wait for the source is said while it lasts
A trace held by a source that asked for a pause said "Nothing is left to follow". Its progress now names the host waited for and that the
trace goes on by itself (`ct-service/src/waits.rs`, `lib/progress.ts`), as "Verify facts" does (ADR-0093 addendum).

## Addendum (2026-12-26): a gap for each kind of TronGrid request
A payment to a busy address took 38 seconds in the app with a key saved, 31 of them a suspension: the look into the sender's payments
asks for five account lists 0.4 seconds apart. TronGrid holds its lists (`/v1/`) to a tighter limit than its node's requests, and what an
address is (`/v1/accounts/{address}`) to a tighter one still. Measured with a key: lists refused at 0.4 and 0.45 seconds, never at 0.6 to 0.7;
the look-up refused at 0.5 and 0.65, never at 1.1. Each kind now keeps its own gap (`KIND_GAPS`), and the node's requests go out between them.
The same payment: 6.9, 7.2 and 6.2 seconds, no refusal. A trace with long histories (the SDNY example, 86 requests, never refused before
either): 40 seconds in both runs, against 73 and 36 before, with the same result. Test: `one_kind_of_request_keeps_its_own_gap`.

## Addendum (2026-12-27): what the weekly search found
The long search of 2026-12-26 (`damaged-answers.yml`, 340,000 damaged answers and files) found three more sums that
stopped their command: what an address put into or got from one Bitcoin payment, the traced parts of a payment's
outputs, and the step number of a case file's graph (fixed on main the same day). All need amounts of more bitcoin than
exist, which the readers already refuse (above), so only a damaged file could hold them. No real trace changes.
