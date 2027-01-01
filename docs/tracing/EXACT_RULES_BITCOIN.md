# A Bitcoin trace, rule by rule

> **This page is part of [TRACING.md](../TRACING.md)**, kept in a file of its own only for its length. Where the
> code, the tests or the decision records say "TRACING.md", they mean these rules too, and a section number (§) that
> is not on this page is a section of TRACING.md, whose section links to the page with its exact wording.

Both parts belong to [§2](../TRACING.md#2-endpoints-where-tracing-stops).

## How tracing proceeds (implemented for Bitcoin)

- Branches are followed **largest amount first**, so a limited budget goes to the biggest
  flows; of equal amounts, the one whose key comes first as text: forward the coin
  (`txid:vout`, so output 10 of a transaction comes before its output 2), backward the
  transaction id. Limits: `--max-hops` (default 12, for a trace back 8), `--max-txs` (default
  150, for a trace back 100; ADR-0178), and a minimum
  branch size (default 0.1% of the traced amount, rounded down, at least 1,000 sats; for
  traces under 100,000 sats the floor is 1% of the amount, rounded down, and never under
  1 sat). A minimum larger than the traced amount, or a continuation share larger than the
  start, is refused rather than clipped.
- The **seed address is never treated as an endpoint**, also when funds come back to it later
  (change to itself): you chose to trace from it, even if it is busy or labelled (scam
  collection addresses often are), and forward no transaction it goes into is a service stop
  either: not its sweep together with many other addresses (a scammer gathering victims'
  payments looks the same; the note on the edge says both readings), nor a batch payout from
  it. Its label, if any, is listed. One exception, forward and with labels (ADR-0105): where
  at least three of the *other* addresses spent together with the seed address carry a label
  the trace stops at, and every such label on those others names one service, whatever the seed address's own label says, the
  second reading is gone (an owner gathering funds would hold the service's labelled addresses
  too). The transaction is then judged like any other: where its shape is a service's, the
  trace ends there with the lead "Likely ‹service›: …" at the seed address (`label.same_wallet`,
  the lower of the shape's and the label's level). A label on the seed address alone never
  does this, nor do any labels in a trace the person asked to take on past that end (`past_start`, "Trace onward through
  this service", ADR-0162), and one or two labelled addresses do not either (they could be another party's
  inputs in a transaction two parties build together). Measured on held-out labels: the same
  service at 130 of 131 addresses where the two sides' labels have unrelated sources (the one
  other is the same company's mining pool; ADR-0105, recomputed with no request by
  `cargo run --release -p ct-verify --example same_wallet_eval`). A second exception, with
  labels: a start coin that a service spent in one of its own payouts, known by the address the
  payout returned its change to, ends there too (ADR-0125, "Labels during a trace"). Traced from a **whole transaction** (either direction),
  the start addresses are its inputs' addresses (the sender's: change back to them is
  theirs): never endpoints, and never checked. Backward, a start transaction that is a
  service payout does stop: that is where the funds came from; a consolidation at the start
  does not (its inputs are; a service spend, many addresses paying several recipients, counts
  as a consolidation here). Tracing forward from a **whole transaction**, its outputs are
  where the funds went: each is checked like any other address (an output to a labelled
  exchange is an endpoint at hop 0).
- **Hops** are counted the same way in both directions: a lead is at most `max-hops`
  transactions away from the seed, not counting steps along a peel chain (§3.4). Each coin
  (backward: each transaction) keeps the shortest route by which the funds reached it, the
  one through the fewest transactions (of equally short ones, the first found), and its hop
  count and path always agree. Branches are followed largest first, so a coin can first
  arrive by a long route: one stopped at the hop limit is checked again at the end and
  followed if a shorter route reached it meanwhile. Forward, the change of a peel step adds
  no hop toward the limit and every other output adds one; backward, going back from a peel
  step whose traced outputs are all its change to the transactions that funded it adds none,
  and every other step back adds one.
- **Backward**, each traced output of a transaction is credited only with what it received,
  and a whole transaction traced back is drawn as the transaction itself. Funds from a
  CoinJoin or a service payout are drawn as coming from that transaction (not from one of
  its input addresses); funds entering a CoinJoin are drawn coin by coin. The traced outputs
  of one transaction waiting in the queue are one branch: its amount is their sum (it is
  ordered, and compared with the minimum, by that sum), and where it stops it gives one lead
  per traced output. An input's address is checked when its share is passed back (never a
  start address; a share under the minimum only against what is already known); a busy
  wallet there is the endpoint of that share.
- Small amounts that reach an address already known as an endpoint count toward it.
- Transactions fetched only to look at (the age of a consolidation's inputs, whether they
  came out of CoinJoins, who funded them, whether a payout's inputs are newly mined: the
  samples of §3.3 and §3.3a) do not use the trace's transaction budget. They have their own
  allowance: at most `max-txs` distinct transactions are read as samples. One already fetched
  to follow funds, or already read as a sample, costs nothing; one that could not be read is
  not counted (it is asked for again when next needed). The reverse does not hold: a
  transaction only sampled still needs the transaction budget when funds are followed into
  it, and is then fetched again and counted in `txs_examined`. For a consolidation or service
  spend (§3.3a), a sample past the allowance stops the branch as "not followed: budget" and
  one that cannot be read as "not followed: data error" (forward at the coin, backward at
  each traced output), except at the start (see "Data errors"); when several samples of one
  transaction fail, the first failure in reading order gives the stop reason. For a mining
  payout (§3.3) a sample that cannot be read means only that it is not a mining payout.
- **Accounting always balances:** leads + fees + small branches = the traced amount.
  Forward, fees go to "fees". In both directions what rounding loses (a few satoshis) is
  counted with fees too: shares are rounded down (section 5), so no coin is credited with
  more than it holds.
- Leads that stop because of limits or data errors are reported as **not followed**,
  separately from real endpoints. They and funds at rest are one lead per coin
  (`txid:vout`), so each can be continued, or frozen, exactly.
- Branches under the minimum are counted as "small branches"; the 200 largest are listed with
  their coin (`small_branches`), so they can be traced on their own. Each part under the
  minimum is a small branch of its own: forward one per queue entry (parts of a coin that met
  in the queue are one), backward one per traced output of the branch.
- Funds at rest in an **unconfirmed** transaction are an inference (Medium), not a fact: the
  transaction can still be replaced or dropped. Any lead whose route passes through an
  unconfirmed transaction is at most Medium and says so (in its evidence, or for a label in
  its title: "reached through an unconfirmed transaction").
- **Data errors are never silent.** An address check that fails, a transaction whose
  outputs exceed its inputs, a coin reported spent without its spending transaction, or
  any other bad answer stops that branch as "not followed: data error" with the reason; the
  report counts failed address checks. A check made to decide a transaction's shape (the
  age or origin of its inputs) that fails also stops the branch as a data error (past the
  samples' allowance, as "not followed: budget"): the verdict would otherwise rest on missing
  data. At the start (forward, a transaction whose verdict is at the start: the coin that
  first reaches it is exempt, or an input of it has a start address, exact rules step 10;
  backward, the start transaction when it is a consolidation or service spend) nothing is a
  service stop, so such a check cannot change where the funds go: the branch is followed
  anyway, but not silently. The report counts the transaction once
  (`start_input_checks_failed`), and its edges' note says what could not be checked and why
  (past the allowance, or the data source's error). A stop by you is not counted.
- **One verdict per transaction.** Whether a transaction is a service (sweep, payout) is
  decided once, so every traced input of a sweep gets the same answer. If any input comes
  from the start address, the start-address rules below apply to all of them. (Forward; when
  a sample fails away from the start, no verdict is kept, so the next part reaching the
  transaction tries again. Backward the shape's verdict is worked out each time a branch is
  taken from the queue, from the same samples.)
- **Limits limit requests too.** Once the transaction budget is used up, a coin is followed
  only if where it went is already known: where an output of its transaction went was already
  read (ADR-0119; for the trace itself, not for the score card of §3.2 or the rules of §3.4b and §3.4c), and it
  is unspent (as of the block) or the transaction spending it was already fetched to follow
  funds (one only sampled does not count). Otherwise only labels and earlier checks apply and
  it is "not followed: budget". This holds for a
  coin under the hop limit that is not continuing a peel chain with allowance left; a coin
  at the hop limit is still checked (its address, and where it went), so it is reported as
  an endpoint, at rest or "not followed: hop limit"; backward, inputs' addresses are checked
  as their shares are passed back. Of these lookups only address checks have a budget of
  their own (3 per transaction of the budget, and at least 50); past it only labels and
  checks already made are used (the address is otherwise followed as a plain one) and the
  report says how many were skipped. Reading where a coin went has no budget. Past 200
  branches cut by the budget, they are reported per transaction. Address activity counts
  are cached for 7 days (they only grow), so repeat traces need no lookups.
- **Stopping.** A running trace can be stopped: it reports what it found, and the branches
  still open are "not followed: trace stopped by you".
- A transaction with several traced inputs is processed once per input, so (forward) a coin
  can be reached again after it was followed: that later part goes the same way whatever
  its size (it is never filed as a separate small branch), and the parts of one transfer are
  reported as one flow when they also share the hop and the mixing (parts arriving by
  different routes stay separate flows). "The same way" is the coin's route (the shortest,
  above): a part that comes by a route through fewer transactions brings that route, and the
  hop limit and the peel-chain allowance apply to the route the part carries. So a later part
  that came by a shorter route counting more hops (one not along a peel chain) can stop at
  the hop limit where the first part, along the chain, went on. Backward there is no such
  exception: a branch reaching a transaction that was already taken from the queue is a new
  queue entry, compared with the minimum by its own amount (parts that meet while it waits
  are summed, as above).

## Exact rules for a Bitcoin trace

What follows is precise enough to recompute a Bitcoin report from the data the trace read
(ADR-0035 A.8). It assumes labels are off, as in the short-trace set; with labels, a label
that stops makes an endpoint wherever an address is checked below, titled by the label and
with its claim (see "Labels during a trace"). An address without a label, or with a Low one of a service, takes
the name its keys give it where the trace has read a payment out of it (`label.company_key`, [§3.6](HEURISTICS_BITCOIN.md#36-named-by-a-companys-key)), or the one another address of its one key carries as
a label (`label.same_key`, [§3.7](HEURISTICS_BITCOIN.md#37-named-by-the-same-key-on-another-chain)):
the title is then "Likely ‹service› (‹category›)". With labels, one step also comes between a CoinJoin
and a service's shape (forward between steps 9 and 10, backward between 6 and 7, at the start
too): a transaction that returned its change to a labelled service's change address (said by the label, or counted, ADR-0149) ends the
coin, or the whole branch, as "Labels during a trace" says; its lead's place is that of a
service's, and no sample is read for it. The heuristics are in §3, the arithmetic in §5,
facts and mixing in §6. Titles are given exactly because leads are told apart by them;
evidence texts and edge notes are explanations, not rules.

**The report.** `direction`; `seed` as text (`txid:vout` for one output, `txid → address` for
a payment, the txid for a whole transaction; for several starts "*N* starts: " and each start's
text in the order given, joined by "; "); `seed_amount`, the amount traced; `seed_outputs`;
`allocation` (`pro_rata`); `min_amount`; `config`, the settings as given; `leads`; `flows`;
`small_branches`; `labels_seen` (empty without labels); `stats`.

**The start.**
- The seed outputs: the chosen output; for a payment, every output paying the address, in
  output order; for a whole transaction, every output that is not an OP_RETURN and holds more
  than 0 sats, in output order. The amount is their sum, except backward from a whole
  transaction: the sum of all its outputs (an OP_RETURN's value included).
- As of a block, the seed transaction must be confirmed at or below it.
- A continuation follows `seed_share` sats (0, or more than the amount, is refused); otherwise
  the whole amount. Each seed output's traced part is its value × the traced amount ÷ the
  amount, rounded down, and what that leaves goes to the first. The trace starts mixed (§6)
  when the settings name the mixing an earlier trace found (`mixed_in`), or else when it
  follows less than the whole amount (mixed in the seed transaction). `seed_outputs` lists
  each with its value, its block time and its traced part.
- A whole transaction none of whose outputs outside OP_RETURN holds more than 0 sats (a burn,
  say: all its value paid to an OP_RETURN) has no seed outputs, so `seed_outputs` is empty and
  no listed output carries the amount (what is left has no first output to go to). Forward,
  its amount is 0. Backward, its amount is still the sum of all its outputs (the OP_RETURNs'
  values), and the transaction is traced back with that amount like any whole transaction (a
  burn is traced back to the coins that paid for it). An amount of 0 (forward always, backward
  when every output holds 0 sats) is refused under the default minimum, which is never under
  1 sat, and under any minimum above 0 (a minimum larger than the traced amount), as is every
  continuation share (0, or more than the amount); under a minimum of 0 it is traced: forward
  nothing is queued, so the report has no leads, flows or small branches and `txs_examined` is
  1 (the seed transaction); backward the transaction is the one branch, of 0 sats, taken by
  the rules below like any other.
- **Several starts** (ADR-0095). A trace can start from several outputs or payments at once,
  of one transaction or of many: 2 to 200 starts, each one output or the payment to one address
  (never a whole transaction), forward only, never a continuation (no `seed_share`, no
  `mixed_in`); anything else is refused. The starts' transactions are read in the order given
  (each once) and each must be confirmed as of the block, as above. The seed outputs are each
  start's outputs, in the order of the starts (a payment's in output order); an output named
  by two starts is refused. The amount is the sum of all seed outputs, and everything else is
  as from one output or a payment: each seed output is a coin of its own at hop 0 with path
  [its own transaction] and its own transaction's block time, the start addresses are the
  addresses of all seed outputs, and the default minimum branch is taken from the whole
  amount. Unless `--max-txs` is set, the budget is 150 and `TXS_PER_FURTHER_START` (50) more for
  each start after the first (ADR-0178); the app takes no more than 5,000.
- Start addresses: from one output or a payment, the seed outputs' addresses; from a whole
  transaction, its input addresses.
- Forward, every seed output is a coin of its own: hop 0, counted hops 0, path [seed
  transaction], not on a peel chain, mixed as the start is. Backward, the seed transaction is
  one branch at hop 0, path [seed transaction], whose traced outputs are the seed outputs with
  their traced parts, or, from a whole transaction, the transaction itself with the whole
  amount.
- A coin is *exempt* (never an endpoint; forward, no shape of a transaction it goes into is a
  service stop, step 10) when it is a seed output of a trace from one output or a payment, or
  its address is a start address. Forward, labels on three other addresses spent with a start address can end it all
  the same ([§3.3b](HEURISTICS_BITCOIN.md#33b-the-wallet-that-spent-the-coin), ADR-0105 and ADR-0162).

**Order of work.**
- The queue holds coins (forward) or branches, a transaction with its traced outputs
  (backward). The entry with the largest amount is taken first (backward: the sum of its
  traced outputs); of equal amounts, the one whose key (`txid:vout`; backward the txid) comes
  first as text.
- A part reaching a coin (a transaction) that is already in the queue joins that entry: the
  amounts add (backward per traced output; a new traced output comes after those already
  there); the entry is mixed as the first part that came mixed was (§6); and it takes the
  new part's route if that is through fewer transactions. The entry's peel-chain flag is that
  of the part that made the entry; parts joining it do not change it.
- Routes: for every coin (transaction) the trace remembers the route through the fewest
  transactions by which any part reached it, with its counted hops and its path (of equally
  short ones, the first found), also after the coin was followed. A part that reaches it by as
  many or more transactions takes the remembered route; one with fewer keeps its own, which is
  remembered from then on.
- Parts held at the hop limit wait until the queue is empty. Then, in the order they were
  held, each whose coin (transaction) now has a remembered route through fewer transactions
  than the part's, with counted hops under the limit, is queued again with that route; each
  other one is "not followed: hop limit". If any was queued again, work goes on; otherwise the
  trace is done.
- Within one step, new parts are queued forward in output order (from a CoinJoin only the
  matched change), backward in input order (from a CoinJoin, the matched changes in the order
  of the traced outputs). Flows and leads are recorded in the order they arise.
- **A part that reaches a seed output** (forward; it can only happen with several starts, when
  one start's funds are paid into the transaction another start is an output of) is not
  queued. The seed output is already traced in full from where it starts, so the part is
  counted there and ends here, never followed twice: its flow is recorded as any part's, and
  it goes into a lead of kind `unexplored` with stop `at_start`, titled "Not followed twice:
  this is a start of the trace, followed from there", at the seed output (its address, its
  transaction and output index; its `via` that same address, as for every lead at a coin), with the part's amount, hops, path, time (the block time of
  the transaction that paid it) and mixing; one lead per seed output, parts reaching it again
  adding as for any not-followed coin. So leads + fees + below-threshold still equal the
  amount, and the sum of the `at_start` leads is exactly what the starts count twice.

**Forward: one coin.** When a coin is taken from the queue, the first of these that applies
decides:
1. *Small.* Its amount is under the minimum and no part of this coin got past this step
   before: if it is not exempt and its address is already known as an endpoint (an earlier
   address check found a busy wallet), it is that endpoint's lead; otherwise a small branch.
   A coin at or above the minimum, or a later part of a coin that got past this step before,
   goes on whatever its size.
2. *Budget used up* (the transactions fetched to follow funds, the seed included and
   peel-chain steps not, number at least `max-txs`): if the coin's counted hops are under the
   limit, it is not on a peel chain with chain steps left, and where it went is not known (as
   in "Limits limit requests too"): a known endpoint as in step 1, else "not followed: budget".
3. *Address.* Unless the coin is exempt or has no address, its address is checked (§3.3a, busy
   address, then the deposit-forwarding rule; the address-check budget applies to each read):
   an endpoint ends the coin; a failed check is "not followed: data error" (a failed address is
   not looked up again: it fails the same way).
   With address checks off (`check_addresses` false in the settings) no address is looked up,
   counted or skipped, in either direction: only labels apply, here and wherever "what is
   already known" is used (steps 1 and 2, backward step 8), so without labels no address is
   ever an endpoint.
4. *Spend.* The spends of all outputs of the coin's transaction are read at once, the first
   time one is needed. As of a block, a spend in a later block, or not confirmed, is not made.
   No answer for this output, or "spent" without the spending transaction: "not followed: data
   error".
5. *Unspent:* funds at rest.
6. *Hop limit.* Counted hops at least `max-hops`: held (above).
7. *Fetch.* "Fetched" here means fetched to follow funds: a transaction only sampled (§2,
   "Transactions fetched only to look at") is not, so it is fetched again and counts in
   `txs_examined`. The spending transaction is a peel-chain step when the coin is on a peel
   chain, the transaction was not fetched yet and fewer than `max_chain_steps` (default
   `MAX_CHAIN_TXS`, 250) steps were; otherwise it needs the budget, unless it was fetched
   already; without it, "not followed: budget". A failed fetch: "not followed: data error".
   The coin's parts beyond are at hop + 1, with this transaction added to the path.
8. *Inconsistent:* not newly mined and paying out more than its inputs: "not followed: data
   error" at the coin.
9. *CoinJoin* (§3.3, any kind and level): the coin's matched change, if any, is queued as a
   coin (counted hops + 1, not on a peel chain, mixed in the CoinJoin unless already mixed);
   the rest, if more than 0, is the CoinJoin's lead.
    Then, with labels, where that did not end it and the coin is not exempt: a company the change of this
    transaction came home to ([§3.4c](HEURISTICS_BITCOIN.md#34c-the-change-comes-home)). The whole coin is the lead
    "Likely ‹service›: the change went to its wallet" (`label.change_home`) at the coin's address, with this transaction,
    at hop + 1. An answer it needs that cannot be read: "not followed: data error" at the coin, and no answer is kept.
10. *Service:* the transaction's verdict (§3.3a) is a service: the whole coin is the
    service's lead. The verdict is computed once per transaction, by the first part that
    reaches this step there, and every later part gets the same. It is *at the start* when
    that part's coin is exempt or any input of the transaction has a start address. At the
    start no shape is a service stop: a consolidation, a service spend and a batch payout
    are all followed (step 11), with the shape's note on the edges (or a one-owner rule's,
    §3.3a). Away from the start, a consolidation, service spend or batch payout at or above
    the stop level for which no one-owner rule holds is a service. The one-owner rules'
    samples are read in both cases (§3.3a). A sample that cannot be read stops the coin away
    from the start ("not followed: budget" or "data error", by the first failure, as in "How
    tracing proceeds") and keeps no verdict, so the next part reaching the transaction
    computes it again; at the start the verdict is kept, the transaction is counted once in
    `start_input_checks_failed` and its edges' note says what could not be checked.
    Away from the start, a transaction that is no service by this (a High or Medium Whirlpool
    Tx0 left out) is one all the same where the rule of the wallet that spent the coin holds
    ([§3.3b](HEURISTICS_BITCOIN.md#33b-the-wallet-that-spent-the-coin)): the whole coin is then the lead
    "Likely service: spent from the same wallet as a busy address" (`service.same_wallet`) at
    the coin's address, with this transaction, at hop + 1. It is part of the one verdict. An
    address it needs that cannot be read: "not followed: data error" at the coin, and no verdict
    is kept.
    Last, where that and (with labels) the rule of a labelled address spent with the coin (§3.3b)
    end nothing and the coin is not exempt: a wallet that pays many people in batches
    ([§3.4b](HEURISTICS_BITCOIN.md#34b-a-wallet-that-pays-many-people-in-batches)). The whole coin is then
    the lead "Likely a wallet that pays many people in batches" (`service.batch_run`) at the
    coin's address, with this transaction, at hop + 1. A payment it needs that cannot be read:
    "not followed: data error" at the coin, and no answer is kept.
11. *Ordinary.* The coin's amount is shared over the outputs (§5). Each output whose part is
    more than 0 is queued as a coin: its address, hop + 1, the path, the transaction's mixing
    (§6); counted hops + 1, except the change of a peel step (§3.4), which adds none and is on
    the peel chain. In a High Whirlpool Tx0 (§3.3) the premix outputs are not queued: their
    parts together are the Tx0's lead. The fee total follows the transaction's rounding loss
    (§5).

**Backward: one branch.** When a branch is taken from the queue, the first of these that
applies decides:
1. *Small:* its amount under the minimum: each traced output is a small branch. (Its
   addresses were looked at when the shares were passed back.)
2. *Hop limit:* counted hops at least `max-hops`: held (above), nothing fetched.
3. *Fetch* as forward step 7 (a peel-chain step when the branch is on a peel chain); without
   the budget, each traced output is "not followed: budget"; a failed fetch, "not followed:
   data error" at each.
4. *Inconsistent:* "not followed: data error" at each traced output.
5. *Newly mined:* each traced output is newly mined.
6. *CoinJoin* (§3.3): each traced output matched as a participant's change is traced back
   through that participant's input with its whole traced amount: the input's address is
   checked as any input's (step 8), and if it is not an endpoint the input's coin is queued as
   a branch at its funding transaction (hop + 1, counted hops + 1, not on a peel chain, mixed
   in the CoinJoin unless already mixed). The other traced outputs, if they hold more than 0,
   are the CoinJoin's lead.
7. *Service:* the shape (§3.3a) is a consolidation, service spend or batch payout at or above
   the stop level for which no one-owner rule holds, and this is not the start transaction
   (hop 0) as a consolidation or service spend; a batch payout at the start stops: one lead
   at the transaction for the whole branch, a mining pool payout when §3.3's rule holds (batch
   payouts only), else a service. Backward nothing is kept per transaction: this is worked out
   each time a branch is taken from the queue (samples already read cost nothing again). The
   one-owner rules' samples are read also at the start transaction (§3.3a). A sample that
   cannot be read makes each traced output "not followed" (budget or data error, by the first
   failure), except at the start transaction as a consolidation or service spend, which is
   followed (step 8), counted in `start_input_checks_failed`, with a note on its edges.
   Where the shape does not stop it, the rule of the wallet that spent the coin is asked
   ([§3.3b](HEURISTICS_BITCOIN.md#33b-the-wallet-that-spent-the-coin)), except in a Tx0, for a
   consolidation or service spend that is the start transaction, whatever its level, and
   where an input has a start address: where it holds, the branch is one lead at the transaction
   ("Likely service: spent from the same wallet as a busy address", `service.same_wallet`), drawn
   as a service's payout is. An address it needs that cannot be read makes each traced output
   "not followed: data error".
8. *Ordinary.* The traced outputs, in the order they joined the branch, are shared over the
   inputs (§5); an input's share is the sum of what they raise it by; the fee total follows
   the transaction's rounding loss. Then for each input in input order whose share is more than
   0: a start address is passed back unchecked; a share at or above the minimum has its address
   checked (an endpoint is that share's lead; a failed check is "not followed: data error" at
   the input's coin); a smaller share is looked up only against what is known. Unless it ended
   there, the share is queued as a branch at the input's funding transaction (the one that
   created the input's coin), whose traced output is that coin: hop + 1, path + the funding
   transaction, the transaction's mixing (§6); counted hops + 1, unless the branch goes back
   along a peel chain (§3.4), then + 0 and on the chain.

**Leads.** Kinds as in the report: `endpoint`, `at_rest`, `mined`, `unexplored` (not followed)
with its stop reason (`hop_limit`, `budget`, `error` with the reason, `stopped`, and `at_start`
for a part that reached a seed output, see "Order of work").

| Lead | Kind | Title | Category | Address | Transaction; output | Hops; path | Claim before mixing |
|---|---|---|---|---|---|---|---|
| Busy wallet (forward at a coin, backward at an input) | endpoint | Likely service (busy wallet) | unknown service | the address | forward the coin's transaction, backward the input's funding transaction; none | forward the coin's; backward the branch's + 1, path + funding transaction | inference, Medium or High (§3.3a) |
| Swap network's vault (forward at a coin, §3.8) | endpoint | Likely THORChain (bridge): vault; Likely Maya Protocol (bridge): vault; without a network: Likely a swap network's vault, built like THORChain | bridge | the address | the coin's transaction; none | the coin's | inference, Medium |
| Deposit address (forward at a coin, §3.3a) | endpoint | Likely service: deposit address; with a label that names the sweeping service (§3.3a): Likely ‹label title›: deposit address | unknown service; with that label, its category | the address | the coin's transaction; none | the coin's | inference, Medium (with a label, at most the label's level) |
| Funds at rest | at_rest | Funds at rest (unspent); as of a block: Funds at rest (unspent as of block N); a coin not confirmed: Funds at rest (unconfirmed) | none | the coin's | the coin | the coin's | fact; not confirmed: Medium inference |
| Not followed at a coin (forward) or an input (backward) | unexplored | Not followed: hop limit reached / transaction budget used up / data error (reason) / trace stopped by you | none | the coin's | the coin | forward the coin's; at an input as a busy wallet there | fact |
| Not followed at a branch's traced outputs (backward), one each | unexplored | as above | none | the output's | the transaction; the output (none for a whole transaction) | the branch's | fact |
| CoinJoin, forward | endpoint | Likely mixed in ‹kind› | mixer | none | the CoinJoin | the coin's + 1, path + CoinJoin | inference, the kind's level |
| High Whirlpool Tx0, forward | endpoint | Likely entering Whirlpool: ‹N› premix outputs (‹pool› BTC pool) | mixer | none | the Tx0 | the coin's + 1, path + Tx0 | inference, High |
| Service, forward | endpoint | Likely service: deposit swept together with ‹N − 1› other addresses (a consolidation or service spend of N distinct input addresses); Likely service: wallet paid out in a batch payout to ‹N› addresses | unknown service | the coin's | the service's transaction | the coin's + 1, path + it | inference, the shape's level |
| Newly mined, backward (one per traced output, merged by place as below) | mined | Newly mined coins (block ‹height›) | none | the output's | the coinbase; the output | the branch's | fact |
| CoinJoin, backward | endpoint | Likely came out of ‹kind› | mixer | none | the CoinJoin | the branch's | inference, the kind's level |
| Mining pool payout, backward | endpoint | Likely mining pool payout: newly mined coins (a label on an input in brackets, §3.3) | mining pool | none | the payout | the branch's | inference, High or Medium (§3.3) |
| Service, backward | endpoint | Likely service: funds sent in a ‹shape› | unknown service | none | the transaction | the branch's | inference, the shape's level |

‹kind› is one of "Whirlpool-style CoinJoin", "WabiSabi CoinJoin (Wasabi-style)", "CoinJoin
(equal-output pattern)", "chip split (ChipMixer-style)". ‹shape› is "consolidation of N
addresses", "N addresses spent together to M recipients" (a service spend, more than two
recipients) or "batch payout to N addresses". In the Tx0's title ‹N› is the number of its
premix outputs, every output at the premix value (§3.3), whatever part each got; ‹pool› is in
BTC without trailing zeros (0.001, 0.01, 0.05, 0.5).
- *Data error reasons* (the text in "Not followed: data error (‹reason›)", which is part of
  the title and so decides which parts merge). Found by the trace itself: "transaction ‹txid›
  pays out more than its inputs: inconsistent data" (forward step 8, backward step 4) and "the
  data source reports this coin spent without the spending transaction" (forward step 4).
  From a failed request, the data source's error message as given (in a replay, as recorded),
  with "address check failed: " before it for an address check and "could not check this
  transaction's inputs: " before it for a sample; a failed fetch of a transaction or of a
  coin's spends has the message alone (a spends answer without this output: "unexpected
  response from ‹the data source's name›: no spend record for ‹txid›:‹output›"). A stop by
  you is never a data error.
- *Claims.* A fact is `Fact`. An inference names its heuristic, fixed per lead: a busy wallet
  `service.busy_address`; a deposit address `service.deposit_address`; a swap network's vault `service.swap_vault`; a wallet that pays in batches `service.batch_run`; a CoinJoin `coinjoin`; a High Tx0 `coinjoin.whirlpool_tx0`; a service
  by shape `service.tx_shape`; a mining pool payout `service.mining_payout`; funds at rest in
  an unconfirmed coin, or a fact made an inference by an unconfirmed route, `unconfirmed`; a
  fact made an inference by mixing `allocation.pro_rata` (§6). (With labels, a label's own
  claim, `label.same_wallet` for a service named from a label or an address in a named service's wallet (ADR-0140:
  with labels, between forward steps 10 and 11, §3.3b), `label.batch_run` for a wallet named by a later coin of it (§3.4b), `label.change_home` for one named by where its change went (§3.4c), `label.change_address` for one known by the
  labelled address its transaction returned its change to, or `label.company_key` or `label.same_key` for an
  address named by its keys.) The level is a rule (the
  table, §6); the evidence texts are explanations.
- *Amount:* what the part brings, with its `certain` part (§5, "The lower bound on Bitcoin").
  A forward CoinJoin's lead gets the coin's amount less its matched change; a service's lead the whole coin (forward) or branch (backward); a Tx0's the
  premix outputs' parts; a backward CoinJoin's the traced outputs that are not matched
  change; a lead at an input, the input's share.
- *Time* (`first_time`): forward, the block time of the coin's transaction for a lead at a
  coin, of the CoinJoin, Tx0 or service transaction for a lead there; backward, of the
  transaction taken from the queue (none for "not followed" at its traced outputs). Merged
  parts keep the earliest; none for a transaction not confirmed.
- *Path:* the route's transactions from the seed, as in the table; `hops` is the route's
  number of transactions after the seed, peel steps included.
- *Via:* forward, the address of the coin being followed (none if it has none), for every
  lead. Backward: at an input, the input's address; at a traced output, that output's
  address; at a transaction (CoinJoin, service, mining pool payout), the address of the
  largest traced output the lead stands for (of equal ones the last in the order they joined
  the branch; none if it has no address); for a CoinJoin, only the outputs that came out of
  the mix count.
- *Mixing* (`mixed_in`, §6): forward, the coin's for a lead at the coin and for a CoinJoin's
  or a service's lead; a Tx0's lead takes the Tx0's (the coin's, or the Tx0 when it mixes).
  Backward, the branch's for a lead at the transaction or at its traced outputs; at an input,
  the transaction's (the branch's, or this transaction when it mixes); at a CoinJoin
  participant's input, the branch's, else the CoinJoin.
- *One lead per kind and place.* Parts make one lead when they share the kind (and stop
  reason), the place (the address, else the transaction), the title and, for funds at rest
  and branches not followed, the coin. The amounts add. The lead keeps the route (hops, path,
  transaction, via) of the first part, until a part with strictly fewer hops brings its own;
  its output stays the first part's (so two traced outputs of one coinbase paying one address
  make one newly mined lead, at the first one's output). It is mixed as its first part was; a
  later mixed part makes an unmixed lead mixed (§6). The time is the earliest; the claim
  otherwise stays the first part's.
- *Past 200 parts cut by the budget* (every "not followed: budget" counts, also a coin's
  later parts and a failed sample's), each further one is filed without address and output,
  so they make one lead per transaction.
- *Order:* largest amount first, then fewer hops, then the order the leads were first made.
- *Two passes at the end.* A lead whose path holds a transaction the trace fetched to follow
  funds (not one only sampled) that is not confirmed (the first such on the path is named): a
  fact becomes a Medium inference ("unconfirmed"), an inference is at most Medium, a label's
  title says "(reached through an unconfirmed transaction)"; the lead's confidence is at most
  Medium. This holds for every lead, funds at rest in an unconfirmed coin included: the coin's
  own transaction is on its path (last), so when an earlier transaction on the path is not
  confirmed either, the evidence names that earlier one as well as the coin's own (if the
  earlier one is dropped or replaced, the coin's transaction goes with it); when the coin's
  own transaction is the first not confirmed, the evidence already names it, once. Then a
  mixed lead whose mixing transaction is neither on its path, nor its own transaction, nor
  the mixing the trace started with, says in its evidence that the mixing happened on another
  route.

**Flows** (`flows`, the graph's edges). Forward, an ordinary transaction gives one edge per
output whose part is more than 0 (a High Tx0's premix outputs excepted), in output order:
from the coin (its address and `txid:vout`) to the output, its part, role "change" with the
guess's level when it is the change found at Medium or more (§3.2), else "payment"; `peel`
when the transaction is a peel step; the transaction's mixing. A High Tx0's premix parts, if
more than 0, then give one "payment" edge to the transaction itself (no address; the coin is
the txid), also with the transaction's mixing (not `peel`). A CoinJoin gives the matched
change's edge first (role "change", High, mixed in the CoinJoin unless already mixed; it is
recorded, and its coin queued, even when its part is 0), then, if the rest is more than 0,
one "payment" edge into the CoinJoin itself with the coin's mixing. A service gives none.
Backward, an ordinary transaction gives, for each traced output in the order it joined and
each input in input order with an increase more than 0, a "source" edge from the input to
the output (a whole-transaction seed's output is the transaction itself), `peel` when the
branch goes along a peel chain. A CoinJoin gives each matched change's edge from the
participant's input (mixed in the CoinJoin unless already mixed), then, if the other traced
outputs hold more than 0 together, one edge from the transaction to each of them (also one of
0 sats), with the branch's mixing; a service or mining payout one edge from the transaction to
each traced output (also one of 0 sats; not to the transaction itself), with the branch's
mixing; newly mined coins none. Every edge carries its transaction, the hop (forward the new
coins' hop; backward the branch's), its block time and a note (for an ordinary transaction:
the channel close, else the verdict's note, else its shape when it has one). Edges that agree
on transaction, from and to (coin and address), hop and mixing are one edge: their amounts
add, in the order first made, with the first's role, peel flag, note and time.
A "change" edge's role also carries `evidence`, what picked the output: the signals of §3.2
that voted for it or, in a CoinJoin, how the change was matched by amount (§3.3). Like the
other evidence texts it is an explanation, not a rule (a transaction's page
shows its signs at Advanced); a report saved before it was recorded has none.

**Small branches.** Forward, one per coin taken from the queue at step 1: the coin, its
address, amount, hop and mixing. Backward, one per traced output of a branch at step 1: the
transaction, the output, its address and amount, the branch's hop and mixing. Listed largest
first, then by fewer hops, then in the order found; the first 200 are listed, all are counted
in `below_threshold`.

**Counts** (`stats`). `txs_examined`: distinct transactions fetched to follow funds (the seed
and peel-chain steps included; samples not). `addresses_checked`: address lookups made,
failed ones included. `fees` (§5). `below_threshold`. `peel_steps`: forward, each part going
through a peel step; backward, each branch going back along a peel chain. `budget_exhausted`:
some lead is "not followed: budget". `address_checks_failed`: lookups that failed (not a stop
by you). `address_checks_skipped`: each time an address not checked yet was to be checked past
the address-check budget. `chain_txs`: peel-chain steps fetched. `start_input_checks_failed`
("Data errors are never silent").
