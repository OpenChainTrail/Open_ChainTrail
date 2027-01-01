# Bitcoin rules, exactly

> **Part of [TRACING.md](../TRACING.md)**, which has the short version. This wording is the one the code follows. Section numbers (§) not on this page are sections of TRACING.md; numbers in capitals are constants in the code.

## Labels during a trace

- A labelled address **stops** the trace if its category is an endpoint (see §2: not
  individuals, perpetrators or addresses named in a forfeiture case) and its confidence is at least the stop level (Medium by
  default).
  Weaker labels are listed as "labelled addresses passed through" and tracing continues.
- A label can carry the time its source listed the address (ADR-0044). The trace does not yet
  compare a transfer's time with it: an address its source lists no more keeps its label at
  Medium confidence, with the dates in the label's note, so it still stops a trace at the
  default stop level and the lead says for which time the listing held.
- An address on a sanctions list as an **individual** (OFAC "Individual" entries) is a
  person's wallet: it is followed through like a perpetrator's and shown as sanctions
  exposure. Sanctioned **entities** (exchanges, mixers, markets) stop the trace, also where another list
  gives the same address for a person.
- A listed person's address that a label of at least Medium confidence calls a **deposit address at a service** goes by
  the service's label, so it stops the trace: the money paid in is the service's to move, and what is paid out of it
  goes to other customers. The label data decides this before the engine asks (`LabelIndex::lookup`), and the person's
  entry is said first: before the answer, in every report and in the words to copy. With a Low label the address is followed as before (ADR-0165).
- An address labelled as a perpetrator, an individual or named in a forfeiture case is
  **followed through** whatever its activity: the busy-wallet check is not applied to it (the 2020 Twitter-hack scam address
  collected hundreds of victim payments and later dust, so it looks "busy").
- A consolidation or payout whose **input addresses are at least half such addresses** (every kind
  that is followed through: a perpetrator's, an individual's, sanctioned or not, or one named in a
  forfeiture case; at the stop level or above) is that
  wallet's own transaction, not a service's: it is followed, and the edge says which label
  decided it (the most certain one; of equally certain ones the last in input order). Fewer are customers' deposits at a service (§3.3a, "Listed holders").
- A service detected by **transaction shape** (deposit consolidation, batch payout) is
  **named** from labels on addresses of the same wallet: any labelled input of the
  transaction (common-input ownership; the most certain one, a sanctions list's only where no
  other is there: it can be a customer's deposit address; of equally certain ones the last in input
  order), or, forward only, for consolidations without one,
  the addresses that received the swept funds: every output that can be spent, but for those to
  an input address, is at an address with a label the trace stops at, and all name one service
  (the least certain of them, capped at Medium). One named payee among several names nobody. A label without a
  name (an exchange, no more known) counts as a name of its own, one for all such labels, here and in §3.3b; a
  lead it names says the category alone. The lead's confidence is the lower of the shape's and
  the label's, and its evidence includes the label's source link.
- **A deposit the service spent in somebody else's payout** (ADR-0125). Some services never gather
  their customers' Bitcoin first: a payout spends the deposit coins of other customers as they lie,
  and returns the change to one address the service keeps for it. Such a payout is an ordinary
  small transaction, so no shape gives it away, and following a deposit into it follows a
  stranger's money. Where an output pays an address whose label says it is that service's **change
  address** (`change address` as a part of the label's note; a label the trace stops at), the
  transaction is the service's: forward the trace ends at the deposit address, "Likely ‹service›:
  deposit spent in one of its own payouts" (or "gathered into its own wallet" where it pays
  nobody else), also when that address is where the trace started; backward it ends at the
  payout, "Likely ‹service›: paid out by it". The basis is `label.change_address`, at the label's
  level where a coin of the change address was spent in the transaction too, and at most Medium
  otherwise, because anybody can pay an address. It is asked before §3.3b, which needs an input
  address that is paid back. It does not apply to a CoinJoin; to a coin that
  is itself at the change address (a trace somebody started there); where such labels name two
  services in one transaction; or, unless a coin of the change address was spent too, where at
  least half of the input addresses carry a perpetrator's or a sanctioned individual's label.
  For some labelled addresses no source says it but the **ledger was counted** (ADR-0149, the pack
  `list-013`, whose rows name nobody): what a company's payments leave over goes there again
  and again. There the rule asks more of the transaction: exactly two outputs, coins of two addresses
  or more, that address getting less than each coin spent, no sign of several parties
  (`joint_but_for_price`), and no coin spent at an address whose label, one the trace stops at, has
  another name. Medium at most, whatever the label's own level.
- An address spent together with a labelled address in a payment that is **not** a service's by shape is
  in that service's wallet (forward, ADR-0140): the trace ends there, Medium at most, also where the payment
  pays nothing back to an address it spends from. When, exactly, is in [§3.3b](#33b-the-wallet-that-spent-the-coin).
- **An account at another company** (ADR-0196): a label whose note has a part "‹its name›'s account at ‹other company›" names
  the company where money is paid *to* the address, and the **other company**, as an exchange, wherever the label speaks of who
  *spends* there: on an input address, or as the wallet a run of payments or the change belongs to. The other company holds the keys and
  spends the address's coins together with its other customers' (`Label::of_the_wallet`).
- A CoinJoin is named when a labelled mixer address (e.g. a coordinator fee address)
  appears in it: by the most confident label that has a name, then the first in the transaction's order,
  inputs before outputs.
- When several labels exist for an address, the strongest wins; at equal confidence a
  sanctions label is shown first, then the user's own labels.

## 3. Bitcoin (UTXO) heuristics

Each heuristic returns a score in `[0,1]` and evidence text. Scores combine into a
confidence level: Certain / High / Medium / Low.

### 3.1 Common-input ownership (clustering)
Inputs spent together in one transaction are usually controlled by one wallet.
**Disabled** for transactions that look like CoinJoins (3.3), because applying it there
merges unrelated people (the "supercluster" failure).
Reference: Meiklejohn et al., *A Fistful of Bitcoins*, IMC 2013.

### 3.2 Change detection
For a payment with two or more outputs, which output returns to the sender? Each signal
votes for one output; votes for the same output combine (noisy-OR), votes for different
outputs cancel (`best × (1 − runner-up)`), so conflicts end up Low.

| Signal | Weight | Rule |
|---|---|---|
| Address reuse | 0.95 | Exactly one output pays an address that is also an input's address |
| Script type | 0.70 | Every input's script type is known and the same, and exactly one output has it |
| Round payment | 0.65 | Exactly one output is not round (at most 2 trailing zeros in sats; 0 sats counts as not round), every other is round (more than 0 sats and at least 4 trailing zeros) |
| Optimal change | 0.55 | At least 2 inputs, and exactly one output is smaller than the smallest input |

Change is guessed only for a transaction that is not newly mined and that meets none of the
rules of the four CoinJoin kinds of §3.3. Those rules are tested on the transaction itself,
whatever kind §3.3 then gives it: a Whirlpool Tx0 can have change, but a Tx0 that also meets
a CoinJoin kind's rule gets no guess (its outputs are then all "payment" edges). The guess
looks at the outputs that are not OP_RETURN, and only when there are at least two of those.
An OP_RETURN output holds no value: it is never change, a recipient, or a part of a split.

Score → confidence: ≥ 0.85 High, ≥ 0.6 Medium, else Low (not followed as "same owner").
With these weights that comes to an exact rule. When the signals that fire point at two or
more different outputs, the guess is always Low. When they all point at one output, it is
High if address reuse is among them, or script type with round payment or with optimal
change; Medium for script type alone, round payment alone, or round payment with optimal
change; Low for optimal change alone. Only a guess of Medium or more is used: it names the
"change" edge (§2, flows) and can make a peel step (§3.4); a Low guess changes nothing.

**The score card beside these signals (ADR-0123).** A trace of the app (`TraceConfig::change_card`; off in recordings made before
it) also asks the card of [§3.5](#35-are-these-wallets-connected), "The change link", with its points and its lead of 46. It is asked only of a
confirmed payment with exactly two outputs in all (an OP_RETURN counts as one), to two different addresses, neither an input's, with every
input's address known, that no several parties built (§3.5) and that is not newly mined; any other transaction keeps the guess above.
- *What spent an output* is read as the trace reads any spend: in a trace as of a block, a later spend had not happened. An
  unconfirmed spend counts as none.
- *Its address is new* when it was paid exactly once in its whole history (that payment is this one). With 25 or more transactions
  it is not new. Otherwise its first history page decides: not new where another transaction there is in an earlier block, or in the
  same block and does not spend an output of this payment (told by what spent the two). Where the counts cannot be read, the page alone
  can still tell, a full one that there are 25 or more. One transaction that spent both outputs gives both the same points.
- A fact is read only while the guess still depends on it; the order changes nothing. Where something
  cannot be read, the card is still used if the facts that can be read settle that, whatever the others are; if they do not, it is silent and leans
  to nothing. None of it uses the transaction or address budget, and a spend the card read does not count as known to the trace (§2, "Limits limit requests too").

| The card | The guess used |
|---|---|
| names the output the signals name | that output, at the signals' level, at least Medium |
| names the other output, or the signals name none | the card's output, Medium |
| is silent, but leads by 25 or more for the output the signals name, at a new address | that output, Medium (a Low guess stays Low) |
| is silent otherwise | the signals' output, Low (not used) |

A trace follows every output of an ordinary transaction whatever the guess, so the card moves only which edge is named "change" and
which steps are peel steps (§3.4): a peel chain whose change is no longer sure uses hops again and can end sooner.

**A round share instead of change** (ADR-0144; `btc/split.rs`). Change is what is left of a payment, so
its share of the coins spent is any number. Where a label says one of the coins' addresses is a
crime's (ransomware, theft, scam, darknet market, terrorist financing), the payment has exactly two
outputs, neither is a round amount and one of them is a multiple of 5% of the coins spent to within a
millionth of them, the step that the change rule names "likely change" says both readings: the sender's
change, or shares paid to two parties. The first payment of the Colonial Pipeline ransom divided 74.99998307
BTC 85% to 15%. Nothing else moves: the output is followed, and the amounts and ends are the same. Of 481
stored payments with two outputs in the test sets, none fits the rule by chance. The reading is a note on a
rule's own guess, never a finding that two people were paid.

Fresh-address and fiat-round signals were considered and not adopted (ADR-0038: fresh address
measured on stored transactions with known change added no reliable guess; fiat-round is noise
at daily price resolution). Weights are initial values to be calibrated. How the guesses the
engine uses came out against payments the WBTC contract states is under "Measured error rates"
(ADR-0096): every wrong one rested on the script-type signal, alone or with optimal change.

Reference: Kappos et al., *How to Peel a Million*, USENIX Security 2022.

### 3.3 CoinJoin detection
| Kind | Rule | Confidence |
|---|---|---|
| Whirlpool-style | 5–8 inputs, same number of outputs, all outputs equal; inputs from 2+ addresses, every output to its own address | High |
| WabiSabi (Wasabi 2.x) | ≥ 50 inputs and outputs, ≥ 50% of outputs are standard denominations (2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ, 5·10ⁿ sats ≥ 5,000); inputs from 25+ addresses; at least 90% of all outputs to distinct addresses | High |
| Chip split (ChipMixer-style) | ≥ 5 outputs of one value 2ᵏ × 0.001 BTC (0.001 to 8.192 BTC), nothing else but at most one small remainder (under a tenth of that value), inputs from 2+ addresses | Medium |
| Generic (JoinMarket, Wasabi 1.x etc.) | ≥ 3 equal outputs, at least as many inputs but at most 6 per equal output, inputs from 2+ addresses, ≤ one change per mixed output plus one coordinator fee (outputs at any repeated value count as mixed: Wasabi 1.x pays several levels v, ~2v, ~4v…) | Medium (High with ≥ 5 equal) |

**Exact rules.** Only a transaction that is not newly mined, with at least 2 inputs and at
least 2 outputs that are not OP_RETURN, can be a CoinJoin; "outputs" below are those. The
equal value *e* is the value most outputs have (of equally common values, the larger); its
count is how many outputs have it. Counting distinct input addresses here, an input without an
address counts as one of its own; counting distinct output places, an output without an
address is a place of its own. "At least 90% distinct" means distinct places × 10 ≥ outputs ×
9. The kinds are tried in the order below, and the first that matches decides:
1. Whirlpool-style: 5 to 8 inputs; as many outputs as inputs, all of value *e*; inputs from at
   least 2 distinct addresses; every output to a distinct place.
2. WabiSabi: at least 50 inputs and 50 outputs; at least half of the outputs at a standard
   denomination (a value of at least 5,000 sats that is 2ⁿ, 3ⁿ, 2·3ⁿ, 10ⁿ, 2·10ⁿ or 5·10ⁿ);
   inputs from at least 25 distinct addresses; at least 90% of all outputs to distinct places.
3. Chip split: at least 5 outputs of value *e*; *e* is 2ᵏ × 100,000 sats for k from 0 to 13;
   at most one other output, and every other output is under *e* ÷ 10 (rounded down); inputs
   from at least 2 distinct addresses; at least 90% of the outputs of *e* to distinct places.
4. Generic: at least 3 outputs of *e*, and *e* more than 0; at least as many inputs as outputs
   of *e*, and at most 6 inputs per output of *e*; inputs from at least 2 distinct addresses;
   the outputs at a repeated value (every value at least two outputs have, *e* included) count
   as mixed, and there are at most twice as many outputs as mixed ones, plus one; the outputs
   of *e* go to at least 3 distinct places, at least 90% distinct. High with at least 5
   outputs of *e*, else Medium. The one more output allows a coordinator's fee when every
   participant also takes change: a Wasabi 1.x round pays its coordinator in one output (the
   committed fixture `coinjoin_wasabi1_161out`, 253d7fce…, pays 1,769,757 sats to its fee
   address beside its 113 mixed outputs). Neither committed fixture reaches the bound: the
   Wasabi 1.x round has 161 outputs of the 227 allowed (113 mixed), the JoinMarket round 21
   of the 23 allowed (11 mixed, all of *e*); JoinMarket has no coordinator's fee.

**The kind of a transaction** is decided once, in this order: newly mined; Whirlpool Tx0 (at
either level); CoinJoin (the kinds above); consolidation or service spend (§3.3a); batch
payout (§3.3a); otherwise ordinary. A CoinJoin of any kind and level stops the branch
(whatever the stop level): forward its lead is "Likely mixed in ‹kind›", backward "Likely
came out of ‹kind›" (§2, exact rules), both an inference at the kind's level. Everything
in a trace goes by this kind, with one exception: change detection (§3.2, and through it
the change edge and the peel step of §3.4) tests the CoinJoin kinds' rules on the transaction
itself, so a Tx0 that also meets one gets no change guess.

**Lightning channels.** A transaction whose single input spends a 2-of-2 multisig (from its
witness script) and that is a commitment transaction (BOLT 3 locktime and sequence markers)
or pays at most two outputs is a likely channel close. While a channel is open, payments move
off-chain, so the balances its close pays are not the coins that went in: from the close on,
amounts are allocations (Medium) and the edge says why. Other 2-of-2 wallets exist, so this
is a likelihood, not a fact; funding outputs are only recognised when they are spent.
Exactly: the input's witness script, as the data source prints it, is seven items separated
by runs of whitespace (one or more whitespace characters in a row, as Unicode counts them:
spaces, tabs, line breaks and the like, make one separator; whitespace at the start or the end
is ignored, so no item is ever empty),
`OP_PUSHNUM_2 OP_PUSHBYTES_33 ‹key› OP_PUSHBYTES_33 ‹key› OP_PUSHNUM_2 OP_CHECKMULTISIG`:
the first, second, fourth, sixth and seventh items are exactly those words, and the two ‹key›
items (the third and the fifth) are not examined at all, whatever their length or characters.
The data source prints the 33 bytes an `OP_PUSHBYTES_33` pushes as 66 hex characters, so in
real data each ‹key› is a 33-byte key; the rule does not check that again, and an item of
another length in its place does not stop the match. It is a force close when the
transaction's locktime has 0x20 as its top byte and the input's sequence 0x80 as its top
byte, else a mutual close when it has at most two outputs that are not OP_RETURN. A channel
close followed as an ordinary transaction mixes, in both directions (§6).

**Mining pool payouts.** Traced back, a batch payout whose sampled inputs (up to five, the
largest) are all newly mined coins (coinbase outputs) is a mining pool paying its miners:
the lead is "Likely mining pool payout: newly mined coins" with the blocks as evidence, not
an unnamed service; where a label on an input would name a plain payout (§2), its title says that label in
brackets after "payout". It is High only if the sampled inputs hold at least 50% of the input
value (`MINED_HIGH_COVERAGE_PCT`); otherwise Medium, and the evidence gives the share
checked. Exactly: only a batch payout that is a service stop backward (§3.3a) is looked at.
The sampled transactions are those that created its largest inputs: inputs by value, largest
first (equal values in input order), up to five distinct transactions (the same sample as
§3.3a's). They are read in that order. If one is not newly mined, or one cannot be read
(past the samples' allowance or a data error, §2), it is not a mining payout, and the rest are
not read. Otherwise it is one when there are at least two sampled transactions, or as many as
the payout has inputs (counted one by one). A sample that cannot be read here stops nothing
and is not counted (not in `start_input_checks_failed` either). The share checked is the
value of all the payout's inputs created by the sampled transactions, as a whole percentage
of its input value, rounded down. If it is not a mining payout, the lead is the plain service
payout; nothing else changes. Forward, a payout is a service as usual.

**Change in a CoinJoin.** In rounds with a single equal amount *e* (JoinMarket style), a
participant's change is identified by arithmetic: for an input of value *v*, exactly one
output of value *v − e* give or take the fees (at most 1% of *e*, or 10,000 sats) that no
other input also matches. Forward, that part of the traced coin is followed as change and only
the rest is the mixer lead; backward, a traced change output is traced back through its own
input, whose address is checked like any other input's (an exchange paying into the round
is an endpoint). Amounts after that are inferences (Medium), since identifying the change is. Rounds
with several mixing levels (Wasabi 1.x) are not matched.
Exactly:
- Only rounds of the generic kind in which exactly one value is repeated (every other output
  value is unique) are matched. The candidates are the outputs whose value no other output
  has. The tolerance is the larger of *e* ÷ 100 (rounded down) and 10,000 sats.
- For each input of value *v* greater than *e*, the candidates within the tolerance of *v − e*
  (either side) and smaller than *v* are its matches (a participant who also takes an output
  of *e* gets back less than *v* as change, so an output at least as large as the input is not
  its change). An input with exactly one match is paired with it, unless another input also
  has that output among its matches (whether or not it was that input's only one).
- Forward, the change's part is the traced coin's amount so far × the change's value ÷ the
  input's value, rounded down, kept per input as in §5 (a later part of the coin passes on
  only what it raises that by). The matched change never counts for more than the coin it
  pairs with: the part is at most the part of the coin that arrived. The rest of the coin,
  rounding included, is the mixer lead, and nothing goes to fees. The edge to the change is
  High (the match is arithmetic and unique); the change and everything after it are mixed in
  the CoinJoin (allocations, §6), since identifying it is an inference.
- Backward, a traced change output passes its whole traced amount back to its participant's
  input (no split, nothing to fees), drawn as a "source" edge from that input, mixed in the
  CoinJoin; the input's address is checked as any input's (§2, exact rules); the CoinJoin's
  lead is the rest.

A **Whirlpool Tx0** (one wallet preparing coins: ≥ 2 equal "premix" outputs above a pool
amount — 0.001, 0.01, 0.05 or 0.5 BTC — by at most 5% for fees, never exactly the pool
amount, an OP_RETURN, and at most 3 other outputs for the coordinator fee and change) is not
a CoinJoin and not a batch payout. It is High only when an output equals the coordinator's
fee for the pool (5% of the pool, or half that with a discount code) and it was confirmed
before 24 April 2024, when the Samourai coordinator was shut down; otherwise Medium.
Forward, a High Tx0's premix outputs become one mixer lead "Likely entering Whirlpool"; its
change and fee outputs are followed as usual. A Medium one is followed like any
transaction: if its outputs do enter Whirlpool, the mix is recognised one hop later.
Backward it is an ordinary transaction (one owner).
Exactly: not newly mined, at least one input, exactly one OP_RETURN output. Among the other
outputs the premix value is the value most have (of equally common values, the larger): at
least 2 outputs have it, and at most 3 outputs have another value. The pool is the first of
100,000, 1,000,000, 5,000,000 and 50,000,000 sats that the premix value exceeds by at most 5%
of the pool (premix > pool and premix ≤ pool + pool × 5 ÷ 100). Every premix output goes to
an address of its own (an output without an address rules it out). High when some output is
worth exactly pool ÷ 20 or pool ÷ 40 and the Tx0 is confirmed in a block whose time is
before 1,713,916,800 (24 April 2024, 00:00 UTC); otherwise Medium. Forward through a High
Tx0, the premix outputs' parts (§5) are added into one lead at the Tx0 ("Likely entering
Whirlpool: ‹N› premix outputs (‹pool› BTC pool)", High, mixed as the Tx0 is, §6) with one
edge from each traced coin into the Tx0; its other outputs are followed as usual.

In every kind, the equal outputs must go to separate addresses (at least 90% distinct; all
of them in a Whirlpool-style round; for WabiSabi, 90% of all outputs):
equal outputs paid to one address are one owner splitting or consolidating funds (seen in
the WannaCry cash-out: 727 inputs into 6 × 500 BTC to one address). Exchange batch payouts
(few inputs, many outputs) and consolidations are explicitly not CoinJoins. Titles of
CoinJoin leads say "Likely mixed in …": the pattern is strong evidence, not proof. A CoinJoin is an endpoint of type *mixer* unless demixing (later phase) gives a
high-confidence link.

### 3.3a Service detection by behaviour
| Signal | Low (noted, trace continues) | Medium (stops) | High (stops) |
|---|---|---|---|
| Consolidation: ≤ 2 recipients (distinct output addresses), many distinct input addresses | ≥ 20 | ≥ 50 | — |
| Service spend: more recipients, but at least 5 distinct input addresses per recipient (a hot wallet sweeping deposits while paying out) | ≥ 20 | ≥ 50 | — |
| Batch payout: many distinct output addresses, fewer inputs | ≥ 20 | ≥ 50 | ≥ 100 |
| Busy address: transactions and spent outputs | — | ≥ 1,000 and ≥ 100 | ≥ 10,000 and ≥ 1,000 |

**Exact rules for the shapes.** Counted over the outputs that are not OP_RETURN: the
recipients are the distinct output addresses plus each output without an address; the distinct
input addresses leave out inputs without an address. A transaction with at least 20 distinct
input addresses is a consolidation when it has at most 2 recipients, or recipients × 5 ≤
distinct input addresses (a service spend; the same shape, described as "N addresses spent
together to M recipients" when M is more than 2); Medium from 50 distinct input addresses,
else Low. Otherwise it is a batch payout when it has at least 20 distinct output addresses
(outputs without an address not counted) and fewer inputs (counted one by one) than that;
High from 100, Medium from 50, else Low. A shape stops the branch as a service only when its
level is at least the stop level (Medium by default) and none of the one-owner rules below
holds, and not at the start (forward no shape is a service stop at the start; backward only a
consolidation or service spend at the start transaction is exempt, a batch payout there
stops: §2); a lower level only adds the shape to the edge's note. The busy-address rule needs
both counts: High with at least 10,000 transactions and 1,000 spent outputs, else Medium with
at least 1,000 and 100, and it stops only at or above the stop level.

**The one-owner rules** are tried for every consolidation or service spend at or above the
stop level, in this order: post-mix, dormancy, regathering. The first that holds decides that
it is followed, with its note on the edge; the rules after it are not tried, and their
samples are not read. They look at the same sample: the transactions that created its largest
inputs (inputs by value, largest first, equal values in input order; up to five distinct
transactions). Post-mix reads it only when the consolidation has at least 5 inputs, at least
80% of them (by count) at a standard denomination (§3.3); dormancy only when the
consolidation is confirmed; regathering only when it has exactly two outputs, one of them a
chosen amount. They are tried, and their samples read, at the start too (§2), where the
transaction is followed whatever they find: there only the edge's note depends on them (and,
if a sample cannot be read, the start count of §2), but the samples read there count against
the samples' allowance (§2) all the same, so they decide what later samples can still read.
A sample that cannot be read, or one past the samples' allowance, stops the branch away from
the start, even when a rule already holds; at the start it is followed and the report says
what could not be checked (§2, "Data errors are never silent").

The busy-address counts are the address's whole history to date (the free API gives no
counts as of a date); the evidence says so. An address that became busy only after the
traced transfer can therefore be over-reported: check the dates for older cases. Some sources
count only so far (Alchemy in bands: exact below 1,000, then "at least 1,000" or "at least
10,000"; TronGrid one page of rows); such a count is a lower bound and the evidence and address
view say "at least".

**Dormancy rule:** before a consolidation is treated as a service, its largest inputs (the
transactions that created them, up to five) are checked. If most had been unspent for more
than 90 days, it is an owner consolidating
old coins (for example a thief moving stolen funds years later), not a service sweeping
fresh deposits, and the trace continues through it. Measured on real transactions: exchange
and darknet-market sweeps had input ages of 0–40 days; the 2016 Bitfinex thief's 2022
consolidations about 2,009 days. The `bitfinex-2016-hack` golden case fails without this rule.
Exactly: all the samples are read (one that cannot be read is passed over here, but stops the
branch away from the start, as above); each that was read and is confirmed gives an age, the
consolidation's block time less its block time, in whole days rounded down (never below 0);
it is dormant when the age is more than 90 days (`DORMANT_AFTER_DAYS`). The rule holds when
more than half of those ages (at least one) are dormant.

**Post-mix rule:** a consolidation whose inputs are at least 80% standard CoinJoin amounts
*and* most (60%) of whose sampled inputs were created by CoinJoin transactions is one user merging
mixed coins (where the trail continues), not a service. Round amounts alone are not enough:
ordinary deposits are often round too. Exactly: at least 5 inputs, at least 80% of them by
count at a standard denomination; all the samples are read (one that cannot be read is passed
over here, but stops the branch away from the start); there must be at least two that could
be read, and at least 60% of those must be CoinJoins (of any kind) by §3.3's "kind of a
transaction": a Whirlpool Tx0 does not count, even one that also meets a CoinJoin kind's
rule, nor do newly mined coins.

**Regathering rule:** a consolidation that pays a chosen amount (one of exactly two outputs
is a multiple of 0.01 BTC, `CHOSEN_AMOUNT_UNIT`) plus change, and whose sampled inputs (the
transactions that created the largest, up to five) were mostly funded by one address (at
least 3, and 60%, of them: `REGATHER_MIN_FUNDED`), is one owner gathering coins it had
spread out, not a service: a sweep moves everything, less the fee, and deposits come from
many senders. It is followed, and the edge's note gives both readings (if it is a service
paying out, the chosen amount went to its customer). Measured on the 2018 Lazarus case
(golden `lazarus-2018-regather`): 79 addresses, each funded by one withdrawal from the same
wallet, paying exactly 3,800 BTC.
Exactly: exactly two outputs that are not OP_RETURN, and exactly one of them a positive
multiple of 1,000,000 sats. The sampled transactions are read in order; if one cannot be
read, the rule does not hold and the rest are not read (and the failed sample stops the
branch away from the start, as above). A sampled transaction's funders are its distinct input
addresses that are not input addresses of the consolidation itself. The address that funds
the most sampled transactions (only the note names it; of equal ones the first as text) must
fund at least 3 of them and at least 60% of all of them.

**Deposit forwarding (exchange deposit addresses; ADR-0045).** An exchange gives each
customer an address of their own to pay into and sweeps each payment there on, soon and
whole, together with other customers' deposits. A sweep of only a few deposits is too small
for the shape rules above, so the address itself is read. Where it applies: forward only, at
the address checked in forward step 3 (never at the start: an exempt coin is not checked),
when the busy-address rule did not stop there, the stop level is Medium or lower, the trace
is not run as of a block (the page is read today, so what the address did after that block
would decide), and the address's activity counts (the same read as the busy rule) show at
least 6 transactions (`DEPOSIT_MIN_TXS`). A labelled perpetrator's or sanctioned person's
address is followed through before this rule is reached (§2). It then reads one page of the
address's confirmed history, newest first (Esplora's `/address/‹A›/txs/chain`: 25
transactions), once per address per trace; the read counts against the address-check budget
(past it, the rule is not tried at that address for the rest of the trace, and the skip is
counted once); a failed read is a failed address check ("address history could not be read:
‹message›"). On that page, leaving out unconfirmed transactions and repeats of a transaction,
and, when the page holds 25 or more transactions (`DEPOSIT_PAGE_FULL`), those of its oldest
block (a full page can end inside a block, and sources order one block's transactions
differently):
- a *spend* is a transaction with an input from the address; a *receipt* is one that pays the
  address without spending from it;
- a receipt's *senders* are the set of its inputs' addresses (an input without an address
  counts as one "none" entry); a spend's *other inputs* are its distinct input addresses other
  than the address (inputs without one not counted); its *coins* are its inputs from the address;
- a *timed coin* is a coin of a spend whose creating transaction is a receipt on the page;
  its delay is the spend's block time less the receipt's.
The rule holds when all of these do: at least 3 receipts (`DEPOSIT_MIN_RECEIPTS`) with at least
3 distinct sets of senders (`DEPOSIT_MIN_SENDER_SETS`); no spend pays the address (change
back is an owner's wallet); at least one spend, and spends × 4 ≥ receipts × 3
(`DEPOSIT_SPENDS_PER_RECEIPTS`); no spend has more than 3 coins
(`DEPOSIT_MAX_COINS_PER_SPEND`); spends with at least 2 other inputs (`DEPOSIT_OTHER_INPUTS`)
× 100 ≥ 80 × spends (`DEPOSIT_CO_SPENT_PERCENT`); at least one timed coin, and timed coins with a
delay of at most 14 days (`DEPOSIT_SWEPT_WITHIN_DAYS`, 1,209,600 seconds) × 100 ≥ 80 × timed
coins (`DEPOSIT_SWEPT_PERCENT`). Then the coin ends at a "Likely service: deposit address" lead
(table in §2), Medium. Its evidence: "‹R› payments from ‹K› different sets of senders, each
swept on in a spend of its own (‹C› of ‹S› spends also spent 2 or more other addresses, never
with change back; ‹W› of ‹T› swept within 14 days), as an exchange sweeps customers' deposit
addresses"; "read from the address's newest ‹N› confirmed transactions to date (from
‹date of the oldest›), not only up to this transfer"; and "the other reading: one owner
forwarding each payment on its own within days, together with other addresses of theirs, as
a launderer can". With labels on, the service that sweeps the address is looked for in four places, and the
first that gives a label names the end (ADR-0159, ADR-0195):
1. the addresses that every spend on the page paid: of those with a label the trace stops at (not a
   sanctioned person's), the most confident, then the first as text ("every spend on the page paid ‹address›,
   which a label names");
2. all addresses the spends paid: where every spend paid at least one with such a label, and all such labels
   name one service (letter case apart), the most confident, then the first as text;
3. all addresses the spends paid, where some have no label: at least 2 of the spends (`DEPOSIT_NAMED_BY_SPENDS`) paid an address whose label is High
   or more and such as the trace stops at, and all labels of any level on addresses the spends paid name one service (letter case apart). Of the labels that count, the most
   confident, then the first as text;
4. the addresses spent with it: each spend is asked by §3.3b, "With a label, going forward", as if it spent
   the traced coin. At least half of the spends give a label there, all of one service (letter case apart), and in
   those spends together at least 3 different other addresses (`DEPOSIT_NAMED_BY_ADDRESSES`) have a label the
   trace stops at. Of the labels the spends gave, the most confident, then the first as text.

Nobody named, and the page full: a service can have changed its wallet since. The next page (the 25 transactions after the
page's last) is read once, counted against the same budget (past it, not read, and the skip is counted), and place 3 alone is
asked over the spends of both pages together, leaving out what the first page's reading leaves out (the oldest block of the two
pages, not of the first). A failed read is a failed address check, and the end stays without a name (ADR-0195).

The title is then "Likely ‹label title›: deposit address", its category the label's, its confidence the lower of Medium
and the label's, with what named it and the label's evidence added. The answer is kept for the
trace, so a later coin at the address (also one under the minimum, as with a busy wallet) ends
there without reading again. The one-owner rules do not apply here: they judge a sweep's
inputs, this rule the address's own history. Tuned on the deposit addresses of forfeiture
complaint 1:20-cv-00606 (Measured error rates); checked on addresses it was not tuned on in
ADR-0045.

**A busy address that hands everything on** (ADR-0195). A company can have its customers pay into addresses that hand each
payment on by itself, to an account the company holds at another exchange. Such an address can be as busy as a wallet, and the
busy-address rule would end there without a name. Asked forward only, not as of a block, with a stop level of Medium or lower.
The newest page of its history is read as above, once, counted against the address-check budget (past it, not read, and the
skip is counted). It holds when the counts fit, 45 to 55 spent outputs for a hundred transactions (`HANDED_ON_SPENT_FROM`, `HANDED_ON_SPENT_TO`), and the page has at least 3 payments out of the address (`HANDED_ON_MIN_SPENDS`), each spends coins
of this address alone into one single output at another address, every one of those has a label the trace stops at, all naming
one service (letter case apart), and at least 2 of the payments (`HANDED_ON_TO_ACCOUNT`) are at a label whose note has a part
beginning "‹the label's name›'s account at ". The coin then ends at "Likely ‹label title›: deposit address", of those labels the most confident,
then the first as text; its category the label's, its confidence the lower of Medium and the label's. Otherwise the next rule is asked; where it gives nothing either, and where the page cannot be read (a failed address
check), the end is the busy wallet it was. Other labels are not enough, however sure: people hand payments on to their own deposit address at an exchange
in just this way.

**A busy address swept with others** (ADR-0201). Some customers are paid so often that their deposit address is as busy as a wallet. Asked of the page just read, where
the rule above gives no name. It holds when the page has at least 3 payments out of the address (`BUSY_SWEPT_MIN_SPENDS`), none pays anything back to it, and in at least 80% of them
two or more other addresses are spent too. The name is that of
"Deposit forwarding", 4: what is spent with it, in at least half of the payments and at 3 or more labelled addresses, all one service's. Where that gives none, and no other address spent in those payments has a label of any
level, it is that of 3: a wallet with a High label that at least 2 of them paid, no label on an address paid being anybody else's. The end is then the same as above; without a name it stays the busy wallet it was.

**Listed holders of deposits.** The labelled address of a perpetrator or an individual, or one named in a
forfeiture case,
makes a consolidation that wallet's own (followed, see §2) only when such addresses are at
least half of its input addresses. A few among many are that person's deposits at a
service: the trace stops there, and the lead says whose deposit it is ("deposit of … swept
together with …") with the label's source. A sanctioned person's address swept with 20 or
more others (Low by shape) is such a deposit too (Medium): OFAC lists persons' exchange
deposit addresses. Where such an address goes by the service's label (§2, ADR-0165), the label's note says so ("on a
sanctions list for the person paying in here") and the sweep is raised the same, however many of its inputs are such
addresses, also at the start where labels name the start's wallet. This raising is forward only: a backward trace reads such a consolidation
by its shape alone, at the shape's own level.

Small fan-outs are not treated as services because launderers also spread funds over a few
dozen mule addresses. Addresses that only receive (donation addresses, dust targets) are
not treated as services.

### 3.3b The wallet that spent the coin
A trace that reaches an address nobody names looks at how the coin there was spent. Addresses
spent together usually belong to one wallet (§3.1). So where the coin is spent together with a
wallet the trace would stop at, it was likely that wallet's before the payment was made: whoever
the payment goes to is that wallet's payee, and an exchange paid by it is the wrong place to ask
(ADR-0139). The trace ends there, at the address that held the coin: "Likely ‹service›: spent from
the same wallet" (`label.same_wallet`) or, where only its activity shows it, "Likely service: spent
from the same wallet as a busy address" (`service.same_wallet`). Backward the same holds for the
transaction the funds came out of.

**Exactly.** Forward and backward, all of these hold:
- the transaction is no CoinJoin and no Whirlpool Tx0, and its shape does not stop it (§3.3a);
- it is not at the start: no start address of the trace is among its inputs;
- its inputs have at least two distinct addresses;
- none of the signs of §3.5 shows that several parties built it, but for one that is not asked here:
  an input address that gets back more than it put in. (A transaction that is not confirmed counts as
  made after the first inscription.)

The addresses it *pays back to* are the input addresses that an output pays too, in output order, each
once. They are looked at in turn, each by its label where the trace stops at that label. One with a
perpetrator's label, or a sanctioned person's, is passed over; any other, also one a sanctions list
names as a company's, is looked at by its activity (the busy-address rule of §3.3a, not the
deposit-forwarding rule). The first that would stop the trace decides. An activity not read before in
the trace is an address check and counts as one; past the address-check budget it is counted as skipped
and the next address is looked at. One that cannot be read ends the branch as not followed, with the
reason. The level is the label's or the activity's, at most Medium; below the stop level nothing stops.
With labels, nothing stops where labels the trace stops at name two services among the inputs, or where
such labelled addresses (a perpetrator's, an individual's, one named in a forfeiture case) are at least half of the input addresses (their own wallet: followed).
A sanctions list's label counts for no service in this section: it can be the listed company's account at
another one.

**Why it must pay back, and why that is not enough.** Two parties can build a transaction together,
and then one input is not the other's. In an ordinary payment, an address that is spent from and paid
is the wallet's own change. In a sale it is not: the seller is often paid at the address the item was
at, and the buyer's change goes back to the buyer. All of 231 saved marketplace sales pay one of the
two back, and in 21 of them the seller's address is busy. So a transaction with a sign of several
parties stops nothing here.

**Measured:** the same holder in all 286 cases tried. The counts are in [MEASURED.md](MEASURED.md#33b-the-wallet-that-spent-the-coin).

**With a label, going forward, no payment back is needed** (ADR-0140). Where neither the service shapes nor the
rule above end a coin, exempt or not (the exact rules, "Forward: one coin"), and its transaction is no CoinJoin and no Whirlpool
Tx0, one input address other than the coin's own with a label the trace stops at is enough: the coin's whole
amount ends at its address, "Likely ‹service›: spent from the same wallet" (`label.same_wallet`), named by the
most certain of those labels (of equally certain ones the last in input order), at most Medium. Not where one of these holds:
- a start address of the trace is among the inputs, unless at least three of the other input addresses have a label
  the trace stops at and every such label on those others names one service, as for the start's own sweep (ADR-0162),
  and the person has not asked to go on past that end (`past_start`, "Trace onward through this service" or "… this wallet").
  The start address's own label then neither names nor hinders: a listed person's deposit address is still the service's;
- an input address, the coin's own included, has a label at the stop level or above that is followed through (a perpetrator's,
  an individual's, sanctioned or not, one named in a forfeiture case), or a mixer's, a mining pool's or a sanctions list's: their labelled addresses can be other people's;
- the labels the trace stops at on the other addresses name two services;
- any sign of §3.5 shows that several parties built the transaction, here with the one left out above;
- five or more of its outputs, whatever they are, have one value;
- the level is below the stop level.

**What it cannot tell.** Whose account the coin was in, and whether the wallet is a service: a busy
address no label names can be a trader's. Two people can also build a transaction that shows none of the signs: a
PayJoin, whose receiver adds a coin, a trading pool that signs for everything, or a sale of a larger item
signed whole. If one of them is busy and is paid back, the other's coin is put into that wallet. Counted by
activity to date, as every busy address.

### 3.4 Peel chains
Repeated pattern: large input → one small output + one large change → repeat.
Followed automatically along the change side; each peel is a candidate lead.

A peel chain is one flow however long it is (the 2018 Lazarus chain in the golden cases runs
about 45 steps), so **steps along its change do not count toward `max-hops`** (a lead's
`hops` is still the real number of transactions) and are fetched **outside the transaction
budget**, up to `MAX_CHAIN_TXS` (250) per trace (a trace can set fewer, `max_chain_steps`;
the short traces use 12). The budget is left for the payments peeled
off, which are where the funds are cashed out. The report counts these fetches
(`chain_txs`). Only peel steps qualify (`is_peel_step`: at most two inputs, two outputs, the
change found with at least Medium confidence and at least five times the payment).
Exactly: at most two inputs; exactly two outputs that are not OP_RETURN; the change guess of
§3.2 at Medium or more names one of them; and the change's value is at least five times the
other's. Forward, the change output of a peel step is queued without a hop toward the limit
and flagged as on the chain; where it went is then fetched as a chain step while the
allowance lasts, and under the budget after that, but its hop is never counted (§2, exact
rules). Every other output of a peel step, and every output of other transactions, adds a
hop.

The same holds **backward**: going back through a peel step whose traced outputs are all its
change stays on the chain (no hop, outside the budget). This matters for a wallet that pays
from one address and sends its change back to it: traced back from its last payment, every
earlier payment is such a step, and counting them had used up all the hops without leaving
the wallet ("hop limit reached" at its own address). Going back from a payment peeled off is
a hop like any other: the payment's receiver is not the chain. Exactly: a branch goes back
along the chain when the transaction is a peel step and every traced output of the branch is
its change (a whole transaction traced back is not); then each input's branch is queued
without a hop and flagged as on the chain, and its transaction is fetched as a chain step
while the allowance lasts.

When parts that came different ways meet in one queue entry, the entry keeps the chain flag
of the part that made it (§2, exact rules): whether fetching that transaction is a chain step
is decided by the first part that reached it since it was last taken from the queue. This
decides only whether that one fetch counts against the chain allowance or needs the budget
(past the budget, whether it is made at all); the hops counted are the route's.

### 3.4a Possibly a service's payout chain (a note, never a stop)
A wallet that pays out by machine spends one coin, pays one receiver, keeps the change, and
spends that change in its next payment minutes later at the same fee rate. A swap service's
or an exchange's wallet paying its customers looks like this. So does one holder paying out
in parts by script: the 2018 Lazarus peel chain of the golden cases (§7) shows the shape many
times. The shape cannot tell the two apart, so it is **never a stop and never above Low**
(ADR-0098): the trace goes on as §3.4 says, no lead, amount or end changes, and the reading
is said beside the result as a possibility with both meanings. It is not among the measured
error rates: no source was found that states, for a set of such chains, whose they are.

What it is for: if the run is a service's, the ends after it are that service's payments to
other people, not the traced funds' ends, and the address paid just before the run is the
one whose holder's records say what happened to the money.

**Exact rule** (`ct_heuristics::btc::payout_chains`, over the transactions the trace read).
A *link* is a confirmed transaction with exactly one input and exactly two outputs that are
not OP_RETURN. A link *follows* another when its input spends an output of the other, its
block time is not earlier and at most 3,600 seconds later, and its fee rate is the other's
to within 2% (|fee₁ × vsize₂ − fee₂ × vsize₁| × 100 ≤ 2 × fee₁ × vsize₂, the earlier one
first). A *run* starts at a link that does not follow the transaction that created its input
and goes on while exactly one link follows its last transaction. It counts when it has at
least 4 transactions and the transaction that created its first input is among those read
and has another fee rate than the run's first link by the same test (a run whose paying
transaction was not read says nothing).

*Before the run.* Let P be that paying transaction. Among the transactions read, take the one
that created coins P spends, if it is exactly one transaction, G. When G spends coins of at
least 3 addresses, has the run's fee rate by the same test against the run's first link, G is at
most 3,600 seconds before P and P at most 3,600 seconds before the run, the hand that pays out
already had the coin at G. From G, go back while the one transaction read that created coins of
the current one has the run's rate too and is at most 3,600 seconds before it. The first that
fails either test is the payment in, instead of P, and the address it paid the one to ask about;
the leads "reached through the run" are then those whose route holds that payment directly
followed by the earliest transaction of the same hand. Where one of these steps finds no
transaction read, or more than one, the run stands as above, with P.

**When it is said** (`ct_service::payout_chain`): on a forward trace, for each such run, the
leads whose route holds the paying transaction directly followed by the run's first
transaction are "reached through the run"; the run is said when their amounts together are
at least 5% of the traced amount, the largest first, and a run all of whose leads are
already under a run said is left out. The note names the address paid, the run's length and
its longest gap.

**In the answer** (ADR-0099, display only): those leads are one group of their own, with the
note's share, whatever each ended at; every other group, exchanges first, counts only the leads
reached another way. The group's sentence says how much of it ended at exchanges.

### 3.4b A wallet that pays many people in batches
Some companies never gather their customers' deposits. They spend one deposit alone on a few customers, the
change of that on the next few, and so on. No single payment has the 50 receivers of a batch payout (§3.3a), so a
trace used to run on through the company and name whoever its customers paid. This rule adds such payments up
(ADR-0156). It says what the wallet does, never who it is: "Likely a wallet that pays many people in batches",
always Medium. One person dividing their own money can look the same.

**Exactly.** Forward only, with `batch_runs` on (the app and the command line; a trace recorded before the rule has it
off), where the stop level is Medium or Low. It is asked for the transaction that spends a coin which is not exempt, where nothing before
(CoinJoin, service, the wallet that spent the coin) ended the coin. "Spendable" outputs are those that are not OP_RETURN.

A *batch* is a confirmed transaction with at most 3 inputs whose spendable outputs have at least 5 different
addresses, and which is neither a CoinJoin (§3.3, a Tx0 among them) nor a consolidation or service spend (§3.3a, any level).
Its *change* is its largest spendable output, the first of equal ones. Its *receivers* are the different addresses
of its other spendable outputs, without the change's address.

1. The run begins with the transaction that spends the coin: a batch with fewer than 50 receivers.
2. If an input of the run's last transaction has a start address, or labelled addresses of a perpetrator or of any other
   holder whose own wallet is followed (§2, "Labels during a trace") are at least half of its input addresses, the rule says nothing.
3. If the receivers of all transactions of the run together are at least 50 different addresses, go to 5.
4. Otherwise the transaction that spends the last one's change joins the run, and step 2 follows. The rule says nothing if
   the change has another address type than every input of that transaction; if the run already has 9 transactions;
   if the change is not spent (at the as-of block); or if the next transaction is not a batch, pays out more than its
   inputs, comes more than 24 hours later by block time, or differs in its version, in having a lock time other
   than 0, or in the sequence number of its first input.
5. *The guard.* Over all spendable outputs of the run but each transaction's change: if at least 50% have one and the same amount,
   or at least 98% are of one address type, the rule says nothing. One holder's own division looks like that.
6. The trace ends at the coin: the whole coin is the lead, with the transaction that spends it, at hop + 1.

**The name.** Among the labels at the stop level or above on the input addresses of the run's transactions: where one is a mixer's, a mining
pool's or a sanctions list's, or two name different services, nobody is named (`service.batch_run`, category unknown
service). Where there is no such label at all, the run is carried on by step 4, for the name alone, one transaction at a time until
one brings such a label (then the same is asked of all of them together) or none joins; one that step 2 would stop at ends this too, without a name. These
transactions change neither the count of receivers nor the guard.
Where still none has a label, the transaction that ends the run is asked: the one of step 4 that spends the last change (of an input's address type,
where the run has fewer than 9 transactions, and paying out no more than its inputs) but does not join. The same is asked of the labels on its
input addresses alone, if all of this holds: that change is at least 90% of all the run's last transaction pays out; it comes within
3 days by block time; its version, use of a lock time and first sequence number are the last one's; it has at least 2 spendable
outputs and no 5 of one amount; and it is no CoinJoin, no Tx0 and shows no sign of several parties (§3.5, without "an input address that gets back more"). Where all labels name one service, the lead is "Likely ‹service›: wallet that pays many people in batches"
(`label.batch_run`), with the label's level, at most Medium: the most certain label, the first of equals.

**Reading.** A transaction of the run not read before is read as a sample (§2, "Transactions fetched only to look at"): outside
the budget, at most as many as `max_txs` in a trace. Past that allowance the rule says nothing. One that cannot be read ends
the coin as not followed, with "could not read the next payments of the wallet that spent this". The answer is kept per first transaction.

**Measured:** on days the rule was not made on. The counts are in [MEASURED.md](MEASURED.md#34b-a-wallet-that-pays-many-people-in-batches).

**What it cannot do.** A person who pays uneven amounts to addresses of several types, all their own, passes the guard. Nobody
labels private people, so how often that happens cannot be counted. That is why the lead stays Medium, names nobody, and
can be traced past ("Trace onward through this wallet"). The seven Coinbase cases of the names test (ADR-0154) that showed the fault shaped
the rule: they are no proof of it. A payment to one or two receivers at a time is not caught.

### 3.4c The change comes home
A company that spends a customer's deposit alone on other customers leaves no name beside the coin. But it goes on with the
change, and sooner or later one payment gathers that change with the company's other coins. This rule names the wallet
from there (ADR-0181): "Likely ‹service›: the change went to its wallet" (`label.change_home`), with the label's level, at most Medium.

**Exactly.** Forward only, with `change_home` on (the app and the command line; a trace recorded before the rule has it off),
where the stop level is Medium or Low. It is asked for the transaction F that spends a coin which is not exempt, after the CoinJoin rule
and the change address of a named service (§3.3b), before every other. *Alike* means: the same version, both or neither with a lock time other
than 0, and the same sequence number of the first input as F. A *new type* is P2WPKH, P2WSH or P2TR.

*F.* The coin is at a P2PKH or P2SH address; F is confirmed, pays no address it spends from (its change would be there), and shows no sign of several parties (§3.5, without "an input address that gets back more"); none of its input addresses is a start address or
has a label of any kind or level.

*Where the run begins* (ADR-0195). A transaction *pays several* if it is confirmed, spends coins of one address alone, pays at least 5 different addresses, none of them that one, and shows no sign of several parties (as for F).
- F has one output, at an address A of a new type: with the transaction P that spends that output, if P pays several, is alike, at most 48 hours after F by block time, does not pay out more than its inputs, has no input address of the two kinds
  passed over below, and A is new. What is read: the spends of F's output, P, A's activity.
- F has more outputs and pays at least 5 different addresses: with F, if it spends at most 3 coins or coins of one address alone.
- F is a *round payment*: see there. Nothing of "The run" and "The name" holds for it but what is named there.
- F may show its change *by the fee rate*: see there, with the same limit. It is asked also of a round payment whose rest names nobody.
- F pays fewer: with F, if it spends at most 3 coins, of several addresses, and one of them, at an address A of a new type, was made by a transaction B that pays several, is alike, at most 3 days before F, does not pay out more than its
  inputs, spent an address of the coin's type, and A is new. The coins are asked in input order: B is read, and A's activity where the rest holds.

Otherwise the rule says nothing. The run's own addresses are, beside those named below, those F spent from, and A in the first case.

*The run.* Of its last transaction T these outputs are looked at: spendable; at an address of a new type (after
the first, of the type of the change the run last followed); not at an address the run spent from; spent by a confirmed transaction (at the as-of
block) at most 48 hours after T by block time. The transactions N that spend them are taken by the earliest block time, then the lowest output. Of an N that spends several of them the
first output counts as the change C.
- Passed over: an N that pays out more than its inputs; one with an input at a start address, or half of whose input addresses or more carry labels of
  a perpetrator or of any other holder whose own wallet is followed (§2, "Labels during a trace"); one that is not alike.
- N spends coins of one address alone: if it pays at least 2 different addresses, the run has at most 12 transactions and C's address is new, the run
  with N added is asked later in the same way, after every run found before it. Otherwise it is passed over.
- N spends coins of several addresses: it is passed over if it spends more than one of the outputs looked at or shows a sign of
  several parties (as for F). Otherwise it is asked for the name, and the first N that gives one ends the search.

*A round payment* (ADR-0198). It spends one coin and has two outputs, to two different addresses, neither of them the coin's. One value is a whole number of 100,000 sats and not 0; the other, its *rest*, is no whole number of 100 sats
and at an address of the coin's own type. A company pays one customer out of another's deposit like this, and so does a person: whose wallet it is, only the coins gathered with the rest say.
- Of the last payment T (F first) the transaction N that spends the rest is read. The rule says nothing where the rest is unspent, N spends the other output too, N is more than 48 hours after T or not confirmed, is not alike,
  or would be passed over by the first point of "The run".
- N spends one coin: the rest's address must be new, and N must be a round payment itself. It is then the last payment. At most 6 payments in a row are looked at, F the first.
- N spends several: it shows no sign of several parties (as for F), names somebody by points 1 and 2 of "The name", and the rest's address is new. Own addresses are those the payments spent from, and the last rest's.

*By the fee rate* (ADR-0198). It spends one coin and has two outputs, to two different addresses, neither of them the coin's and at least one of the coin's own type, and pays 2 satoshis per virtual byte or more
(`HOME_RATE_LEAST`). A wallet often keeps its fee rate from one payment to the next; whoever was paid has no reason to pay the same.
- Of the last payment T (F first) each output at an address of the coin's own type is looked at, in output order, and the transaction N that spends it is read. It *goes on* when N does not spend the other output too, is alike, its fee rate differs
  from T's by at most 1% of T's (`HOME_RATE_PERCENT`), and the output's address is new. Exactly one output goes on, and its N is at most 48 hours after T and not passed over by the first point of "The run"; else the rule says nothing.
- N spends one coin: it must be such a payment itself and is then the last payment. At most 6 in a row are looked at.
- N spends several, at most 100 (`HOME_RATE_GATHERS`; a larger one is a company gathering what it was paid): as for a round payment.

*New* is an address whose activity counts exactly one received output, ever.

*The name* that N gives. The run's own addresses are those its transactions spent from, and C's.
1. Among the labels on N's other input addresses at the stop level or above that are a service's, and no mixer's, mining pool's or sanctions list's, the most
   certain is taken, the first of equals. At least one such label is on an address of the coin's type.
2. No label of any level on an input address of N, own ones included, or on another own address names anybody else (letter case aside).
3. Of N's inputs at addresses of C's type that are not own ones, the transactions that made them are read, in input order, each once, those of the run
   left out, at most the first 8. Each is alike, and no label of any level on its input addresses names anybody else.
4. At least one of those was made at most 3 days before N by block time and has input addresses, none of them an own one.
5. C's address is new.

**Reading.** At most 120 answers for one F: the spends of a transaction's outputs and a transaction count one each, also where they were
read before; an address's activity does not count. Where the 121st would be needed the rule says nothing. A transaction not fetched, nor sampled (§2), nor read by this
rule before is read outside the budget with an allowance of the rule's own, at most 3 times `max_txs` in a trace (`HOME_BUDGETS`), so that the samples of the other rules do not
run out through it; they do not use what it read. An address's activity is an address check. Past either allowance the rule says nothing (for an address: it is not new). One that cannot be read ends the coin as
not followed, with "could not read the next payments of the wallet that spent this" (for an address, as for any address check). The answer is kept per F and address type.

**Measured** on unseen spans of three days, companies and people's own wallets: [MEASURED.md](MEASURED.md#34c-the-change-comes-home).

**What it cannot do.** It says the company held the wallet, not whose account it was. Before 2018, when nearly all payments were put together the same way, and where the change stays
at an address of the old type, it knows round payments and payments at one fee rate only. The start's own coin is not named. The Coinbase cases of the names test (ADR-0154) shaped the rule: they
are no proof of it.

### 3.5 Are these wallets connected?
Two to twenty Bitcoin addresses compared (ADR-0115; `ct_heuristics::btc::connect`, `ct_service::connect`). It is a
page of its own: it changes no trace, names no owner, and never says "not connected", only that no link was found
in what was read.

**What is read.** Of each address the newest 200 confirmed transactions. Then the addresses two or more of them dealt
with: one a label names is set aside; of the others the 12 used by most are looked at, one with more than 200
transactions is set aside as busy, and the histories of up to 8 quiet ones are read the same way and join the
comparison. What was not read is said.

**Transactions several parties build**, with two input addresses or more, say nothing about one owner and are left out of every sign:
- a CoinJoin ([§3.3](#33-coinjoin-detection)), or a smaller one of its shape: as many equal outputs, each to an address
  of its own, as input addresses, and beside them only each input address's own change (what it put in less the equal
  amount, less at most the fee; an address with no more than the fee left may have none), at least one of them with such change; or a CoinJoin of two people
  with several coins each: two equal outputs to separate addresses, exactly two others, and at most 12 input addresses that
  can be shared out so that each side's coins make one of each, less at most the fee;
- a purchase, told by an input with a signature that leaves the other inputs open (`SIGHASH_ANYONECANPAY`), as a
  marketplace's listing has for a stranger to complete; by an input address that gets back more than it put in (the seller's price); by a data output (`OP_RETURN`) whose data
  begins with `SHORD`, an order-book trade in tokens where the buyer spends the seller's one-time order coin; or, from block 767,430
  (the first inscription), by a coin of at most 10,000 sats from one input address handed on at exactly its own value to
  another address, or a larger one where the transaction has at least 3 outputs with a value, room for the price and
  change. The last also drops an owner's own transfer of a collectible: a link lost, never one made up;
- the deposit two traders lock up together, as on Bisq: exactly two input addresses, version 1, lock time 0 and every
  sequence number final, and the first output that can be spent a P2WSH script, or a P2SH one where an `OP_RETURN` of 32 bytes (the
  contract's hash, written until 2022) stands beside it, with at most one other such output (a trader's change).

**The signs**, for two addresses among those compared:

| Sign | Exactly | Level |
|---|---|---|
| One key runs them | a payment out of one shows its single key, and that key makes the other's address too ([§3.7](#37-named-by-the-same-key-on-another-chain)); a key everybody knows shows nothing | High |
| Spent together | both are input addresses of one transaction | Medium; High where a second transaction says it of the same two: spent together again, emptied together or handed back |
| Took the change of its payment | the score card below names an output of a payment one of them signs, at the other's address, as its change | Medium |
| Emptied together | each sent on, in a transaction of its own whose inputs are all its own and which has one output, to the same quiet address with no label; the last at most 60 minutes after the first of its wave; the amounts of the wave not all equal; and wallets emptied so are at least half of all the payments others ever made to that address | Low; Medium where a second sign says it of the same two: one key runs both, spent together, one took the change of the other's payment, one paid the other, handed back, or emptied together into a second address |
| Handed back in the same block | its whole history read, one address was paid only by the other, each payment in a transaction with that one input address, and sent everything back there in one-output transactions, in the same blocks | Medium |
| One paid the other | an output of a transaction one of them signs pays the other, which does not sign it | Low |
| Paid the same address | both paid one quiet address with no label, and were not emptied into it together | Low |

**The change link.** The card (`ct_heuristics::btc::change_card`) reads a confirmed payment that no several parties built (as
above), with exactly two outputs, to two different addresses, neither an input's. Each output gets these points, in tenths of a
natural-log unit:

| Fact about the output | Points |
|---|---:|
| the same script type as every input | +6 |
| its value in sats ends in exactly three zeros / in four or more | -34 / -46 |
| two or more inputs, and its value is below the smallest | +33 |
| it is the last output | +8 |
| its address was never paid and never spent before the payment | +18 |
| spent by a transaction of another version | -33 |
| of another lock-time habit: none, the block's height or up to 101 below it, anything else | -36 |
| of another sequence habit: all ffffffff, all fffffffe, all fffffffd, all 0, all another value, mixed | -21 |
| of another signature habit: one of the two holds a DER signature with a 33-byte R, the other at least four DER signatures and none such | -28 |

An output not seen spent gets none of the last four. The output that leads by 46 points or more is the change, where its address was
never used before and is not a service's (by label, activity or the way it is emptied); an address of more than 200 transactions counts as
used, and is not read. The points were fitted on payments of April and May 2025 and tested, frozen, on five other periods
(ADR-0120): 99.81 to 99.88% right on small wallets whose later spending shows the change, an estimated 1.9 to 2.3% wrong at most
among all payments of wallets of up to 20 addresses, and up to 11% by one estimate at larger ones. A change link never makes a group of more than 200 addresses. Each step of a way has its chance, 0.98 for a change
link and 0.995 for any other; they multiply, and a group that needs a way under 0.95 is Low: two change links in a row are Medium, three are not.
The traces ask the same card, with the limits of [§3.2](#32-change-detection).

"Quiet" is at most 200 transactions in the address's whole history. That one address paid both is **not** a sign and is
only listed among the things left out. The page lists one entry a transaction (or a shared address) with every wallet it
links, not one a pair, and says in the answer itself how the signs it rests on can be wrong.

**Groups.** High and Medium signs join addresses; Low ones never do, so wallets emptied together are joined only where a
second sign agrees. A group is High when High signs alone join all of it, else Medium. Where a member is a service's by its label, its activity or the way it is emptied (§3.3a), the page
says that the one owner can be the service and its customers different people. It says "possibly a service" where a
transaction that spends members together has one output, to an address with more than 200 transactions or one labelled as
a service's (up to 4 such addresses are looked at): that is how a service gathers what its customers deposited. Every
answer that joins wallets also says that a service signs for its customers. It says "possibly a service" too where members are
joined by wallets emptied together, 20 or more in one go: a service, or a thief, empties many people's wallets so, and few
people keep that many. The 20 is chosen, not measured.

**Looking further out.** Where what the wallets did themselves does not join them all, the search goes on from each of
them through wallets nobody asked about (`connect::web`, `ct_service::connect::outward`):
- one step is one transaction that spends several addresses, a payment and its change, or one address handed back to; to find
  the change, both addresses paid are read, which counts towards the limit, eight payments of a wallet before the search moves on. Only these strong signs are
  followed, never a payment, and never wallets emptied together, which alone show nothing;
- how far it goes is the person's choice ("How far to look"): wallets up to 3 steps from one asked about and 60 in all
  unless set otherwise, at most 50 steps and 5,000 wallets; the nearest are read first and in turns, so one large wallet
  does not use up the limit of the others;
- a way counts only when every wallet on it was read or looked at. None leads through a wallet with more than 200
  transactions, one that behaves as a service's or as a deposit address, or one labelled as a service's; a step
  that holds such a labelled wallet, or more than 50 addresses, is a service at work and is not taken;
- a group joined this way is Medium at most, whatever its signs: each step adds its own chance of being wrong.
  A group that needs a wallet more than 3 steps from every one asked about is Low, and said with "possibly".

The page says how many were read, why the search ended, and, for each wallet asked about, the other wallets strong
signs lead to, also where they lead to none of the others, with the confidence (Medium; Low beyond 3 steps) and how that can
be wrong. Of wallets emptied in the same go only the number is said: nobody asked about them, and they can be strangers. Stop, or a source that no longer answers, ends the search and
keeps what the wallets did themselves.

**On Ethereum, its rollups and Tron** (`ct_heuristics::account::connect`, `ct_service::connect::accounts`) dealings are listed: one
paid the other, and both paid the same quiet address, each Low. Nothing further out is looked for, and the answer says so.
- **One key that signed for two accounts joins them, on Tron** (`connect.one_key`, High, ADR-0121). The key is recovered from the
  signature. Counted are the newest 200 transactions each account sent, where they have exactly one signature and pay, call a
  contract, or were signed with the owner's right (a right used only to lend energy or bandwidth is a rental service's). It is proof that one key
  controlled both at the time, not that they have one owner, and is said so.
- **One has full control over the other, on Tron** (ADR-0142): a fact read from the account, not a sign, so it joins nobody. Said where the key of one
  wallet asked about alone reaches the threshold of the other's owner permission, which can move everything and change who may; also whether
  the account's own key still does. Rights shared by several keys, active permissions and holders nobody asked about are not listed.
- **One gave the other its first ether, on Ethereum** (`connect.first_ether`, Low, joins nobody, no number given): the first payment of
  ether by a transaction that the wallet took part in was the other's to it. Not where the giver is a labelled service, has more than 1,000
  transactions or token transfers, or made more than 8 a day on the days it did anything.

Of each
address the newest movements are read (4 pages of the source). Counted are transfers of more than nothing in the chain's coin and in
the tokens listed as known (USDT, USDC, by contract): a made-up token can name a payer who never paid, and a transfer of
nothing can be sent in anyone's name. An address several of them dealt with is set aside where a label names it, where it is a
contract (a contract wallet is not), or where it has more than 200 transactions or token transfers.

**Measured:** each sign on 52 whole days of the chain, and whole groups with a known answer. The counts are in [MEASURED.md](MEASURED.md#35-are-these-wallets-connected).

### 3.6 Named by a company's key
Some services give each customer a shared-signature address, one that needs several keys to pay out, and put a key of their
own into every one of them. The first payment out of such an address shows its script, and with it all its keys. If the
service's key is among them, the address is one more of the service's (`label.company_key`, ADR-0132).

**The list.** A label pack's `[[key]]` rows (`list-017.toml`, counted by the linking study on days of 2022 to 2026): the keys
that all of a service's addresses share, how many keys an address has and how many must sign, the wallet whose label names
them, how many such addresses were seen, and how many of those had a name already. A key is listed only where all those names were one service's.
The list itself names nobody: without a label on that wallet a key says nothing.

**Exact rule** (`ct_heuristics::btc::company_key`, `ct_trace::key_label`), for an input whose keys are shown:
1. its script asks for the listed number of signatures out of the listed number of keys, and **every** key of the row is among
   them, compared by x coordinate (a key's shorter and longer form are one key);
2. the script made again from the keys shown gives this address, as P2SH, P2WSH or P2WSH in P2SH. A
   transaction's id does not cover the witness, so what a source shows there counts only when the address itself proves it;
3. the wallet the row names has a label of a service (not a sanctioned person's).

**How sure.** Medium where the other keys are too few to sign without the service: whoever pays out of the address, the
service signed. **Low** where they are enough: the service's key is public, and anybody can put it into an address of their own to look like the
service. Never surer than the label on the wallet the row names, and never High.

**In a trace** the name counts wherever a label does, once the trace has read a payment out of the address; nothing extra
is read. An address's own label comes first, unless it is a Low one of a service and the key's name is surer. At Medium the trace ends there: "Likely ‹service› (‹category›)". At
Low it goes on, as at any Low label. An address that has paid nobody yet shows no key and stays unnamed. The Bitcoin address page and the command line
say the name too, from the payments on the page.

**What it cannot tell**: whose account at the service it is, or whether the address is a customer's or the service's own.
A service can also run wallets for another company, whose addresses would then carry its key.

### 3.7 Named by the same key on another chain
One private key makes one address on Ethereum and its rollups (the same text), one on Tron and five on Bitcoin, all by fixed
recipes. Whoever can pay out of one can pay out of all of them, so a label on one names the others (`label.same_key`, ADR-0133;
`ct_heuristics::one_key`, `ct_trace::same_key`). That the addresses share a key is arithmetic; the name is only as good as the label it comes from.

**Exact rule**, for an address with no label of its own, or only a Low one of a service:
1. **a key runs it, and the same one.** On Bitcoin a payment out of the address shows a single key, and that key makes this very
   address: P2PKH from the key's shorter or longer form, P2WPKH, P2WPKH in P2SH, or taproot without a script (BIP 86). On an account chain
   the addresses compared have the same 20 bytes, and the newest transaction the account sent is signed with its own key (on Tron the key is
   recovered from the signature; on Ethereum and its rollups the sender's key always signs). A contract has no key, and without such a transaction there is no name;
2. **another of the key's addresses has a label of a service** (not a sanctioned person's). A label of a crime or of a private person names nothing here. The
   surest label counts; of two as sure, Ethereum's before Tron's, then the rollups', then Bitcoin's;
3. **the key is a secret.** One of the first 1,048,576 private keys, or one made from a famous phrase, is
   everybody's: it names nothing. Of an account, whose public key is not at hand, a shorter list of such keys is asked.

**How sure.** As the label it comes from. A label on **Tron** counts for Medium at most: a Tron account can be handed to
another key, and whether that one was is not looked at.

**In a trace** the name counts wherever a label does. On Bitcoin nothing extra is read; on an account chain one request is made,
and only where the same digits carry a service's label on another chain. At the stop level the trace ends there: "Likely ‹service› (‹category›)". The address
pages say the name, and list the key's other addresses whether or not one is labelled. "Check secondary source" reads again who signed the
transaction that shows the account's key: on Tron it recovers the key itself, on the others Infura states the sender.

**What it cannot tell**: whether the label it comes from is right, who else has a copy of the key, or
what the service uses the address for. Many services use another key on each chain, and then this rule says nothing.

### 3.8 A swap network's vault, by the notes in its own payments
THORChain and the networks built like it keep their bitcoin at a few addresses, their vaults, and change them every 3 to
30 days, so a list read once a week is always behind. Every payment such a network makes says in its `OP_RETURN` output
which payment in it answers. An address whose own payments carry those notes is a vault (`service.swap_vault`, ADR-0148).

**Where it is asked.** In a forward trace, on the page the deposit rule reads (§3.3a "Deposit forwarding": the same
conditions, the same one request, the same count), after a name by a company's key (§3.6) and before the deposit rule. The coin ends
there, and the answer is kept for the trace like that rule's. At a **busy** address the trace ends as before, "Likely service (busy wallet)": the page is
then read beside the trace, for the same ends as in §4.7 (5% of the traced amount or more), and a vault found there is said beside the result. It
is not in the trace's record, and "Check secondary source" does not check it. The Bitcoin address page asks it of the payments it shows, where no label names the address.

**Exact rule** (`ct_heuristics::btc::swap_vault`), on a page of the address's history, leaving out what the deposit rule leaves out. A
transaction's *note* is the text of its first `OP_RETURN` output that holds one.
1. A *noted payment* spends from the address, and its note is `OUT:` or `REFUND:` (capitals) and then an id, whose first
   character is a hexadecimal digit. There are at least 10 (`VAULT_MIN_NOTED`), and every one spends from this address alone: one
   with any other input, or an input without an address, and the rule does not hold.
2. The network is told by three signs. *A listed vault*: a payment whose note begins `MIGRATE:`, from the address to
   another (outputs worth more than 0) or paying it from another, where that other address has a label with the name THORChain or
   Maya Protocol. *The number it states*: such a payment's note, `MIGRATE:` and then digits only, gives the network's own block number at
   that moment. Where it lies within 150,000 (`VAULT_CLOCK_WITHIN`) of one network's count at the payment's block time, by the table below,
   it is that network's; further from both, it says nothing. *Its orders*: of the transactions that do not spend from it, pay it in their first output that has an address, and whose
   note is an order (at least 8 characters; before the first colon, in any letter case, one of `=`, `s`, `swap`, `+`, `add`, `a`, `-`, `wd`, `withdraw`,
   `$+`, `$-`, `loan+`, `loan-`, `donate`, `d`, `bond`, `~`, `trade+`, `trade-`, `secure+`, `secure-`, `r`, `=<`, `m=<`), those that name
   an account of a network: `thor1` or `maya1`, in any letter case, right after a colon, a slash or a comma (a test network's `sthor1` is
   none). THORChain: at least 3 (`VAULT_MIN_ORDERS`) name its accounts and none Maya's. Maya: at least 3 name its accounts, and they are at
   least 5% (`VAULT_MAYA_ORDERS_PERCENT`) of the orders that name either's, for Maya's vaults take orders for THORChain accounts too.
3. Where the signs there are name one network, the end is "Likely THORChain (bridge): vault" or "Likely Maya Protocol (bridge): vault". Where there is none, or two
   disagree, it is "Likely a swap network's vault, built like THORChain". Category bridge, Medium, always.

**The networks' counts**, at noon UTC, read from their vaults' own notes. Between two days the count runs evenly (of 8,360 numbers seen
7,474 lay within 60,000 of it and the others, test networks', a million or more away); before the first day there is none; after the last it grows by the daily number for each whole day.

| THORChain | Block | Maya | Block |
|---|---|---|---|
| 2021-04-14 | 67,401 | 2023-04-15 | 528,100 |
| 2021-07-15 | 1,475,802 | 2023-10-07 | 3,183,803 |
| 2021-11-23 | 3,018,254 | 2025-03-01 | 10,069,361 |
| 2023-09-21 | 12,694,848 | 2026-11-15 | 19,283,612 |
| 2025-10-04 | 23,116,966 | | |
| 2026-12-17 | 29,129,192 | | |
| a day after that | 13,700 | a day after that | 14,800 |

**Measured:** 14 of 18 listed vaults found, none given the wrong network. The counts are in [MEASURED.md](MEASURED.md#38-a-swap-networks-vault).

**What it cannot tell**: that nobody wrote such notes on purpose. None was seen in 115 days, but anyone can. A vault opened a short time ago
has made too few payments. The table ends in December 2026: a network's pace changes, and after a year or two its numbers may lie
outside the line, which then says nothing until the table is carried on.
