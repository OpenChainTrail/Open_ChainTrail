# 0175: Each transfer, and each bridge record, is matched once

**Status:** Proposed (2026-12-28); changes what a trace can say, so it waits for the owner

## Context
An outside reading of the code named two places where one thing on the chain could be taken for two. Both were
reproduced by failing tests first. The rules in `docs/tracing/EXACT_RULES_ACCOUNTS.md` said the same as the code, so the
independent reference implementation agreed with the engine and could not find them.

1. **Two payments to one address in one Tron transaction.** The transaction look-up numbers a transaction's event logs,
   an address's history its own transfers, so the same payment has two numbers. Backward, a payment not found by its
   number was taken to be the first payment of the transaction to that recipient, whatever its amount: payments of 30 and
   70 were traced back as 30 and 30, to the wrong sender. An equal number was trusted too, though it can be another
   payment's. Forward had the second fault: a payment could be missed in the recipient's history and added to it again.
2. **One bridge record for two transfers.** A record that names its depositor was matched to every transfer of its amount
   by that depositor. With two such transfers and one record, both were "recorded", and both got the same arrival on the
   other chain.

## Decision
1. Two sightings are one transfer only if their amounts agree too. A payment is found in a history by its number and
   amount, else by its transaction, other side and amount, and each history entry is found once, in both directions.
   A payment the history does not hold at its amount is said to be missing, never replaced by another.
2. Payments alike in all of this (same sides, same amount, one transaction) cannot be told apart. They are still two, each
   with an entry of its own. Which source paid which is then the allocation rule's choice, said as such: nothing in the
   transaction shows it.
3. Where a depositor made more transfers of an amount into a bridge in a transaction than the bridge's records name, no
   record is chosen, and the exit says why. As many records as transfers stay recorded; no arrival is read for records
   alike, as before.

## Consequences
- Every stored recording gives the same report as before. The case needs two payments between the same two addresses in
  one transaction: batch payouts and contracts do that, ordinary wallets do not.
- A saved trace that had such a case reads differently when made again by "Verify facts" or traced again.
- The reference implementation follows the new text (its D10 and D11), with fixed cases and a mutation for each.
