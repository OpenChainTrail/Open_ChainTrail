# 0147: A payment through Bridgers is followed by the note it carries

**Status:** Accepted (2026-12-26); the owner said yes to following Bridgers. The forward price line waits for a test on days it
was not made from, and this decision is not merged before that test has passed.

## Context
Bridgers is a swap service that takes bitcoin and pays out on other chains. About 6 in 100 fresh Bitcoin payments that reach a
service go there, and every trace ended there. Unlike most such services it writes on the Bitcoin ledger what each payment is for: a payment
in says which coin to pay and to which address, a payment out what was paid in for it and by whom.

The linking study tested both ways with rules fixed before the days were read. Forward, the payment out was found for 279 of 289
payments; backward 113 of 115 were right. The forward test compared prices with the service's own median of the day, which an app that reads
one payment does not have.

## Decision
1. **The rule is TRACING.md §4.12** (`ct_core::bridgers` reads the notes, `ct_heuristics::bridgers` holds the lines,
   `ct_service::swaps::bridgers` reads the other chain). Only coins that were tested are looked for: USDT on Tron; USDT, USDC and ether on Ethereum.
2. **It is said beside the trace,** as THORChain's and NEAR Intents' swaps are (ADR-0104, ADR-0125): no lead, amount or end changes.
   A forward trace goes on at the payment found by itself; the way back is a button.
3. **Exactly one payment that fits, or none is named.** The address comes from the note, so a wrong one could only be another payment by
   Bridgers to the same person at about the same time for about the same money.
4. **The market's price takes the place of the service's median:** 10% below to 2.5% above. On the study's days 258 of 260 dollar
   payments lie inside. The line was drawn on those days, so it has to be tested on new ones first.
5. **The three Bitcoin addresses and the paying wallets are constants beside the rule,** not labels: the note without the address, or the address
   without the note, says nothing.

No new host, no key, no cost: the other chain is read by the readers the app has.

## Not decided here
- Teleport DAO writes notes too. It is small and is not part of this decision.
- The rule follows the service's addresses as they are. If Bridgers changes them, its payments are no longer recognised.
- "Verify facts" does not check the note; a trace that goes on from it is checked like any other.
