# 0162: A payment to a deposit address ends there, however the service spends it

**Status:** Accepted (2026-12-27), approved by the owner; the old build and the new were compared first. One clause of the rule in `wallet_named`, `crates/ct-trace/src/btc.rs`; it extends
ADR-0105 and replaces point 3 of ADR-0140.

## Context
A forward trace never ends at the address it starts from: a person may start at a scammer's address. ADR-0105 made
one exception, a sweep in which three other addresses carry one service's label. It asked for a service's shape as
well, and ADR-0140's rule for ordinary payments left out every payment that spends a start address.

Some exchanges spend their customers' deposits in ordinary payments to a few customers. A trace from such a deposit
address went on into those payments and showed other people's withdrawals as the way the money went. In the case that
showed it, all 33 other addresses spent with the start carry one exchange's label; 32% of the money was still told as
going to three other companies and an unnamed address.

## Decision
1. **The rule.** A payment that spends a start address is asked by ADR-0140's rule too, where at least three
   (`START_WALLET_LABELLED_MIN`) of the other addresses spent with it carry a label the trace stops at and every such
   label names one service. The trace then ends at the address the payment went to: "Likely ‹service›: spent from the
   same wallet", Medium at most, with ADR-0105's sentence on why it ends where it starts.
2. **Every guard of ADR-0140 stays:** two services, a mixer's, a pool's or a followed label on another address, any sign
   of several parties, five equal outputs.
3. **The start's own label neither names nor hinders.** It never counted toward the three. A sanctioned person's deposit
   address is still in the exchange's wallet, and their label is said beside the trace as before. (Corrected 2026-12-28, ADR-0165: the code still asked the start's own
   label to agree, so one company under two spellings, "Huobi (HTX)" and "Huobi", was taken for two and the trace went on.)
4. **A way on.** "Trace onward through this service" starts again at the payment to that address, so it would end there
   again. That button, and nothing else, asks the engine to go on past the end (`past_start` in the settings, kept with
   the trace and in its link); its result says as before that what follows are the service's own payments.
5. **The address's own label is said as what it is:** the same name as the end's, another one, or none.

## Measured
- **Held-out names** (`--example shared_spend_eval -- FILE --shapeless`, 1,974 stored payments of no service's shape):
  an address hidden and named by three or more others, no source on both sides and no label made from shared spends:
  35 of 35 right. Thin: 7 addresses, 34 of the 35 Huobi's. With one other address 28 of 28, with two 16 of 16.
- **Live, by a session that did not write it** (2026-12-28): 17 payments from 70 random blocks to addresses later spent
  with three or more labelled addresses of one service, 12 services named, none of them Huobi. All 17 end wholly at
  that service, at the address paid; 3 did before, and 6 of the other 14 had their largest share somewhere else. They
  were picked by the rule's own condition, so this shows it works cleanly and is no error rate. 13 payments into
  wallets labels link to crime are followed as before; none of them met the condition, so only the tests cover that case.
- **Over the whole ledger** ADR-0140 counted 182,326 payments with two labelled addresses or more, none with two
  services' names; asking for three is stricter.
- **The case above:** 100% ends at the exchange, at the address paid, read with 2 transactions (before: 3 transactions
  and 3 address checks, 68% at that exchange).
- **Sampled payments** (`named_ends`): not one end changes. The gain is for payments made to an exchange's deposit
  address, which the sample hardly holds.
- **The reference implementation** takes the same clause: nine cases, one more mutation, 0 differences.
  Not blind: the same session wrote both.

## Consequences
- A trace from a deposit address says where to ask at its first step and no longer names companies that had no part.
- A person who shares one transaction with three of a service's customers without a sign of it would be put in that
  service's wallet. That is ADR-0140's limit.
