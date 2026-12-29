# Amounts and confidence, exactly

> **Part of [TRACING.md](../TRACING.md)**, which has the short version. This wording is the one the code follows. How mixed money is shared out, and when an amount or a lead is a fact.

## 5. Allocation in mixed wallets

When traced funds land in a wallet that also holds other money, which outgoing payments
carry the traced funds? Selectable rules:

| Rule | Meaning |
|---|---|
| **FIFO** | First in, first out |
| **LIFO** | Last in, first out |
| **Pro-rata (haircut)** | Each outgoing payment carries a proportional share |
| **Poison** | Every outgoing payment counts as fully tainted (upper bound) |
| **LIBR** | Lowest intermediate balance rule |

The default for automatic tracing is **pro-rata** (no single payment is overstated). On
Bitcoin every rule but pro-rata is planned; on Ethereum and Tron all five are implemented
(`ct_trace::account::allocate`, exact `u128` arithmetic with 256-bit intermediate products;
exact rules in §5.1).
On Bitcoin a transaction's traced amount is shared pro rata over its outputs (forward) or
its inputs (backward): each part is the amount traced into the transaction so far, times the
part's value, divided by the transaction's total, rounded down to the satoshi; a coin traced
in later adds only what it raises each part by. So no part is credited with more than its
coin's value, a transaction whose inputs are all traced passes on exactly its outputs'
values, and the order in which coins reach a transaction does not change what each part gets.
What rounding loses is counted as fees, so amounts can be a few satoshis below a coin's value
when only some of a transaction's inputs are traced.

Exactly, on Bitcoin, for each transaction the trace keeps *T*, the traced amount that has
entered it so far, over all parts and all traced coins (backward: over all its traced outputs
and branches). Let *W* be its total input value (at least 1). Forward the parts are its outputs
that are not OP_RETURN, backward its inputs, each with its value *w*; a part is owed
floor(min(*T*, *W*) × *w* ÷ *W*). When more traced funds enter, *T* grows and each part
receives what it is owed now less what it already received (never less than 0). Only a part
that receives more than 0 is passed on (forward an output's coin and edge; backward an
input's edge and share). The transaction's loss is *T* less everything owed: forward the
fee's share, any OP_RETURN value and rounding, backward only rounding. The report's fee
total is the sum of the losses as they stand: when *T* grows, the fee total takes the change
in the loss, which can also be a decrease. Backward, the traced outputs of a branch enter one
after another in the order they joined it, and an input's share for the branch is the sum of
what they raised it by. Three amounts are not shared this way and give nothing to fees: a
forward CoinJoin's matched change, kept per participant's input with *W* the input's value
and the change as the only part (§3.3); what enters a CoinJoin or a service (the whole rest of
the coin or branch is the lead); and a backward CoinJoin change, passed whole to its input. A
High Tx0's premix outputs are owed their parts as above, and the parts are added into one
lead. A continuation's share is spread over several seed outputs rounded down, with what that
leaves added to the first (§2, exact rules).

**The lower bound on Bitcoin** (`certain`, forward; ADR-0046). However the traced funds are
allocated, the other funds in a transaction (its inputs that are not sure traced funds) can make
up at most their own value of any one output, so at least *the output's value less the other
funds* of it is traced funds whatever the rule. A coin carries its `certain` part: a seed coin
all of its traced amount (none for a continuation, which carries no bound from the earlier
trace); every part it passes on gets its bound as below; merged parts of one coin add their
`certain` parts (at most the coin's amount). Exactly, per transaction, beside *T* the trace
keeps *S*, the `certain` parts of the coins that entered it so far (each coin's at most its
amount). With *W* and the parts as above, *O* = *W* − min(*S*, *W*). A part of value *w* is
bounded by min(*w* − *O* (at least 0), what the part has received so far); when more traced
funds enter, its coin gets the bound now less what the part's coins got as bound before (never
less than 0). Since every part's pro-rata share is at least its bound, the bound never exceeds
the amount. Other amounts take a part of a coin: a part of *a* sats of a coin with amount *A* and
`certain` *C* gets *a* − (*A* − *C*), at least 0. That is the rest that enters a forward
CoinJoin when no change of the coin is matched, a service's or endpoint's lead at the coin, funds
at rest, and branches not followed. Two places pass no bound (`certain` 0), because what follows
rests on more than the chain: a forward CoinJoin's matched change and, when a change is matched,
the rest that enters the mix (matching the change is an inference); and every output of a
Lightning channel close (§6; its balances can include payments made off-chain). A High Tx0's premix lead gets the sum of its premix outputs'
bounds. A lead's `certain` is the sum of its parts', at most its amount. Backward there is no
bound yet: a lead's `certain` is its amount when it is not mixed, else 0. At the end, a lead of
funds at rest or a branch not followed whose claim is the allocation inference
(`allocation.pro_rata`) and whose `certain` equals its amount (above 0) is a fact (Certain),
before the pass for unconfirmed transactions; other leads keep their claim and show
"at least `certain` whatever the rule". This is the usual case after **dust**: a 1,693-sat
input spent with a 74.99998307 BTC ransom leaves every output at least its value less 1,693
sats of ransom, whatever the rule.

The rule used is recorded with every trace. Under Poison, once other funds have been
counted as traced (they arrived while traced funds were held, or were held when traced
funds arrived), every later amount from that address is an upper bound, never a fact.

**Rule-independent lower bound (account chains).** However the rules disagree, a payment
can carry other funds only up to what the address could hold of them when it paid: that is
most if every earlier payment took the traced funds first. So at least *payment − the most
other funds it could have held* of each payment is traced funds under **every** rule
(`ct_trace::account::lower_bounds`; tested against all five rules). The bound is carried
from address to address on the certain parts only (the uncertain part of a traced inflow
counts as other funds), so it holds for the whole path. Backward, the least each source
must have paid into an outflow is found the same way, per source. A swap's output has no
bound (amounts after a swap are allocations, ADR-0012). Leads report it as `certain`:
- `certain` = amount: the amount is an on-chain fact whatever the rule. This is the usual
  case after **dust** from look-alike addresses (address poisoning): the few units cannot
  have replaced the traced funds. Funds at rest and branches not followed are then facts
  (Certain); identifications keep their own claim.
- 0 < `certain` < amount: the amount is an allocation; "at least `certain` of it whatever
  the rule" is shown next to it.
- `certain` = 0: nothing is certain (the other funds could have covered the whole payment).

### 5.1 Exact rules on account chains

All amounts are whole base units; every product is exact (256 bits wide) before it is divided,
and every division rounds down. Sums that would pass 2¹²⁸ − 1 (spam tokens) stop at 2¹²⁸ − 1.
These are all the sums of a trace: here, every rule's balance, holdings and other funds (Poison's
absorbed funds included), lots taken, held totals, shortfalls and end holdings, the lower bound's
*S* and *O*, and the weights' total *W* of Split and Apportion; in §4.5, a joined traced inflow's
or outflow's amount, seed equivalent and `certain` ("Reaching a key again"), an outflow's traced
amount *A* and equivalent *E* (rule 7), what a replay leaves held, its seed equivalent and a
key's part of `over_allocated` (rules 7 and 8), the sums of a hop-limit lead (rules 6 and 10)
and of an ending lead with what was sent on, traced back and held there (rule 9), what the
sources funded of an outflow (rule 10), a swap's sent and received sums (rules 16 and 17), a
bridge exit's traced part (rule 23), the missing amounts placing compares (rules 27 and 28) and a
merged unlisted-source lead's sums (rule 29), the fee and small-branch totals, the
total a report accounts for, and the graph's node and edge totals; and rule 15's balance, which instead makes the key
no deposit address. Placing's signed balance arithmetic (rule 28) stops at ±(2¹²⁷ − 1). Where *W* stopped there, Split's and Apportion's rounded parts are cut, first
to last, so that together they are at most *A* (each part at most what is left of *A* after the
parts before it), and only what is then left is handed out as the remainder. Below 2¹²⁸ nothing
changes.

**Two integer splits.**
- **Split** (dividing an outflow among what is held; backward, also the amount traced back of
  an outflow over what each source put into it): amount *A* over weights *w₁…wₙ* with total
  *W* (*A* ≤ *W*). Each part is *A* × *wᵢ* ÷ *W*, rounded down. The remainder goes to the
  parts in order of weight, largest first (of equal weights the first), each taking as much as
  it can without passing its own weight, until none is left. No part exceeds its weight.
- **Apportion** (sharing an amount over parts that need not add up to it: the seed's shares,
  seed equivalents): each part is *A* × *wᵢ* ÷ *W*, rounded down, and the
  whole remainder goes to the largest weight (of equal weights the first). If every weight is
  0, all of *A* goes to the first part.

**The replay.** A history replay is a list of events in order: inflows, each a traced inflow
(forward: one per matched or added traced inflow, §4.5 rule 5; backward: every incoming
transfer, each its own source) or other funds, and outflows (transfers and fees). Traced
inflows are numbered in key order forward and in history order backward; "first" and "latest"
below refer to that numbering. For each outflow the rule gives its part of each traced inflow
(only parts above 0 count), whether it is **mixed** (it left while the address also held other
funds, so its traced part is the rule's choice), and any **credit** it needed: an outflow
larger than everything held needs the difference as a credit the history lacks, added as
other funds just before it (one shortfall per step forward, §4.5 rule 11). At the end the rule
gives what each traced inflow still holds and whether that is mixed. Backward, a traced
outflow whose route order moves incoming transfers (§4.5, Terms) gets its parts, its mixing and
its bounds from a replay of its own with those transfers moved; every other outflow uses the
shared replay.

- **Pro rata.** Each traced inflow has a holding, the other funds one more. An inflow adds to
  its own. An outflow is mixed if some traced holding and the other funds are both above 0
  (after any credit); it is split (above) over the traced holdings in order, then the other
  funds, and each holding gives its part. The end is mixed if something traced and other funds
  are both held.
- **Poison.** Pro rata, except that other funds become traced on contact: a traced inflow takes
  every other fund held when it arrives into its holding; other funds arriving while any traced
  holding is above 0 join the largest traced holding (of equal ones the latest). Credits stay
  other funds. Once either has happened in a replay, every later outflow made while traced
  funds are held is mixed, and so is the end if traced funds are held. The amounts are upper
  bounds: they can add up to more than the traced funds.
- **FIFO / LIFO.** Every inflow above 0 is a lot, in arrival order: a traced inflow's lot or a
  lot of other funds. A credit is a lot of other funds added as the oldest. An outflow is mixed
  if lots of both kinds are held (after any credit); it takes from the oldest lot (FIFO) or the
  newest (LIFO), lot by lot, each traced lot giving its part. The end is mixed if lots of both
  kinds are left.
- **LIBR.** The balance and each traced inflow's holding. An inflow adds to the balance and to
  its holding. A credit raises the balance to the outflow. An outflow is mixed if the balance
  before it (after any credit) is above everything traced held and that is above 0. The balance
  then falls by the outflow; if what is traced held is now above the balance, the excess
  leaves, split (above) over the traced holdings. The end is mixed if something traced is held
  and the balance is above it.

**The lower bound** (`certain`; ADR-0012). The same events, each inflow counted as **sure** funds
and **other** funds: forward, a traced inflow's sure part is the lower of its `certain` and the
amount replayed for it, the rest of it is other funds, and other inflows are other funds;
backward, for one source, that source's inflow is sure and every other inflow other. Sure
funds *S* and other funds *O* start at 0. An inflow adds to both (bound 0). An outflow of *A*:
if *A* > *S* + *O*, *O* grows by the difference (a credit is other funds); the outflow's bound
is *A* − *O*, at least 0; then it is paid from sure funds first (the lower of *S* and *A*) and
the rest from other funds. The end's bound is the *S* left. So each bound is what must be
traced funds whatever the rule, and every rule's traced part is at least its bound.

## 6. Confidence

| Level | Meaning |
|---|---|
| Certain | On-chain fact |
| High | Deterministic protocol match or multiple strong signals agree |
| Medium | One strong signal, or several weak ones agree |
| Low | Weak or single weak signal; shown but never followed automatically |

A path's confidence is the **lowest** confidence of any hop on it.

**The stop level** (the trace's stop confidence: a label, shape or busy wallet ends a branch
only at or above it) is Medium wherever this text says "Medium by default". The app and the
command line always trace with Medium: neither offers a way to set another level. The field
exists in the trace settings (`stop_confidence`) so that the blind reference tests (ADR-0035
A.8) can try the rules at other levels; the rules for other levels are written down for them.

**Amounts after mixing are allocations, not facts.** On Bitcoin (account chains below), a
lead's amount is an on-chain fact only if the traced funds were never mixed with other funds on
the way (forward: every input of each transaction was a coin wholly made of traced funds that
were never mixed — a coin only partly traced, or a share after mixing, counts as other funds;
backward: every output with value was traced; fees are not other funds). A trace continued with
only part of an output starts as an allocation. After mixing, amounts are pro-rata shares: the
lead records the transaction where the funds were first mixed (`mixed_in`), shows "pro-rata
share", and a lead that would be a fact (funds at rest, not followed) becomes an inference
about the amount (Medium) whose evidence names that transaction. Forward, each lead also states
its `certain` part, the amount that is traced funds whatever the allocation (§5, "The lower
bound on Bitcoin"): shown as "at least …", a fact; when it is the whole amount, funds at rest
and branches not followed are facts again. Identifications (labels,
service and CoinJoin detection) keep their own confidence; the amount basis is shown next to
them.

**Account chains** (§4, exact rules §4.5). Every flow, small branch and lead records a mixing
point (`mixed_in`), the transaction the trace names for where its funds were mixed with other
funds, or nothing. An amount is an allocation under the rule (§5) when it has a mixing point
and not all of it is traced funds whatever the rule (`certain` below the amount); otherwise it
is a fact. An amount above its `certain` part always has a mixing point (the rules below make
sure of it), so above 0 an amount is a fact exactly when all of it is `certain`, mixed or not
(mixed only with dust, §5: the mixing point is still shown). An amount of 0 (seed equivalent
only) is a fact when it has no mixing point. The mixing point:
- **A payment** (forward): the mixing point of the first traced inflow in it (key order) that
  has one; else, if the payment is mixed under the rule (§5.1) or its sure part is below its
  traced amount (§4.5 rule 7), the payment's own transaction: the funds it carries were mixed
  by then, at the address that made it.
- **A source part** (backward): the traced outflow's mixing point; else, if that outflow is
  mixed under the rule, was paid from more than one source, or this part's `certain` is below
  its amount, the outflow's own transaction: mixed by then, at the address that made it.
- **A swap** (§4.5 rules 16 and 17): forward, the payment into the swap, the transfers it paid
  back and the traced inflows they become take the payment's mixing point (above) or, if it has
  none, the swap's transaction, so they always have one; backward, the transfers given for the
  swap and the traced outflows they become take the swapped traced outflow's mixing point or, if
  it has none, the swap's transaction. Their `certain` is 0 (a swap's output has no bound, §5),
  except the forward payment's own (§4.5 rule 7's *dC*): its amount stays a fact when all of it
  is `certain`, with the swap's mixing point shown.
- **Funds at rest:** the mixing point of the first held traced inflow (key order) that has one;
  else, if any outflow of the replay or the end is mixed under the rule, or the `certain` held is
  below the amount held, the transaction of the held traced inflow with the fewest hops at that
  step (of equal ones the first in key order; the first traced inflow below the hop limit, in
  key order, if none is held), which on the step that made the lead is the one whose route it
  took (§4.5 rule 8). The funds were mixed **in or after** that transaction (the replay does
  not name the moment).
- **Hop-limit and ending leads:** the first mixing point among their traced inflows (backward:
  traced outflows).
- A traced inflow or outflow keeps the first mixing point it gets, and so does a lead: a lead
  updated later that had none takes the new one, and if it was a fact (funds at rest, not
  followed) it becomes an allocation.

Claims: funds at rest and leads not followed (hop limit, budget, data error) are facts
(Certain) without a mixing point, else inferences about the amount (`allocation.<rule>`,
Medium); at the end, those whose amount is above 0 and all `certain` are facts again
(Certain), the mixing point still shown. The evidence of such an inference names the mixing point
without saying when the mixing happened (that depends on the kind of mixing point, above):
funds at rest, whether the step that made the lead or a later step gave it its mixing point,
"the traced funds were mixed with other funds (mixing point: transaction *m*); the amount
still held is their share under the *rule* rule", every other lead "the traced
funds were mixed with other funds (mixing point: transaction *m*); amounts are their share
under the *rule* rule" (*rule* as in `allocation.<rule>`). "Likely service (busy
wallet)" is an inference (Medium, `service.busy_wallet`) whatever the mixing. "Destroyed" and
"Newly issued" are facts about the burn or the issue; their amount is still an allocation by
the rule above, and the mixing point is shown next to them. "Credited without a transfer" is
an inference (Medium, `account.unexplained_credit`) with `certain` 0. Flows and small branches
carry no claim of their own: their amount is a fact or an allocation by the rule above.

**Exactly, on Bitcoin.** Every hop of a Bitcoin route is an on-chain fact under pro rata (each
output gets its share whatever change detection says; the change guess only names an edge
and decides peel steps), so a lead's confidence is its own claim's, lowered only by mixing
and by an unconfirmed route (§2, exact rules).
- Forward, a coin counts as wholly traced funds never mixed when it is a seed output of a
  trace that does not start mixed, or any output of a transaction that a part went through as
  an ordinary transaction (§2, exact rules, step 11) without mixing. This is decided as the
  trace goes, from what it has followed so far: an input whose own transaction no part has
  gone through yet counts as other funds at that moment, so the order of work matters. A part
  going through an ordinary transaction is mixed there unless it came unmixed and every input
  of the transaction is such a coin; a channel close (§3.3) always mixes. A part keeps the
  first mixing on its way (`mixed_in`: where it happened).
- Backward, a branch going back through an ordinary transaction is mixed there unless it came
  unmixed and every output of the transaction that is not an OP_RETURN and holds more than
  0 sats is among the branch's traced outputs as it is taken from the queue (a whole
  transaction traced back counts as all traced); a channel close always mixes.
- Neither a CoinJoin nor a service mixes what reaches it: their leads take the coin's or the
  branch's mixing. A CoinJoin's matched change is mixed in the CoinJoin, in both directions,
  since identifying it is an inference. A High Tx0's lead is mixed as an ordinary transaction
  would be there.
- A lead is mixed if its first part was, or becomes mixed when a later part is (§2, one lead
  per kind and place). When mixed, a fact (funds at rest, not followed, newly mined) becomes
  an inference about the amount ("allocation.pro_rata"), Medium, whose evidence names the
  transaction; an inference keeps its level and adds that evidence; a label's claim is
  unchanged. Edges and small branches carry their own mixing.
- The levels, then: funds at rest, not followed and newly mined are facts (Certain) unless
  mixed (Medium); funds at rest in an unconfirmed coin are Medium; a busy wallet is Medium or
  High (§3.3a); a service by shape has its shape's level; a mining pool payout High or Medium
  (§3.3); a CoinJoin its kind's level; a High Tx0 High. A lead reached through an unconfirmed
  transaction is at most Medium.

**Continuing a trace.** A continuation follows only the share the earlier trace carried
(`seed_share`), keeps its earlier mixing (`mixed_in`) and records the earlier trace's seed
(`continued_from`) so exports can be followed back to it; the record does not change what
is traced. Continuing from an address on the way uses the largest transfer into it
(forward) or out of it (backward); the UI says when other transfers would be separate traces.
