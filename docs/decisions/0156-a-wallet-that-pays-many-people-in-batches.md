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

**The names test (ADR-0154), before and after (2026-12-27).** 140 of its 161 Bitcoin readings give the same answer from what was saved. The
other 21 were read live again. Over all 233 cases: 142 right (143 before), 7 wrong (6), 39 without a name (39), 45 not decided (45).

| Changed | Before | After |
|---|---|---|
| `stated-004`, `stated-007` | wrong | no name: the main end is a wallet that pays many people in batches |
| `stated-003` | right, Coinbase on 92% of the money | wrong: that end has no name now, and small sums (0.7%) carry others |
| `stated-002`, `stated-008` | no name, right one on 12% and 2% | wrong: small sums (0.8% and 0.2%) carry other names |

The test counts a case as wrong when another name carries more of the money than the right one, however little. By money, over the nine Coinbase cases, wrong names
fell from 8.9% to 0.3%, and right ones from 12.9% to 0.5%, nearly all of that `stated-003`. The small sums left come from the deposit's own first payment: its
change goes to another address type, so the link does not start there.

`stated-003` lost its name because the wallet's next payment is no batch: it puts 41 coins together, one of them a labelled one of Coinbase's. The
trace used to go that far.

**The 88 stored forward Bitcoin traces** (`card_traces -- --batches`): one ends differently (`005-consolidation-forward`: 99% "not followed, step
limit" is now such a wallet). 16 more requests in all, on 3 of the 88.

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
