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
   Where they have none either, the payment that ends the run is asked, the one that gathers coins where the run paid people: only if the
   run's last change was at least 90% of what that payment paid out, it follows within three days, is put together the same way, has
   two outputs or more and no five equal ones, and shows no sign of several people.
5. **Forward only.** Nothing was measured backward.
6. **Old recordings are as they were:** the setting `batch_runs` is off in them, as `change_card` is (ADR-0123).

## Measured
On unseen days: 25,019 links right and 13 wrong over 64 companies; the guard kept 823 of 825 runs of 19 companies and held back 436
of 7,344 unnamed ones. A second way to link (77 right, 18 wrong) was dropped after its test was seen. The names on the way (5,167
right, 25 wrong) are from the days the rule was made on. Of 9,014 addresses of known thieves, scammers and
listed people, 11 reach 50 receivers: seven are services, two a listed person's deposits at a service, two are payout wallets of
Ponzi schemes, which pay their members.

**The payment that ends the run** was asked for because the first form of the rule lost a right name (`stated-003`). Any such payment: 581
right, 319 wrong, not usable, since the largest output is often a customer's withdrawal. With the conditions of point 4, written down
before: 150 right, 0 wrong, 15 companies, on 54 unseen spans of three days. The limits: the first 36 spans gave 79 cases where 80 were asked
for, so 18 more were read, the rule unchanged; Paxful and HTX are half of the 150; one is Coinbase's, though 168 of the 452 unnamed runs it would
name are; most labels on both sides rest on shared spends, and only 3 cases, all right, are free of that.

**The names test (ADR-0154), before and after (2026-12-27).** 140 of its 161 Bitcoin readings give the same answer from what was saved. The
other 21 were read live again. Over all 233 cases: 144 right (143 before), 5 wrong (6), 39 without a name (39), 45 not decided (45).

| Changed | Before | After |
|---|---|---|
| `stated-005` | wrong | right: Coinbase on 99.9% of the money |
| `stated-004`, `stated-007` | wrong | no name: the main end is a wallet that pays many people in batches |
| `stated-002`, `stated-008` | no name, right one on 12% and 2% | wrong: small sums (0.8% and 0.2%) carry other names |

The test counts a case as wrong when another name carries more of the money than the right one, however little. By money, over the nine Coinbase
cases, wrong names fell from 8.9% to 0.3%, and right ones rose from 12.9% to 22.4%. The small sums left come from the deposit's own first
payment: its change goes to another address type, so the link does not start there.

**The 88 stored forward Bitcoin traces** (`card_traces -- --batches`): one ends differently (`005-consolidation-forward`: 99% "not followed, step
limit" is now such a wallet). 16 more requests in all, on 3 of the 88.

## What it cannot do
- About 6 in 100 unnamed wallets of this kind look like one person dividing their own money. The guard holds most of those back. A person who
  pays uneven amounts to addresses of several types passes it, and nobody can count how many do.
- The seven Coinbase cases of the names test shaped the rule, `stated-003` its last step too. They are not independent proof of it.
- Payments to one or two receivers at a time are not caught (`ordered-014` of the names test).
- The guard would suit a single payment to 50 or more (§3.3a) too. That was not tested and is not changed here.

## Consequences
- Up to eight more payments are read where a coin is spent on a small batch, as samples outside the trace's budget.
- "Trace onward through this wallet" follows the people paid. Where the wallet's change goes on in batches, the trace can stop at it again.
- A second engine follows the rule from its text (`tests/reference_btc`). It is not blind: one session wrote the text and both.
