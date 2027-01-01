# 0198: A round amount, or the fee rate, tells which coin is the change

**Status:** Accepted (the owner said yes on 2027-01-01). Rules: TRACING.md §3.4c; builds on ADR-0181 and ADR-0195.

## Context
Of 55 fresh Bitcoin cases (ADR-0195) 6 got a wrong name, all from one cause: the company spent a customer's deposit alone on **one** other customer. On the chain that is what a person does too. The
trace followed both coins and named where the other customer's money went. The change comes home (ADR-0181) asks for five receivers, because with one it could not tell the company that pays from
the company that is paid: either way one of the two coins ends beside a company's own.

## Decision
1. **People and companies pay round amounts, and change is uneven.** Where a payment of one coin pays one address a whole number of 0.001 BTC, and the other amount ends on at most one zero and goes to a new
   address of the coin's own type, the uneven one is the change.
2. **The company whose coins gather that change held the deposit,** at once or after up to five more payments of the same kind, each within 48 hours and put together alike. One company only, no other name on the way.
   The lead is the same as before: "Likely ‹service›: the change went to its wallet", at most Medium.
3. **Of two uneven amounts the fee rate tells,** and nothing else so far. A wallet keeps its fee rate from one payment to the next; whoever was paid has no reason to pay the same. Where exactly one of the two amounts goes to a new
   address of the coin's own type and is spent next, within 48 hours, by a payment put together alike at a rate within 1%, that one is the change. It is asked at 2 satoshis per virtual byte or more, because many pay the least there
   is, and the payment that gathers the change spends at most 100 coins: a larger one is a company gathering what it was paid. Without the rate the best form was wrong in 39 of 697.

## Measured
Rule and marks were written down, with checksums, before 40 spans of three days between 2014 and 2026 were drawn: at least 100 judged, at most 5% wrong with 95% certainty.

| Judged on | Right | Wrong | Wrong at most |
|---|---|---|---|
| All, 139 companies | 3,810 | 10 | 0.44% |
| Without Coinbase | 3,024 | 8 | 0.48% |
| By names from outside the ledger alone | 2,401 | 3 | 0.32% |
| People's own wallets, asked 1,416 | none named | | 0.21% |

The same for the fee rate, on 24 other spans drawn after its rule and marks were written down:

| Judged on | Right | Wrong | Wrong at most |
|---|---|---|---|
| All, 82 companies | 3,015 | 16 | 0.80% |
| Without Coinbase | 1,846 | 14 | 1.17% |
| By names from outside the ledger alone | 1,587 | 12 | 1.21% |
| People's own wallets, asked 6,249 | none named | | 0.05% |

- For the round amount the marks for people's wallets asked for 3,000 before giving a rate; there were 1,416, so that line is a count with its bound, not a pass.
- Half the first 10 wrong are a mining pool and the exchange of the same company; the app names no wallet by a pool's label.
- The round test looked at addresses paid at most three times in three days. On three of the days used for finding the rule, busier ones gave 296 right and 0 wrong, so the app has no such limit.
- The app asks more than the test did: a label sure enough to end a trace, one of them on the deposit's address type, and a change address that was never used again.

## What it cannot do
- Only one of the 6 wrong cases pays a round amount, and its change moves on alone, so nothing names it. All six stay wrong: they showed the gap, and this closes it for other payments.
- In three of the six no change comes back at all: both amounts go to customers. Nothing that follows the money can name those.
- Most payments with one receiver after 2019 are in newer address types or batches: the rule is mainly about 2014 to 2019.
