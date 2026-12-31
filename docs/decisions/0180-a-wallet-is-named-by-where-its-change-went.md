# 0180: A wallet is named by where its change went

**Status:** Accepted (2026-12-31, with the owner's yes, on the condition that no answer of the names test gets worse). Rule: TRACING.md §3.4c.

## Context
Most Bitcoin questions of the names test (ADR-0154) that end without a name are Coinbase deposits. The deposit is spent alone, on other
customers, so nothing beside it says whose it is, and the runs of ADR-0156 often find no name either.

## Decision
1. **The change is followed home.** The payment that spends a deposit of an old address type (1… or 3…) pays five addresses or more and sends its change to a
   new address of a newer type (bc1…). When the wallet's next payment, put together the same way, gathers that change with coins of one company, the
   deposit was likely that company's: "Likely ‹service›: the change went to its wallet", at most Medium. Up to 8 payments out of the change alone are followed.
2. **One company or none.** One of its names must be on an address of the deposit's type, another payer's change must be there too, every
   such coin must come from a payment put together the same way, and no label of any level may name anybody else.
3. **Two limits for the sake of private people,** each added after a check on their wallets failed (below). A payment that pays an address it spends from says
   nothing: its change is there, and the new address was paid by somebody. And five addresses are asked for, since a person pays one or two.
4. **An allowance of its own** for what it reads, as large as that of the other rules' samples. With a shared one the rule took the readings from ADR-0156's, and two answers
   of the names test got worse.
5. **Forward only, never at the start's own coin,** and `change_home` is off in recordings made before.

## Measured
Rule and pass marks were written down, with checksums, before each set of days was drawn. "At most" is with 95% certainty.

**Companies,** before the two limits. 27 unseen spans of three days, 2018 to 2026: 11,311 right, 13 wrong; without Coinbase 2,089 right and 8 wrong over 35
companies (at most 0.7%); by names from outside the ledger alone 410 right, 11 wrong (at most 4.3%). With the limits, on 40 later spans, 15,224 right and 20
wrong stay of 25,815 and 21. What they cost is mostly before August 2020, when Coinbase paid one customer at a time.

**People's own wallets.** They carry no label, so a sign stands for them: an address that gets the change of a payment it made is somebody's own wallet, and hardly ever
a company's deposit address. *Exposed* are those with money gathered beside coins of one company, where a wrong name can happen.

| Check, on unseen spans | Result | |
|---|---|---|
| 1, 16 spans, neither limit | 4 of 46,865 named (at most 0.02%, allowed 0.1%); 4 of 152 exposed (at most 5.9%, allowed 5%) | failed |
| 2, 24 spans, with the first | of 5,716 whose change did not come back in that payment, 3 named (at most 0.14%, allowed 0.1%); 3 of 44 exposed | failed |
| 3, 24 spans, with both | of 4,874 such, none named (at most 0.06%, allowed 0.1%); companies 7,989 right, 7 wrong (at most 0.2%), without Coinbase 926 and 5 (at most 1.1%) | passed |

All four of the first check paid their change back to themselves. Of the three of the second, two were Coinbase deposits after all (a customer had asked for a payout to
their own deposit address, and Coinbase paid it out of that deposit) and one was wrong: a person who paid Deribit and one other.
For the third check the sign counts only in payments to fewer than five addresses. In its first reading 21 spans had been read without labels, a fault of the tool; they were read again.
Only 210 of the 4,874 pay five or more at once and one was exposed: the rule is safe there because it hardly ever asks, not because it was tried often.
On those 72 days 22,886 wallets without a name got one, about 320 a day.

**The names test, before and after.** All 95 Bitcoin cases that had to be read again were read with the rule on and off, on the same answers. *stated-006* goes from
no name to right (Coinbase, all of the money) and *stated-003* from 97.8% to all of it. Nothing else changes, and none of the 47 own wallets among them gets a name.

**The 88 stored forward Bitcoin traces** (`card_traces -- --home`): none ends differently, no request more.

## What it cannot do
- Say whose account it was: only the company that held the wallet.
- Name a deposit whose run is long or pays many: 60 answers are read at most. That is why *stated-002* and *stated-004* are still not named.
- Say anything before 2018, when nearly all payments were put together alike, or where the change keeps an old address type (tried: 24 right, 107 wrong).
- Most labels on both sides rest on shared spends. The Coinbase cases of the names test shaped the rule and prove nothing about it.
- A private wallet that never pays change back to itself shows no sign, unless another of its payments does. Few of those met a company's coins (see above).
