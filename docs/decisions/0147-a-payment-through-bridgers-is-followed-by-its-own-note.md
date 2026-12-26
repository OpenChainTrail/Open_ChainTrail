# 0147: A payment through Bridgers is followed by the note it carries

**Status:** Accepted (2026-12-26); the owner said yes to following Bridgers. Tested on new days and tried live the same day, see "Measured".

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
   payments lie inside. The line was drawn on those days, so it was tested on new ones, below.
5. **The three Bitcoin addresses and the paying wallets are constants beside the rule,** not labels: the note without the address, or the address
   without the note, says nothing.

No new host, no key, no cost: the other chain is read by the readers the app has.

## Measured
**The price line, by the linking study.** Its rule and its pass line were fixed before each pair of days was read.
- 17 and 18 December: exactly one payment fitted for 255 of 263. It did not pass. The pass line allowed 1% of payments that fit 3 to 24 hours later, and
  there were 12. That line was set wrongly: it looked at 21 hours where the rule looks at 4, and most of those payments were the same customer's next swap.
- 19 and 20 December, with the pass line corrected beforehand and the rule unchanged: 215 of 223, seven with several, one with none, 0.3% by chance. Passed.
- The payments out lie 0.7% to 4.5% under the market. One in thirteen comes up to 6 minutes before the block; while the three hours still run such a
  one is not named yet. An order paid out in parts is not found.

**The app itself, live on 26 December,** through its own readers:

| | Tried | Exactly one named | Several, none named | None found |
|---|---|---|---|---|
| Forward, 20 December to 14:00 UTC on the 24th | 44 | 41 | 3 | 0 |
| Backward, 24 December before 15:00, coins on chains it reads | 9 | 8 | 1 | 0 |
| Forward, 24 December from 15:43 on | 11 | 0 | 0 | 11 |

**The last row is Bridgers, not the rule.** The payments from 15:43 on have no payout from the known wallets. The three Bitcoin addresses were
emptied by the evening, all but a remainder, and have been silent since, and in the blocks read since then no payment carries the notes, while the wallet on Tron goes on paying
for other coins. Why is not known. So the rule serves payments made until then, and later ones only if the service takes bitcoin this way again.

## Not decided here
- Teleport DAO writes notes too. It is small and is not part of this decision.
- The rule follows the service's addresses as they are. If Bridgers takes bitcoin at new ones, they have to be found and added.
- "Verify facts" does not check the note; a trace that goes on from it is checked like any other.
