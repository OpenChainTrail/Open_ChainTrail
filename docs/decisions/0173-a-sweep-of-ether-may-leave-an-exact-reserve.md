# 0173: A sweep of ether may leave an exact round reserve

Date: 2026-12-29. Status: accepted (the owner's yes of that day).
Goes on from ADR-0053 and settles the open item "Rule 15 on ether".

## Context

The deposit-address rule (TRACING.md §4.1, §4.5 rule 15) asks that every payment of an address leaves at most 1% of itself behind. For
ether this missed 36 of 37 publicly tagged Binance deposit addresses. The histories show why: the exchange's sweep leaves a round sum
there for later fees, exact to the last wei before the sweep's own fee: 0.002 ETH mostly, also 0.004, 0.014, 0.015, 0.02 and 0.04. The sum paid is
not round. Binance US, Bybit, SwissBorg and XT.com do the same with sums of their own. On a small deposit it is far more than 1%.

## Decision

1. On Ethereum, for ether, where the wallet paid has a label, a payment that leaves more than 1% is still a sweep when it leaves a
   whole multiple of 0.0001 ETH (`SWEEP_RESERVE_STEP`), at most 0.05 ETH (`SWEEP_RESERVE_MOST`), to the wei.
2. At least one payment of the address must have done so with a sum that is not itself round. A person types round sums; nobody works out by hand the
   sum that leaves a round rest.
3. Such an address is at most Medium, and the evidence says how many payments left what.
4. Nothing else moves: a busy wallet without a label, tokens, Tron and the rollups keep the 1% test alone.

## Measured (2026-12-29, live histories, labels on; judged by a separate script on the saved histories)

The app's own deposit check gave the same 34 and 36. An address counts only if all it paid went to one labelled service. "Before" is the rule with the 1% test alone.

| Set | Such addresses | Before | With the reserve |
|---|---|---|---|
| Publicly tagged Binance deposit addresses that paid out | 37 | 0 | 34 |
| Publicly tagged Bitget deposit addresses | 40 | 0 | 0 |
| Payers into 11 large exchanges, drawn after the rule was written, none seen before | 60 | 22 | 36 |
| of these: Binance, Binance US, Bybit | 18 | 3 | 17 |
| Ordinary wallets drawn from random blocks (147 read) | 16 | 5 | 5 |
| Wallets of thieves, attackers and defendants (124 of 130 read) | 11 | 1 | 1 |

The payers are not proved to be deposit addresses, so their row says what the rule names, not how often it is right. No ordinary wallet left an
exact reserve in 5,947 payments. One thief's wallet did in two, but paid wallets without a label, so point 1 kept it out.
The numbers are a study, not a published error rate: the samples stay out of the repository (ADR-0045).

The before-and-after counts of ordinary wallets show a weakness that was there already: 5 of them emptied themselves once into a labelled
service (gambling, a swap service, an exchange) and read as its deposit address. This decision neither adds to them nor cures it.

## Not taken

- **Not counting a payment's own fee as left behind.** It finds the small deposits at Gate.io, MEXC and others (45 instead of 36 of the 60), but it
  also calls 7 more of the ordinary wallets deposit addresses: a person who sends everything to a gambling or swap service leaves the same picture.
- **A higher percentage.** It would accept what anyone may leave.
- **Bitget.** Its sweeps come in runs and leave no exact sum; still open.

## Consequences

A trace of ether that reaches such an address stops there and names the exchange ("Likely Binance (exchange): deposit address", Medium) where it
went one step on before. Saved traces keep their result. The blind reference implements the step on its own, and a mutation of each condition is caught.
No stored result of the short traces, the error rates or the names test changes.
