# 0150: An end on Tron is possibly a company's when one company's wallet pays its fees

**Status:** Accepted (2026-12-26); the owner said yes to building it. Tested on the study's pages and tried live the same day, see "Measured".

## Context
An exchange gives each customer a deposit address. On Tron the app knows such an address by its sweep: the money goes on to the exchange's
wallet (rule 15). Until that happens, minutes to weeks, the trace said only "still held", though that is when asking the exchange helps most.

A new address on Tron holds no TRX and cannot pay a fee. The company therefore lends it energy from a wallet of its own. The linking
study found wallets that lend to one company's addresses and to nobody else's, and tested on days it had not opened that an address they lent
to is that company's: 299,472 right, 38 not. Two cautions came later: a lender must be judged over all periods together (three passed single
days and stood at 81 to 83% over all), and some of the names it had started from were not supported.

## Decision
1. **The rule is TRACING.md §4.13** (`ct_heuristics::fee_payer`). Lenders of energy only. Wallets that send TRX for the fee are left out: an
   exchange's paying wallet sends TRX to strangers too, and 22 of 65 did.
2. **It is said beside the end** (`ct_service::fee_payer`), as ADR-0100's note is: no lead, amount or end changes. Making it an end of the trace
   is a second step that needs its own decision.
3. **The list names nobody** (`data/labels/energy-lenders.toml`, `[[lender]]` rows, as ADR-0127's codes and ADR-0132's keys). The company is the one the
   lender's own label names at Medium or above, and the note is never surer than that label. A label that is corrected corrects the note with it.
   The study allowed High for every lender seen in two periods; most lenders' labels are Medium, so most notes are.
4. **47 lenders of 29 companies are listed.** `tools/import_energy_lenders.py` takes those the study judged at 95% or more over all 39 periods and checks
   that share and the label again. Two lenders of Upbit are left out though they reach 100%: their addresses' names rest on the project's own match only.
5. **Quiet where anything speaks against it:** lenders of two companies, a payment to another company, more than 10 payees, a loan more than 180 days away
   from the lender's sightings, a label or rule that names the end already, or §4.7 naming another exchange.
6. **One request for each of at most three ends,** the newest page of the address's transactions. A loan comes just before a payment out, so it stands on
   the newest page.
7. **The loan is a fact and is checked:** "Verify facts" reads the transaction again, both addresses against its raw bytes. The company's name is a label
   and is not checked by it.
8. **Words:** "Possibly a deposit address of …"; where the money is still there, that it has not been moved on yet and to ask soon. For a company that
   runs payments or wallets for others: "Possibly a payment address run with …", the shop behind it is not known. Never the customer, never that the
   company has the money.

No new host, no key, no cost.

## Measured
- **The study's 28 pages** (invented addresses) go through the app's own reader, trace and rule offline: `ct-service/src/fee_payer/tests.rs`. The two that rest
  on sent TRX alone expect silence here.
- **The list's rule** passed on 18 new periods: 26 right, 0 wrong, 0 of 3,225 by chance.
- **Live, 2026-12-26:** for 55 deposit addresses of 27 companies, taken from the labels the same study made, the newest page held the listed
  lender's loan every time, also for the 22 whose history is longer than a page. The names agreed too, which proves little: those labels come from the same lenders.
  Then 13 payments of USDT were traced whole, one step on. Nine had moved on and ended at a labelled wallet: no note, as meant. Four, chosen because the
  address had been lent energy by a listed wallet, were still held: three got the note (OKX High; Gate and AlphaPo Medium), one stayed silent because the
  address has a label already. "Verify facts" read the loan again for the first two of the three and agreed. This shows the note works on live answers, not how often the name is right.

## Consequences
- An end without the note was not shown to be nobody's: the lender may be missing from the list.
- The 180 days, 10 payees and 2 periods are choices that only make the rule quieter; nobody measured them.
- Lenders are replaced: the list has to be made again about once a quarter, with each study.
- The address page and the command line do not say it yet.
- "Same lender" is no sign of one owner and is not used by "Are these wallets connected?".
