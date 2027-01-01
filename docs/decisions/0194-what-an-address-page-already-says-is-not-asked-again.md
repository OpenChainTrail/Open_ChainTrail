# 0194: What an address's page already says is not asked again

**Status:** Accepted (2027-01-01). Goes on from 0119 and 0123.

## Context
A Bitcoin trace takes as long as its requests to mempool.space at four a second (ADR-0187), so only fewer requests make it faster. Thirteen traces were
recorded whole, six of them long ones with 12 steps: 1,393 requests. 61% were the first page of an address, which answers most: how busy the address
is and what spent the coin. Hardly any request was repeated or unused (9 of them), but one in ten asked for what that page had said:
- 89 for an address's newest page. The first page begins with the same 25 confirmed transactions; where both were read, they were the same each time.
- 119 for an address's counts, 50 of them where the first page held the whole history.

## Decision
1. **The first page is the newest page too** (`ct-providers/src/ahead.rs`), and is what is asked for when the newest page is wanted. Not one from the cache
   unless it holds the whole history: it may be older.
2. **Counts come from the page whenever it holds the whole history** (`whole_history_summary`): fewer transactions than the source puts on a
   longer history's first page, which is 50 at mempool.space and mempool.emzy.de and 25 elsewhere. It was 8. Counted this way, all 50 gave what the source says.
3. **The score card asks for the page of an address's uses before its counts.** The page mostly settles what the counts would
   (HEURISTICS_BITCOIN.md, §3.2), and is one request however busy the address is. Where what spent the outputs is
   needed too and cannot be read, the counts are still asked for, so the order of asking changes no answer.

## Measured
Results are the same to the last field in every trace.

| 12 steps | Requests before | Now |
|---|---|---|
| Thirteen traces played back from the recording | 1,393 | 1,249 (10% fewer) |
| Eight of them live, before and after in turn, 2027-01-01 | 1,062 in 277 s | 941 in 245 s (12% less time) |

The slowest went from 60 to 53 seconds. A short trace gains a second or less.

## Left
- Five transactions are read to tell whether a gathered payment's coins were old, and three can be enough. Stopping there saves another twentieth, but the
  other two can show a key that names a wallet.
- What remains is one request for each address the trace goes to. Less than that needs a source that answers for several addresses at once; none of the free
  ones does.
