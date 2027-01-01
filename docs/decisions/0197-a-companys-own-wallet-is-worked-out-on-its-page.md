# 0197: A company's own wallet is worked out on its page too

**Status:** Accepted (2027-01-01), with the owner's yes.

## Context
[ADR-0190](0190-an-address-without-a-name-is-worked-out-on-its-page.md) names the exchange whose customer's deposit address an address is. The busy wallets those addresses are emptied into stayed
unknown: of 100 exchanges' own wallets it names 7.

## Decision
1. **The rule is TRACING.md §4.17** (`ct_heuristics::own_wallet`; `ct_service::whose` reads for it after §4.16 gave no answer).
2. **Two signs.** What its payers also paid: a customer's deposit address is emptied into one wallet of its company and later into another. And its own payments: a company moves money between its
   wallets, both ways. Either is enough; if they name two companies, nothing is said. The second needs no many payers: half of the companies' wallets have fewer than ten.
3. **An inference, "likely" at most.** The page says "Likely a wallet of X" and how sure, or "an address of X" where it may be a customer's deposit address as well. Nothing in a trace changes.
4. **Not said:** contracts, swap services, wallets labelled as one of two companies', and anything on another chain than Ethereum and Arbitrum One. On Base 14 of 46 were named, none wrong: too few to tell.

## What was tried and dropped
- **Money going to one company's wallets, alone:** right about 19 times in 20, because partners pay each other. Now it must come back too, or go to two wallets.
- **Being paid by a company:** proves little; exchanges pay everybody.
- **The same signs for payment firms and gambling sites by their own payments:** their customers pay both ways too.

## What the test said
Rule and pass line were fixed before 1,317 addresses were read: 155 right of 74 companies, 1 wrong, none of 300 private wallets named. Money both ways, whatever the
number of payers, was tested the same way on 1,634 others: 190 right of 69 companies, none wrong, none of 306 private wallets, 106 of which had paid a company's own wallet directly.
Running the app's own code found what the test could not: two private wallets named after a swap service whose wallets are labelled as one of two companies'. Those labels name nobody now. More in `docs/tracing/MEASURED.md`.

## What it costs
Two or three more reads; about 18 and 10 seconds at an address that ten or more paid. No new host.

## Not decided here
Companies none of whose wallets has a name yet, and the other chains.
