# Bitcoin reference: disagreements with the engine

The reference (`reference.rs`, `rules.rs`) computes a Bitcoin report from `docs/TRACING.md`
alone (ADR-0035 A.8); `../reference_btc.rs` compares it with the engine's report, exactly, on
every recording of the `bitcoin` and `bitcoin-scenarios` sets and on the synthetic graphs of
`generator.rs` (with the boundary modes of `boundaries.rs`). Each disagreement below is OPEN
until an adjudicator, who may read the engine,
adds an "Adjudication": ENGINE BUG (engine fixed), DOC GAP (TRACING.md changed) or REFERENCE BUG
(the sentence misread).

Round 1: 161 of 161 recordings compared, no difference. Synthetic (default 2,400 graphs,
`CT_REFERENCE_CASES` raises it): every difference is D1 (cases 824 and 1725 of the default run;
9 of 10,000 with `CT_REFERENCE_CASES=10000`: 824, 1725, 3746, 4544, 5525, 6103, 8264, 9264,
9424). Each differing case prints the readings below it used; all nine used only
"witness script key not 33 bytes".

Re-run after the round-1 adjudication (the reference updated to §3.3 "Lightning channels" as it
now reads: the two key items are not examined): 161 of 161 recordings compared, no difference;
synthetic, default 2,400 graphs (2,142 compared, 258 refused by both), no difference; 10,000
and 40,000 graphs (`CT_REFERENCE_CASES`), no difference. The generator now also gives
channel closes a key item of 64 or 68 hex characters or of other characters (`OP_0`, `zz`), and
two spaces between two items now and then. Every mutation is caught by a difference. Nothing
is OPEN.

Round 2 (the review after round 1). The reference now follows §2 "The start" as it reads
after D2 and §3.3's witness items as "separated by runs of whitespace" (Unicode whitespace,
none at the ends); 12 boundary modes (`boundaries.rs`, one case in 32 each) put every rule
boundary the review named exactly at, just under and just over the value, each with a
mutation in `rules.rs` and a "… decided" coverage key counting the cases where the boundary
changed the outcome (`RULES`; the rarer ones must be reached at least 5 times, `OFTEN_RULES`).
Newly compared: whether an edge has a note where §2 "Flows" says what the note is, the
transactions a lead's evidence must name (§2 "Two passes at the end", §6), and, when both
refuse, the rule that refused; each recording set must list at least one recording and
every listed one is compared. Results: 161 of 161 recordings compared (`bitcoin` 150,
`bitcoin-scenarios` 11), no difference. Synthetic, default 3,200 graphs: 2,936 compared, 264
refused by both (every one for a rule the reference refuses it by: as-of 155, minimum 69, no
seed output 25, share 15), 14 differ, every one only as D3 (cases 577, 867, 896, 900, 964,
1315, 1569, 1604, 1731, 2209, 2240, 2916, 3012, 3171). 10,000 graphs: 9,200 compared, 800
refused by both, 33 differ, every one only as D3. Each of the 44 mutations is caught by a
difference (the test prints the counts); "default minimum one sat higher" mostly by the
report's `min_amount` itself, while a part exactly at a default minimum of 100,000 sats
(100,000,000 traced; key "part exactly at a default minimum of 0.1%") is what "<= for < at the
minimum" turns around. D2 is resolved (the reference follows §2 as
changed; `d2_whole_transaction_burning_everything` passes). OPEN: D3.

Follow-up round 1 (D3 adjudicated: ENGINE BUG, the engine fixed). Re-run: 161 of 161
recordings compared, no difference; synthetic, default 3,200 graphs: 2,936 compared, 264
refused by both (as-of 155, minimum 69, no seed output 25, share 15), none differ; 10,000
graphs: 9,200 compared, 800 refused by both, none differ; every mutation is still caught.
Nothing is OPEN.

Follow-up round 2 (the reference updated to §2 "Two passes at the end" as it reads after D3).
For funds at rest in an unconfirmed coin the reference now requires the coin's own
transaction in the evidence as well as an earlier unconfirmed one, and, when the coin's own
is the first not confirmed, exactly once (interpretation 25; counted only where the text
fixes the count). `d3_smallest_case` runs the D3 graph and the same graph with U1 confirmed;
the coverage the test asserts gained "lead behind two unconfirmed transactions", "at rest
unconfirmed: its own transaction the first unconfirmed" and "at rest unconfirmed behind an
earlier unconfirmed transaction" (each at least 5 times in the default run) and the reading
"at rest unconfirmed, mixed in its own transaction"; three mutations were added: "last
unconfirmed transaction on the path named", "every unconfirmed transaction on the path
named" and "unconfirmed coin's own transaction named twice". The `(D3 only)` marking is
gone. Re-run: 161 of 161 recordings compared (`bitcoin` 150, `bitcoin-scenarios` 11), no
difference; synthetic, default 3,200 graphs: 2,936 compared, 264 refused by both (as-of 155,
minimum 69, no seed output 25, share 15), none differ; 10,000 graphs: 9,200 compared, 800
refused by both, none differ. Each of the 47 mutations is caught by a difference (the three
new ones in 18, 21 and 12 synthetic cases). Nothing is OPEN.

After the engine's "change" edges began to say what picked the output (ADR-0036 stage 4a:
`evidence` on the role, the signals that voted or the CoinJoin amount match). §2 "Flows" now
says so and calls it an explanation, not a rule, so `compare.rs` compares a change edge's role
and confidence and leaves that text out, as it leaves out the other evidence texts' wording.
`reference.rs` changed in one way only: the two places that make a change edge fill the new
field with nothing, because the engine's type now requires it; no rule was read from the
engine for it. The stored reports with a change edge were refreshed for the new field
(ADR-0035 A.13: `bitcoin` 40, `bitcoin-scenarios` 4; recordings kept). Re-run: 161 of 161
recordings compared (`bitcoin` 150, `bitcoin-scenarios` 11), no difference; synthetic, default
3,200 graphs: 2,936 compared, 264 refused by both, none differ; every mutation is still
caught. Nothing is OPEN.

Deposit forwarding (§3.3a, ADR-0045, 2026-12-13). **Not blind:** the same session wrote the
rule into the engine and TRACING.md and then this part of the reference, from the TRACING.md
paragraph "Deposit forwarding" as written, without copying engine code; an author reading
their own text can repeat their own misreading, so this part checks the engine against the
text, not the text against an independent reader. A second reader should redo `rules::deposit`
and `St::deposit_check` from the paragraph alone. What changed: the data gains each address's
first history page (`Data::history`; the in-memory one derives it as
`generator::history_page`: confirmed transactions paying or spending the address, newest block
first, 25; recordings of the synthetic graphs carry it for every address whose activity shows
6 transactions or more); `check` tries the rule where the busy-address rule did not stop
(forward, stop level Medium or lower, not as of a block, at least 6 transactions; the read
counted against the address-check budget); a failed read is a failed check ("address history
could not be read: …") and its lead a data error. Labels are not part of the reference, so the
named title (a label every spend paid) is not compared. A 13th boundary mode builds a deposit
address with one boundary deciding per variant (a sweep at exactly 14 days, exactly 3 receipts,
a full page whose oldest block holds a spend with change back, exactly 80% of the spends
co-spent) and a history the replay lacks; four mutations turn those around. Re-run: 161 of
161 recordings compared, no difference (every one is as of a block or backward, where the rule
does not apply); synthetic, default 3,200 graphs: 2,955 compared, 245 refused by both, none
differ; the rule tried 135 times, held 77, its read failed 19 times and was skipped by the
budget once; each of the 51 mutations is caught by a difference (the four new ones in 20, 19,
19 and 19 synthetic cases). Nothing is OPEN.

The CoinJoin kinds' "inputs from 2+ addresses" (§3.3, 2026-12-19). Deleting that condition from
the engine's Whirlpool-style, chip-split or generic rule, or from the reference's, failed no
comparison, even over 10,000 graphs: no template paid equal outputs from inputs at one address,
so the condition never decided. `rules.rs` is unchanged as a reading of the text (it already
had `din >= 2` for the three kinds); what is new is test data and three mutations, written by a
session that had read the engine, so this part checks the comparison, not the reading. A 14th
boundary mode (`one_address` in `boundaries.rs`) builds a round of each of the three kinds with
every other rule of the kind met and the inputs at one address, at two, or each at its own;
three mutations ("Whirlpool from one input address", "chip split from one input address",
"generic from one input address") let one address be enough, and the reference counts where the
condition decided. Re-run: synthetic, default 3,200 graphs: 2,989 compared, 211 refused by both,
none differ; the condition decided 13, 15 and 30 times, and each new mutation is caught in as
many synthetic cases; 10,000 graphs: 9,300 compared, 700 refused by both, none differ (48, 50
and 106). The engine with `>= 1` in each kind's rule in turn differs from the reference in 13,
15 and 30 cases. All 56 mutations are caught by a difference. Nothing is OPEN.

A trace from several starts (ADR-0095, 2026-12-20). The reference now follows §2 "The start",
"Several starts", "Order of work", "A part that reaches a seed output" and the stop reason
`at_start`, written from that text alone by a session that did not read the engine, its tests
for this or the change that added it. The generator makes one case from several starts for
every five others, beside them (`several_case`; the cases before keep their random streams):
starts anywhere in one random world (so a start is often paid on in a transaction another
start is an output of, in either order), two worlds apart or joined by one transaction, a
chain of starts each paid on into the next (with other funds or a second traced coin beside it,
two seed outputs at one address), payments to one address in different transactions spent
together, and what the rule refuses (one start, 201, a whole transaction or a nested list as a
start, backward, a share or a mixing point, an output named twice, an output that is not
there, an unreadable transaction, a start after the as-of block). Results: 161 of 161
recordings compared, no difference (a trace from one start is unchanged). Synthetic, default
3,200 + 640 graphs: 3,517 compared, 323 refused by both (60 by the several-starts rule, each
by a rule the reference refuses it by), none differ but as D5 (162 cases: every case in which a
part reaches a seed output from another address); a part reached a seed output 369 times (228
mixed, 55 a seed output reached again). Four new mutations, each caught by a difference: "part
reaching a seed output queued anyway" (5 cases: those that agree, which D5 leaves few of),
"at_start lead with the seed output's own route" (5), "default minimum from the first of
several starts" (209), "start addresses of the first of several starts only" (143). 10,000 + 2,000 graphs
(`CT_REFERENCE_CASES=10000`): 10,925 compared, 1,075 refused by both, none differ but as D5 (476
cases). D5 was then adjudicated (ENGINE BUG, fixed): with it closed, the default run has none that
differ.

The score card (§3.2, ADR-0123), first round: `generator::card_case` adds one case with the card on for
every two others. Default run 5,440 graphs, 1,600 of them with the card on and 911 where it is asked:
every difference is D6 (6 cases), D7 (13) or D8 (5), all OPEN; with `CT_REFERENCE_CASES=12800` (21,760
graphs, 6,400 with the card on) the same three, 21, 59 and 19 cases. All three were gaps in the text (below):
with TRACING.md's sentences added and the reference following them, the default run has none that differ.
No stored recording was made with the card on, so none of this is checked on real transactions yet.

## D1. A 2-of-2 witness script whose key is not 33 bytes is a channel close to the engine

- **Status:** RESOLVED (adjudicated in round 1: DOC GAP). The reference now follows §3.3 as
  changed: the third and fifth items are not examined, so `d1_case(64)` is a mutual channel
  close for both, and `d1_smallest_case` passes. (The generator draws more for a channel
  close now, so the case numbers above name other graphs; every synthetic case agrees.)
- **Smallest case:** `generator::d1_case(64)`, run by the test `d1_smallest_case`
  (`cargo test -p ct-verify --test reference_btc d1_smallest_case`). Transaction S (block 100)
  pays one output, 9,990,000 sats, to address A. Transaction C (block 101, locktime 0,
  sequence 0xffffffff) spends S:0 alone; the input's witness script is
  `OP_PUSHNUM_2 OP_PUSHBYTES_33 02 11…11 (66 hex characters) OP_PUSHBYTES_33 03 22…22
  (64 hex characters, 32 bytes) OP_PUSHNUM_2 OP_CHECKMULTISIG`; C has one output, 9,980,000
  sats to address B, unspent. Forward from the output S:0, `max_hops` 3, `max_txs` 10,
  address checks off, stop level Medium, no minimum, no as-of. The same graph with a second key
  of 66 hex characters (`d1_case(66)`) agrees: both see a channel close.
- **TRACING.md, §3.3 "Lightning channels":** "Exactly: the input's witness script, as the data
  source prints it, is the seven items `OP_PUSHNUM_2 OP_PUSHBYTES_33 ‹key› OP_PUSHBYTES_33 ‹key›
  OP_PUSHNUM_2 OP_CHECKMULTISIG`; it is a force close when the transaction's locktime has 0x20
  as its top byte and the input's sequence 0x80 as its top byte, else a mutual close when it
  has at most two outputs that are not OP_RETURN. A channel close followed as an ordinary
  transaction mixes, in both directions (§6)."
- **Reference expects:** `OP_PUSHBYTES_33 ‹key›` pushes 33 bytes, so each ‹key› is 66 hex
  characters as the data source prints it. A 64-character item after `OP_PUSHBYTES_33` is not
  that script, so C is no channel close: an ordinary one-owner payment. Lead "Funds at rest
  (unspent)" at B, C:0, 9,980,000 sats, a fact (confidence certain), `mixed_in` none; the flow
  S:0 → C:0 unmixed.
- **Engine gives:** C is a channel close. The same lead is `mixed_in` C with claim
  inference `allocation.pro_rata` Medium (confidence medium), and the flow S:0 → C:0 is mixed
  in C. Every other compared field agrees.

Adjudication (round 1): DOC GAP. The sentence names the five opcodes but not whether the two
‹key› items are checked, and both readings are fair: the reference's (a key pushed by
`OP_PUSHBYTES_33` is 33 bytes, so 66 hex characters) and the engine's (‹key› stands for
whatever item is there; only the five opcodes are compared). The engine's reading is
acceptable: the data source prints exactly the 33 bytes an `OP_PUSHBYTES_33` pushes, as 66 hex
characters, so on real data the two readings never differ (every one of the 851 two-of-two
witness scripts in the `bitcoin` and `bitcoin-scenarios` recordings, repeats counted, has two
66-character keys); only made-up data can put another item there. Where they differ, the
engine's answer is the cautious one (a likely channel close, an allocation at Medium, not a
fact), so it presents no guess as a fact, and the amounts are the same. The detection rule
is not changed. TRACING.md §3.3, "Lightning channels": the "Exactly" sentence now says the
script is seven items separated by spaces, the first, second, fourth, sixth and seventh
exactly those words, and the two ‹key› items (the third and fifth) not examined at all,
whatever their length or characters; an item of another length there does not stop the
match. With that reading, `d1_case(64)` is a mutual channel close like `d1_case(66)`. No
engine change, no short-trace report changed.

## D2. A whole-transaction start with nothing outside OP_RETURN

- **Status:** RESOLVED (DOC GAP: §2 "The start" changed, quoted below; no engine change). The
  reference used to refuse such a start ("no seed output"); it now follows the text: no seed
  outputs, forward an amount of 0 (refused under the default minimum or any minimum above 0,
  under a minimum of 0 traced with nothing queued and `txs_examined` 1), backward the sum of
  all outputs traced back like any whole transaction. Re-run: the fixed test
  `d2_whole_transaction_burning_everything` (both directions, the default minimum and a
  minimum of 0, with 990,000 sats or 0 sats paid to the OP_RETURN) agrees in all 8 settings,
  refusing the same 3 for the same rule (the minimum); the start mode of `boundaries.rs`
  draws such burns both ways (two OP_RETURNs and a 0-sat output, every output 0 sats, a
  coinbase with nothing outside OP_RETURN) under minimums of 0, 1 and the default, and a
  whole transaction with a 0-sat output among others: every one agrees. Coverage keys "whole
  transaction without seed outputs (forward)" / "(backward)", "a burn traced back", "whole
  transaction: a 0-sat output left out"; mutations "whole transaction with 0-sat seed outputs"
  and "burn traced back with amount 0" are caught.
- **Raised by** a reviewer who read the engine, after the round-1 re-run.
- **Case:** a coinbase (block 98) pays 1,000,000 sats to address A; transaction T (block 100)
  spends it alone and pays 990,000 sats to an OP_RETURN and 10,000 sats in fees, nothing else.
  From the whole transaction T: backward, 990,000 sats traced, `seed_outputs` empty, one lead
  "Newly mined coins (block 98)" of 990,000 sats, a fact; forward, refused under the default
  minimum, and under a minimum of 0 a report of 0 sats with no leads, flows or small branches.
- **TRACING.md §2 now says:** "A whole transaction none of whose outputs outside OP_RETURN holds
  more than 0 sats (a burn, say: all its value paid to an OP_RETURN) has no seed outputs, so
  `seed_outputs` is empty and no listed output carries the amount (what is left has no first
  output to go to). Forward, its amount is 0. Backward, its amount is still the sum of all its
  outputs (the OP_RETURNs' values), and the transaction is traced back with that amount like any
  whole transaction (a burn is traced back to the coins that paid for it). An amount of 0
  (forward always, backward when every output holds 0 sats) is refused under the default
  minimum, which is never under 1 sat, and under any minimum above 0 (a minimum larger than the
  traced amount), as is every continuation share (0, or more than the amount); under a minimum
  of 0 it is traced: forward nothing is queued, so the report has no leads, flows or small
  branches and `txs_examined` is 1 (the seed transaction); backward the transaction is the one
  branch, of 0 sats, taken by the rules below like any other."

## D3. Funds at rest in an unconfirmed coin, reached through an earlier unconfirmed transaction

- **Status:** RESOLVED (adjudicated in follow-up round 1: ENGINE BUG; the engine now names
  the first unconfirmed transaction on the path for these leads too, and the smallest case
  agrees). The reference follows §2 as changed (follow-up round 2): such a lead's evidence
  must name U1 and U2; with U1 confirmed, U2 exactly once. `d3_smallest_case` checks both
  graphs, the reference's names on its own and the engine against it; both agree.
- **Smallest case:** `boundaries::d3_case(false)`, run by the test `d3_smallest_case`
  (`cargo test -p ct-verify --test reference_btc d3_smallest_case`). Transaction S (block 199)
  pays one output X, 5,000,000 sats, to a fresh address; U1, not confirmed, spends X alone and
  pays Y 4,990,000 sats; U2, not confirmed, spends Y alone and pays Z 4,980,000 sats,
  unspent. Forward from the output S:0, `max_hops` 4, `max_txs` 50, minimum 1 sat, address
  checks off, stop level Medium, no as-of. (U1 is
  `19e2e66cb454334395759d13eaac4a2c6aa7327ddf84a4225f8af098a602d17e`, U2
  `1f28bb92486b699f69e9e80e69bf1d7175ea1486cca841383eae5328abcb9c93`.)
- **TRACING.md, §2 "Two passes at the end":** "A lead whose path holds a transaction the
  trace fetched to follow funds (not one only sampled) that is not confirmed (the first such
  on the path is named): a fact becomes a Medium inference ("unconfirmed"), an inference is at
  most Medium, a label's title says "(reached through an unconfirmed transaction)"; the
  lead's confidence is at most Medium." And §2 (the rules of the trace): "Any lead whose route
  passes through an unconfirmed transaction is at most Medium and says so (in its evidence, or
  for a label in its title: "reached through an unconfirmed transaction")."
- **Reference expects:** the lead "Funds at rest (unconfirmed)" at Z (U2:0, 4,980,000 sats, a
  Medium inference) is a lead whose path holds U1, the first transaction not confirmed on it,
  so its evidence names U1.
- **Engine gives:** the same lead, every compared field equal, but its evidence is only
  "transaction U2 is not confirmed yet: it can still be replaced or dropped, so the funds may
  not end up here": U1 is not named. (Leads of other kinds behind U1 do name it: "transaction
  U1 on the route is not confirmed yet".)
- **Where:** in the synthetic run only leads "Funds at rest (unconfirmed)" behind an earlier
  unconfirmed transaction differ, and only in the names their evidence must hold (a mixed one
  names the mixing transaction and misses the unconfirmed one): 14 of the default 3,200 cases,
  33 of 10,000 (the test marks such a case "(D3 only)"). No recording has such a lead.
- **Possible readings:** the pass names the first unconfirmed transaction on every lead's path,
  this one included (the reference); or a lead already Medium for its own unconfirmed coin,
  saying so in its evidence, is left as it is (the engine). The text does not except it, and
  it does not say whether the coin's own transaction counts as on its path; either way U1 is
  on it and comes first.

Adjudication (follow-up round 1): ENGINE BUG. The reference reads the sentence right: the
first transaction not confirmed on a lead's path is named, and the text makes no exception
for funds at rest in an unconfirmed coin. The engine left such a lead's evidence as it was
(naming only the coin's own transaction), a skip whose only purpose is not to name the
coin's own transaction twice when it is the first not confirmed. When an earlier
transaction on the path is not confirmed (U1 here), the skip dropped it with no reason,
although it is the one that matters first: if U1 is dropped or replaced, U2 goes with it,
and the funds never reach Z. The engine now names it: the lead at Z says that U2 is not
confirmed yet and that U1 on the route is not confirmed yet; when the coin's own
transaction is the first not confirmed, it is named once, as before. The lead's claim kind,
heuristic, confidence (Medium already) and amount are unchanged, so no guess becomes a fact
and the accounting is untouched; only the evidence gains the name. A test on the D3 graph
(and on the same graph with U1 confirmed, which must name U2 once and nothing else) failed
before the fix and passes after it. TRACING.md §2, "Two passes at the end", now says in
plain words that the rule holds for funds at rest in an unconfirmed coin too: the coin's own
transaction is on its path (last), an earlier unconfirmed one is named as well, and the
coin's own is named once. No recording, short-trace report or fixture has such a lead
(every short trace replays to its stored report), so none was refreshed. Re-run: the
counts above; every synthetic case that differed only as D3 now agrees.

## D4. A matched CoinJoin change larger than the coin it pairs with

- **Status:** RESOLVED. Not found by the comparison: found by a code audit of the engine
  (item LB-1), and the engine, TRACING.md and the reference were changed together. So for this
  sentence the reference is not blind: it follows the sentence the audit's fix added.
- **What was wrong:** with an equal amount *e* under the tolerance of 10,000 sats, an output
  larger than an input can be that input's only match (§3.3: within the tolerance of *v − e*,
  either side). The change's part, amount so far × change ÷ input, was then more than the part
  of the coin that arrived. The engine subtracted it from the coin's amount (a stop in a test
  build, a wrapped amount in a release build); the reference kept the larger change and a
  rest of 0, so its sum was over the seed amount as well. Both followed the text as it stood,
  so they agreed wherever both ran, and the generator never made such a round (its generic
  rounds have *e* of at least 20,000 sats).
- **Then (2026-12-17):** §3.3 said "The matched change never counts for more than the coin it
  pairs with: the part is at most the part of the coin that arrived". Engine and reference
  took the smaller of the two for each part; what the input's split remembers was unchanged.
- **Now (2026-12-18, the owner's decision on the rest of LB-1):** §3.3 also says the matches
  are the candidates within the tolerance "and smaller than *v*" (a participant who also takes
  an output of *e* gets back less than *v* as change). Engine (`change_pairs`) and reference
  (`rules::coinjoin_change`) both leave an output at least as large as the input out of its
  matches, before the "another input also matches" step, so such an output no longer blocks
  another input's match either. The clamp above stays in both, but no part can reach it any
  more (a match under *v* gives a part under the coin's), so it has no key or mutation of its
  own. Again not blind: written by the session that changed the engine, from the sentence
  written first.
- **Covered by:** the boundary case `coinjoin-change-over-input` (`boundaries.rs`: *e* of
  2,500, 5,000 or 9,999 sats, the output one sat under the input, equal to it, one over, or
  the whole tolerance over; only the first is a match), the key "CoinJoin change: an output at
  least as large as the input decided" and the mutation "CoinJoin change at least as large as
  its input" (which replace "… larger than the coin's part decided" and "CoinJoin change above
  the coin's part"). No recording has such a round (every short trace replays to its stored
  report).

## D5. The `via` of a lead at a start of the trace

- **Status:** RESOLVED (ENGINE BUG and DOC GAP: the engine now gives the seed output's own address,
  reading (a); §2 says so; `D5_OPEN` is `false`, so such a case fails like any other).
- **Smallest case:** `d5_case` in `generator.rs` (test `d5_smallest_case`). S pays 9,990,000
  sats to A (S:0). D spends S:0 alone and pays 9,980,000 sats to B (D:0), unspent. Forward from
  the two starts S:0 and D:0, address checks off.
- **TRACING.md says** (§2 "Order of work", "A part that reaches a seed output"): the part "goes
  into a lead of kind `unexplored` with stop `at_start` … at the seed output (its address, its
  transaction and output index), with the part's amount, hops, path, time (the block time of
  the transaction that paid it) and mixing; one lead per seed output, parts reaching it again
  adding as for any not-followed coin". §2 "Leads", "One lead per kind and place", counts `via`
  as part of a lead's route ("the route (hops, path, transaction, via) of the first part").
  Nothing in §2 says what a Bitcoin lead's `via` is.
- **Reference gives:** the lead at D:0 with `via` B, the seed output's own address, as for
  every other lead at a coin (funds at rest, not followed: hop limit, budget, data error), where
  the engine agrees on every recording and generated case.
- **Engine gives:** the same lead, every other compared field equal (address B, D:0, 9,980,000
  sats all certain, 1 hop, path [S, D], D's block time, not mixed), with `via` A: the address of
  the coin that was spent into D.
- **Where:** every generated case in which a part reaches a seed output from a coin at another
  address (162 of the default run's 640 cases from several starts); nothing else differs in
  them. The comparison counts such a case apart while this is OPEN (`D5_OPEN` in
  `../reference_btc.rs`: set it to `false` once this is settled).
- **Possible readings:** (a) the lead is one more lead at a coin ("as for any not-followed
  coin"), so its `via` is the coin's address like theirs (the reference); (b) the part never
  becomes the seed output's coin (it "is not queued"), so the last traced address before the
  lead is the one that paid it (the engine; the report type's own comment on `via` reads
  "where the funds were just before reaching it"). The text states neither; whichever is
  meant, §2 should say what `via` is for this lead (and, better, for every lead at a coin).

## D6. Whether a spend the guess no longer depends on must be readable

RESOLVED, and since ADR-0123's addendum of 2026-12-25 the reading taken below is the rule, for addresses and spends alike: a fact that
cannot be read silences the card only where the guess depends on it. Then (DOC GAP) the engine was kept, which read both
spends always; that made a long trace nearly three times slower. The old reading is the mutation `card_reads_all`. That
addendum's text, the engine's part and the reference's were written in one session, so this part is no longer blind.

As found: §3.2: "Both are read only while the guess still depends on them, the address of the output with
more points first (of equal ones the last output's). Where something cannot be read the card is silent
and leans to nothing." "Both" are what spent an output and whether its address is new. The order is given
for the addresses, not for the two spends.

Reading taken: each output's spending transaction, in output order, and only while the guess can still
change with it. Smallest case (`boundaries::settled_case(0)`, test `d6_to_d8_smallest_cases`): a payment of
two inputs whose output 0 has the inputs' script type and is under the smaller input, and whose output 1
ends in exactly three zeros. Output 0 is spent with the payment's own habits, at a new address. Without
output 1's spend it leads by 6 + 33 + 34 - 8 = 65 before the addresses' points, and points for that
spend are only ever taken from output 1. That spend's transaction cannot be read. The reference names
output 0; the engine names nothing.

The reference with one change, both spends always read, gave the engine's
report in every case that differs. The effect is only ever a guess not used, and only where the data
source fails.

## D7. A purchase whose inputs are all one address's

RESOLVED (DOC GAP; the engine kept). Several parties need two addresses to sign: what one address builds
alone is its own. §3.5 now says "with two input addresses or more".

As found: §3.5, "Transactions several parties build": "a purchase, told by an input with a signature that
leaves the other inputs open (`SIGHASH_ANYONECANPAY`)", or "from block 767,430 ..., by a coin of at most
10,000 sats from one input address handed on at exactly its own value to another address". Neither says
that the transaction must have two input addresses.

Reading taken: as written, whatever the number of input addresses. Smallest cases: a payment of one
input with such a signature (`settled_case(1)`), the same with two inputs of one address, and a coin of
9,998 sats handed on beside another coin of the same address. The script type names output *a* at Medium.
The reference does not ask the card, so the guess stands; the engine asks it, it is silent, and the guess
is not used.

The reference with one change, no purchase where all inputs are one address's (now what it does; the old reading is the mutation `card_one_payer`),
gives the engine's report in every case that differs. With two input addresses both agree.

## D8. Two equal outputs alone, from two input addresses

RESOLVED (DOC GAP; the engine kept). Two people who pay one sum each to two others, or a payment in two
halves, look the same; without the change it is no sign of a CoinJoin. §3.5 now asks for at least one such change.

As found: §3.5: "or a smaller one of its shape: as many equal outputs, each to an address of its own, as
input addresses, and beside them only each input address's own change (what it put in less the equal
amount, less at most the fee; an address with no more than the fee left may have none)".

Reading taken: two equal outputs to two addresses from two input addresses, each with no more than the
fee left, are such a CoinJoin (no change beside them), so the card is not asked. Smallest case
(`settled_case(2)`): inputs of 8,519,181 and 8,521,181 sats at two addresses, outputs of 8,516,181 sats
twice, fee 8,000 (3,000 and 5,000 left). The reference keeps the script type's Medium guess; the engine
asks the card, which is silent. By the text this is a CoinJoin; the text gives no least number of equal
outputs, and one equal output from one input address would meet its words too, which cannot be meant.

The reference without this case (now what it does; the old reading is the mutation `card_two_equal`) gives the engine's report in every case that
differs.

## D9. A label without a name

RESOLVED (DOC GAP; the engine kept). Counting a nameless label as a name of its own is the careful side: beside
another name nothing is named, and alone the lead says the category only, never a name. §2 now says so. The old
reading is the mutation `label_nameless_none`.

As found: §2 "Labels during a trace": a sweep without a labelled input is named by "the addresses that received
the swept funds: every output that can be spent, but for those to an input address, is at an address with a
label the trace stops at, and all name one service". §3.3b: "nothing stops where labels the trace stops at name
two services among the inputs". Neither says what a label with an empty name (an exchange, no more known) names.

Reading taken: it names no service. Smallest cases (`label_cases::open_cases`, test `d9_to_d13_smallest_cases`):
- 20 addresses swept (stop level Low) to one address with a nameless exchange label at High. Engine: "Likely
  exchange: deposit swept together with 19 other addresses" (`label.same_wallet`); reference: "Likely service: ..."
  (`service.tx_shape`).
- three inputs, one at an address with a nameless exchange label, paid back to, one at an address labelled "Alpha",
  traced back from the payment. The engine follows (two services); the reference stops ("Likely exchange: spent from
  the same wallet").

The reference with one change, the empty name as a name of its own, gave the engine's report in every case that
differs. A label without a name that is the only one among the inputs of §3.3b names the lead by its category on
both sides.

## D10. Which of several equally certain labels

RESOLVED (DOC GAP; the engine kept). The label decides only which source a "Likely" lead prints, with its link; which
of two equal ones is a matter of order. §2 now says the last. The old reading is the mutation `label_tie_first`.

As found: §2: "any labelled input of the transaction (common-input ownership; the most certain one, ...)" and, of a
perpetrator's own sweep, "it is followed, and the edge says which label decided it". Of equally certain labels
neither says which.

Reading taken: the first in input order. Smallest cases: 20 addresses swept (stop level Low), the second labelled "Beta
Pay" and the third "Alpha", both High: the engine names Alpha, the reference Beta Pay. A payment of three inputs, two at
addresses with a scam label at High, that pays back to an address labelled "Alpha": followed by both, and the engine
lists the label of the later input, the reference that of the earlier. A person who reads a sweep of two names sees
one of them only: the text could also say that both are told.

The reference with one change, the last of equally certain ones, gives the engine's report in every case that differs.

## D11. A sweep named by who received it, traced backward

RESOLVED (DOC GAP; the engine kept). Backward, who received a sweep is where the traced money came to, not whose
wallet swept; the plain title claims less. §2 now says forward only. The old reading is the mutation
`label_payees_backward`.

As found: §2, the sentence of D9 ("or, for consolidations without one, the addresses that received the swept funds"),
gives no direction. §3.3a says of another rule beside it: "This raising is forward only".

Reading taken: both directions. Smallest case: 20 addresses swept (stop level Low) to one address labelled "Alpha",
traced back from what that address paid. Reference: "Likely Alpha (exchange): funds sent in a consolidation of 20
addresses" (`label.same_wallet`); engine: "Likely service: funds sent in a consolidation of 20 addresses"
(`service.tx_shape`). A labelled input names it backward on both sides.

The reference with one change, receivers asked only forward, gives the engine's report in every case that differs.

## D12. Whose own sweep it is: addresses named in a forfeiture case, and individuals

RESOLVED (DOC GAP; the engine kept). The sentence before it in §2 names all the kinds that are followed through, and a
wallet followed through at one address cannot end the trace when it spends several together. §2, §3.3a and §3.3b now
name every kind. The old reading is the mutation `label_forfeit_apart`.

As found: §2: "A consolidation or payout whose **input addresses are at least half such addresses** (a perpetrator label or
a sanctioned individual, at the stop level or above) is that wallet's own transaction ...: it is followed". §3.3a
"Listed holders of deposits": "A perpetrator's or a sanctioned person's labelled address". §2 names the perpetrators:
"labels of category ransomware, hack, scam, terrorist financing", and beside them, apart, individuals and addresses
named in a forfeiture case ("the label states no crime and no holder"). §3.3b says "a perpetrator's labelled
addresses".

Reading taken: as written, so a label of category forfeiture or individual (no sanctions list's) counts for neither
rule. The engine counts both categories. Smallest cases:
- 20 addresses swept (stop level Low), the traced one named in a forfeiture case. Engine: "Likely service: deposit of
  Someone (named in a forfeiture case) swept together with 19 other addresses"; reference: without "of Someone ...".
- the same with 10 of the 20 so named, the traced one not: the engine follows the sweep, the reference stops there.
- a payment of three inputs, two at such addresses, that pays back to an address labelled "Alpha": the engine follows,
  the reference stops ("Likely Alpha (exchange): spent from the same wallet").
"Such addresses" may have been meant to reach back to the sentence before it, which names all three kinds; the words in
brackets then need the other two.

The reference with one change, every label that is followed through counted, gives the engine's report in every case
that differs. The raising of a small sweep (Low by shape) to Medium is for a sanctioned person's address alone on both
sides.

## D13. A mining pool payout from a labelled address

RESOLVED (DOC GAP; the engine kept). A label on the pool's own input is evidence of which pool it is, and the reader
is shown it with "Likely". §3.3 now says so. The old reading is the mutation `label_mining_plain`.

As found: §3.3 "Mining pool payouts": "the lead is "Likely mining pool payout: newly mined coins" with the blocks as
evidence, not an unnamed service"; the leads' table of the exact rules gives the same title. Neither speaks of a label
on an input of the payout.

Reading taken: the title as written. Smallest case: a payout of two newly mined coins to 50 addresses, one coin at an
address labelled "Alpha", traced back from one of those paid. Engine: "Likely mining pool payout (Alpha (exchange)): newly
mined coins"; reference: "Likely mining pool payout: newly mined coins". Category (mining pool), claim and level are the
same on both sides.

The reference with one change, the title says the label that would name a plain payout (§2), gives the engine's report in every
case that differs.

## Interpretations

Places where TRACING.md left a choice; the reference takes the reading given. Those marked
with a coverage key are counted in the synthetic run (`INTERPRETED` in `../reference_btc.rs`)
and each is reached at least once; "agrees" means no compared case differs on it.

1. **Channel-close items** (§3.3, "Lightning channels"): no longer a reading. The text now says
   the items are "separated by runs of whitespace (one or more whitespace characters in a
   row, as Unicode counts them … make one separator; whitespace at the start or the end is
   ignored, so no item is ever empty)"; the reference splits with Rust's `split_whitespace`
   (Unicode White_Space). The boundary modes give closes items separated by tabs, line
   breaks, `\r\n`, U+00A0, U+2003, U+3000, U+0085 and U+2028, and whitespace at either end:
   rule key "channel close: whitespace other than spaces decided", mutation "witness items
   split at spaces only" (caught). The two ‹key› items are not examined (D1, resolved); rule
   key "channel-close key item not 66 hex characters". Agrees.
2. **Busy-address counts** (§3.3a table, "Busy address: transactions and spent outputs"): the
   address summary's `tx_count` and `spent_outputs` as given; its unconfirmed counts are not
   added. Exercised with 999 or 9,999 transactions plus 10 unconfirmed ones. Agrees.
3. **"The amount traced"** (§2 "The report", `seed_amount`; the default minimum is "0.1% of
   the traced amount"): with a continuation `seed_share`, that share; otherwise the seed
   outputs' amount. Agrees.
4. **Whole transaction traced back with an OP_RETURN value** (§2 "The start": "the sum of all
   its outputs (an OP_RETURN's value included)" and "what that leaves goes to the first"): the
   seed outputs (not OP_RETURN, more than 0) get value × traced ÷ amount, rounded down, and all
   that is left, the OP_RETURN's share included, goes to the first, so `seed_outputs[0]`'s part
   can exceed its value. Keys: "whole transaction back with an OP_RETURN value", "first seed
   output's part above its value". Agrees.
5. **A seed output whose part is 0** (§2 "The start": "Forward, every seed output is a coin of
   its own"): still queued; under the minimum it is a small branch of 0 sats. Key: "seed output
   with a part of 0". Agrees.
6. **"Already known as an endpoint"** (§2 forward step 1, "(an earlier address check found a
   busy wallet)"; backward step 8, "only against what is known"): only a busy-wallet result.
   An address whose check failed is not known as an endpoint, so a small part reaching it is a
   small branch, and at the budget it is "not followed: budget". Key: "small part to an address
   whose check failed". Agrees.
7. **As-of before "spent without the spending transaction"** (§2 forward step 4): a spend in a
   later block (or unconfirmed) is not made even when the record lacks the spending
   transaction, so the coin is at rest rather than a data error. Key: "spent without its
   transaction, after the as-of block". Agrees.
8. **A failed fetch** (§2 step 7; "Counts", `txs_examined`: "distinct transactions fetched"):
   fetched nothing, so it counts neither in `txs_examined` nor against the transaction budget.
   Key: "budget decided with a failed fetch not counted". Agrees.
9. **Role of backward edges from a transaction** (§2 "Flows": "one edge from the transaction
   to each of them" for a CoinJoin's other traced outputs, a service or a mining payout; only
   the ordinary edge is named "source"): these edges are role "source" too. Agrees.
10. **A backward CoinJoin at a whole-transaction seed** (§2 "Flows": "not to the transaction
    itself" is said of a service or mining payout only): a CoinJoin's edges skip the whole
    transaction's own traced output as well. Key: "backward CoinJoin at a whole-transaction
    seed". Agrees.
11. **`peel_steps` forward** ("each part going through a peel step"): one per coin taken
    through a peel-step transaction at step 11, whether or not that coin was on the chain.
    Agrees.
12. **Tx0 premix addresses** (§3.3 Tx0, "Every premix output goes to an address of its own"):
    the premix outputs' addresses are pairwise distinct; another (change or fee) output may
    pay one of them. Key: "Tx0 premix address shared with another output". Agrees.
13. **One-owner rules after a sample failure** (§3.3a: "The first that holds decides … the
    rules after it are not tried"; "A sample that cannot be read … stops the branch away from
    the start, even when a rule already holds"): a failed sample does not end the trying; the
    later rules are still tried on the samples read, and the first failure in reading order
    gives the stop reason. Key: "sample failure then another rule tried". Agrees.
14. **An unconfirmed route** (§2 "Two passes at the end": "an inference is at most Medium …
    the lead's confidence is at most Medium"): the claim's own confidence is lowered to Medium,
    not only the lead's `confidence` field. Key: "unconfirmed route lowers an inference".
    Agrees.
15. **Budget parts past 200** (§2 "Leads": "filed without address and output"): only the
    address and the output are dropped; `via`, hops and path stay as the part brought them.
    Agrees.
16. **A failed spends read** (§2 forward step 4: "read at once, the first time one is
    needed"): not remembered; read again when another coin of that transaction needs it (as
    a failed sample is). Spends that cannot be read are exercised; a second coin of such a
    transaction is not counted separately. Agrees.
17. **Held parts queued again** (§2 "Order of work"): they join an entry already in the queue
    like any arriving part. Agrees.
18. **Merged lead time** (§2 "Leads", "Merged parts keep the earliest; none for a transaction
    not confirmed"): the earliest known time; a part without a time does not clear a known one.
    Agrees.
19. **The traced coin's input in a CoinJoin** (§3.3 "Change in a CoinJoin", "for an input of
    value v"): the input whose previous output is the traced coin (txid and output). Agrees.
20. **Forward CoinJoin change "kept per input as in §5"**: the amount so far is capped at the
    input's value (§5's min(T, W)) before × change ÷ input; a later part passes on only what it
    raises that by. Keys: "CoinJoin change: a later part", "CoinJoin change of 0 sats queued".
    Agrees.
21. **High Tx0 lead** (§2 "Flows": "A High Tx0's premix parts, if more than 0, then give one
    payment edge"): the lead, like the edge, is made only when the premix parts add up to more
    than 0. Agrees.
22. **Which rule refused** (TRACING.md gives no refusal texts): when both refuse, the engine's
    refusal is read by the word its message uses: "minimum" the minimum, "share" the
    continuation share, "output", "address" or "not pay" a seed output that is not there,
    "block" or "confirmed" the as-of block; any error other than invalid input is the data
    source's (the seed transaction could not be read). The reference lists every rule that
    refuses the start (several can at once: an unpaid address under a minimum, say), and the
    engine's must be among them. Agrees in every refused case (the engine names one rule).
23. **A seed output that is not there** (§2 "The start" names the seed outputs of an output, an
    address or a whole transaction, but not what a seed naming an output the transaction does
    not have, or an address it does not pay, gives): refused, as there is nothing to trace.
    Keys: "refused: no such output", "refused: no output to the address". Agrees (both refuse,
    the engine with "transaction … does not pay …" or a message naming the output).
24. **Edge notes** (§2 "Flows": an ordinary transaction's edge carries "the channel close, else
    the verdict's note, else its shape when it has one"): only whether a note is there is
    compared, and only for the edges of a transaction followed as an ordinary one: a note for
    a channel close or a transaction with a shape (§3.3a; whatever its verdict, as the verdict's
    note or the shape is then there), none for a transaction of the ordinary kind (§3.3). Not
    compared: a Tx0 or a CoinJoin followed as an ordinary transaction (the text gives it no
    shape or verdict to note), and the edges of CoinJoins, Tx0 premixes, services and mining
    payouts (the text does not say what their note is). Agrees.
25. **Evidence** (TRACING.md gives no Bitcoin evidence text): a lead's inference must name, in
    its evidence, the mixing transaction (§6: "whose evidence names the transaction"; an
    inference "adds that evidence") and the first unconfirmed transaction on its path (§2 "Two
    passes at the end"); a name is a txid found in the evidence text (its strings taken
    together). Funds at rest in an unconfirmed coin (an `at_rest` lead whose coin's
    transaction is not confirmed) must name the coin's own transaction too (§2: "the evidence
    names that earlier one as well as the coin's own"); when the coin's own is the first not
    confirmed, the text says the evidence "names it, once", read as: its txid occurs exactly
    once in the evidence text. The count is compared only there, and not when the lead is mixed
    in that same transaction (§6 then names it as the mixing transaction as well, and the text
    does not say whether that is a second naming; key "at rest unconfirmed, mixed in its own
    transaction"). Evidence that names more than these is not a difference (the text does not
    say the evidence names nothing else), so a reference requiring fewer names would not be
    noticed: the mutations here each require a name or a count the engine must not give.
    Evidence saying "the mixing happened on another route" names no transaction the text
    fixes, so it is not compared. Agrees (it differed only as D3, now resolved).
26. **"Trace stopped by you"** (§2): the in-memory and replay providers used here cannot cancel
    a trace, so a stop by the user is not compared; nothing is read into it.
27. **The lower bound** (`certain`, §5 "The lower bound on Bitcoin", ADR-0046): written by the
    same session that wrote the engine's, from the TRACING.md text written first; so for this
    rule the reference is not blind (ADR-0035 A.8 asks for a reference written from the text
    alone; here the text and both codes share one author). The mutation "other funds off by
    one" is caught. A lead all certain made a fact again is not reached by the generated
    graphs (their transactions pay a fee, so a mixed lead's bound stays below its share) nor by
    a stored trace; the engine's unit tests cover it. Agrees on every recording and generated case.
28. **The route of an `at_start` lead** (§2 "Order of work": "with the part's amount, hops,
    path"; "Routes": "A part that reaches it by as many or more transactions takes the
    remembered route"): the seed output's coin has a remembered route (hop 0, [its own
    transaction]) from the start, and every part reaching it comes by more transactions. Read
    as the sentence about this lead says: the part's own hops and path, not the remembered
    route. Keys "part reaches a seed output" (": mixed", ": again"); mutation "at_start lead
    with the seed output's own route". Agrees.
29. **The starts' transactions in the counts** (§2 "Several starts": "read in the order given
    (each once)"; step 2: "the seed included"): every start's transaction counts once in
    `txs_examined` and toward the budget, and is "fetched already" when a coin is spent into
    it (step 7). Agrees.
30. **What several starts refuse** (§2 "Several starts": "anything else is refused"): fewer
    than 2 or more than 200 starts, a start that is a whole transaction or itself a list of
    starts, backward, `seed_share` or `mixed_in` given, an output named by two starts (also
    once by its number and once through a payment to its address); a start's output that is not
    there, an unpaid address, an unreadable transaction, a start not confirmed as of the block
    and a minimum above the amount refuse as from one start. The rule compared is "several
    starts" (the engine's messages name starts), else the rule as before. Keys "refused: …
    starts …". Agrees in every refused case.
31. **`seed` as text** (§2 "The report": "*N* starts: "): *N* is the number of starts given
    (not of seed outputs or transactions). Agrees.

The score card (§3.2, ADR-0123), written blind from §3.2 and §3.5:

32. **An address is new** (§3.2: "when it was paid exactly once in its whole history (that payment is
    this one). With 25 or more transactions it is not new. Otherwise its first history page
    decides"): three steps, the first that applies deciding. Paid once by its counts: new, no
    page read. So an address paid again only later is new too ("never paid and never spent
    before the payment", §3.5). Mutation "an address paid once judged by its page". Counts that
    contradict themselves (paid once, 25 transactions) are not generated. Agrees.
33. **Address checks off** (§2 step 3: "With address checks off ... no address is looked up"): said
    of the endpoint checks; the card still reads its two addresses. Agrees.
34. **The card's reads and what the trace knows** (§3.2: "None of it uses the transaction or address
    budget"; §2 "Limits limit requests too": "where an output of its transaction went was already
    read"): since 2026-12-25 the spends the card read do not count as read, so what a trace says at its
    budget does not hang on which facts the card needed. Until then they did. A transaction the card read counts
    neither as fetched nor as a sample. Mutation "its spends known to the trace". Agrees.
35. **Not a service's address** (§3.5: "and is not a service's (by label, activity or the way it is
    emptied)"; §3.2 names only a new address): not applied in a trace. The case
    "emptied-like-a-deposit" (paid first by the payment, then by three others, each payment swept
    on with other wallets' coins) is named. Agrees; the text could say it.
36. **An output of 0 sats** (§3.5: "ends in exactly three zeros / in four or more"): no points for
    zeros. Agrees.
37. **Sequence habits** (§3.5: "all another value"): all inputs the same value, one not listed; two
    transactions with different such values have the same habit, and different values within one
    transaction are "mixed". Agrees.
38. **Lock-time habits**: each transaction's against its own block; 0 is "none" at any height. Agrees.
39. **An unconfirmed spend without its transaction**: unconfirmed first, so it counts as none.
    Agrees.
40. **One transaction spending both outputs**: the four rows give both the same points, so the guess
    does not depend on it.
41. *(Gone with the sentence it was about: the order of reading changes nothing.)*

Labels (§2 "Labels during a trace", §3.3a, §3.3b, ADR-0105), written blind; those marked (r) were first read otherwise
and settled by the engine's *reports*, never its code, so there the text could say more:

42. **What a label is**: its title, and how it says that a sanctioned address is a person's (a part "Individual" of
    its note), are stated for accounts only (EXACT_RULES_ACCOUNTS.md, rule 19); taken for Bitcoin too. Agrees.
43. **One name**: names are compared without letter case and without space around them, in §3.3b, for the receivers
    of a sweep and at the start (ADR-0105). The text says "one service" and "two services" only. Mutation "names
    compared by letter case". Agrees.
44. **Labels listed** (r): the ones passed through, not one that ends a part (that is its lead). Of the seed address, "its
    label, if any, is listed", also one that would stop; from a whole transaction back, each output's that holds
    something; from a whole transaction forward, none for being at the start. Agrees.
45. **Followed through** (r): a perpetrator's, an individual's or a forfeiture label at any level, also below the stop
    level, so the address's activity is not asked. The text gives no level here. Agrees.
46. **Edge notes of a perpetrator's own wallet** (r; §3.3b, "their own wallet: followed"): the edges have a note only
    where §3.3b would have stopped without that rule. Agrees.
47. **"deposit of …"** (r): the label of the lead's own address, not of another input's. Agrees.
48. **A CoinJoin's name** (r): "Likely mixed in" or "Likely came out of" "‹name›: ‹kind›", the mixer's label the trace
    stops at, the most certain, on an input or output. Agrees.
49. **Address checks off**: labels apply everywhere, §3.3b too. Agrees.
50. **A label's lead behind an unconfirmed transaction**: at most Medium, and its title says so, though its claim stays
    the source's. Agrees.

Adjudication: ENGINE BUG, with a DOC GAP. The lead is at the seed output, one more lead at a coin, and a
reader of a report expects `via` to mean the same at every such lead. The engine stamped the address of
the coin being spent because the part is never queued; it now stamps the seed output's address. §2 "A
part that reaches a seed output" now reads "its `via` that same address, as for every lead at a coin".

## The wallet that spent the coin (§3.3b, ADR-0139, 2026-12-25)

**Not blind:** the same session wrote the rule's text, the engine's part and this one. Their agreement shows that the
text is exact and that both follow it, not that the rule is right: that rests on the held-out measurement in ADR-0139.
A reader from outside who writes it from TRACING.md alone would be worth more.

An outside reader has since read §3.3b alone and compared it with every stored trace: no certain disagreement, six open
points in the text (now settled there: backward too, "at the start", which labels count, a failed read) and one fault in the rule
itself, sales (ADR-0139, addendum). The signs of several parties are written here a second time, whole, in
`rules::built_by_several`, from §3.5. Mutations "in a transaction several parties built" and "a larger payment back as a sale".

The sign added on 2026-12-25, a data output that begins with `SHORD` (§3.5), was written on both sides in one session too, and so was
its mutation "an order trade taken for one wallet".

## Labels (2026-12-25)

Until now both sides ran without labels, so no name, category or level a label gives was compared. Now one synthetic
case with made-up labels is added for every four of the first count (`label_cases.rs`; the other cases are unchanged),
and engine and reference are given the same ones: several names in two letter cases, one empty, nine categories, every level. Built
cases put each rule at its limit: §3.3b with one name, two names, one name in two letter cases, a sanctions label, a low
label, each paid back to and not; sweeps at half and one under half of a perpetrator's addresses; two, three and four
labelled addresses beside the start; sweeps named by an input or by the receivers; deposit addresses; CoinJoins. The
rest are the random graphs of the other modes with labels strewn over them. Compared for a lead: kind, title (so the
name), category, the claim with its heuristic id or source, and the level; for the report: the labels listed, each with
its claim.

**Blind:** the label rules (`label_rules.rs` and their places in `reference.rs`, §3.3b's part with labels among them) were
written from TRACING.md and `docs/tracing/` alone by a reader who did not open the engine or its tests. §3.3b without
labels is as described above.

**Counts.** Default run, 6,240 synthetic graphs, 1,040 of them with labels: 5,771 compared, 469 refused by both.
Before D9 to D13 were settled 70 differed, all of them only by those entries (D9 9, D10 30, D11 7, D12 14, D13 3, D10
and D12 together 7), and in a run of 19,500 graphs 223 of 17,989; D13 was found by the larger run. Since then none
differs. All 158 mutations, 35 of them of label rules, are caught by a difference.

The default run stops a mutation's cases at its third difference (about one minute instead of five); a run with
`CT_REFERENCE_CASES` counts them all.

Not covered: names by the keys a spend shows (§3.6; the generated inputs show none), and several labels on one address
(each side is given one).

## Spent with a labelled address, nothing paid back (§3.3b, ADR-0140, 2026-12-25)

**Not blind:** the same session wrote the text, the engine's part and this one. `label_rules::spent_with` and
`fwd_spent_with`, with cases in `label_cases.rs` that turn one condition each (`AWAY`) and eight mutations
("label: spent with …"), all caught. Since ADR-0162 (2026-12-27, the same way) a payment that spends a start address is asked too,
with the three labelled addresses of ADR-0105: nine cases and one more mutation.

## A swap network's vault (§3.8, ADR-0148, 2026-12-26)

**Not blind:** the same session wrote the text, the engine's part and this one. `rules::vault` and `vault_lead` in `reference.rs`, with cases in
`label_cases.rs` that turn one condition each and ten mutations (eight "vault: …", two "label: a vault …"), all caught.

## A wallet that pays many people in batches (§3.4b, ADR-0156, 2026-12-27)

**Not blind:** the same session wrote the text, the engine's part and this one. `rules::run_…`, `label_rules::run_name` and `batches` in
`reference.rs`, with cases in `label_cases.rs` that turn one condition each and nineteen mutations (ten "batches: …", nine "label: a run's …"),
all caught.

## The change comes home (§3.4c, ADR-0181, 2026-12-31)

**Not blind:** the same session wrote the text, the engine's part and this one. `rules::home_…`, `home` and `home_name` in `reference.rs`, with cases in
`label_cases.rs` that turn one condition each and 23 mutations ("label: change home: …" and "label: a wallet not named by where its change went"), all
caught.

## A made-up page that contradicted its counts (ADR-0194, 2027-01-01)

Case 4140 (card-card-chain-forward) differed once the engine read an address's page before its counts: it said 10,000 transactions and had a page of two.
No source answers that. `generator::recording` now fills such a page as `honest` did; engine and reference stay as they were, and agree.

## Two labelled mixers in one CoinJoin (§2, 2027-01-01)

DOC GAP, found in a run of 24,960 cases (24788, labels-boundary-wabisabi): the text did not say which label names the CoinJoin. The engine took the first,
the reference the most confident. Now both take the most confident that has a name, then the first, and §2 says so.
