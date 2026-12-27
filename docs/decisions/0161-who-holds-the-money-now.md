# 0161: The answer says who held or got the money where the trace stood silent

**Status:** Proposed (2026-12-27). Built; the owner is asked before it merges. Adds to [0098](0098-possibly-a-services-payout-chain.md),
[0080](0080-the-answer-in-one-vocabulary.md) and [0152](0152-a-swap-of-several-assets-is-shared-by-worth.md).

## Context
Four places where a trace knew more than it said, or said more than it knew:
- Coins gathered with others' two payments before a possible payout chain went on by several ways, and only the chain's own way was
  marked. An exchange reached four years later on another way stood under "Who to ask for records" without a word.
- A swap that pays another address than the sender's ended "at a contract". Who got the other coin is in the same transaction.
- A swap whose transaction could not be read ended "Sent to a contract", High: a failed read looked like an answer.
- Coins paid straight to an exchange's labelled address and not moved since were "still held where they arrived", without the exchange's name.

## Decision
1. **The hand behind a payout chain is looked for before the run too** (TRACING.md §3.4a): where the payment into the run comes, at the run's own fee
   rate, from one that gathered the coin with those of three addresses or more, every way on from that gathering is behind the note, and
   the address to ask about is the one paid before it. Nothing stops there: it stays an inference, Low.
2. **An end reached a year or more after the traced payment says so** in the answer and beside the service to ask: the coins may have
   changed hands.
3. **Who a swap paid is said beside the end** (TRACING.md §4.3): the one address outside the swap that got at least 90% of the one other asset the
   transaction paid out. A note, one line under the answer's bars and in the short report, each address with a link that
   starts a trace from its payments in "More about this answer". No lead, amount or end changes, and an exchange
   contract is not listed among those to ask for records: it keeps none.
4. **A swap that could not be read is "Not followed: data error"**, with the source's words, and can be tried again.
5. **Money still held at an address a label names an exchange's or a service's is said with that name**, first in the answer and among those to ask. The
   accounting keeps it as still held.
6. **A backward trace has one numbering**, the trace's own steps from the payment asked about, in the Story, the Route table, the results, the
   reports and the workbook.

## Not done
- Ending a trace at an address a court paper says the money was seized at. One address of the built-in labels is of that kind, the answer
  names it first already, and "named in a forfeiture case" is no end elsewhere ([0044](0044-label-sources-and-basis.md)).
- Following the other coin of point 3 by itself: a swap's receiver is often another service, so the person decides.
