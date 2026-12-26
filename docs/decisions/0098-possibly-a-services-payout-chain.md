# 0098: Possibly a service's payout chain on Bitcoin: a note beside the trace, never a stop

**Status:** Accepted (2026-12-21)

## Context
A forward trace of the WannaCry cash-out of 3 August 2017 (transaction `409803bb…`, 8.73 BTC)
follows 1.8376 BTC to one address and then on through a run of four transactions, each with
one input and two outputs, 6 to 17 minutes apart, all at one fee rate, paying 0.0153, 0.0916,
0.1537 and 0.531 BTC to different receivers. The payment to that address was made at another
fee rate. This is how a service's wallet pays its customers by machine, and public reporting
says this money was exchanged at swap services. No label names the address, no service shape
of §3.3a fits (each transaction is small), and the trace reported the receivers down the run
as where a fifth of the ransom went: named exchanges among them. If the run is a service's,
those are other people's withdrawals, and the answer has the wrong shape for that fifth.

The obvious fix is a rule that stops at such a run, as the busy-wallet rule stops at a busy
address. Tried on the recordings the repository holds, the shape (TRACING.md §3.4a) is also
found many times in the 2018 Lazarus peel chain of the golden cases, where the chain is the
thief's own script and the receivers peeled off are exactly where the funds were cashed out:
a stop there would hide the documented answer. One input, two outputs, minutes apart and a
fixed fee rate describe automation, not ownership. No source was found that states, for a set
of such chains, whose they are, so a stop could not be measured either (ADR-0035 B).

## Decision
1. **A note, never a stop, never above Low.** The engine is unchanged: the trace goes on
   through the run as §3.4 says, and no lead, amount or end changes. The reading "possibly a
   service's payout chain" is an inference, Low, said beside the result with both meanings:
   if it is a service's, the ends after the run are that service's payments to other people
   and the address paid just before it is the one to ask about; if it is one holder's, the
   ends stand.
2. **The shape** is `ct_heuristics::btc::payout_chains` (exact rule in TRACING.md §3.4a,
   constants beside its tests): at least 4 links in a row, each one input and two spendable
   outputs, each spending the one before within an hour at its fee rate to within 2%, and
   entered by a transaction of another fee rate that the trace read.
3. **When it is said:** `ct_service::payout_chain` reads the transactions the trace itself
   read (no request is added) and gives `TraceView::payout_chains`: the address paid, the
   run, and the leads reached through it, only on a forward trace and only where those leads
   hold at least 5% of the traced amount (`ct_trace::rules::PAYOUT_CHAIN_MIN_SHARE_PERCENT`).
4. **Where it is said:** directly under the Story's answer in one sentence marked inferred,
   with what was seen, both readings and the rule on click (`lib/payoutChain.ts`,
   `components/PayoutChain.tsx`); in the full report after the answer, in the short report in
   its one sentence. The rule is in `ct_trace::rules` (`service.payout_chain`) and the
   glossary ("Payout chain").

## Not decided here
- A stop, or folding the ends behind a run into one end, needs a measured row first: chains
  whose owner a court record or the service itself states. Until then the headline's shares
  are the engine's, and the note says what they may be.
- Naming the service. The note names an address, never a holder.

## Consequences
- A reader of the WannaCry trace is told, under the answer, that about a fifth of it possibly
  entered a service at one address, and which ends that puts in doubt.
- The note also appears on a holder's own automated chain when it is entered by a payment at
  another fee rate. Its words allow for that; it costs a sentence, not an answer.
- A trace made before this has no note; tracing again gives it.
- Tests: the rule at each limit and on the Lazarus recording (`btc/payout_chain.rs`), the note
  on the saved WannaCry trace (`ct-service/tests/fixtures/payout_chain/`), the words and the
  reports on `app/ui/fixtures/btc_trace_payout_chain.json`.

## Addendum, 2026-12-21
ADR-0099 changes one point of "Not decided here": the ends past a run are a group of their own
in the answer, so the headline's other shares no longer count them. The leads are unchanged.

## Addendum (2026-12-26): the warning goes with the trace onward
"Trace onward" from an end past a possible payout chain opened a trace that said nothing of the chain, so a stranger's payment could be
handed over as the person's. The link and the request now carry the mark (`via=chain`), and the new trace says first that it may follow
another customer's money, on the page and in every report, as a trace past a service does (ADR-0077).
