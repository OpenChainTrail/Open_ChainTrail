# 0114: The address paid is read to its end where that can finish

**Status:** Accepted (2026-12-23)

## Context
- An account trace stops at a wallet of more than 2,000 movements: past that, reading costs minutes
  and the wallet is most often a service's (TRACING.md, "Limits").
- The rule also held for the address a person names as the one they paid. A payment to an address
  of 2,211 movements then followed nothing: one lead, "stopped at the trace's limit", at the start.
- The person could press "Read all of its movements" (ADR-0066), but had to wait for an empty answer
  first, and to know that pressing it was the thing to do.

## Decision
1. **The start address is read to its end up to 6,000 movements** (`START_HISTORY`), where its own
   summary says that its whole history fits. Every other address keeps the trace's limit.
2. **A longer history at the start is not begun**: the trace stops there at once, as before, and
   says so (ADR-0066).
3. **A limit the person sets higher than 6,000 is used as set.** The rule only ever reads more.
4. **Only the reading changes.** What the start address is (a busy wallet, possibly a service) is
   said beside the trace by the same rule and at the same number of movements as before.
5. The rule is number 2a in `docs/tracing/EXACT_RULES_ACCOUNTS.md`. A saved trace or recording made
   without it keeps its own limit when it is made again.

## Why 6,000
A Tron history comes 200 movements a page. 6,000 is 30 pages, a minute or two without a key. It covers
an address somebody uses by hand or for a small shop; an exchange's collecting wallet has far more.

## Measured
The payment that showed it (Tron, USDT, 2026-12-23, with keys): before, 79 seconds for one lead and
nothing followed. Now 18 leads and 95 transfers, in 133 and 227 seconds.

## How it stays true
- `a_start_address_a_little_past_the_limit_is_read_to_its_end` in `crates/ct-trace/tests/account_trace.rs`.
- The blind reference implementation has the rule too, with fixed graphs at both sides of the limit
  and two planted errors that the comparison must catch (`crates/ct-verify/tests/reference_account`).
