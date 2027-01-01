# 0198: A round amount tells which coin is the change

**Status:** Proposed (waits for the owner's yes). Rules: TRACING.md §3.4c; builds on ADR-0181 and ADR-0195.

## Context
Of 55 fresh Bitcoin cases (ADR-0195) 6 got a wrong name, all from one cause: the company spent a customer's deposit alone on **one** other customer. On the chain that is what a person does too. The
trace followed both coins and named where the other customer's money went. The change comes home (ADR-0181) asks for five receivers, because with one it could not tell the company that pays from
the company that is paid: either way one of the two coins ends beside a company's own.

## Decision
1. **People and companies pay round amounts, and change is uneven.** Where a payment of one coin pays one address a whole number of 0.001 BTC, and the other amount ends on at most one zero and goes to a new
   address of the coin's own type, the uneven one is the change.
2. **The company whose coins gather that change held the deposit,** at once or after up to five more payments of the same kind, each within 48 hours and put together alike. One company only, no other name on the way.
   The lead is the same as before: "Likely ‹service›: the change went to its wallet", at most Medium.
3. **An uneven amount says nothing.** The best form without the round amount was wrong in 39 of 697.

## Measured
Rule and marks were written down, with checksums, before 40 spans of three days between 2014 and 2026 were drawn: at least 100 judged, at most 5% wrong with 95% certainty.

| Judged on | Right | Wrong | Wrong at most |
|---|---|---|---|
| All, 139 companies | 3,810 | 10 | 0.44% |
| Without Coinbase | 3,024 | 8 | 0.48% |
| By names from outside the ledger alone | 2,401 | 3 | 0.32% |
| People's own wallets, asked 1,416 | none named | | 0.21% |

- The marks for people's wallets asked for 3,000 before giving a rate; there were 1,416, so that line is a count with its bound, not a pass.
- Half the 10 wrong are a mining pool and the exchange of the same company; the app names no wallet by a pool's label.
- The test looked at addresses paid at most three times in three days. On three of the days used for finding the rule, busier ones gave 296 right and 0 wrong, so the app has no such limit.
- The app asks more than the test did: a label sure enough to end a trace, one of them on the deposit's address type, and a change address that was never used again.

## What it cannot do
- Only one of the 6 wrong cases pays a round amount, and its change moves on alone, so nothing names it. All six stay wrong: they showed the gap, and this closes it for other payments.
- Most payments with one receiver after 2019 are in newer address types or batches: the rule is mainly about 2014 to 2019.
