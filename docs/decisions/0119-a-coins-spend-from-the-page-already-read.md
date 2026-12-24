# 0119: A coin's spend from the page already read

**Status:** Accepted (2026-12-24)

## Context
- A forward Bitcoin trace asked two things of every coin: the first page of its address's movements
  (is this a service?) and its transaction's list of spends (where did it go?).
- An address used little is on that page whole, so the page mostly holds the very transaction that
  spent the coin. The second question then asked what the first answer had already said.
- The 8-step follow-up of ADR-0113 sent 582 requests: 300 address pages, 267 spend lists, 15 others.
  At four requests a second that is most of its 147 seconds.

## Decision
1. **A confirmed transaction on the page that has the coin as an input is where it went**
   (`OutputSpend::shown_by` in `ct-core`, `BitcoinProvider::known_spend`). The spend list is then not
   asked for.
2. **Only what a page shows is used.** No spender on it says nothing: the page may be one of several,
   or older than the spend. The list is asked for as before, so "still unspent" always rests on it.
   An unconfirmed spender is not used either, because it can still be replaced.
3. **The trace ends where it ended before.** A spend list also told where the payment's other outputs
   went, and the budget rule went by that. Once the budget is used up, a coin of a transaction of
   which one output's spend was read is now asked for by itself (`spends_read` in `ct-trace/src/btc.rs`).
   Without this the live trace gave the right facts and slightly different ends.
4. **"Verify facts" proves each one.** The recording keeps them apart (`shown_spends`), and the checker
   goes by the spending transaction's own bytes: they must name the coin as the input stated, and their
   block must be the one recorded. A spender that is not in the recording is settled by the lists of
   both sources, as every spend was before.
5. **The cache keeps an address's first page**, so a trace run again knows the same spends without
   asking.

## Not taken
- mempool.space answers the spends of several transactions in one request; blockstream.info does not.
  It would have made the two sources behave differently and saved less.

## Measured
The 8-step follow-up above on 2026-12-24, without keys or a cache, old and new build turn about:

| Build | Seconds, five runs | Middle | Spend lists asked for |
|---|---|---|---|
| before | 147, 148, 147, 147, 147 | 147 | 264 |
| this one | 87, 87, 87, 87, 88 | 87 | 26 |

**About 40% less time.** The printed reports of all ten runs are identical. "Verify facts" on each build's
recording, one run each: before 1,434 seconds, this one 1,218; both confirmed every fact (this one: 298 of
351 spends proved from the spending transaction's bytes, 53 agreed by both sources, none wrong). One run of
each is not enough to call the check faster.

## How it stays true
- Every trace test also runs on a source whose pages show the spends: the report must be the same, the
  recording the same apart from where a spend was read, and the recording must replay
  (`crates/ct-trace/tests/btc_trace.rs`; the budget rule has a test of its own there).
- A made-up spend, input number or block in a recording fails the check
  (`crates/ct-verify/tests/btc_verify.rs`).
