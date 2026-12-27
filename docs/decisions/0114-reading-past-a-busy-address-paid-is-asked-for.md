# 0114: Reading past a busy address paid is asked for, never done unasked

**Status:** Accepted (2026-12-23); point 1 replaced by [0158](0158-an-address-past-the-limit-read-in-part.md) where the money had left again. Replaces, on the same day and before any release, this record's first
decision: to read the address paid up to 6,000 movements in every trace.

## Context
- An account trace stops at a wallet of more than 2,000 movements (TRACING.md, "Limits"). That holds for
  the address a person names as the one they paid too: a payment to an address of 2,211 movements ends
  there, and the answer is to report that address first (ADR-0066).
- For a few hours every trace read such an address up to 6,000 movements and went on (rule 2a). Someone who
  did not write it timed that as a new user has it, without keys, and it was a step back.

| The payment (Tron, USDT, 2,211 movements), without keys | Stops at the address | Reads on in every trace |
|---|---|---|
| First answer | 80, 89 and 98 seconds | 366, 384 and 630 seconds |
| "Verify facts", every fact | 611, 1,228 and 1,324 seconds | not finished after 30 minutes |
| What the answer says first | report the address paid | the same |
| Beyond it | one button to read on | 18 ends, none of them named, all of them shares |

One run each; the free hosts' pace is most of the spread. With Tron's two free keys reading on took 133 and 227 seconds, stopping 79.

## Decision
1. **The limit of 2,000 movements holds for the address paid as for any other.** Rule 2a, its setting
   and its constant are gone from the engine, from the exact rules and from the blind reference.
2. **Reading on is one button**, "Read all of its movements and go on" (`readOn` in
   `app/ui/src/lib/goOn.ts`, ADR-0066), under the advice.
3. **The button says its wait before it is pressed**, on Tron in minutes with and without the two free
   keys (`tronReadOnWait`), and that checking every fact of the longer trace can take over half an hour.
   The minutes are worked out from the wallet's own count: about 0.65 for each 1,000 movements, then
   the addresses it paid. They rest on one payment, so they are a wide band. On the other chains nothing was
   timed, and it only says that it takes longer.

## Why
The person who paid needs to know what to report, and gets it at least four times sooner. What is past a shared
wallet are estimates; whoever wants them can ask, knowing the price.

## How it stays true
- `long_histories_are_busy_wallets` in `crates/ct-trace/tests/account_trace.rs`, and the blind reference's
  "busy.seed_forward" rule.
- `app/ui/src/lib/goOn.test.ts` and `e2e/story.e2e.mjs` (the button and its words).

## Addendum (2026-12-26): reading on is the main button where nothing else is
Where a trace stopped at the address paid because its history is just over the limit, nothing but "Read all of its movements" gets the
person further, so it stands first and is the main button there (`readsOnFirst` in `lib/goOn.ts`); the report to hand over comes second.
