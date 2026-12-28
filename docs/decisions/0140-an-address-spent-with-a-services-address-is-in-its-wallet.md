# 0140: An address spent together with a named service's address is in that service's wallet

**Status:** Accepted (2026-12-25, by the owner). One rule, removed by
deleting `wallet_named` in `crates/ct-trace/src/btc.rs`.

## Context
Addresses spent together belong to one wallet (TRACING.md 3.1). A forward Bitcoin trace uses that to name
an end only where the payment has a service's shape: a sweep of many addresses or a payout to many
(`label.same_wallet`, ADR-0105). A payment that spends three addresses of an exchange, two of them labelled,
has neither shape, so the trace follows the exchange's own money on. ADR-0135 builds in a short list of each
service's wallet, picked so that every shared spend the wallet made holds a listed address: made to be read
by a rule like this one.

ADR-0139 since ends a trace at an ordinary payment that also pays back to a labelled or busy address it spends
from. A service that sends its change to a new address, as most do, is still passed.

## Decision
1. **The rule.** Forward, when the payment that spends a traced coin has no service's shape, and another
   address spent in it carries a label the trace stops at, the trace ends at the coin's address:
   "Likely ‹service›: spent from the same wallet" (`label.same_wallet`), at the label's level and Medium
   at most.
2. **What names nothing.** Labels of two services among the other addresses, or, on any address spent, the
   coin's own too, a perpetrator's or sanctioned person's label. A payment several parties may
   have built: a CoinJoin, or any payment TRACING.md 3.5 (`joint`) flags. Five or more outputs of one value
   (`SAME_WALLET_EQUAL_OUTPUTS`). A mixer's label, or a mining pool's: their lists hold other people's
   addresses (4,257 of 189,868 payments mix two pools'). A sanctions list's label: it can be the listed
   company's account at another one (SUEX's at Binance).
3. **The start is as before** (since ADR-0162 it is asked too, with ADR-0105's three labelled addresses). A payment that spends an address the person traces from is never read this way; ADR-0105's three
   labelled addresses and a service's shape stay its rule.
4. **A sweep or a payout is named as before**, from its inputs first and its destination only then.
5. **After ADR-0139.** Its rule is asked first; this one only where it stops nothing.
6. **Backward traces are unchanged.**

## Measured
- **Two names in one payment.** Over every shared payment of the ledger to 2026-12-22 that points 1 and 2 let
  through and in which two or more addresses carry a label that does not itself rest on shared payments:
  182,326 payments of 28 services, none with two services' names. OKX makes 69% of them and BitMEX 14%, so it
  says less about the others. It does not count a payment whose second party has no label.
- **One labelled address alone**, which the count above cannot see (`--example shared_spend_eval`, on 8,841
  payments read for ADR-0139): one labelled address hidden and named by the others, no source on both sides
  and no label made from shared spends. Named by a single other address, 40 of 40 right; by two or more, 51 of
  51. Only Binance, OKX and Huobi have two such sources, 29 addresses at most, so it is thin.
- **Sampled payments** (`named_ends`, no error rate): 46 of 66 end at a named service with the rule and
  without it. In one half of the Bitcoin set the amount named from the same wallet goes from 13.04% to
  13.85%; in the other nothing changes. The gain there is small because the ends still without a name are
  wallets nobody has named: none of the seven listed is in a group the ledger study has a name for. More
  names, not more reach, is what those need.

- **The independent reference** (`reference_btc`) takes the rule too, with cases at each limit and a mutation
  for each. Written by the same session as the engine's part, so not blind: it shows that text and engine agree.
  Writing it settled three things in the engine: a perpetrator's label on the coin's own address counts, any
  mixer's, pool's or listed label among the inputs names nothing, and Medium below the stop level stops nothing.

## Consequences
- A wrong label reaches the addresses spent with it. The guards are point 2, Medium at most, and the
  evidence, which quotes the labelled address with its source.
- A PayJoin whose receiver is a labelled service shows none of the signs: the payer's address is then put
  into the wallet that was in fact paid. ADR-0139 has the same limit.
- Traces with labels off, and so the short-trace sets, their stored reports and the blind reference
  implementation, are unchanged.

## Not adopted
- Asking for two or more labelled addresses: the short lists put one into most payments.
- Reading a busy wallet's payments for a labelled address spent with it: more requests, and none of the
  seven sampled ends would gain a name.
