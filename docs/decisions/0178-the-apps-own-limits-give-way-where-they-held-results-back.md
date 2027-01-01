# 0178: The app's own limits give way where they held results back

**Status:** Accepted (2026-12-31), on the owner's word of the day before: the program's own limits are suggestions, to be changed as the
evidence supports.

## Context
The app has limits of its own: how far a trace goes, how much it reads, how many ends it looks at twice, how much a list shows. Each was set by
judgement. Only the steps on Tron had been measured against what a person does not get to see because of them ([MEASURED.md](../tracing/MEASURED.md), §4).
All of them were gone through, and those that cost results were changed.

## Decision
1. **A limit stays where it protects something:** what a free source allows, the computer's memory, or a trace from running on into other customers' money.
   One that only saves reading is as large as the work needs. Where a limit cuts something short, the app says so in that place.
2. **Every end with 5% or more of the money is looked at** for "possibly an address at a named exchange" (§4.7) and for who pays its fees (§4.13).
   Before, only the three largest were. By their share there can be no more than twenty, one request each.
   The same goes for the look one step past a sweep that the app makes by itself at an unnamed deposit address (ADR-0077).
3. **A trace from several payments may read more for each payment after the first:** 50 transactions on Bitcoin, 15 address histories on the other chains
   for each further address paid. Before, up to 200 payments shared what one may read, and on Bitcoin each payment's own transaction counts in it: with a
   hundred there was nothing left to follow the money with. It is what a trace *may* read: it stops when the money is followed. A limit the person sets is used as it is.
4. **An Ethereum address with more than 100 different tokens shows its balances again:** the first 100 its source lists, and the official tokens asked for by
   name, so that none of those is ever missing. The page says where there are others. Before, it showed none, and "What to do now" could not say whether the
   USDT was still there.
5. **Three lists on the screen** left something out without a word (labelled addresses passed through, matches on the way, the payments of a transaction to trace
   instead). They now show the rest or lead to it.
6. **A Bitcoin trace forward follows 12 steps and reads up to 150 transactions** unless set; before, 8 and 100. A trace back keeps 8 and 100: there the further steps
   brought too many wrong names for what they found. "Follow it further" goes on from there as before.

## Measured
The pass lines were written down before the addresses were read; the counts are in [MEASURED.md](../tracing/MEASURED.md).
- **Ends past the third** (Tron): 1 of 42 got a name, against 1 of 215 among the first three. The line was: at least half as often.
- **Several payments** (Bitcoin): with the reading of one trace, 5 payments lost 5.7% of the money to this limit and 20 payments 22.8%. With 25 transactions more for
  each payment it was still 2.1% of 5; with 50 more, none. The size on the other chains is set with room to spare, from what traces of one payment read there.
- **Steps on Bitcoin:** 200 wallets forward at 8, 12, 16 and 24 steps. At 12, 46.4% of the money ended at a named exchange instead of 43.7%; of the money in traces whose
  exchange was hidden 8.1% got a wrong name instead of 7.4%. 16 steps added less than the line asked for. Back, on 67 wallets, wrong names rose by more than a third of the gain.

## What it cannot do
- It names nobody by itself: more ends are reached and looked at, by the same rules and at the same confidence.
- The 8 steps on Tron and the stop at an unnamed wallet with 1,000 payments or more were measured before and stay. On Ethereum a first
  look (21 traces of USDT and USDC) found nothing more at a named exchange past 8 steps, so they stay too.
