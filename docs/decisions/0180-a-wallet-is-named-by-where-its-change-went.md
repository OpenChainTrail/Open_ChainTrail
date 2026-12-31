# 0180: A wallet is named by where its change went

**Status:** Accepted (2026-12-31, with the owner's yes, on the condition that no answer of the names test gets worse). Rule: TRACING.md §3.4c.

## Context
Most Bitcoin questions of the names test (ADR-0154) that end without a name are Coinbase deposits. The deposit is spent alone, on other
customers, so nothing beside it says whose it is, and the runs of ADR-0156 often find no name either.

## Decision
1. **The change is followed home.** The payment that spends a deposit of an old address type (1… or 3…) sends its change to a new address of a newer
   type (bc1…). When the wallet's next payment, put together the same way, gathers that change with coins of one company, the
   deposit was likely that company's: "Likely ‹service›: the change went to its wallet", at most Medium. Up to 8 payments out of the change alone are followed.
2. **One company or none.** One of its names must be on an address of the deposit's type, another payer's change must be there too, every
   such coin must come from a payment put together the same way, and no label of any level may name anybody else.
3. **A payment that pays an address it spends from says nothing.** Its change is there, and the new address was paid by somebody. This was added after the first
   check on private wallets (below).
4. **An allowance of its own** for what it reads, as large as that of the other rules' samples. With a shared one the rule took the readings from ADR-0156's, and two answers
   of the names test got worse.
5. **Forward only, never at the start's own coin,** and `change_home` is off in recordings made before.

## Measured
Rule and pass marks were written down, with checksums, before each set of days was drawn. "At most" is with 95% certainty.

**Companies.** 27 unseen spans of three days, 2018 to 2026: 11,311 right, 13 wrong; without Coinbase 2,089 right and 8 wrong over 35 companies (at most 0.7%); by
names from outside the ledger alone 410 right, 11 wrong (at most 4.3%). Per day about 1,250 Coinbase deposits get a name that had none.

**People's own wallets.** They carry no label, so a sign stands for them: an address that gets the change of a payment it made is somebody's own wallet, never a
company's deposit address. *Exposed* are those with money gathered beside coins of one company, where a wrong name can happen.
- First check, 16 unseen spans, without point 3: 4 of 46,865 own wallets named (at most 0.02%, allowed 0.1%), but 4 of the 152 exposed (at most 5.9%,
  allowed 5%): **failed.** All four paid their change back to themselves in that very payment. Point 3 loses 2 of 11,708 right names on those days.
- SECOND_CHECK

**The names test, before and after.** NAMES_RESULT

**The 88 stored forward Bitcoin traces** (`card_traces -- --home`): CARDS_RESULT

## What it cannot do
- Say whose account it was: only the company that held the wallet.
- Name a deposit whose run is long or pays many: 60 answers are read at most. That is why *stated-002* and *stated-004* still get no name.
- Say anything before 2018, when nearly all payments were put together alike, or where the change keeps an old address type (tried: 24 right, 107 wrong).
- Most labels on both sides rest on shared spends. The Coinbase cases of the names test shaped the rule and prove nothing about it.
- A private wallet that never pays change back to itself shows no sign, unless another of its payments does. Few of those met a company's coins (see above).
