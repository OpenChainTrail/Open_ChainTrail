# 0160: A check of the facts ends when a source goes quiet, and a first one takes about a minute

**Status:** Proposed (2026-12-27). Built; the owner is asked before it merges. Adds to [0093](0093-tron-checks-by-the-list.md),
[0118](0118-tron-traces-in-fewer-requests-and-faults-kept-apart.md) and [0122](0122-both-bitcoin-sources-serve-the-proofs-of-a-check.md).

## Context
- "Verify facts" on a Bitcoin trace of two steps ran over 20 minutes and was stopped by hand; another stood still at 17 of 174 facts
  while one of its two sources did not answer. The trace had read history pages of a busy service: each row was proved by reading every
  transaction its inputs came from, hundreds of them for one sweep.
- On Tron the free sources allow a few requests a second. Checking every fact of a payment through a busy wallet takes 10 to 50 minutes,
  and the facts behind the answer alone 8 to 25: a person with a report to hand over today had no short check at all.
- The trace of such a payment took two and a half minutes: the sources were asked one after another, and each waited for the other.

## Decision
1. **A Bitcoin source that does not answer is left alone after a few requests** and asked once more at the end. What it alone could say is
   said as not checked, by its name; what the other source proves counts as before.
2. **What a history row's inputs held is taken from the sources' own lists** of the address, where two lists or more give the same amount
   and script. The row's own transaction and block are still proved by its bytes. Where the lists differ, or only one is there, the
   transactions are read as before.
3. **A third, shortest check: the payment and the address paid.** It holds the traced payment, its block and what the trace read of
   the address paid. It is offered where the check of the answer takes longer than a minute and a half, and "Report to hand over" runs it
   first there. It is always called what it is, "Payment checked", and never stands in for a longer check: one that covers more is not
   replaced by it.
4. **On Tron the trace says what it will ask next** (`AccountProvider::ahead`, [0113](0113-reading-ahead-on-bitcoin-traces.md)'s way): the
   next answers are fetched from one source while the other is waited for, at the same pace per source. No result depends on it.
   With a key TronGrid is asked every 0.25 s for transactions (it was 0.4), and a block's id is read from Tronscan (DATA_SOURCES.md).

## Measured (live, 2026-12-27, one or two runs each)
| | Before | After |
|---|---|---|
| Bitcoin check, two steps, long histories of a service | stopped by hand at 25 minutes | 4 min 41 s, passed |
| Tron trace past an address over the limit, with keys | 154 s | 56 s |
| The same without keys | about 330 s | 146 s |
| The same in the app, without keys, with the notes it adds | 360 s, 371 requests | 174 s, 265 requests |
| Its shortest check, by its plan | 8 to 25 minutes | 14 to 42 s with keys, 35 to 98 s without |
| That check run live, without keys | - | 65 s, nothing wrong |

The trace's result was the same in each run.

## Not done
- Stopping at the first address over the limit again, which would be quicker and answer nothing (0158).
- Several requests in one: TronGrid suspends the caller at once.
