# 0156: A wallet that pays many people in batches ends the trace, without a name

**Status:** Proposed (2026-12-27). Built; the owner is asked before it merges. Rule: TRACING.md §3.4b.

## Context
In 3 of the 6 wrong Bitcoin names of the first names test, all Coinbase deposits, the deposit was spent alone, within about an hour, on 6
to 28 customers, its change on the next few, and so on. No single payment had the 50 receivers of a batch payout (§3.3a), so
the trace ran on through the company and named whoever its customers had paid.

## Decision
1. **Payments out of each other's change are added up.** Two small batches are one wallet's when the second spends the largest output
   of the first within 24 hours, is put together the same way, and that output keeps the address type. At 50 different
   receivers, the number at which one payment already stops a trace, the trace ends at the coin.
2. **A guard for one person dividing their own money.** Half or more equal amounts, or 98% or more of the receivers' addresses of one type: no stop.
3. **It says what the wallet does, not who it is.** "A wallet that pays many people in batches", Medium, owner unknown. Never "a service" as
   a fact, never "an exchange". The app does not ask people to suggest a public name for it, since it may be a private person's.
4. **A label further on names it,** at most Medium, where only one service is named there. Where the payments up to 50 people have none, the
   next ones are read for it, up to eight after the first.
5. **Forward only.** Nothing was measured backward.
6. **Old recordings are as they were:** the setting `batch_runs` is off in them, as `change_card` is (ADR-0123).

## Measured
On unseen days: 25,019 links right and 13 wrong over 64 companies; the guard kept 823 of 825 runs of 19 companies and held back 436
of 7,344 unnamed ones. A second way to link (77 right, 18 wrong) was dropped after its test was seen. The names on the way (5,167
right, 25 wrong) are from the days the rule was made on. Of 9,014 addresses of known thieves, scammers and
listed people, 11 reach 50 receivers: seven are services, two a listed person's deposits at a service, two are payout wallets of
Ponzi schemes, which pay their members.

**The names test, on its saved readings (2026-12-27).** Of its 161 Bitcoin readings, 140 give the same answer as before. The other 21 need payments
that the saved readings do not hold, so their new answer is not known until they are read live. Today 6 of them have a right name
(`stated-003`, `stated-014`, `agreed-151`, `-181`, `-251`, `-296`), 3 a wrong one (`stated-004`, `-005`, `-007`), 7 none (`stated-001`, `-002`, `-006`,
`-008`, `-009`, `agreed-191`, `ordered-024`), and 5 are people's own wallets (`own-003`, `-004`, `-007`, `-011`, `-048`). So names could be lost as well
as gained. The live reading decides, and its result is added here before the merge.

## What it cannot do
- About 6 in 100 unnamed wallets of this kind look like one person dividing their own money. The guard holds most of those back. A person who
  pays uneven amounts to addresses of several types passes it, and nobody can count how many do.
- The seven Coinbase cases of the names test shaped the rule. They are not independent proof of it.
- Payments to one or two receivers at a time are not caught (`ordered-014` of the names test).
- The guard would suit a single payment to 50 or more (§3.3a) too. That was not tested and is not changed here.

## Consequences
- Up to eight more payments are read where a coin is spent on a small batch, as samples outside the trace's budget.
- "Trace onward through this wallet" follows the people paid. Where the wallet's change goes on in batches, the trace can stop at it again.
- A second engine follows the rule from its text (`tests/reference_btc`). It is not blind: one session wrote the text and both.
