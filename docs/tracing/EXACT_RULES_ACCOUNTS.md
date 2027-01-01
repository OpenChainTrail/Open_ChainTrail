# An account trace, rule by rule (Ethereum, its rollups and Tron)

> **This page is part of [TRACING.md](../TRACING.md)**, kept in a file of its own only for its length. Where the
> code, the tests or the decision records say "TRACING.md", they mean these rules too, and a section number (§) that
> is not on this page is a section of TRACING.md, whose section links to the page with its exact wording.

## 4.5 Exact rules for reproducing an account trace

These rules give an account trace's report exactly, so that it can be recomputed from the data
it read without the engine's code (ADR-0035 A.8). They cover Ethereum, Tron, Arbitrum One, OP
Mainnet and Base traces, with labels off or on, and with address checks off (the sampled
short-trace sets' settings, ADR-0035 A.3: labels off) or on (the account scenario sets, ADR-0035
A.14: labels and address checks on, as in the app; arrivals, rule 25, are not in them). With address checks on they also cover what the
checks decide: contracts, smart-contract wallets, busy addresses by their activity counts,
deposit addresses with gas funding (§4.1), and swaps, wrapping and unwrapping ether included
(§4.3), forward and backward (rules 13 to 18; with address checks off no address has facts for
them, so no swap is recognised and none of rules 13 to 17 ends a key). With labels on they cover
labelled endpoints,
addresses followed through and the labels seen (rules 19 to 22), and forward the bridge exits
with the records matched to them (rules 23 and 24, §4.4); not the arrivals, which are read after
the trace (rule 25). On the rollups they cover the deposits brought from Ethereum and ether a
source does not list, placed by the address's balance (rules 26 to 29, ADR-0026, §8). A
reference implementation should refuse, not guess, a trace outside them: a trace stopped by its
user; a trace with labels on whose recording was made before labels were kept (it has no
`labels`, rule 19); and a trace whose recording lacks a read these rules make (a history page, a
transaction lookup, a bridge exit's transaction, an address's facts, the first page of a native
history for gas funding, a balance at a block, a label lookup): failed reads are not recorded,
so with every read present the reference may take it that no read failed; and a trace whose native history states TRX moved through a Tron Bancor exchange (ADR-0039, §8). The allocation rules'
arithmetic is §5.1; which amounts are facts is §6.

**Terms.**
- A **key** is an address and an asset (the asset's token contract; none for the native coin).
  Work, histories, traced inflows and outflows, pending amounts and leads are per key. A trace
  without swaps has one asset, so a key is then in effect an address; after a swap (rules 16 and
  17) an address can have a key in each asset it swapped into or gave. A key's **asset** (its
  symbol and decimals, as the report shows them on its leads, flows and small branches) is set
  when the key is first reached and never changes: a seed key (forward the seed address's,
  backward each seed sender's) takes the asset of the first seed transfer as the lookup names it;
  a key reached by a payment (rule 7) or a source (rule 10) takes the asset of the key that paid
  it (forward) or was paid by it (backward), not the history row's name, so one token keeps one
  name along a route; a key reached through a swap takes the asset of the received transfer
  (forward, rule 16) or of the given transfer (backward, rule 17) as the lookup names it. Two
  names of one token contract are the same asset (below). An address's facts (rule 13) are per
  address, read once and used by all its keys.
- The **seed address** is the address the seed transfers pay; forward its keys (in every asset)
  are exempt where the rules say so.
- A movement's **position** is its block, the position of its transaction in the block, and its
  place in the transaction: a transfer's place is its index plus 1, a fee's place is 0 (so a
  transaction's fee comes before its transfers).
- Forward, a **traced inflow** of a key is a transfer into the address that carries traced
  funds; backward, a **traced outflow** is a transfer out of the address whose funding is traced
  back. Each has a position, a transaction, the address on its other side (forward its sender,
  backward its recipient), a time, an amount, a seed equivalent, a `certain` part, a hop count,
  a path (the transactions from the seed to it, none repeated in a row), a mixing point (a
  transaction, or none; §6), its transfer's own amount, and whether the transaction lookup
  numbered it (the seed transfers, forward the transfers a swap paid the address, backward the
  transfers the recipient of a swap gave: rules 16 and 17) or a history did (all others). Its
  **route** is its hop count, path, transaction, other side and time; a lead that takes one's
  route takes all five (except an ended key's lead, whose time is set apart: rule 9).
  It never carries more than its transfer: when made, its amount is cut to the transfer's
  amount and its `certain` part to its amount (this changes nothing unless the same funds
  reached it twice, below).
- Two sightings are the **same transfer** when their transaction, block, index, other side and
  transfer amount agree (the transaction's position in the block is not compared), or when one was
  numbered by the lookup and the other by a history and all of these but the index agree (§4,
  "Same transfer, two sources"). Sightings of different amounts are never one transfer.
- Two transfers are in the **same asset** when their token contracts agree (none for the native
  coin); symbol and decimals are not compared.
- The transaction **lookup** of a transaction lists its transfers in a fixed order, the order the
  rules below take them in ("lookup order"; on Ethereum: ether first, the transaction's own value
  then internal transfers, then token transfers and WETH moves by log index). A transfer's
  position from the lookup is its block, the transaction's position in its block as the lookup
  gives it, and its index plus 1.
- **Key order:** a key's traced inflows are kept in the order they first reached it.
  **Target order:** a key's traced outflows are kept ordered by block, then the position of the
  transaction in the block, then place, then transaction hash (as text), then the recipient's
  address (as text), each under the position it was first reached with: a seed transfer's and a
  swap's given transfer's (rule 17) come from the transaction lookup (on Ethereum, with the
  transaction's real position in its block), any other from the recipient's history (on Ethereum token and WETH histories, transaction
  position 0). So in the seed's block, on Ethereum tokens, outflows reached from histories come
  before the seed transfers unless the seed transaction is the first in its block.
- **Reaching a key again.** Forward, a traced inflow that reaches a key joins the first one the
  key already has (key order) that is the same transfer by transaction, block, index, other
  side and amount; failing that, the first that is the same transfer by the lookup-and-history test. Joined,
  their amounts add up to at most the transfer's amount, their `certain` parts to at most the
  joined amount, and their seed equivalents in full; it takes the new route (hop and path) only
  if that has strictly fewer hops (on equal hops the first stays); it takes the new mixing point
  only if it had none; it keeps its first position, other side, time, transfer amount and
  numbering. Backward the same holds for traced outflows (first in target order). The amount
  is cut when the seed transaction pays the same funds to the seed address twice (1 pays 2, 2
  pays 3 and 3 pays 2 back, all in the seed transaction): the seed counts them twice, and the
  transfer reached again keeps its own amount with both routes' seed equivalent.
- **Route order.** A traced inflow's path lists the transactions its funds went through, in
  order, so they reached the address after all of them. In a forward replay (rule 5) the traced
  part of an inflow is therefore placed right after the last of the address's own movements
  (in history order) that belongs to a transaction on its path other than the one it arrived by,
  when that movement comes later than the inflow's own place; the rest of its transfer, if any,
  stays where it was, and inflows moved after the same movement keep their order. Backward
  (rule 10), for each traced outflow, the address's incoming transfers that come before it and
  belong to a transaction on its path other than its own are moved right after it, keeping
  their order, for that outflow's replay only. On Ethereum, whose histories are in exact chain
  order, this never moves anything. On Tron, where a block's incoming transfers come first, it
  stops traced funds from paying for a transaction they already went through.

**1. The seed.** The seed transaction must be confirmed (in a block; as of a block, at or below
that block) and must have succeeded. A transaction in no block is refused also without an as-of
block: it has moved nothing yet and can still be replaced or dropped, and its transfers have no
position and no block time to trace from (the data sources report such a transaction as not
succeeded, with nothing moved). The **seed transfers** are the transaction lookup's transfers
of the asset to the seed address whose sender is another address, in the order the lookup
lists them; with none the trace is refused. The **traced amount** is their sum, or, continuing an
earlier trace, the share to follow (more than 0 and at most the sum). The **minimum branch** is
the one given (at most the traced amount, raised to 1 if 0), else the traced amount ÷ 1,000
rounded down, at least 1 base unit. Each seed transfer's share is the traced amount apportioned
over the transfers' amounts (§5.1; with the whole sum traced, each share is its transfer's
amount). A transfer whose share is 0 is left out. Each other one is traced on its own: forward
a traced inflow of the seed address (other side: its sender), backward a traced outflow of its
sender (other side: the seed address), with the lookup's position, time = the seed block's
time, amount = seed equivalent = its share, `certain` = its share (0 when continuing funds
already mixed, whose mixing point it then carries), hop 0, path [the seed transaction], its
transfer's amount, numbered by the lookup. The report's seed sender is the first
seed transfer's sender; its transfer amount is the sum.

**1a. Several starts** (ADR-0095). A trace can start from what several transactions paid, each to
an address of its own or to the same one, in one asset: the first start and up to 199 more, each
a transaction and a recipient; a transaction and recipient named twice are refused. The starts'
transactions are read in the order given (a transaction named by two starts once), each held to
rule 1; each start's seed transfers are the lookup's transfers of the asset to its recipient
from another address, in lookup order, and a start with none is refused. Each start has its own
**traced part**: the sum of its seed transfers (refused if it cannot be added up), or,
continuing an earlier trace, its share to follow (more than 0 and at most that sum), and with
it the mixing point it carries, if any. The first start's share and mixing point are the
settings' (`seed_share`, `mixed_in`, as in rule 1); each other start names its own. A start's
traced part is apportioned over its own seed transfers (§5.1), and each transfer with a share
above 0 is traced on its own as in rule 1, with its own transaction's block time, `certain` =
its share (0 when its start carries a mixing point, which it then carries too). The seed
transfers of the trace are those of all starts, in the order of the starts; the traced amount
is the sum of the starts' traced parts (refused if it cannot be added up), and the default
minimum branch is taken from it. Unless `max-addresses` is set, it is 60 and
`ADDRESSES_PER_FURTHER_START` (15) more for each different recipient after the first (ADR-0178);
the app takes no more than 2,000. Forward, every start's recipient is a **seed address** (exempt
wherever the rules exempt the seed address); backward, as from one start, no address is. The
keys' asset is the first seed transfer's. The report's `seed` is "*N* starts: " then each start
as "*transaction* → *recipient*", joined by "; ", then " (*symbol*)"; its seed transaction,
sender, recipient and time are the first start's, its transfer amount the sum of all starts'
seed transfers, and `starts` lists every start in order (transaction, the sender of its first
seed transfer, recipient, block time, the sum of its seed transfers, its traced part). A trace
from one start has no `starts`.

A traced part that reaches a transfer that is itself a seed transfer (forward a traced inflow,
backward a traced outflow, that is the same transfer as a seed transfer's by either test of
"Reaching a key again") is, in a trace from several starts, **counted once**. The seed transfer
has **room**: its transfer's amount less the amount it already carries (0 when its start traces
it whole, which is every start that is not a continuation). Of the part, an amount up to the
room joins the seed transfer as a transfer reached again does ("Reaching a key again"); what is
beyond the room is funds the start already traces from where it starts, so it ends here and is
never followed twice. When the part's amount is at most the room, all of it joins. When the
room is 0, or the part has no amount (whatever the room), all of it ends here. Otherwise the part is split: the
joining piece has amount = the room, and seed equivalent and `certain` part = the part's ×
room ÷ the part's amount, rounded down; the piece that ends here has the rest of each. The
piece that ends here adds nothing to the key's pending amount and goes into a lead of kind
`unexplored` with stop `at_start`, titled "Not followed twice: this is a start of the trace,
followed from there", at the key's address and in its asset, one per seed transfer: the first
piece gives its amount, seed equivalent, `certain` part, route (hops, path, transaction, other
side), time and mixing point; a later piece adds its amount (the sum at most the transfer's
amount), its seed equivalent in full and its `certain` part (at most the amount), moves the
time to the earlier of the two, takes the new route only with strictly fewer hops, and its
mixing point as a lead that takes more funds does (rule 9). Its claim is a not-followed lead's
(§6). The flow that paid the part is recorded as any other, whole. So the accounting of rule 12
holds unchanged, and the sum of the `at_start` leads is exactly what the starts count twice. In
a trace from one start nothing changes: a transfer reached again joins as above.

**2. Reading a history.** An address's history of the asset lists every transfer in or out of
it and, for the native coin, every fee it paid. It is read oldest first, page by page. Left out:
movements after the as-of block, transfers from the address to itself, transfers that do not
touch it, and fees of 0. A page that holds a movement after the as-of block is the last one
read; a page cursor given twice is a data error. When, after a page, the movements kept so far
are more than the history limit, the address is **busy** and nothing more is read (so an
address is busy exactly when it has more movements up to the as-of block than the limit). Each
history read, busy or failing ones included, counts toward `max-addresses` and the report's
histories. A token history is taken as busy without reading a page where the recording holds
a source's word for it (`long_histories`, ADR-0118): the trace had no as-of block, the address's
facts had been read and count more than the limit plus 100 token transfers
(`SELF_TRANSFER_ROOM`, or say "at least"), and in one request the source listed a transfer
of the token after that many newest ones. The 100 leave room for transfers to itself. A source
that lists none, fails or cannot say leaves the rule above as it stands. Order:
- **Ethereum:** by block, then the transaction's position in the block, then place, then
  transaction hash. Native histories give each transaction's position; token and WETH histories
  give position 0 and number transfers by the block-wide log index, so this is exact chain
  order. (Synthetic test data that gives position 0 with indexes counted per transaction
  interleaves the transactions of one block by index, then hash: the rule is applied as stated.)
- **Tron:** by block; within a block incoming transfers first, then fees, then outgoing
  transfers; within each kind by transaction hash, then place.
- A native history's pages can also list unlisted ether (rule 27); it is not a movement and does
  not count toward the history limit.
- Movements equal in all of this keep the order the source listed them in (pages in order;
  within a page transfers before fees).

**3. Order of work and budget.** Each key has a **pending** amount. Every time traced funds
reach it (a traced inflow forward, a traced outflow backward, the seed transfers and a swap's
transfers included, each on its own), their seed equivalent, at least 1, is added. Keys are
kept in the order they were first reached. The next key worked on is the one with the most
pending; of equal ones, the one first reached latest. Its pending is set to 0 and one **work step** is taken (rule 4 forward, rule 10
backward). The trace ends when nothing is pending. Budgets: at most `max-addresses` × 8 work
steps; a key taken after the last of them ends "Not followed: budget used up" (rule 9) without
a step (one that had already ended keeps its lead, recomputed). A key whose history would be
read after `max-addresses` histories were read ends the same way. Either sets
`budget_exhausted`: every key taken after the last step sets it, one that had already ended and a swap
key too, since what reached it last was not worked through. Every key reads its own history: a swap into another asset reads the
address's history of that asset, which counts toward `max-addresses` and the report's histories
like any other.

**4. A work step forward**, in this order:
1. A key that has ended: its lead is recomputed (rule 9) and the step ends.
2. At the key's first step only: the zero address (Ethereum `0x000…000`, Tron's
   `T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb`) ends as "Destroyed: *symbol* sent to the zero address
   (burned)". It is checked before anything else, also at the hop limit and for the seed
   address.
2a. At the key's first step only, also when its traced inflows are all at the hop limit: its
   label (rule 20, with labels on), then the address checks of rule 14 (the seed address is
   exempt from the busy test, and from ending at its label unless it is a contract). A key they
   end does not go on.
3. If every traced inflow of the key has reached the hop limit (hop ≥ `max-hops`), its hop-limit
   lead is updated (rule 6) and the step ends: no history is read.
4. Its history is read (once; later steps use it again). A data error ends the key "Not
   followed: data error (…)". A busy seed address, or a busy address followed through by its
   label (rule 20), ends "Not followed: data error (the address has more than N movements of
   *symbol*; raise the history limit)": it is followed whatever its activity, but cannot be
   replayed. Any other busy address ends "Likely service (busy wallet)" (rule 9).
   **4c. A history read in part.** Before it ends so, a key of a token (never of the native coin)
   whose address is a seed address or is followed through may still go on. Its **part** is the
   movements read (rule 2, the page that went past the limit included) less those of the last
   block among them, which may go on on the next page. The part takes the place of the history
   from here on, at this step and later ones, and at every step that reaches this point it is
   replayed (rules 5 and 7) if (a) every traced inflow below the hop limit is in an earlier block
   than that last one, and (b) what the traced inflows still hold where the part ends is nothing
   (no amount and no seed equivalent), or has a seed equivalent below the minimum branch. Then
   nothing left out can change where the funds went before it, and all the payments after it
   together carry less than one branch the trace leaves out anyway. No deposit check (4a) is made
   of a part. What is still held is not a lead: its seed equivalent is added to below-threshold
   (each step's takes the place of the step's before), without an entry among the small branches,
   and the report names the key in `read_in_part` with the number of movements in the part, the
   time of the last and that equivalent. If (a) or (b) does not hold, the key ends as step 4 says,
   with no replay at this step (what earlier steps sent on stays sent, rule 9; what they added to
   below-threshold here is taken back). When such a key's facts count at most 5 times the limit in
   token transfers and do not say "at least" (`IN_PART_LIMITS`), rule 2's word of a source is
   asked only of the transfers in blocks before the latest traced inflow below the hop limit
   (`before` in the recording): with it, (a) cannot hold and the key ends as step 4 says without a
   page read; without it, or where that inflow has no time, its pages are read.
4a. If the key's address is not the seed address: the deposit check (rule 15), at every step that
   reaches this point (its outcome is the same at each). A deposit address ends there.
4b. A native-coin key whose history lists unlisted ether: it is placed (rules 27 and 28) at every
   step that reaches this point; a placement that fails ends the key (rule 28).
5. The history is replayed (rules 5, 7, 8) and the hop-limit lead updated (rule 6).

**5. Matching traced inflows to the history (forward).** Traced inflows at the hop limit are
left out of the replay: their transfers count as other funds there. The others, in key order,
are each matched to the first incoming transfer of the history (in history order), not matched
yet, with the same transaction, block, index, sender and transfer amount; then each one still
unmatched, again in key order, to the first incoming transfer (in history order) of the same
transaction from the same sender, of its transfer's amount, that no other traced inflow matched. The
replay then takes the history in order: an incoming transfer is its traced inflow, if one
matched it, for at most the transfer's amount, followed by the rest of the transfer, if any, as
other funds; an outgoing transfer or a fee is an outflow. A traced inflow that matched nothing
(its source should list it) is added for its whole amount at its own position, sorted in as an
incoming transfer of its own transaction after the movements that order the same. Last, route
order (Terms) moves the traced part of an inflow right after the last movement of an earlier
transaction of its route, where that is later. Each piece of other unlisted ether that the step's
placement gave (rule 28) is an incoming transfer of other funds after every movement of its last
block (rule 29); and at a key whose history lists unlisted ether, a traced inflow missing from
the history (rule 27) is a whole transfer that arrived unlisted, so the rest of that transfer
beyond the traced amount is an incoming transfer of other funds at the inflow's own position,
right after it (it is not moved by route order). The inflow's whole seed equivalent is shared
over where it went (rule 7), also when it is more than its amount.

**6. Hop limit (forward).** Traced inflows that reached a key `max-hops` transfers after the seed
are not followed. A key keeps one lead "Not followed: hop limit reached" holding exactly its
traced inflows at the limit (the sums of their amounts, seed equivalents and `certain` parts),
updated at every work step at the key that does not end it; it can drop to nothing when a
shorter route reached one of them (a lead of nothing is dropped at the end). It is made at the
first work step at the key that finds any (rule 4 step 3 or 5), after that step's funds-at-rest
lead. When it is made and at every update, its route (hop count, path, transaction, other side
and time) is that of the one with the fewest hops among the inflows it holds then (of equal ones
the first in key order), so that it never names a transfer whose funds were followed: when that
inflow leaves the hop limit, the lead takes the route of one it still holds, and a lead that
holds none keeps the route it had. Its mixing point is the first one's among them that has one;
it keeps the first mixing point it gets, also when the inflow that gave it leaves the lead (the
amount stays an allocation; later ones: §6).

**7. Following payments.** Each work step replays the whole history afresh with all the traced
inflows below the hop limit (§5.1). Each traced inflow's seed equivalent is apportioned (§5.1)
over its parts: the outflows it has a part in, in replay order, then what it still holds at the
end (possibly 0). Then for each outflow carrying traced funds, in replay order (an outflow
carrying none this time is passed over, whatever an earlier step sent on it):
- Its traced amount *A* is the sum of its parts; its seed equivalent *E* is the sum of those
  traced inflows' equivalent parts at it. An outflow is known across steps by its position,
  transaction and recipient (none for a fee); what earlier steps sent on it is *SA* (amount),
  *SE* (equivalent) and *SC* (certain), 0 at first.
- The **increase** is *dA* = *A* − *SA* and *dE* = *E* − *SE*, each at least 0; if both are 0,
  nothing more happens. Its sure part is the lower of *A* and the outflow's bound (§5.1), and
  *dC* = (sure − *SC*, at least 0), at most *dA*. Then *SA* becomes the larger of *SA* and *A*,
  *SE* the larger of *SE* and *E*, and *SC* grows by *dC*.
- The traced inflow with the largest part in it (of equal ones the latest in key order) gives
  it its hop, plus 1, and its path, plus this transaction unless that is already last. Its
  **mixing point**: §6.
- A **fee**: *dE* is added to fees, whatever its size. Nothing else.
- An **outgoing transfer** whose *dE* is below the minimum branch is a small branch (its
  transaction, this address, the recipient, the key's asset, *dA*, *dE*, hop, mixing point),
  and *dE* is added
  to below-threshold. Each step's increase is judged on its own: there is no adding of small
  amounts to an endpoint. Otherwise, if it is a swap (rule 16; this reads the recipient's
  facts, rule 13), it is followed as one. Else it is a flow (role payment: the transfer's
  transaction, time and amount, the key's asset, *dA*, *dE*, *dC*; no note, no swap) and a
  traced inflow of the
  recipient's key with *dA*, *dE*, *dC*, that route and mixing point, at the position this
  history gives the transfer, other side this address, numbered by a history.

After the outflows, the key's part of `over_allocated` is set (it replaces the key's earlier
part; `over_allocated` is the sum of all keys' parts): over every outflow anything was ever sent
on, *SE* less the *E* it carries in this replay (0 if it carries no traced funds now), each at
least 0. A later replay can move traced funds away from a payment already followed (rounding,
or traced funds that now arrive elsewhere in the replay); what was sent on stays sent, and this
part says by how much it exceeds what the payments now carry.

**8. Funds at rest.** What the replay leaves held of the traced inflows is, at each key, one
lead "Funds at rest (still held as of block N)" ("Funds at rest (still held)" without an as-of
block): amount = what the traced inflows still hold, seed equivalent = their equivalent parts
at the end, `certain` = the end's bound (§5.1), at most the amount. It is made at the first
step that leaves something held (an amount or an equivalent above 0); its route is that of the
held traced inflow with the fewest hops (of equal ones the first in key order), or, if none is
held, of the first traced inflow below the hop limit (key order). Later steps update only its
amount, equivalent and `certain` (possibly to nothing: then it is dropped at the end), and its
mixing point (§6). Its route is kept even when a later step leaves nothing held of the inflow it
came from, because that inflow's traced funds did reach the address and stay in what every
replay there pools (an inflow below the hop limit never leaves it), and which inflow's funds are
the ones still held is only the rule's choice, never a fact (the lower bound, §5.1, pools them
too), whereas a hop-limit lead holds exactly the transfers that were not followed (rule 6). Its
kind is `at_rest`; it is a fact unless it is an allocation (§6).

**9. Ending a key.** A key ends when it is busy, out of budget, a data error, the zero address,
at a label that stops (rule 20), when its address's facts end it (rule 14), forward when it is a
deposit address (rule 15), when its unlisted ether cannot be placed (rules 27 and 28), or
(backward) when all its traced outflows are at the hop limit. It gets one lead holding every
traced amount that reached it (forward its traced inflows, those at the hop limit included;
backward its traced outflows) less what earlier steps sent on from it (forward, every outflow's
*SA*, fees and small branches included) or traced back (backward, traced outflows passed
through a swap included, rule 17), and less what is at rest
there, at least 0; the seed equivalent likewise; `certain` = the sum of the `certain` parts
less the same amounts, at least 0 and at most the amount. The key's part of `over_allocated`
(rule 7) becomes what it sent on or traced back plus what is at rest there, in seed equivalent,
less the seed equivalent of everything that reached it, if above 0. Its route is that of the
one with the fewest hops (of equal ones the first in key order forward, in target order
backward), but its time is the earliest of them all; its mixing point is the first one's that
has one. Its hop-limit lead, if any, is emptied into it. Traced funds that reach it later are
added on its next step: the lead is recomputed the same way, its hop count, path, transaction
and other side unchanged, but its time again the earliest of all the traced amounts that
reached it, the later ones included (a traced amount that reached it later can be from an
earlier block, and the lead's time is then that block's); mixing point §6.
Leads (with the report's kind): "Not followed: budget used up", "Not followed: data error (…)",
"Not followed: hop limit reached" (`unexplored`, stop `budget`, `error`, `hop_limit`; claims
§6); "Not followed twice: this is a start of the trace, followed from there" (`unexplored`, stop
`at_start`, rule 1a, never made by ending a key); "Likely service (busy wallet)" (`endpoint`, category unidentified service, an inference,
Medium, whatever the mixing); "Destroyed: …" (`burned`, a fact); "Newly issued *symbol*"
(`mined`, a fact); "Brought from Ethereum: …" (`mined`, a fact, rule 26); "Not followed: *text*…"
for unlisted ether (`unexplored`, stop `unlisted`, claims §6; rules 27 to 29). With labels on, a
label that stops ends a key at the label (rule 20): `endpoint`, the label's title and category,
its attribution as claim and confidence whatever the mixing; and a deposit address of a labelled
wallet takes the label's title, category and confidence (rule 21). With address checks on, the
leads of rules 14 and 15 also end keys: "Sent to
a contract …" (`account.contract`), "Likely service (busy wallet)" by activity counts
(`service.busy_wallet`) and "Likely service: deposit address" (`account.deposit_address`; with labels on
also `account.deposit_code`, rule 14a), all
`endpoint`, category unidentified service, inferences whose confidence is their own whatever the
mixing (they are never made facts, rule 12). A busy history (rule 2) is judged only where the
checks did not end the key; its lead is "Likely service (busy wallet)" at Medium with the
evidence "the address has more than N movements of *symbol* (busy wallet)", whatever the stop
confidence. The seed address forward is never a busy wallet (rule 4). Where its activity counts
meet rule 14's busy-wallet thresholds, the app says so beside the trace (`AccountTraceView::busy_start`,
ADR-0066): an inference under `service.busy_wallet`, no lead, and no change to any amount or end.

**10. Tracing back.** A work step backward:
0. A swap key (rule 17): the swap test of rule 17 on its traced outflows.
1. A key that has ended: its lead is recomputed (rule 9).
2. At its first step only: the zero address ends as "Newly issued *symbol*" (on OP Mainnet and
   Base, at a native-coin key, "Brought from Ethereum: …", rule 26).
2a. At its first step only, also when its traced outflows are all at the hop limit: its label
   (rule 20, with labels on), then the address checks of rule 14 (no address is exempt). A key
   that ends as "Sent to a contract", or at a label that stops as a DEX or DeFi protocol with
   facts that say it is a contract that is not a smart-contract wallet (rule 17), becomes a swap
   key and gets the swap test of rule 17 before its lead is made.
3. If every traced outflow of the key is at the hop limit, the key ends "Not followed: hop limit
   reached" (rule 9; traced funds reaching it later join that lead).
4. Its history is read as forward; no address is exempt, so a busy seed sender is a "Likely
   service (busy wallet)" (unless its label is followed through, rule 20).
4b. A native-coin key whose history lists unlisted ether: it is placed (rules 27 and 28); a
   placement that fails ends the key (rule 28).
5. The replay (§5.1): every incoming transfer is a source of its own, in history order, and so
   is each piece of other unlisted ether the placement gave (rule 29); every outgoing transfer
   and fee is an outflow. Other funds are only credits the history lacks.
   Then each traced outflow below the hop limit, in target order:
   - Its **outflow** is an outgoing transfer of the history that is no other traced outflow's.
     They are found before any is traced back: one found in an earlier step stays; then each
     traced outflow without one, in target order, takes the first outgoing transfer (history
     order) with the same transaction, block, index, recipient and transfer amount that is not
     taken; then each still without one, again in target order, the first of the same
     transaction, recipient and transfer amount that is not taken; there may be none. (Two
     transfers alike in all of this cannot be told apart, and which source paid which is the
     rule's allocation; they are still two.)
   - Its increase: *dA* is the lower of its amount and the outflow's amount, less the lower of
     what earlier steps traced back of its amount and the outflow's amount, at least 0 (with no
     outflow: its amount less what was traced back, at least 0); *dE* is its seed equivalent
     less what was traced back of it, at least 0 (in full: a traced outflow reached twice can
     have more seed equivalent than amount). Both 0: skip. *dC* is the lower of its `certain`
     and the outflow's amount (with no outflow: its `certain`), less what was traced back as
     certain, at least 0, at most *dA*. Its whole amount and equivalent are then recorded as
     traced back, and *dC* is added to what was traced back as certain.
   - With no outflow: a lead "Credited without a transfer" for *dA* and *dE*, made as the
     credit part's lead below but with the evidence "the transfer is not in the sender's
     history" (no shortfall counted). Nothing else.
   - The outflow's sources: route order (Terms) first; if it moves no incoming transfer, the
     shared replay is used, else this outflow's own replay with those transfers moved right
     after it (§5.1, for this outflow only). Weights: what each source put into the outflow
     under the rule, in source order, then the **credit part**: the outflow's amount less all
     the sources' parts. *dA* is split (§5.1, Split) and *dE* apportioned (§5.1, Apportion)
     over these weights, so no part is more than its source put in.
   - Each source part with an amount or equivalent above 0 gets `certain` = *dC* + least − the
     outflow's amount, at least 0 and at most its amount, where *least* is the outflow's bound
     with only that source's inflow counted as sure (§5.1), in the same replay as the weights.
     Hop + 1; path plus the source's transaction unless it is already last; mixing point: §6.
     If its equivalent is below the minimum branch it is a small branch (the source's
     transaction, from its sender to this address, the key's asset), counted in
     below-threshold; else a flow (role source: the source's transaction and time, its sender
     to this address, the key's asset, the part, the
     transfer's amount, its equivalent and `certain`) and a traced outflow of the sender's key,
     at the position this history gives the transfer, other side this address, numbered by a
     history.
   - A credit part above 0 (amount or equivalent) is its own lead "Credited without a
     transfer" (`mined`) at this address, with the traced outflow's route (hops, path,
     transaction, other side, time) and mixing point, `certain` 0, an inference (Medium,
     `account.unexplained_credit`, evidence "credited without a transfer the history shows
     (rewards, withdrawals or other credits)"), and counts one shortfall: one lead per traced
     outflow per step.
At the end, keys in the order they were first reached: each that did not end and has traced
outflows at the hop limit gets one lead "Not followed: hop limit reached" holding them all
(sums; the route of the one with the fewest hops, of equal ones the first in target order; the
first mixing point among them). A key that ended at the hop limit is final: traced outflows
with fewer hops that reach it later join its lead instead of being traced back (this cannot
happen with 2 hops and one seed transfer; it can with several seed transfers).

**11. Credits the history lacks.** An outflow larger than what the address held under the
rule needs a credit the history does not show (staking, rewards, other credits; §5.1 says how
each rule adds it). Forward, each work step whose replay needed one counts one shortfall,
whether or not traced funds were involved; the credit is other funds. Backward, rule 10.

**12. The report.** Leads holding no amount and no seed equivalent are dropped; every lead's
`certain` is cut to its amount; funds at rest and not-followed leads whose claim is an
allocation and whose `certain` equals their amount (above 0) become facts (§6). Leads are listed
by seed equivalent, largest first, then by fewer hops, else in the order they were made; flows
and small branches in the order they were made. The statistics a reference reproduces:
histories, fees, below-threshold, shortfalls, `over_allocated`, `budget_exhausted`, `swaps`
(rules 16 and 17), `addresses_checked` (rule 13) and `unlisted_placed` (rule 28) (requests count
lookups and depend on what was already read); and the labels seen (rule 22). Then, forward, the
leads at bridges get their exits (rule 23). Accounting: leads + fees + small branches
= the traced amount + `over_allocated`, exactly, under every rule but Poison (rules 7 and 9;
backward `over_allocated` is always 0).

**13. Address checks.** With address checks on, the trace reads an address's **facts**: whether
it holds contract code (on Tron: is a contract account), its verified contract name and where
that name came from (when the source says), the hash of its code (Ethereum, when read), its
counts of transactions and of token transfers over its whole history to date (not as of the
trace's block), and whether each count is only a lower bound. Facts are per address and read at
most once in a trace: the first read's answer is kept and used at every later check of that
address, by every key. A read is made only while fewer reads than the **check budget** have been
made: `max-addresses` × 4, at least 20 (`ACCOUNT_CHECKS_PER_ADDRESS`). Each read adds 1 to the
report's `addresses_checked`. Once the budget is spent, an address not read yet has no facts and
is not read later either; with address checks off no address has facts. Every check that needs
facts passes when there are none: the address is not a contract, not busy by its counts, not a
service wallet (rule 15), and a payment to it is not a swap. Facts are read at five moments, in
the order the trace comes to them:
- (a) at a key's first work step, its address, after the zero-address test (rule 4 step 2, rule
  10 step 2: the zero address is never read there) and the label (rule 20: not read when the
  key ends at its label), before anything else of the step;
- (b) forward, in the deposit check of a key whose address is not the seed address (rule 15
  step 2): the one address all the key's outgoing transfers went to, when there is one, before
  the sweep test (not read when its label stops, rule 21);
- (c) forward, for each outgoing transfer that rule 7 follows (its *dE* at least the minimum
  branch), its recipient, in replay order, before the swap test (rule 16). These include
  recipients that never become keys (a swap's contract), the zero address and plain wallets.
  Fees and small branches read nothing. Not read when the recipient's label stops and is
  neither a DEX nor a DeFi protocol (rule 21).
- (d) backward, at a key's first step that ends it at a label that stops as a DEX or DeFi
  protocol (rule 20), its address, for the swap-key test (rule 17).
- (e) at a placement of unlisted ether (rule 27), the key's address, for placing only: it uses
  the facts (a) to (d) read, if they did; else it reads the address once for placing, whether
  address checks are on or off and whatever the budget, without counting in
  `addresses_checked`. What (e) reads is kept apart: no check at (a) to (d) ever uses it (with
  address checks off, nothing it reads ends a key or names a swap), and a later check of the
  address reads it as if (e) had not.
Backward only (a), (d) and (e) read. An address already read (at any moment, for any key) is not read again
and does not count again. A failed read (which a reference never meets, see the first paragraph)
counts and is kept like any other: at (b) the candidate is then not a service wallet; at (c) the
payment is not a swap and reaches the recipient's key; at (d) the key is not a swap key; at (e)
the pieces are not placed (rule 27); at (a), whenever the address is a key's, the key ends as a
data error (rule 14 step 1). The lookup of a payment's transaction (rules 16 and 17) can fail too, which
a reference never meets either: the payment then reaches the contract's key, and that key, wherever
rule 14 or 20 would end it as an `endpoint`, ends "Not followed: data error (what this contract
paid out in the same transaction could not be read: *error*)" (rule 9); one that ended before is
changed to that.

**14. An address's facts at a key's first step** (rule 4 step 2a, rule 10 step 2a), after its
label (rule 20, which changes steps 2 and 3 with labels on), in this order:
1. A failed read ends the key "Not followed: data error (could not check *address*: *error*)"
   (rule 9; the seed address too). A reference never meets it (see the first paragraph).
2. A contract that is not a smart-contract wallet ends "Sent to a contract: *name* (not
   identified)", or "Sent to a contract (not identified)" without a verified name (rule 9): kind
   `endpoint`, category unidentified service, an inference (`account.contract`, High) with the
   evidence, in this order: "the address holds contract code: funds sent to it are pooled by
   the contract"; then, only with a name, "name in its verified source code: *name* (*source*)"
   when the facts say where the name came from (*source*, as the facts give it), else "verified
   contract name: *name*" (*name* exactly as the facts give it). This holds for the seed address
   forward and the seed sender backward too. A **smart-contract wallet** is a contract whose
   code hash, in lower case, is one of `SAFE_PROXY_CODE_HASHES` (the code of Safe proxies,
   ADR-0024: `0xf8fffcb9b9c73fbc4ffb6dc52f0001fa998951e0d4177894b1b899f7732b6eaf` v1.0.0,
   `0xaea7d4252f6245f301e540cfbee27d3a88de543af8e49c5c62405d5499fab7e5` v1.1.1,
   `0xb89c1b3bdf2cf8827818646bce9a8f6e372885f8c55e5c07acbd307cb133b000` v1.3.0,
   `0xd7d408ebcd99b2b70be43e20253d6d92a8ea8fab29bd3be7f55b10032331fb4c` v1.4.1), or whose name
   comes from no
   stated source (older recordings) and is, with white space around it removed, one of
   `CONTRACT_WALLET_NAMES` (`GnosisSafeProxy`, `SafeProxy`); a name from a stated source is
   never enough. A smart-contract wallet goes on to step 3 like a plain address. With labels on, a
   contract that would end here is first looked up by its code (rule 14a).
3. Busy by its counts, except the seed address forward (backward no address is exempt) and an
   address followed through by its label (rule 20): the
   activity is the larger of the two counts; at least `ACCOUNT_SERVICE_HIGH` (10,000) is High,
   at least `ACCOUNT_SERVICE_MEDIUM` (1,000) Medium, else nothing. The key ends only if that
   level is at least the trace's stop confidence (Medium by default; the order is Low, Medium,
   High, Certain): "Likely service (busy wallet)", kind `endpoint`, category unidentified
   service, an inference (`service.busy_wallet`) at that level, with the evidence "address has
   *T* transactions and *K* token transfers (busy wallet)" and "counted over the address's whole
   history to date, not only up to this transfer", where *T* and *K* are the counts in decimal
   digits without separators, each preceded by "at least " when it is a lower bound.
4. Otherwise, or without facts, the step goes on.
Each such lead is made by rule 9: it holds everything that reached the key, those at the hop
limit included (a hop-limit lead of the key, if any, is emptied into it), with rule 9's route,
time and mixing point; its claim and confidence are the ones above whatever the mixing. With
several keys at one address, each key is checked at its own first step with the same facts, so
all end alike (except where rule 15 or a busy history is per key).

**14a. Deposit contracts known by their code** (§4.1a, ADR-0127; with labels on, Ethereum). For a contract that
would end by rule 14 step 2, the list of codes is asked for its code hash. No entry, or no code hash among its
facts: rule 14 step 2 decides. An entry gives the wallet *W* these contracts pay, the number *N* of contracts with
the code, the number *P* of them seen paying, and the list's name and date:
1. The **level** is Medium when *P* is at least `DEPOSIT_CODE_MEDIUM_PAYING` (20), else Low.
2. The evidence, in this order: "its code is the same, byte for byte, as that of *N* contracts on *chain* (list
   *name*, counted *date*): a service makes its customers' deposit addresses this way"; "*P* of them were seen
   paying out, most often to *W*" (*N* and *P* with a comma every three digits; without a date, ", counted *date*"
   is left out).
3. *W*'s label is looked up. It **names** the contract when its category is an endpoint (§2), it is not a
   sanctioned individual's, and the category collects deposits (rule 21) or is a bridge. "*W*: " and the
   label's evidence are then added, and the confidence is the lower of the level and the label's:
   - at least the trace's stop confidence: the key ends "Likely *title*: deposit address" (*title* the label's),
     the label's category, an inference (`account.deposit_code`) at that confidence whatever the mixing, its evidence
     followed by the contract's verified name as in rule 14 step 2, where it has one. *W*'s label is added to the
     labels seen.
   - below it: rule 14 step 2's end, its own evidence followed by this one and "possibly a deposit address of
     *title*: not named, since too few of these contracts were seen paying" (the level is Low, and the lower or they are
     equal); else, where the label's confidence is at least the stop confidence, "…, since a name from a contract's code is never
     more than medium, and this trace asks for more"; else "…, since the label of the wallet they pay is not sure enough". The
     label is not seen.
4. Without a label that names it, and with the level at least the stop confidence, *W* is tested as a service
   wallet (rule 15 step 2, its facts read): if it is one, the key ends "Likely service: deposit address",
   category unidentified service, `account.deposit_code` at the level, with "*W* is a busy wallet" and then the
   verified name after the evidence.
5. Otherwise rule 14 step 2's end, with the evidence of step 2 here after its own.
A label on the contract itself that stops comes first (rule 20), and a smart-contract wallet is never looked up.
This holds in both directions, and at the seed address too. A recording keeps each answer of the list
(`AccountRecording::codes`); one made before this rule replays without it.

**14b. An account named by its key** (§3.7, ADR-0133; with labels on). At rule 14, for an address that is no contract, not
exempt and not followed through by its label (rule 20), and before its counts are judged:
1. Its **twins** are the same 20 bytes on the other account chains: Ethereum, Tron, Arbitrum One, OP Mainnet, Base. None is asked
   for an account of a key everybody knows. The twin whose label is surest names it, the first in that order among equals; only labels
   of a category that is an endpoint (§2) and not a sanctioned individual's count (a crime's is no endpoint).
2. The newest transaction the address sent and signed with its own key is asked for. None, or a failed request: no name.
3. The name is an inference (`label.same_key`) at the twin label's confidence, Medium at most when the twin is on Tron. It takes the place of the
   address's own label only where it is surer.
4. At least the trace's stop confidence: the key ends "Likely *title*" (*title* the twin label's), its category, that inference as claim whatever
   the mixing. The labels seen do not list it: the address carries none.
5. Forward, before the key ends so: where its counts do not make it a busy address (rule 14 step 3), a traced outflow is below the hop limit and the
   address budget allows it, its history is read and rule 15 asked. A deposit address with a name ends by rule 15; one without
   takes the title "Likely *title*: deposit address" with this rule's claim, rule 15's evidence added. Else, or where the history cannot be read, step 4.
The wallet a deposit address pays (rule 15 step 2) takes its name the same way, and is then added to the labels seen. A recording keeps the twins' labels
(`twins`) and the signed transactions (`own_keys`); one made before this rule replays without it.

**15. Deposit addresses (forward).** At each forward work step of a key whose address is not the
seed address, after its history is read (rule 4 step 4) and before it is replayed:
1. The history's outgoing transfers (rule 2: up to the as-of block, transfers to itself left out;
   fees are not transfers) are looked at. With none, the key is not a deposit address and the
   check ends. With two or more different recipients, step 1b decides instead of steps 2 to 6.
2. Their one recipient *D* is the candidate collecting wallet. With labels on, its label decides
   first (rule 21). Else its facts are read (rule 13 b).
   *D* is a **service wallet** when it has facts, holds no contract code (a smart-contract wallet
   is not one either) and its activity (rule 14 step 3) is at least `ACCOUNT_SERVICE_MEDIUM`
   (1,000), whatever the stop confidence.
3. The sweep test, on the whole history in order (traced or not; fees left out): a balance starts
   at 0. An incoming transfer adds its amount (if the balance would pass 2¹²⁸ − 1, the key is not
   a deposit address), and its sender is noted if not noted yet. An outgoing transfer of *P*:
   if *P* is more than the balance, the key is not a deposit address (money came in that the
   history does not show, so nothing says what was left behind); what is left is the balance less
   *P*; if what is left × 1,000 is more than *P* ×
   `SWEEP_LEFTOVER_PER_MILLE` (10) (products exact), the key is not a deposit address; else the
   balance becomes what is left and it is one **sweep**. The **outside senders** are the noted
   senders other than *D*. The key is a deposit address when there is at least one sweep, at
   least one outside sender, and *D* is a service wallet.
   3a. **An exact reserve** (ADR-0173). Asked only for a key of ether on Ethereum, and only when *D* is labelled as step 2
   says (in step 1b: when no recipient is unlabelled). A payment that leaves too much by step 3 is still a sweep when it
   leaves a **reserve**. Beside the balance of step 3 a second one runs, which also loses the fees the address paid, a
   transaction's fee after all its movements; once it would go below 0, no later payment leaves a reserve. What it holds
   right after an outgoing transfer (before that transaction's fee) is a reserve when it is more than 0, at most
   `SWEEP_RESERVE_MOST` (0.05 ETH) and a whole multiple of `SWEEP_RESERVE_STEP` (0.0001 ETH), to the wei. Where a sweep
   needed this step, at least one of the key's payments, of whatever kind, must have left a reserve while its own amount
   was no whole multiple of the step; else the key is not a deposit address. The confidence of steps 4 and 1b.6 is then
   at most Medium by the counts, and after "is a busy or labelled service wallet" (in step 1b: after "other address(es)")
   the evidence says "*k* of these payments left an exact round amount there for later fees (*amounts*), as an
   exchange's automatic sweeps do": *k* the payments that needed this step, *amounts* what they left, each different one
   once, in order, as "0.002 ETH" (no zeros at the end).
4. Confidence: High with at least `DEPOSIT_HIGH_SWEEPS` (3) sweeps and at least
   `DEPOSIT_HIGH_SENDERS` (2) outside senders, else Medium. Evidence, in this order: "every
   payment from this address (*s*) forwarded its whole balance to *D*", "it received from *n*
   other address(es)", "*D* is a busy or labelled service wallet" (*s* the sweeps, *n* the
   outside senders, in decimal digits; *D* as the report writes addresses).
5. **Gas funding**, for a token key only (never the native coin): the first page of the address's
   native-coin history is read (the page a native history read starts with, as the source pages
   it; only that page). Of its transfers into the address from another address, of more than 0,
   in a block at or before the as-of block, the one with the lowest position (block, then the
   transaction's position in it, then index; of equal ones the first the page lists) names the
   **funder**. If the funder is *D*, the evidence "its first *native* (for fees) came from *D*
   too" is added and the confidence becomes High; if another address *F*, "its first *native*
   (for fees) came from *F*" is added and the confidence stays (*native* is ETH on Ethereum, TRX
   on Tron). With no such transfer nothing is added. This page is not a history read: it counts
   neither toward `max-addresses` nor in the report's histories, and it is read again at every
   step that reaches this point (requests only).
6. The key ends "Likely service: deposit address" (rule 9): kind `endpoint`, category
   unidentified service, an inference (`account.deposit_address`) at that confidence with that
   evidence (with labels on, when *D*'s label stops: rule 21's title, category, confidence and
   evidence).
1b. **Several recipients** (ADR-0053). Their list *R* is in order of first payment.
   1. Every recipient is looked at, however many there are.
   2. Each recipient's label (rule 21; with labels off none stops): one that stops in a category
      that does not collect deposits ends the check (not a deposit address); one that stops in a
      category that does is a **labelled collector**; any other is **unlabelled**. With no
      labelled collector, with the first one's entity empty (white space around it removed), with
      any labelled collector whose entity (so trimmed) differs from the first one's, or with more
      than `DEPOSIT_MAX_UNLABELLED_COLLECTORS` (1) unlabelled, the key is not a deposit address.
   3. The sweep test (step 3) with every recipient in *R* as a collector: an outgoing transfer
      to any of them can be a sweep; the outside senders are the noted senders in none of *R*.
      Without a sweep or an outside sender, the key is not a deposit address.
   4. For a token key, the funder is read as in step 5 (the same page, the same choice). The
      funder is **the service's** when it is one of the labelled collectors, or its own label
      stops in a category that collects deposits with the same entity (trimmed) as the first
      labelled collector's.
   5. With an unlabelled recipient *U*: each outgoing transfer's position (block, then the
      transaction's position, then index) is compared. The key is not a deposit address unless
      the lowest position of a transfer to *U* is above the highest of a transfer to the labelled
      collectors (*U* paid **after**), or the highest to *U* below the lowest to them (**before**);
      nor unless the funder is the service's (a native key has no funder: never); nor unless *U*
      is a service wallet (step 2; its facts are read last, only when everything else holds).
   6. Confidence: High with at least `DEPOSIT_HIGH_SWEEPS` sweeps and `DEPOSIT_HIGH_SENDERS`
      outside senders, else Medium; High when the funder is one of the labelled collectors; then
      the lowest of it and every labelled collector's label confidence; with *U*, at most Medium.
      Evidence, in this order: "every payment from this address (*s*) forwarded its whole balance
      to one of *k* wallets: *R*" (*k* the recipients, *R* as the report writes addresses, joined
      by ", "); "it received from *n* other address(es)"; for a funder that is a labelled
      collector *F*, "its first *native* (for fees) came from *F* too", for another funder step
      5's sentence with its label (below); for each labelled collector in *R*'s order,
      "*address*: " and its label evidence (rule 21); with *U*, "*U* has no label: a busy service
      wallet, paid only after (before) every payment to *E*'s labelled wallets, by an address
      whose fees *E* paid; likely *E*'s newer (earlier) collecting wallet" (*E* the entity).
   7. The key ends with the first labelled collector's label: title "Likely *label title*:
      deposit address", its category, an inference (`account.deposit_address`) at that
      confidence with that evidence; every labelled collector's label is seen (rule 21).
5b. **The fee payer's label** (ADR-0053). In step 5, when the funder *F* is not *D* and *D* has
   no stopping label, *F*'s label is looked up (rule 21; with labels off none stops); in step 1b.4
   it always is. When it stops, step 5's sentence reads "its first *native* (for fees) came from
   *F*, labelled *label title*". In step 5, when that label's category also collects deposits,
   the evidence then adds "possibly a deposit address of *label title*: not named, since a
   customer's own withdrawal from *entity* pays a new wallet's first fee the same way" (*entity*
   trimmed; "that service" when empty). The title, category and confidence do not change, and
   *F*'s label is not seen.
The history and the facts read do not change during a trace, so the outcome is the same at every
step: it decides at the first step that reaches it. Keys of the seed address are never checked.

**16. Swaps forward.** An outgoing transfer from the key's address *A* to *C*, followed by rule 7
(*dE* at least the minimum branch), is a **swap** when *C*'s label does not stop, or stops as a
DEX or DeFi protocol (labels on, rule 21; else *C*'s facts are not read and it is not a swap),
*C*'s facts (rule 13 c) say it is a contract that is not a smart-contract wallet, and the lookup
of the transfer's transaction lists at least one transfer to *A* (from any sender, not only *C*)
of more than 0 in an asset other than the key's (Terms, "same asset"). Those are the **received** transfers, in lookup order. A
small branch is never tested (it stays a small branch to *C*). Otherwise rule 7's plain flow and
traced inflow of *C*'s key follow (a payment to a contract that paid nothing back reaches *C*'s
key, which then ends by rule 14). A swap, with this transfer's increase *dA*, *dE*, *dC* (rule
7), hop *h* (the hop of the traced inflow with the largest part in it, as rule 7 chooses it,
plus 1) and path *p* (that inflow's path, plus this transaction unless it is already last):
1. **Sent** is the sum of the lookup's transfers from *A* in the key's asset in this transaction
   (to anyone; the sum stops at 2¹²⁸ − 1, §5.1), or the transfer's own amount (as its history
   gives it) if that is larger.
2. It is counted in the report's `swaps` once per transaction, address *A* and contract *C*, however
   many replays or outflows pass through it.
3. **Via** is, with labels off, *C*'s verified contract name, else "contract *C*". The swap marker
   (`swap` on flows) is *C* with the verified name (none without one). With labels on, *C*'s label
   title comes first in both (rule 21).
4. Its **mixing point** *m* is the payment's own (§6, "A payment") or, if that is none, this
   transaction.
5. A flow (role payment): this transaction, hop *h*, the transfer's time (from the history), from
   *A* to *C*, the key's asset, amount *dA*, transfer amount the transfer's, seed equivalent *dE*,
   `certain` *dC*, note "swapped via *via*", mixing point *m*, the swap marker. No traced inflow
   of *C*'s key is made: the contract is not reached.
6. *dE* is shared out over the received transfers by rule 16a; the other side is the key's asset
   with *sent* less the lookup's transfers to *A* in that asset (what came back of it was not swapped; both sums stop
   at 2¹²⁸ − 1, and the difference is at least 0), or none when the lookup lists a transfer from *A* of more than 0 in an asset other
   than the key's.
7. For each received transfer *r* that rule 16a does not leave out, in lookup order: its **amount** is *r*'s amount × *dA* ÷ sent,
   rounded down. A flow (role swap): this transaction, hop *h*, the same time as the payment flow,
   from *r*'s sender to *A*, *r*'s asset, that amount, transfer amount *r*'s, seed equivalent its
   share, `certain` 0, note "*S* funds swapped for *R* via *via*: the traced share of what was
   sent, applied to what came back" (*S* the symbol of the key's asset, *R* of *r*'s), with rule 16a's
   addition where its share is an equal one, mixing point *m*, the swap marker. Then a traced inflow of *A*'s key in *r*'s asset (a key not yet
   reached takes *r*'s asset and is placed last in the order of keys, rule 3): position from the lookup, other side *r*'s sender, time
   *r*'s, that amount, its share, `certain` 0, hop *h*, path *p*, mixing point *m*, transfer amount
   *r*'s, numbered by the lookup. It joins a traced inflow the key already has as in "Reaching a
   key again" (Terms) and adds its share, at least 1, to the key's pending amount (rule 3).
The payment flow comes first, then for each received transfer its flow and its traced inflow. The
new key is worked on like any other: rule 14 at its first step (its address is *A*, already
read, so nothing is read and it ends only if *A*'s other keys would), its own history, rule 15
unless *A* is the seed address, and the replay, where rule 5 matches its traced inflow (by the
first pass where the history numbers the transfer as the lookup does, as Ethereum token and WETH
histories do; else by the second). A later replay that raises the same outflow's increase makes
it a swap again with the new increase: new flows and shares, whose traced inflows join those made
before (their amounts add up to at most each received transfer, their seed equivalents in full);
`swaps` does not grow.

**16a. Sharing out a swap** (ADR-0152). A seed equivalent *E* is shared out over a list of transfers (one side of a swap), given
the **other side**: one asset with an amount *O*, or none.
1. Each transfer's asset is of a **kind**. **Coin**: the chain's native coin and its wrapped form (Ethereum
   `0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2`, Arbitrum One `0x82af49447d8a07e3bd95bd0d56f35241523fbab1`, OP Mainnet and Base
   `0x4200000000000000000000000000000000000006`, Tron `TNUC9Qb1rRpS5CbWLmNMxXBjyFoydXjWFR`). **Dollar**: these token contracts,
   never a symbol: Ethereum `0xdac17f958d2ee523a2206206994597c13d831ec7` (USDT), `0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48` (USDC),
   `0x6b175474e89094c44da98b954eedeac495271d0f` (DAI); Arbitrum One `0xfd086bc7cd5c481dcc9c85ebe478a1c0b69fcbb9`,
   `0xaf88d065e77c8cc2239327c5edb3a432268e5831`, `0xff970a61a04b1ca14834a43f5de4533ebddb5cc8`,
   `0xda10009cbd5d07dd0cecc66161fc93d7c9000da1`; OP Mainnet `0x94b008aa00579c1307b0ef2c499ad98a8ce58e58`,
   `0x0b2c639c533813f4aa9d7837caf62653d097ff85`, `0x7f5c764cbc14f9669b88837ca1490cca17c31607`,
   `0xda10009cbd5d07dd0cecc66161fc93d7c9000da1`; Base `0x833589fcd6edb6e08f4c7c32d4f71b54bda02913`,
   `0xd9aaec86b65d86f6a7b5b1b0c42ffa531710b6ca`, `0x50c5725949a6f0c72e6c4a641f24049a917db0cb`; Tron
   `TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t`. Every other token contract is a kind of its own. A transfer's **worth** is its amount,
   for a coin or a dollar times 10^(18 − the asset's decimals) (times 1 from 18 decimals on); a kind's worth is the sum of its
   transfers'. All of these stop at 2¹²⁸ − 1 (§5.1). The kinds are in the order their first transfers have in the list.
2. A kind is a **speck** when its worth × `SWAP_DUST_PER_WHOLE` (1,000,000) (the product too stops at 2¹²⁸ − 1) is less than one
   whole unit: 10^18 for a coin or a dollar, else 10^(the decimals of the kind's first transfer's asset), which stops at 2¹²⁸ − 1 like the worth. Specks are left out,
   unless every kind is one: then none is.
3. If two or more kinds remain, the other side is given, *O* is above 0, its asset is a coin or a dollar, and one of the
   remaining kinds is that kind: with *W* that kind's worth and *T* the worth of *O*, the kind's part is *E* when *W* is at least
   *T*, and every other kind is then left out; else it is *E* × *W* ÷ *T*, rounded down, and what is left of *E* goes to the
   other remaining kinds by step 4.
4. The remaining kinds (all of them where step 3 does not apply) get what there is apportioned with equal weights (the
   remainder to the first). Where they are two or more, *n*, these are **equal shares**.
5. A kind's part is apportioned over its transfers with their worths as weights (the remainder to the largest, of equal ones the
   first).
A flow of a transfer with an equal share adds to its note "; shared equally between *n* assets, whose worth beside each other is
not known". A transfer left out has no flow and no traced inflow or outflow.

**17. Swaps backward.** A key that rule 14 ends as "Sent to a contract" (a contract that is not a
smart-contract wallet) is a **swap key**; with labels on, so is a key that rule 20 ends at a
label that stops as a DEX or DeFi protocol when its facts (rule 13 d, or read before) say it is a
contract that is not a smart-contract wallet. A key ended at any other label that stops never
is. Its swap test is made at its first step before its lead is made (rule 10 step 2a), and
again at every later step of the key, before its lead is recomputed (rule 10 step 0). A busy wallet, a data error or the zero address is never a swap key,
nor is an address without facts (checks off, or the check budget spent before its first step):
it is followed as a plain address (its history traced back) and never becomes a swap key later.
A swap key's later tests use the facts read at its first step: the budget never changes them.
The test takes the key's traced outflows in target order; for each:
1. It is passed over if its amount and its seed equivalent are both at most what was already
   traced back of it (by an earlier test).
2. Its recipient *R* is its other side. The **given** transfers are the lookup's transfers of its
   transaction from *R* (to anyone, not only to this contract) of more than 0 in an asset other
   than the key's, in lookup order. With none, it is not a swap: it stays in the key's lead.
3. A swap is counted in `swaps` once per transaction, *R* and this key's address. The traced
   outflow's whole amount and seed equivalent are recorded as traced back (what was traced back
   as certain does not change). Its increase is *a* = its amount less what was traced back of its
   amount before, at least 0, and *e* likewise for its seed equivalent. **Received** is the sum of
   the lookup's transfers to *R* in the key's asset in this transaction (from anyone; the sum
   stops at 2¹²⁸ − 1, §5.1), or *a* if that is larger. *e* is shared out over the given transfers by rule 16a; the other side is
   the key's asset with *received* less the lookup's transfers from *R* in that asset (what was given back of it; at least 0,
   the sum stops at 2¹²⁸ − 1), or none when the lookup lists a transfer to *R* of more than 0 in an asset other than the key's.
4. For each given transfer *g* that rule 16a does not leave out, in lookup order: its amount is *g*'s amount × *a* ÷ received,
   rounded down (0 when received is 0, which happens only when *a* is 0). A flow (role swap): this
   transaction, hop the traced outflow's (not plus 1), *g*'s time, from *R* to *g*'s recipient,
   *g*'s asset, that amount, transfer amount *g*'s, seed equivalent its share, `certain` 0, note
   "*S* came out of a swap: traced back through the *G* given for it" (*S* the symbol of the
   key's asset, *G* of *g*'s), with rule 16a's addition where its share is an equal one, mixing point the traced outflow's or, if it has none, this
   transaction, swap marker *g*'s recipient (named by its label's title when it has a label,
   rule 19, with labels on; else from its facts if a check read them before, at (a) to (d),
   never (e); else unnamed). Then a traced outflow of *R*'s key in *g*'s asset (a key not yet reached takes
   *g*'s asset and is placed last in the order of keys, rule 3):
   position from the lookup, other side *g*'s recipient, time *g*'s, that amount, its share,
   `certain` 0, the traced outflow's hop and path unchanged, that mixing point, transfer amount
   *g*'s, numbered by the lookup; it joins as in "Reaching a key again" and adds its share, at
   least 1, to *R*'s key's pending amount.
No minimum-branch test and no hop-limit test is made here: a share below the minimum branch is
still a flow and a traced outflow (rule 10 may make it a small branch one step back, at *R*), and
a traced outflow at the hop limit passes through and ends at *R*'s key, whose traced outflows are
then at the hop limit. The key's lead (rule 9) holds what reached it less what was traced back,
so swapped traced outflows leave it; its route, time and mixing point are still taken from all
of them. If every traced outflow was a swap, it holds nothing and is dropped (rule 12).

**18. Wrapping and unwrapping ether (Ethereum).** No rule of its own: wraps and unwraps are swaps
at the WETH contract under rules 16 and 17, because of how the data shows them. In the lookup,
WETH's `Deposit(dst, wad)` is a WETH transfer of *wad* from the WETH contract to *dst* and
`Withdrawal(src, wad)` a WETH transfer of *wad* from *src* to the contract, numbered by log index
like token transfers (asset WETH, 18 decimals), and the ether is listed as ether transfers (the
value sent to the contract, the ether it pays back as an internal transfer). In an address's WETH
history the same moves are WETH transfers from and to the contract, never a mint or a burn; its
ether history lists the ether it sent to the contract and the ether the contract paid back. So
forward, ether paid to the WETH contract in a transaction that pays the address WETH is a swap
into its WETH key, and WETH paid to the contract in a transaction that pays it ether back is a
swap into its ether key; backward, ether or WETH that the WETH contract paid is traced back
through the WETH or ether its recipient gave. A wrap or unwrap made by a router credits or debits
the router, not its caller. Tron has no such events: a payment there is a swap only as rule 16
reads the lookup.

**19. Labels (data).** With labels on, the trace looks addresses up in a label index. A lookup
returns at most one label: the address, an **entity** (a name; may be empty), a **category**, a
**note** (or none) and a claim, which is an attribution: a **source** (the id of the pack it came
from), a confidence, an **as of** date (the pack's, or none) and a **url** (where it can be
checked). These rules take the answers as data: the recording keeps every address the trace
looked up and its answer, a label or none (`labels`, keyed by address), and a reference reads
them from there, never from the packs. An address looked up that the recording has no answer for
is a missing read. A recording made before labels were kept has no `labels`: the reference
refuses it with labels on (the app's replay then asks the label index it is given). How the
app's index answers, below, says where the recorded answers came from.
- The built-in index is every pack in `data/labels/*.toml`, loaded in file-name order (byte
  order). A pack has a `[pack]` table (`id`, `source`, `category`, `confidence`, optional `as_of`)
  and `[[group]]` tables (`entity`, optional `category`, `confidence`, `source` and `note`, and
  address lists per chain: `bitcoin`, `ethereum`, `tron`, `arbitrum`, `optimism`, `base`). Each
  address of a group is one label of that chain only (an Ethereum-form address is kept in lower
  case; the same hex address on Ethereum and on a rollup is two addresses): entity, the group's
  category, confidence and source where it states them, else the pack's; note the group's; url
  that source; as of the pack's. A label equal in every field to one the address already has from
  the same pack is not added again. A pack whose id was already loaded replaces it: the old
  pack's labels are removed and the new ones added after all others. The app loads the user's
  own packs (pack id `user`) and an updated OFAC list (pack id `ofac-sdn`, replacing the built-in
  snapshot) after the built-in packs; a recording made with them needs them too.
- Of an address's labels the lookup returns the first by: higher confidence (Certain, High,
  Medium, Low); then category sanctioned before any other; then pack `user` before any other;
  then the order they were added.
- Category names, as titles show them: exchange, token issuer, mixer, bridge, DEX, DeFi protocol,
  swap service, payment processor, wallet service, mining pool, gambling, darknet market, scam,
  ransomware, hack / theft, terrorist financing, sanctioned, individual, named in a forfeiture
  case, unidentified service (in pack files `exchange`, `token_issuer`, … `forfeiture`,
  `unknown_service`, snake case).
- A category is an **endpoint** unless it is individual, named in a forfeiture case, ransomware,
  hack / theft, scam or terrorist financing. A label is a **sanctioned person's** when its category is sanctioned and
  its note, split at `;`, has a part that is `Individual` once white space around it is removed.
  A label **stops** when its category is an endpoint, it is not a sanctioned person's, and its
  confidence is at least the trace's stop confidence. It is **followed through** when its
  category is not an endpoint or it is a sanctioned person's, and its confidence is at least the
  stop confidence. A label below the stop confidence does neither.
- A label's **title** is "*entity* (*category*)", or "*category*" when the entity is empty. Its
  **evidence** is "labelled *entity* by *source*" ("labelled by *source*" when the entity is
  empty), then " (as of *as of*)" when it has a date, then ": *url*" when it has a url.

**20. Labels at a key's first step** (rule 4 step 2a, rule 10 step 2a), after the zero-address
test and before the facts of rule 14. Forward the seed address is **exempt**; backward no
address is.
1. The key's address is looked up (rule 19).
2. A label that stops, at an address that is not exempt: the label is added to the labels seen
   (rule 22) and the key ends at it (rule 9): kind `endpoint`, title the label's title, category
   the label's, claim the label's attribution and confidence the label's, whatever the mixing.
   No facts are read (rule 13 a). Backward, rule 17's swap-key test follows (a key ended at a
   label that stops as a DEX or DeFi protocol can be a swap key).
3. Otherwise a label that stops (at the exempt seed address) is kept as the **start label**; the
   address is **followed through** when its label is; any label found is added to the labels
   seen; and rule 14 follows, changed in two places: at its step 2 a contract that is not a
   smart-contract wallet ends at the start label, made as in step 2 of this rule, where there is
   one (a trace started at a bridge contract ends at the bridge, rule 23), else as "Sent to a
   contract"; its step 3 (busy by counts) is skipped also at an address followed through.
   Without facts (address checks off, or the check budget spent) the start label is never used:
   the seed address is then followed like a plain address whatever its label (kept as it is: a
   trace started at a labelled bridge or other stopping contract with checks off follows the
   contract, and usually ends at the history limit, rule 4 step 4).
An address followed through is followed whatever its activity: a busy history (rule 4 step 4,
rule 10 step 4) ends its key "Not followed: data error (the address has more than N movements of
*symbol*; raise the history limit)" as at the seed address forward, never as a busy wallet. Its
deposit check (rule 15) is made as at any address other than the seed address.

**21. Labels elsewhere in the trace.**
- **Deposit check** (rule 15 step 2): the candidate *D* is looked up. If its label stops and its
  category is not one that collects deposits (exchange, token issuer, swap service, payment
  processor, wallet service, gambling, darknet market, sanctioned, unidentified service), the key
  is not a deposit address and the check ends; *D*'s facts are not read. If its label stops and
  its category collects deposits, *D* is a service wallet and its facts are not read. Otherwise
  (no label, or one that does not stop) rule 15 step 2 decides. A key that then ends as a
  deposit address of a *D* whose label stops gets the title "Likely *title*: deposit address"
  (*title* the label's title), the label's category, and the confidence of rule 15 (after gas
  funding) or the label's, whichever is lower; its evidence is rule 15's (gas funding included)
  followed by the label's evidence; heuristic `account.deposit_address`. Only then is *D*'s label
  added to the labels seen.
- **Swaps forward** (rule 16): when the recipient *C*'s label stops and its category is neither
  DEX nor DeFi protocol, the payment is not tested for a swap: *C*'s facts are not read (rule 13
  c) and the payment is rule 7's plain flow and traced inflow of *C*'s key (which then ends at
  the label, rule 20, unless *C* is the seed address). Otherwise the test is rule 16's, and its
  *via* and swap marker are named by *C*'s label (any category, any confidence): *via* is the
  label's title, else the verified contract name, else "contract *C*"; the marker's name is the
  label's title, else the verified name, else none.
- **Swaps backward** (rule 17): see that rule; the swap marker of a given transfer is named by
  its recipient's label title first.
- **Bridges**: rules 23 and 24 read the labels of the bridge and of the contracts in its
  records.
Labels are read nowhere else. A label found at a swap contract, at a bridge record's contract, or
at a deposit check that does not end its key is not added to the labels seen.

**22. Labels seen.** The report lists the labels added (rule 20 steps 2 and 3, rule 21's deposit
address), one per address (the first added; a later one at the same address is not listed), in
the order first added: address, entity, category, claim.

**23. Bridge exits (forward).** After the leads are put in order (rule 12), each lead of kind
`endpoint` and category bridge (a key ended at a bridge label that stops, rule 20; a deposit
address is never of category bridge, rule 21), in lead order, gets its **exits**. Let *B* be the
lead's address and *X* its asset (token contract).
1. Its transfers into the bridge, in order. First, if *B* is a seed address and *X* is the seed
   asset (same token contract): each seed transfer to *B* whose share is above 0 (rule 1), in seed
   order, as (seed transaction, its sender, its transfer amount, its share). Then each flow of
   the report, in report order, whose recipient is *B*, whose asset is *X* and whose amount is
   above 0. Each entry is one transfer: a seed transfer is numbered by the lookup, a flow's
   transfer as rule 7 (or rule 16) numbered it (a payment by the sender's history, a swap's by
   the lookup). A flow joins the entry already listed that is the same transfer: same
   transaction and sender, and the same index when both are numbered alike, or the same
   transfer amount when one is numbered by the lookup and the other by a history (§4, "Same
   transfer, two sources"). Its traced part then grows by the flow's amount (the sum stops at
   2¹²⁸ − 1). Else it is listed last as (its transaction, its sender, its transfer amount, its
   amount). Two transfers are never one entry, whatever their amounts.
2. Each entry is one exit: its transaction, sender, *B* as bridge, the lead's asset, its traced
   part, its transfer amount, the outcome of rule 24 for it (from that transaction's lookup), and
   no arrival (rule 25).
The lead (its amounts, claim and route) does not change: the exits only say what the bridge
recorded. A lookup read here that the trace had not read is not a history read. Backward traces
have no exits; leads of any other kind or category have none.

**24. A bridge's record of a transfer** (§4.4). The data are the transaction's lookup: its chain;
its transfers in lookup order, each with its asset (token contract; none for the native coin),
sender, recipient, amount and **index** (log index for tokens and WETH; for ether, the order its
source gives); whether its source lists ether moved by contracts there (`internal_unlisted`,
Arbitrum One and OP Mainnet); and its **records** (`bridge_deposits`): the deposit and
withdrawal records its source decoded from the receipt, in its order, each with its log index,
protocol, recording **contract**, **relay** contract (or none), **depositor** (or none),
recipient, token (none for ether), the token there, amount, **fee** (a stated amount or none, and
whether the bridge took a fee the record does not state, its **unstated** fee), arrival
reference, withdrawal reference, chain, the swap it asks for, and Wormhole's message (its
sequence and message fee among the rest) — or no records (read without them). Decoding records
from a receipt is data reading, not tracing (§4.4; "Check secondary source" checks it with its own
decoder); these rules take the records as given. One exit is matched: sender *F*, bridge *B*,
asset *X*, transfer amount *k*. All numbers in texts are in decimal digits.

Terms of this rule:
- An address's **bridge label** is its label (rule 19) when the category is bridge, the entity
  is not empty, and its confidence is at least the trace's stop confidence (as the lead's label
  must be to stop). *N* is the entity of *B*'s bridge label; an address is **of the bridge**
  when its bridge label's entity is *N* (a weaker label of the same entity, or one without an
  entity, never makes an address of the bridge).
- *R* is the records whose contract is of the bridge and whose relay is none or of the bridge,
  in record order.
- A record **covers** an amount *a* when its amount plus its stated fee (0 if none) is *a* (a sum
  past 2¹²⁸ − 1 covers nothing), or, with an unstated fee, when *a* is at least its amount.
- A record **names** *F* when it has no depositor, when its depositor is *F*, or, for a record
  that is neither a withdrawal nor Wormhole's, when its depositor is *F*'s alias: *F* plus
  `0x1111000000000000000000000000000000001111` modulo 2¹⁶⁰, written `0x` and 40 lower-case hex
  digits.
- **Wormhole's** records are those of protocol Wormhole or Wormhole transfer-with-payload.
- **into**(*Y*, *a*): the lookup's transfers in asset *Y* of amount *a* whose recipient is of the
  bridge and whose sender is not, in lookup order.
- *W* is the chain's WETH9 when *X* is the native coin: Ethereum
  `0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2`, OP Mainnet and Base
  `0x4200000000000000000000000000000000000006`; none on Arbitrum One and Tron, and none when *X*
  is a token.
The first step that gives an outcome ends the rule; "not recorded: …" gives that reason.
1. The chain is not Ethereum, Arbitrum One, OP Mainnet or Base: not recorded: "bridge records are
   not read on *chain*" (*chain* "Tron").
2. *B* has no bridge label: not recorded: when *B*'s label is of category bridge with an empty
   entity, "*B*'s bridge label names no bridge (its entity is empty): which contracts are the
   same bridge, and so which records are its, is not known"; else "*B* is not a labelled
   bridge".
3. The lookup has no records: not recorded: "the transaction was read without its deposit
   records (read again to see them)".
4. *M* is the records of *R* in asset *X* that cover *k* and name *F*, in record order.
5. If a record of *M* has no depositor, *M* becomes the result of pairing by amount (24a) in *X*
   for *k*. Else, if a record of *M* is Wormhole's (it then has a depositor), *M* becomes the
   result of 24b.
6. If *W* exists and *M* is empty: if *R* has a record of Wormhole's, *M* and the **wrap** come
   from 24d; else, if *R* has a record of token *W* without a depositor that covers *k*, from 24c.
7. If a record of *M* has an unstated fee: let *c* be the number of the lookup's transfers in *X*
   from *F* to an address of the bridge (any amount). If *c* is more than 1 or *M* has more than
   one record: not recorded: "*N* recorded *m* deposit(s) by this sender without stating its fee,
   and the sender made *c* transfer(s) of the asset into it in the transaction: which record is
   this transfer's is not shown" (*m* the records in *M*).
8. *M* is empty: not recorded, with the first that applies: the lookup's list of records is
   empty: "the transaction has no deposit record this app reads (a bridge, a version of one or a
   method it does not decode, or not a deposit)"; *R* is empty: "the transaction's *n* deposit record(s)
   are not by contracts of *N*" (*n* all the lookup's records); no record of *R* is in *X* nor,
   where *W* exists, in *W*: "*N*'s *n* deposit record(s) in the transaction that this app read
   are all of another asset than this transfer's: a deposit of funds converted first (a swap) is
   not paired with the transfer" (*n* the records of *R*); else: "none of *N*'s *n* deposit
   record(s) in the transaction is for this transfer (asset, amount and depositor)" (*n* the
   records of *R*).
8a. If the first record of *M* names a depositor, is not Wormhole's and has no unstated fee: let
   *o* be the number of the lookup's transfers in *X* of amount *k* from *F* to an address of the
   bridge. If *o* is more than the records of *M*: not recorded: "*N* recorded *m* deposit(s) of
   this amount of the asset naming this sender as its depositor, and the sender made *o*
   transfer(s) of that amount into it in the transaction: which of them a record is of is not
   shown" (*m* the records in *M*).
9. Two records **say the same** when they agree in every field but their log index, arrival
   reference, withdrawal reference and Wormhole sequence. If a record of *M* does not say the
   same as the first: **ambiguous**, with the recipients of *M*, sorted as text, each once.
10. Else **recorded**: destination the entity of the bridge label of the first record's contract,
    destination claim that label's claim (an attribution), the record the first of *M*,
    `identical` the number of other records in *M*, and the wrap of step 6 if any.
The report holds the outcome (`recorded`, `ambiguous` or `not_recorded`, as above); "recorded for
0x… through *bridge*" is how the app shows a recorded one, not a text of the report. A recorded
outcome states what the bridge's contract recorded (its recipient and amount are facts of the
record); its destination is the label's attribution.

**24a. Pairing by amount** (in asset *Y* for amount *a*; ADR-0031):
1. *U* is the records of *R* in *Y* that cover *a* (whatever they name). If one has no depositor
   and an unstated fee: not recorded: "a record of *N* names neither the depositor nor the fee:
   which transfer paid it is not shown". Else, if one has a depositor: not recorded: "*N*
   recorded deposits of this amount of the asset in the transaction that name the depositor and
   others that do not: which is this transfer's is not shown".
2. *Y* is the native coin and the lookup is `internal_unlisted`: not recorded: "*N*'s record does
   not name the depositor, and the source lists no ether moved by contracts on *chain*: how many
   transfers of the amount went into it is not known".
3. *I* = into(*Y*, *a*). No transfer of *I* is from *F* to *B*: not recorded: "*N*'s record does
   not name the depositor, and this transfer is not among the transaction's transfers of the
   asset into it from outside it".
4. *I* and *U* differ in number: not recorded: "*N* recorded *u* deposit(s) of this amount of the
   asset in the transaction, not naming the depositor, and the transaction made *i* transfer(s)
   of that amount into it from outside it: a record that does not name the depositor is paired
   with a transfer only when there are as many of each".
5. The bridge must pass on *Y* (24e). The result is *U*.

**24b. Wormhole's records that name their caller** (ADR-0033), in *X* for *k*:
1. *V* is the records of *R* in *X* that cover *k*. If one has no depositor: not recorded: "*N*
   recorded deposits of this amount of the asset in the transaction that name the depositor and
   others that do not: which is this transfer's is not shown". *Mine* is those whose depositor is
   *F* itself (never its alias).
2. *I* = into(*X*, *k*). No transfer of *I* is from *F* to *B*: not recorded: "this transfer is
   not among the transaction's transfers of the asset into *N* from outside it".
3. *o*, the transfers of *I* from *F*, differs from the number of *Mine*: not recorded: "*N*
   recorded *m* deposit(s) of this amount of the asset naming this sender as its depositor, and
   the sender made *o* transfer(s) of that amount into it in the transaction: a record is paired
   with a transfer only when there are as many of each".
4. *I* and *V* differ in number: not recorded: "*N* recorded *v* deposit(s) of this amount of the
   asset in the transaction, and the transaction made *i* transfer(s) of that amount into it from
   outside it: a record is paired with a transfer only when there are as many of each".
5. The bridge must pass on *X* (24e). The result is *Mine*.

**24c. Ether paid for records of WETH** (ADR-0032 point 3), for *k*:
1. *U* as 24a step 1 in *W* for *k* (with its two reasons).
2. The lookup is `internal_unlisted`: not recorded: "*N*'s record is of WETH and does not name the
   depositor, and the source lists no ether moved by contracts on *chain*: whether its contracts
   wrapped this ether is not known".
3. *W* is of the bridge: not recorded: "*N*'s record is of WETH, and the WETH contract is labelled
   as one of its contracts: not paired".
4. *E* = into(native, *k*). No transfer of *E* is from *F* to *B*: not recorded: "*N*'s record is
   of WETH and does not name the depositor, and this transfer is not among the transaction's
   transfers of ether into it from outside it".
5. The **wraps** are the lookup's transfers of token *W* from *W*, of amount *k*, to an address of
   the bridge, in lookup order. Their number differs from *E*'s: not recorded: "*N*'s record is of
   WETH, and its contracts were credited *w* wrap(s) of this amount of ether in the transaction,
   which made *e* transfer(s) of that amount of ether into it from outside it: ether is paired
   with a wrap only when there are as many of each".
6. For each contract the wraps credit, in text order: if *R* has a record of ether (any amount)
   made by it: not recorded: "*N*'s contract *c* was credited a wrap of this amount and also
   recorded a deposit of ether in the transaction: whether the ether it wrapped is this transfer's
   is not shown"; if its ether transfers to *W* of amount *k* are fewer than its wraps: not
   recorded: "*N*'s contract *c* was credited *w* wrap(s) of this amount and paid the WETH contract
   *p* transfer(s) of that amount of ether in the transaction: what it wrapped is not shown".
7. The bridge must pass on ether (24e).
8. *I* = into(*W*, *k*); its number differs from *U*'s: not recorded: "*N* recorded *u* deposit(s)
   of this amount of WETH in the transaction, not naming the depositor, and the transaction made
   *i* transfer(s) of that amount of WETH into it from outside it (its wraps among them): a record
   that does not name the depositor is paired only when there are as many of each".
9. The bridge must pass on *W* (24e). The result is *U*, and the wrap: WETH *W*, the first wrap's
   index and recipient (`credited`), `others` the number of wraps less 1, nothing returned, no
   message fee.

**24d. Ether into Wormhole's token bridge** (ADR-0033), for *k*:
1. *H* is Wormhole's records of *R*, in record order; *T* the first's contract (the token bridge).
   One made by another contract: not recorded: "*N*'s records in the transaction were made by more
   than one contract: not paired".
2. *B* is not *T*: not recorded: "*N*'s records are its token bridge's (*T*), which wraps the ether
   paid into it; this ether went to *B*, another of its contracts: not paired".
3. The lookup is `internal_unlisted`: not recorded: "the source lists no ether moved by contracts
   on *chain*: whether *N*'s token bridge wrapped this ether is not known".
4. *W* is of the bridge: not recorded: "*N*'s records are of WETH, and the WETH contract is
   labelled as one of its contracts: not paired".
5. The **core** is the first record's relay, and *f* the message fee: unless the core exists and
   every record of *H* has the same message fee, stated (a record without Wormhole's message, or
   whose fee is not stated, counts as one without), not recorded: "the message fee of *N*'s core
   contract at the block was not read the same before the block and after it: how much of the
   ether the token bridge passed on to it is not known".
6. The **split** of *a* wei: with *n* = *a* − *f* (none if *a* < *f*) and *r* = *n* mod 10¹⁰, it
   is (*r* sent back, *n* − *r* wrapped) when *n* > *r*, else none.
7. The **moves** are the lookup's ether transfers to or from *T* whose sender is not their
   recipient, in lookup order. For each move to *T*, in order: its sender is of the bridge: not
   recorded: "*N*'s contract *s* sent ether to its token bridge in the transaction: how the token
   bridge's ether was used is not shown"; its amount is *f* and *f* > 0: (core, *f*) is
   **expected**; else its split is none: not recorded: "*N*'s token bridge was paid *a* wei by *s*
   in the transaction, which it does not wrap (not more than one of Wormhole's units, 10^10 wei,
   beyond the core's message fee of *f* wei): how its ether was used is not shown"; else with its
   split (*r*, *w*): (its sender, *r*) is expected when *r* > 0, (*W*, *w*) is expected, (core,
   *f*) is expected when *f* > 0, and *w* is a **wrap amount**.
8. The moves from *T*, as (recipient, amount), differ from the expected ones as multisets: not
   recorded: "*N*'s token bridge's moves of ether in the transaction are not those its code makes
   for the ether paid into it (to each caller the part below Wormhole's units of 10^10 wei, the
   core's message fee of *f* wei to the core, the rest to WETH): how its ether was used is not
   shown".
9. The **credits** are the lookup's transfers of token *W* from *W* to an address of the bridge.
   Their amounts differ from the wrap amounts as multisets, or one credits another address than
   *T*: not recorded: "*N*'s contracts were credited *c* wrap(s) by WETH in the transaction, not
   the *w* its token bridge's code makes of the ether paid into it, of the same amounts: what it
   wrapped is not shown".
10. No move is from *F* to *T* of amount *k*: not recorded: "this transfer is not among the
    transaction's transfers of ether into *N*'s token bridge: not paired".
11. *f* > 0 and *k* = *f*: not recorded: "this ether is the message fee of *N*'s core contract at
    the block (*f* wei, read from it), which the token bridge passed on to the core, as it does
    with a message it publishes: not a deposit".
12. (*r*, *w*) is *k*'s split. *Wrapped* is "*N*'s token bridge sent *r* wei of this ether back and
    wrapped *w* wei" when *r* > 0, else "*N*'s token bridge wrapped *w* wei of this ether". *V* is
    the records of *H* of token *W* that cover *w*. None: not recorded: "*wrapped* as WETH, and none
    of its records in the transaction is of that amount of WETH (with its fee)".
13. *I* = into(*W*, *w*). If a record of *V* has a depositor: if another has none, not recorded:
    "*wrapped* as WETH, and *N* recorded deposits of that amount of WETH that name the depositor
    and others that do not: which is this transfer's is not shown"; *Mine* is those whose
    depositor is *F*; *o* is the transfers of *I* from *F* plus *F*'s ether transfers to *T* whose
    split wraps *w*; *o* differs from the number of *Mine*: not recorded: "*wrapped* as WETH, and
    *N* recorded *m* deposit(s) of that amount of WETH naming this sender as its depositor, which
    paid it *o* such amount(s) of ether or WETH in the transaction: a record is paired only when
    there are as many of each"; the paired records are *Mine*. Else they are *V*.
14. *I* and *V* differ in number: not recorded: "*wrapped* as WETH, and *N* recorded *v*
    deposit(s) of that amount of WETH in the transaction, which made *i* transfer(s) of that
    amount of WETH into it from outside it (its wraps among them): a record is paired only when
    there are as many of each".
15. The bridge must pass on *W* (24e). The result is the paired records and the wrap: WETH *W*,
    of the credits of *w* the one with the lowest index (of equal ones the first in lookup order)
    for its index, `credited` *T*, `others` the credits of *w* less 1, `returned` *r* when *r* > 0,
    `message_fee` *f* when *f* > 0.

**24e. The bridge passes on asset *Y*** (ADR-0032 point 2), or not recorded with the first reason:
1. The **moves** are the lookup's transfers in *Y* whose sender is not their recipient and whose
   sender or recipient is of the bridge, ordered by index (equal indexes in lookup order). The
   **recording contracts** are the contracts of *R*'s records in *Y*.
2. The first move from a recording contract to an address of the bridge: "*N*'s contract *s*,
   which made a record of the asset, sent some of it to its contract *t* in the transaction: what
   paid the records is not shown".
3. For each recording contract *c*, in text order: for each of its records in *Y*, in record
   order, what it took is its amount plus its stated fee; a record with an unstated fee (or whose
   sum passes 2¹²⁸ − 1): "*N*'s contract *c* made a record of the asset that does not state what
   it took: what paid its records is not shown". Then if what its records took and the amounts of
   the moves to *c* differ as multisets: "*N*'s contract *c* made *r* record(s) of the asset and
   received *p* transfer(s) of it in the transaction, not one of each record's amount: what paid
   its records is not shown".
4. Every other contract of the bridge keeps a list of amounts, empty at first. Through the moves
   in order: a move from such a contract removes one entry equal to its amount from the sender's
   list, and with none: "*N*'s contract *s*, which made no record of the asset, did not pass on
   what it received of it: it sent an amount it had not received before in the transaction (from
   a balance it held): what paid the records is not shown"; then a move to such a contract adds
   its amount to the recipient's list.
5. The first contract, in text order, whose list is not empty: "*N*'s contract *c*, which made no
   record of the asset, did not pass on all it received of it in the transaction: what paid the
   records is not shown".

**25. Arrivals.** Reading where a recorded deposit or withdrawal arrived (§4.4, ADR-0026,
ADR-0027) is not part of the trace: the app does it after the trace, on the other chain, from the
record's own references (`read_arrivals`), and it sets each exit's arrival. These rules give the
report as the trace makes it, every exit without an arrival. A reference may add one case: an
exit recorded with `identical` above 0 whose record has a withdrawal reference or an arrival
reference gets the arrival "not known": "the transaction has *n* identical *withdrawals* (with a
withdrawal reference) or *deposits* (else), each with its own transaction on *chain*: which of
them is this transfer's is not known" (*n* = `identical` + 1; *chain* the withdrawal's chain, else
the arrival reference's). Every other outcome (arrived, not delivered, not known with another
reason) is a fact of the other chain that the recording does not hold in full (it keeps only the
arrivals found, `arrivals`, without what was read to find them or the other outcomes): it is
outside these rules and is checked by "Check secondary source" there.

**26. Arbitrum One, OP Mainnet and Base.** Traced as Ethereum by rules 1 to 25 (Ethereum's
history order, the zero address `0x0000000000000000000000000000000000000000`, native coin ETH;
with labels, only the labels listed for that chain, rule 19; bridge records there are
withdrawals to Ethereum, matched by rule 24 like deposits, never by alias), except:
- Backward, on OP Mainnet and Base, the zero address at a native-coin key ends "Brought from
  Ethereum: ETH credited by a deposit through the *chain* portal" (*chain* "OP Mainnet" or
  "Base"), kind `mined`, a fact, instead of "Newly issued ETH" (on Arbitrum One, and for tokens,
  "Newly issued *symbol*").
- A native history may list unlisted ether (rules 27 to 29). Their sources list it on Arbitrum
  One and OP Mainnet, where they do not list ether moved by contracts; the rules apply wherever a
  page lists some, on any chain.

**27. Unlisted ether.** A page of a native-coin history may list **pieces** of unlisted ether:
a run of blocks (first and last), whether more ether reached the address than the page lists
(in) or more left (out), and how much. A history keeps the pieces of every page read, in page
order and within a page in its order, less those whose first block is after the as-of block (a
later last block is cut by rule 28). A traced inflow is **missing** from the history when the
history has no incoming transfer of its transaction from its sender (its other side) of its
transfer's amount; placing then counts that transfer's whole amount, whatever share of it is
traced. Placing counts the same traced inflows as the replay: those below the hop limit (an
inflow at the limit is other funds in the replay, rule 5, so its ether is placed like any other
untraced inflow). A native-coin key whose
history has pieces is **placed** at every work step that reaches rule 4 step 4b or rule 10 step
4b; a token key, or one without pieces, never is.
1. The address's facts are read first (rule 13 e). If they say it holds contract code (a
   smart-contract wallet too), or the read failed, its pieces are not placed, since its ether can
   also leave unlisted. Each piece, in the key's order, is **explained** when it is in and its
   amount equals the sum (stopping at 2¹²⁸ − 1) of the transfer amounts of the key's traced
   inflows below the hop limit that are missing from the history and in a block from its first
   to its last (backward a key has no traced inflows: the sum is 0); the first piece not explained ends
   the key "Not followed: *text*, so when it moved is unknown" (rule 29, the piece as the key
   holds it, its last block not cut to the as-of block); with every piece explained the step
   goes on with no placed pieces.
2. Otherwise the pieces are placed by balance (rule 28).

**28. Placing by balance.** The data are the address's native balance after a block, as the
source gave it (recorded in `balances`). The balance before block 0 is 0 and is not read. Each
balance is read once per address and kept for the whole trace; at most `MAX_BALANCE_READS` (200)
are read per address over the whole trace, and a balance needed after that, not read before,
makes the placement fail as **too many**.
- The **listed movements** are the history's movements (rule 2) with their block: an incoming
  transfer adds its amount, an outgoing transfer or a fee takes its amount. The **markers** are
  the blocks of the outgoing transfers and fees; backward, unless the rule is pro rata or poison,
  also of the incoming transfers; forward, also of every traced inflow of the key below the hop
  limit, each of which counts its transfer's amount as **missing** when it is missing from the
  history (rule 27), else 0. Markers are sorted, each block once.
- The unlisted amount of blocks *a* to *b* is the balance after *b*, less the balance after
  *a* − 1, less the sum of the listed movements in *a* to *b* (the balance after *a* − 1 is read
  before the one after *b*). This arithmetic is signed; amounts and balances past 2¹²⁷ − 1 count
  as 2¹²⁷ − 1, and the sums and differences stop at ±(2¹²⁷ − 1), never wrap.
- A work list holds runs (*a*, *b*, *P*), started with the key's pieces in order, each its own
  *P*, the **piece being placed**; the first is taken first. Taking (*a*, *b*, *P*): *b* is cut
  to the as-of block, and if *a* > *b* the run is dropped. *d* is the unlisted amount of *a* to *b*
  (a read that fails or is too many makes the placement fail, naming *P*, whose amount is known,
  and the run *a* to *b* being read, whose amount is not). *d* = 0: the run is dropped. Else *p* is the
  piece (*a*, *b*, in when *d* > 0 else out, |*d*|). An out piece makes the placement fail as
  **left**, naming *p*. When the missing amounts of the traced inflows in blocks *a* to *b* add up
  to *p*'s amount, *p* is **kept** (it is those inflows, already added where they arrived, rule
  5). Else, with no marker in *a* to *b*, *p* is kept and is **other** ether (an untraced
  inflow). Else if *a* = *b*, the placement fails as **same block**, naming *p*. Else, with *m*
  the marker at 0-based position ⌊*n* ÷ 2⌋ of the *n* markers in *a* to *b*, the runs (*a*,
  *m* − 1, *p*) if *m* > *a*, (*m*, *m*, *p*) and (*m* + 1, *b*, *p*) if *m* < *b* are taken next,
  in that order, before the rest of the list.
- A placement that succeeds: the kept pieces, in the order kept, become the key's pieces (the
  next placement starts from them), and the other ones are what the replay uses (rule 29). The
  first placement of an address that gives at least one other piece adds 1 to the report's
  `unlisted_placed` (once per address). A placement that fails ends the key "Not followed:
  *text*" (rule 29) followed by: same block ", in a block where the address also moved ether or
  traced funds reached it: their order within the block is unknown"; left ", so when it moved is
  unknown" (both with *p* as the piece); too many ", and placing it in *run* would take more than
  200 balance reads"; a failed read ", and its balance could not be read to place it in *run*
  (*error*)" (both with *P* as the piece; *run* "block *a*" or "blocks *a* to *b*", the run being
  read; a reference never meets a failed read: the recording lacks the balance). The key's pieces
  are then unchanged; the balances read stay read.

**29. Placed ether in the replay, and its texts.** The *text* of a piece is "*amount* *symbol*
more reached this address" (in) or "*amount* *symbol* more left this address" (out), then " in
block *a*" when its first and last block are one, else " in blocks *a* to *b*", then " than its
listed transfers show (its balance says so); *source* does not list ether moved by contracts".
*amount* is in the key's asset's decimals, with a decimal point only when needed and no trailing
zeros (1500000000000000000 wei of ETH is "1.5"); *source* is the name of the trace's data source
(`AccountProvider::name`: in a recording its `tx_source`, so a replay names the source the live
trace named; a recording without `tx_source` names "replay"). A lead whose title is "Not followed: …"
from rules 27 to 29 has kind `unexplored` with stop `unlisted` and, as its detail, the title
after "Not followed: "; it is made by rule 9 (ending a key) or below, and its claims are §6's for
leads not followed.
- **Forward** (rule 5): each other piece is an incoming transfer of other funds, after every
  movement of its last block (and after the traced inflows rule 5 sorts in or moves there). Its
  funds are other funds under every rule and in the lower bound (§5.1).
- **Backward** (rule 10 step 5): each other piece is a source. Sources are numbered: the
  history's incoming transfers in history order, then the other pieces in order of their last
  block (of equal ones, the order kept); this numbering is "source order" and "first"/"latest" in
  §5.1 (this numbering, not the replay's order, decides pro rata's remainder and those ties; it
  is kept as it is). In the replay a piece comes after every movement of the history in a block up to its last
  block and before the movements of later blocks; pieces between the same two movements come in
  numbering order. Route order (Terms) moves only the history's incoming transfers. A piece's part
  of a traced outflow is computed as any source's (weights, `certain`, mixing point). If its seed
  equivalent is below the minimum branch it is added to below-threshold, and no small branch is
  listed. Otherwise it is a lead at this key: "Not followed: *text*, so who paid it is unknown",
  with the part's amount, seed equivalent, `certain` and mixing point; a source one hop back, as a
  source flow is: hop count the traced outflow's plus 1, its path (no transaction added: who paid
  is not listed), transaction, other side and time the traced outflow's. A key has one such lead
  per title: a later part with the same title (the same piece, of any traced outflow, at any
  step) joins it: amounts, seed equivalents and `certain` parts add up (each sum stops at
  2¹²⁸ − 1); when the part's hop count is lower, the lead takes the part's hop count, path,
  transaction and other side (of equal ones the first stays); its time becomes the earlier; it
  takes the part's mixing point if it had none (its claim then becomes the allocation inference
  of §6).
