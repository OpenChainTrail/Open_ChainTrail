# 0046: Bitcoin lower bound: the part of a lead that is traced funds whatever the rule

**Status:** Proposed (2026-12-13).

## Context
A review of the Colonial Pipeline case (golden case `colonial-pipeline-2021`, investigator
finding M1) found that one 1,693-sat dust input spent together with the ransom coin
(74.99998307 BTC, transaction 0677781a…) made every lead after it "Inferred, pro-rata,
Medium", the 63.69 BTC at the FBI's Subject Address included. Pro-rata is only one way of
saying which coins went where; but some of each amount does not depend on any rule: dust
cannot have paid for 63 BTC. The account chains already state that part (`certain`, TRACING.md
§5, the rule-independent lower bound) and make an amount mixed only with dust a fact again.
Bitcoin did not.

## Decision
1. **The bound** (TRACING.md §5, "The lower bound on Bitcoin", exact enough for the reference):
   forward, every coin carries a `certain` part. Per transaction the trace keeps *S*, the
   certain parts of the coins that entered it; the other funds are *O* = *W* − min(*S*, *W*)
   (*W* the inputs' total). An output of value *w* is at least *w* − *O* traced funds whatever
   the rule (at least 0), and never more than its share. A part of a coin (funds at rest,
   branches not followed, a service's lead, the rest entering a CoinJoin) gets its amount less
   the coin's uncertain part. Backward there is no bound yet: `certain` is the amount when not
   mixed, else 0.
2. **No bound where the next step is not on the chain:** a CoinJoin change matched by amount
   (and the rest entering the mix when one is matched) and every output of a Lightning channel
   close (balances can include payments made off-chain) carry `certain` 0. A continuation
   carries none from the earlier trace.
3. **Fact again:** at the end, before the pass for unconfirmed transactions, a lead at rest or
   not followed whose amount is all certain and whose claim is the pro-rata allocation becomes
   an on-chain fact (Certain). Otherwise the amount stays an allocation and states "at least
   *certain* whatever the rule": the CLI, the leads list, the details panel, reports and CSV, as
   for account traces. The invariant leads + fees + below threshold = seed amount is untouched:
   `certain` is a part of an amount, never an amount of its own.
4. **Reports:** `Lead.certain` (sats; serde default 0, so older reports read as before and the
   UI shows no bound for them). The Bitcoin short-trace sets were refreshed offline (ADR-0035
   A.13, 92 reports): each changed only in the new field; no claim and no amount changed. The
   reference (`tests/reference_btc`) was given the same rule from the text, by the same author
   (DISAGREEMENTS.md item 27), with a mutation (other funds off by one) that the comparison
   catches.

## Consequences
- Colonial: the Subject Address lead (3 hops, as the golden case runs it) is 63.69093287 BTC
  pro-rata, of which at least 63.69008985 BTC whatever the rule, now asserted by the golden
  case (`min_certain_sats`). It stays an allocation: the pro-rata share is 84,302 sats above
  the bound, so the claim does not become a fact. The amount the trace states as certain never
  exceeds what the chain proves.
- In the stored sets the fact upgrade fires on no lead (real transactions pay fees, which keep
  a mixed lead's share above its bound); it fires on the engine's unit tests, where rounding
  makes the two equal.
- A bound on backward traces, and on flows and graph edges (account traces have both), is left
  for later.
