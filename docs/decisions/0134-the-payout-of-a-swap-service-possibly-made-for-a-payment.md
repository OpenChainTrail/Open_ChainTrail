# 0134: Where a trace pays into FixedFloat or SideShift, the payment out possibly made for it is named by arithmetic, with its chance, and followed only when asked

**Status:** Accepted (2026-12-24) for FixedFloat and SideShift, forward traces on Bitcoin, Ethereum and Tron.
The points under "Not decided here" are open.

## Context
FixedFloat and SideShift take one coin and pay out another within minutes, often on another chain, without an
account. A trace that reaches one ends there, and nothing on any ledger says where the money came out: there is
no memo and no public record by transaction, as THORChain has (ADR-0104). For a person following stolen money
that is the end of the free road; paid tools offer a guess here.

There is arithmetic to go by. Such a service pays out a fixed share of what came in, less a network fee, from one
wallet per chain, mostly within two minutes. Of all its payments in those minutes, often only one is worth the
right amount. How often is the question that decides whether this may be said at all, so it was measured before
it was built, on days the rule had not seen.

The danger is plain: naming the wrong payment points at an uninvolved person.

## Decision
1. **An inference, with its chance, or nothing.** `ct_heuristics::payout_match` gives every payment out in the
   time looked at its chance of being the one made for the deposit: how well its worth and its time fit, against
   how many payments of about that size the service makes anyway. The best is named only at 95% or more. The
   exact rule, its numbers and what was measured are TRACING.md §4.10. Its confidence is Medium and never more:
   the two payments are facts, that one was made for the other is arithmetic. It is worded "possibly", marked as
   inferred and carries its percentage (rounded down, at most 99) wherever it stands.
2. **Beside the trace, never a step of it.** `ct-service/src/payout_match.rs` reads after the trace is done and
   fills `TraceView::payout_matches` / `AccountTraceView::payout_matches`. No lead, amount or end changes; the
   end is still the service, by its label. The note is not in the trace's record and "Verify facts" does not
   check it; a trace that starts at the payment out has its own record and check.
3. **Never followed by itself.** A shown THORChain payout is carried on without asking (ADR-0104); this one is
   not. "Follow it" starts a new trace at the payment out, with the traced part of the payment in as the same
   part of it, and its link carries `via=payout`: the page and every report of that trace say first that it
   starts at a payment only possibly made for this money.
4. **What counts as a payment into the service.** The trace's start or a transfer it followed, to an address
   that then paid the same coin on to a wallet of the service (in what the trace read) or that a label calls a
   deposit address of it, or, on Ethereum, whose contract has the code of the service's deposit contracts
   (ADR-0127), which is "likely" and said so. At most three per trace.
5. **What is read, and from whom.** The service's own payments between two times, never a history: Ethereum from
   Alchemy, Tron from TronGrid, Bitcoin from the two public sources (blocks found by their time). First the
   minutes after the deposit; the twelve hours around only for the coins that can still decide something. Prices
   come from the same ledgers (two Uniswap V3 pools, one SunSwap V3 pool, each within 0.05% of the market where
   compared), so no price service is asked and no new host sees anything. What is asked are the service's wallets
   and times, not the person's transaction.
6. **What could not be read is said.** A chain without a key or an answer makes every other candidate less
   likely by the part of payouts it usually has; where nothing is named then, the note says which chain was not
   read rather than "none stands out". Within 65 minutes of the deposit nothing is named and the note says when to
   look again.
7. **The services' paying wallets are constants of the rule, not labels.** Four of the five are the services' by
   public labels or their own list of swaps. FixedFloat's on Bitcoin (`bc1qns9f…zqfw`) no source names: it was
   found because its payments fit thousands of FixedFloat's deposits on other chains. It is used to look for
   payments, it is not shown as a label, and a payment named from it says how the wallet is known.

## Measured
Three days not looked at before the rule was fixed (10 to 12 December 2026), recomputed offline by
`crates/ct-verify/tests/payout_match.rs`; the files hold amounts and times, and numbers in place of addresses.
- FixedFloat: of 7,260 deposits of $100 or more, 2,728 (38%) get a payment out named. The same deposits moved to
  other hours get one by chance so seldom that at most 3.4% of the 2,728 are wrong. SideShift: 63 of 314 (20%), at
  most 1.4%.
- Where the depositor was paid at that same address, so that the right payment is known: 172 right, 2 wrong and
  86 not named for FixedFloat; 5, 0 and 4 for SideShift.
- The app's own way of reading (near minutes first, then only what can decide) gives the same answers on every
  deposit; the test asserts it.

The tests of the reading (`ct-service/src/payout_match/tests.rs`) run on three payments into SideShift of 23
December 2026 and all it paid out in the twelve hours around, with every customer's address and every
transaction id replaced by a made-up one: this repository is public, and whose payments they were is nobody's
business.

**On real payments, live (25 December 2026).** Not used to make or measure the rule. The program before and after,
on the same deposits:

| | SideShift, 53 swaps | FixedFloat, 40 deposits |
|---|---|---|
| Which | every swap of $95 or more paid in on Ethereum or Tron in SideShift's own public list (ADR-0128) from 24 December 12:00 to 25 December 03:00 UTC whose deposit was found on the chain | drawn from its deposits of 23 and 24 December: 18 on Ethereum, 12 on Tron, 10 on Bitcoin |
| Before | the trace ends at the service, or (24) at "a contract, not identified" | the trace ends at the service |
| After: a payment out named | 11 | 17 |
| Named, and what the list says was paid | 11 of 11, to the last digit | no list to compare with |
| Paid out where the rule can see it, and not named | 4 of 15 | not known |
| Paid out on another chain or in another coin | 38, none given a wrong name | not known |

No trace's amounts changed, and no end but those 24, which ADR-0127's list now names. Two of the FixedFloat deposits
could not be read at first: Alchemy lists one of the service's payments in a replaced block too (ADR-0029, amended).

## Considered and not taken
- **Say the best fit whatever its chance.** Most deposits would then get an answer and many a wrong one.
- **High confidence at 99%.** It is still arithmetic about two unrelated records, and rests on rates the service
  may change tomorrow.
- **Make it a step of the trace.** Amounts would be added across an inference, and everything after it would read
  as traced.
- **Counting bitcoin payments over three hours instead of six** to save requests: slightly worse, so the study's
  own number stays.
- **A price service.** One more host that sees when a payment was made; the pools' own prices are as good.

## Not decided here
- SideShift's saved public list (ADR-0128) holds both exact amounts of each swap: matching by it names a payment
  with near certainty and is the next step (ROADMAP).
- Payouts on other chains and in other coins; the many smaller services of the same kind.
- Backward: which payment in a payout was made for.
- Following the services' rates as they change. Until then a change makes the rule silent, not wrong: payments
  stop fitting. The measurement is to be made again when it falls silent, and at the latest with each release.

## Consequences
- A trace that reaches one of the two services takes longer, by up to three readings of the service's wallets;
  it can be stopped meanwhile, and the trace is then kept without the note. With the trace itself already in the
  cache the 93 traces above took 8 seconds (SideShift) and 12 seconds (FixedFloat) at the median, note included,
  and 43 at most.
- A Bitcoin trace can ask the Ethereum and Tron hosts, and the other way round: PRIVACY.md, the README and
  Settings say so.
