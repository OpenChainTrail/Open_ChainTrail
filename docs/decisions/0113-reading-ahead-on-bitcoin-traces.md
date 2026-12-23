# 0113: Reading ahead on Bitcoin traces

**Status:** Accepted (2026-12-23)

## Context
- The Bitcoin engine takes one coin at a time and asks one thing at a time. On a wide trace nearly
  all of its time went into waiting for one answer before the next question was sent.
- An 8-step follow-up of a ransom payment's developer share took 317 seconds on 2026-12-23.
- The pace per host (`HttpConfig::min_interval`, a quarter of a second between two requests) was
  often not reached: mempool.space had spells in which it held every answer back for 5 to 30
  seconds, and nothing else was asked in that time.

## Decision
1. **A layer between the engine and the data source** (`ct_providers::ahead::ReadAhead`). The engine
   says which coins are next (`ct-trace/src/btc/ahead.rs`); their answers are fetched while it waits
   for the one it asked for.
2. **It changes when an answer is fetched, never what the trace does.** The engine asks for
   everything itself, in the same order as before. An answer read ahead and never asked for is
   dropped; so is a failure, and the engine's own question is then sent as if nothing had been read.
3. **The pace per host is unchanged.** Every request goes through the same client, so a host never
   gets requests faster than before; it gets them without gaps.
4. **At most 12 questions under way** (`UNDER_WAY_MAX`), from the 16 largest waiting coins
   (`COINS_AHEAD`). With 4 under way, the first try, a few held answers filled every place and the
   same trace was not finished after 362 seconds.
5. **A source that lets 5 seconds pass is not waited for alone** (`PATIENCE`): the other source is
   asked as well and the first answer is taken. The one that was overtaken is left alone for a
   minute, as after a failure (`PROVIDER_COOLDOWN`). Both are the sources the app already used one
   after the other; before, the second was asked only when the first had failed five times, up to
   30 seconds each. Each keeps its own pace. Reading ahead
   alone was not reliably faster: it took between 182 and 506 seconds, because whole spells of 10 to 30
   seconds without any answer hold up everything that waits.
6. **An address used at most 8 times is read in one request instead of two**: its first page of
   movements holds its whole history, so the counts are taken from the page
   (`BitcoinProvider::address_start`). Where a coin spent from the address has no arrival on the page,
   the page is not the whole history and the counts are asked for as before.
7. **What a recording holds is what the engine asked for.** The recorder sits above this layer. The
   list of requests in the evidence bundle is made by the HTTP client, so it also names the few
   requests read ahead and not used.

## Measured
The 8-step follow-up above, without a cache, the two builds one after the other, on 2026-12-23. Someone
who did not write this change ran five of each, in this order (17:10 to 17:51 UTC):

| Build | Seconds, in the order run | Middle |
|---|---|---|
| before | 280, 261, 238, 284, 259 | 261 |
| this one | 389, 172, 176, 166, 174 | 174 |

Order: before, this, before, this, this, before, this, before, this, before. **About a third less
time**, with one run in five slower than any of the old build's.

Two pairs made earlier by the author of the change (15:33 to 16:07 UTC), when mempool.space answered
badly: before 575, this one 181, before 558, this one 180. The old build suffers from such an hour and
this one mostly does not; it is not what a user gains on an ordinary one. Still earlier the old build
took 317 and 244 seconds. The reports of all runs are identical, byte for byte. The host's own speed is
most of the spread, so one run of each would prove nothing.

## How it stays true
- Every trace test runs with and without this layer and must give the same report
  (`crates/ct-trace/tests/btc_trace.rs`, `golden.rs`; the recordings must be equal too).
- `ahead.rs` has tests of its own: an answer read ahead is not asked for twice, a failure read ahead
  is not passed on, and the engine's question never waits behind those read ahead.
- `a_slow_source_is_not_waited_for_when_the_next_one_answers` in `ct-providers/src/bitcoin.rs`.
- The two sources can differ for a moment about a payment made seconds ago. That was so before too;
  "Verify facts" asks both.

## Not done
- Ethereum and Tron: their traces read whole histories, one page after the other, and each page
  names the next. Reading two addresses' histories at once could be a later step.
- "Verify facts" keeps its own request code and its own pace (ADR-0093).
