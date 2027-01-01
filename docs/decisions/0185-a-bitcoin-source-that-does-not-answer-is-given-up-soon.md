# 0185: A Bitcoin source that does not answer is given up soon

**Status:** Accepted (2027-01-01). Adds to 0113 and 0155.

## Context
On 2026-12-31 one payment was looked up from a home connection for over a minute and then not found. mempool.space took the connection in
20 milliseconds, never sent its encrypted greeting and dropped the line after 12 seconds, on every one of five tries. blockstream.info,
asked after five seconds, answered "too many requests" and was asked seven times. Tron is asked only when Bitcoin says "not found", so a
Tron payment could not be found either. The page then said to check the internet connection, which was fine.

## Decision
1. **Connecting to a Bitcoin source may take four seconds** (`BITCOIN_CONNECT`), the encrypted greeting included. Through a proxy from
   Settings the old time holds: Tor needs longer.
2. **Where another source stands in, one is not tried again and again** (`HttpConfig::stand_in`): no retry when it cannot be reached or
   does not answer in time, one after any other failure. One that refuses for too many requests is then sent nothing for 10 seconds, or as
   long as it says. It gets fewer requests than before, never more.
3. **A source that keeps failing is left alone longer**: one minute, then two, four and five, until it answers. It is still asked, last,
   where no other source answers.
4. **A trace is as patient as before.** Where no source answers, it goes round them again after 2, 6, 14 and 25 seconds (`ROUND_PAUSES`),
   together as long as one source was tried alone. Somebody who waits for a look-up or a page hears it after one round (`one_round`).
   A read of many requests that belong together (`address_txs_between`) keeps the old retries, for the next source would begin it again.
5. **Tron is asked when Bitcoin has not answered in one second**, or fails, not only after "not found". Bitcoin's sources answer in a
   third of a second on an ordinary day, so Tron's are not told of most Bitcoin payments and its daily allowance is spared. A look-up
   waits 20 seconds at most for Tron's sources, whose own tries went on for minutes.
6. **The error is one sentence, with "Try again"**; what each source did is under "Details". An id that one chain does not have and the
   other could not be asked about is said to be so; no page opens that asks the same sources once more.

## Consequences
- When and whom the app asks changes, never what an answer is taken to mean: the readers and the rules are untouched.
- "Verify facts" has its own request code and keeps its own retries.
- A third free Bitcoin source is looked at next; the code takes any number.
