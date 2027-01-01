# 0184: Behind a bridge nobody reads: the payer's own address on another chain, as likely

**Status:** Accepted (2026-12-31); the owner saw the test first and said yes to building it, as "likely" and never as a fact.

## Context
A trace stops at every bridge, swap service or contract whose records the app cannot read, and there are more of those than can ever be decoded one by
one. Most people move money across chains to themselves, and one key holds the same address on Ethereum and its rollups. So the payer's own
address on the other chains often shows where the money came out.

## Decision
1. **The rule is TRACING.md §4.15** (`ct_heuristics::own_address` holds the table of odds and the chance, `ct_service::swaps::own_address` reads and says it).
2. **It is an inference,** "likely" (Medium) from a chance of 95% and "possibly" (Low) from 80%, with the chance beside it. No ledger joins the two payments.
3. **It is a note beside a forward trace,** as in ADR-0104: no lead, amount or end changes. A "likely" one is carried on as a trace of its own; a "possibly" has only the
   button.
4. **The odds were learned without any answer known:** how much oftener a receipt of that kind stands in the hour after a payment than in the hour before it. The
   answers used for judging, the bridges' own numbers, are not read by the rule.
5. **Records come first.** Where a decoded bridge or a swap service's record already shows the payment out, this is not asked.
6. **Not at exchanges.** There the payer's receipts elsewhere were no more frequent after a payment than before it.
7. **OP Mainnet** was held back until its own measurement was in (2026-12-31, below). Money that arrives there is now said like any other. A payment that leaves
   it is followed since 2027-01-01, measured on its own (below).

8. **BNB Chain, Polygon, Avalanche, Linea, Unichain and Scroll** (2027-01-01) are read for this question alone, each after its own measurement: no pages, histories or traces there, so they are no
   `Chain` of the app, and a "likely" one there has no button to go on. Unichain passed a second test, after the first had counted the payer's own next transactions. Scroll passed once enough payments were read.

9. **Ether a contract pays** on Arbitrum One, OP Mainnet, Linea, Unichain and Scroll is in no free list (2027-01-01). For a payment in ether the payer's balance there is read at 15 moments from 16 seconds
   before to 30 minutes after it. Where it rises by 80% to 110% of the payment, the block is found by halving, and the one transaction of it whose events name the address is the receipt. Then
   the rule is the same: one the payer sent itself does not count.

One host more for each of the six, the same key, no cost. The key reads them only where its owner has switched these networks on at Alchemy; where not, the note says
that they could not be read.

## Measured
See [MEASURED.md](../tracing/MEASURED.md#415-the-payers-own-address). The pass line was fixed before four unseen days were read: "likely" 9,224 right and 18 wrong,
"possibly" 1,428 right and 50 wrong. OP Mainnet, read for payments whose bridge number leads there: 377 right and 6 wrong at 95%; no right answer elsewhere turned into a wrong one.
Payments that leave OP Mainnet: 96 right and 1 wrong at 95%.
The six of 2027: 519 right and 3 wrong in the tests they passed; by the jump of the balance, ether alone, 568 right and 5 wrong on Linea, Unichain, Arbitrum One and OP Mainnet.

## Not decided here
- Ether paid by a contract on those chains for a payment in another coin: the balance is not read for it, so it is missed.
- Taking into account what a contract's other payers show: it finds more and makes more mistakes.
- Backward; payments out of the six; payments signed by a helper for a smart account, where the sender is not the payer.
