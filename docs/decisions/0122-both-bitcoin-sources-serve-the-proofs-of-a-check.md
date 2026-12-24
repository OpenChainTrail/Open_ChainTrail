# 0122: Both Bitcoin sources serve the proofs of a check

**Status:** Accepted (2026-12-24)

## Context
- "Verify facts" asked its two Bitcoin sources one request at a time: everything one source can prove from
  mempool.space, and what the two must agree on from both. A check's time was therefore mempool.space's pace,
  four requests a second, while blockstream.info stood idle.
- Checking the 8-step follow-up of ADR-0119 takes 5,381 requests and 20 minutes. 4,818 go to mempool.space.
  3,313 of all of them are the transactions behind the inputs: an input's amount is stated only there.

## Decision
1. **A proof may come from either source** (`crates/ct-verify/src/btc/share.rs`). A transaction's bytes must hash
   to its id, a header must meet its own target and hash to the block's id, and a Merkle proof must lead to that
   header's root. The checker tests this itself, so it does not matter who served it. A source's answer that
   fails is not used and the other is asked, as before.
2. **What rests on agreement is asked of every source, as before:** the block at a height, a spend status, an
   address's counts, a history. No fact is left out, and no rule for "proved", "agreed", "wrong" or "not
   verified" changes.
3. **Requests are sent ahead, in the order the check needs them**, up to 6 under way at a source. The pace per
   host stays what it was, a quarter of a second between two requests.
4. **blockstream.info helps only so far** (`HELPS_MAX`): until it has had 600 requests in the last 20 minutes,
   whichever check they were for and with those only it can answer counted first. After a refusal, or a proof
   held back for 5 seconds, it serves no more proofs in that check.

## Why the limit
Without point 4 the long check ran at eight requests a second for almost six minutes. Then blockstream.info,
after 1,383 requests, answered every one with "too many requests" and still did six minutes later. The check
stood still, because agreement needs that source too: it was stopped unfinished after 12 minutes. It publishes no number.
600 is well below what it took then.

## Measured
On 2026-12-24, without keys, old and new build turn about (the last three runs of the short traces overlapped in part). All verdicts and counts of the finished runs are identical.

| Check | Requests | Before, seconds | This one, seconds |
|---|---|---|---|
| short trace 118 | about 170 | 33, 31, 32, 33 | 17, 17, 19, 17, 17 |
| short trace 022 | about 490 | 102, 102, 102, 102, 102 | 52, 52, 52, 52, 52 |
| the 8-step follow-up | 5,381 | 1,218 | 1,211 |

One run of the old build on trace 118 did not finish in 400 seconds and was stopped. It came minutes after the
uncapped trial above, so blockstream.info was most likely still refusing.
A first run of the long check also began while it refused (it answered a single request with 429 half an hour
later) and was stopped. The one in the table ran after twenty minutes without requests, with none refused: 4,840 to
mempool.space at 240 a minute from start to end, 611 to blockstream.info.

95% of the sampled short traces need fewer than 500 requests, so **an ordinary check takes half the time**.

## The floor for a long check
Beyond the first thousand or so requests a check takes a quarter of a second for each request to
mempool.space: about 20 minutes for the one above. It cannot be made faster without giving something up:
- **More from blockstream.info:** it refuses, as above.
- **A quicker pace at mempool.space:** it publishes no limit and says that clients who go over it may be banned.
- **Fewer requests:** the amounts of 3,220 of the 3,313 earlier transactions' coins belong to inputs of the oldest kind, whose
  signatures do not cover the amount, so nothing but the earlier transaction proves them. Reading them from
  address pages instead would still take 2,759 requests, each a much larger answer.
- **A third host:** proofs could come from any, but it would see the person's lookups. Not taken here.
- **Checking less:** no. The quick check of the answer's facts (ADR-0093) is there for a person in a hurry.

## How it stays true
- Tests in `share.rs` at the sources' real pace: each proof asked once, agreement asked of both, a source that refuses or holds
  back, the limit within one check and across two.
- Every planted wrong fact and every lying source of `crates/ct-verify/tests/btc_verify.rs` is still caught.
