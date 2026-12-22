# 0077: Past a service, a payment is the service's own

Status: Accepted (2026-12-19)

## Context

"Look one step past the sweep" (ADR-0048; ADR-0066 took it off busy wallets on Ethereum and Tron) was
offered at any unnamed service found by behaviour, a busy Bitcoin wallet included, and went two steps
from the deposit. At a hot wallet the next spend of the deposited coin is not a sweep of that deposit: it
is the service's own payment, made from many customers' pooled funds. An outside test followed one: a
swap service's hot wallet paid an address labelled Bittrex nine days after the deposit, and the app said
that more than 99.99% "reached an address labelled Bittrex", with the exchange advice under it to ask
Bittrex to look at the deposit and hold the funds. The chain shows a payment by the service, not where the
victim's funds went. "Trace onward through this service" gave the same words on any end past a service,
with only its button's tooltip saying that the amounts after a deposit are an allocation.

Where a deposit address really is swept, the wallet the sweep goes into is the service's own, and a label
on it is a lead to who runs the deposit address. One step further, that wallet's payments are again the
service's own.

## Decision

1. "Look one step past the sweep" is offered only where a forward trace stopped at a sweep of deposits:
   an unnamed end found by `service.deposit_address` or `account.deposit_address`, or by
   `service.tx_shape` when the shape is a consolidation. Never at a busy address or busy wallet, on any
   chain, and never at a batch payout (which pays the service's customers).
2. The look goes one step: the sweep, and the wallet it went into. An address labelled as an exchange
   there makes that exchange likely to run the deposit address: an inference on a label, worded as a lead
   ("ask whose account it was credited to"). A look made by an earlier version, two steps deep, names any
   exchange beyond the sweep's wallet as "the service's own payments", never as reached.
3. The look's result says how long after the payment into the deposit address the sweep was made.
4. A trace taken on through a service is marked in its address (`via=service`): "Trace onward through
   this service" sets it, and every forward continuation from such a trace, or from a look past a sweep,
   keeps it. Its Story and its reports (full, short, HTML and Excel through the same blocks) say first
   that from the service on each payment is the service's own, made from pooled funds, so its ends show
   where the service sent money, not where these funds went, and that the service's own records say what
   happened to the deposit.
5. Nothing past a service asks anyone to hold or freeze funds. At its ends "What you can do now" says the
   payment was the service's own and to ask the service first; the lead details show no records request
   and no freeze request to whoever the service paid, and the reports print no records request. One step
   past a sweep keeps the records request: it names the deposit address the sweep came from.
6. A deposit address paid by the start itself (a trace of all of a payment's outputs) is continued from
   the start's own output to it, so its "Look one step past the sweep" and "Trace onward through this
   service" are offered too.

Display only: no rule of the engine changed, and every number shown is the one the trace computed.

## Consequences

- A busy Bitcoin wallet's end offers "Trace onward through this service" but no look past it; its
  "What you can do now" says the service's records are the way to the account.
- The mark is part of the trace's address, like the look's own. A trace past a service that is saved to a
  case keeps its result but not the mark, so its case report has the usual words; following it on again
  from the trace page brings the mark back.
- Tests: `lib/nextSteps.test.ts` (where the look is offered, its one step, the gap, ends past a service
  never asking to hold funds, the reports' first block and no records request); `e2e/story.e2e.mjs` (a
  busy wallet's end offers no look, the marked continuation's first words, a consolidation's one-step
  look).

## Addendum (2026-12-21): the look is made without being asked

An outside first-time reader did not find the button: the answer said "no label names them" and the one
step that could name the service waited behind a click at the end of the page.

1. Where a forward trace's answer (the first lead of the Story's first bar) is an end the button is
   offered at under point 1, the one-step look starts by itself when the trace finishes. Nothing about
   where it is allowed changes: never at a busy wallet, never at a batch payout, never from a trace that is
   itself past a service.
2. It is the button's own request (`lookPastRoute`), run through `lib/tasks.ts` as its own listed task,
   "One step past the sweep": it shows in the strip of running work, can be stopped there or where the
   Story says it is running, and counts toward the limit of work at once (where that limit is reached
   nothing is queued and the button stays). It asks the same hosts as the trace, about the next
   transaction; Settings' "Who sees your lookups" and PRIVACY.md say that it starts by itself.
3. It starts only for a trace that has just finished whole on this page. A trace shown again from memory,
   a saved trace opened from a case, and a partial trace read nothing by themselves: a look already held
   is shown, otherwise the button stays.
4. Its outcome is one line under the headline, marked "A lead": swept into a wallet labelled X "(a label,
   not proof)", or that the wallet it was swept into is not labelled either, or that the wallet is too
   busy for a short look. The sentence the short trace's own page says first opens under it, with a link
   to that trace. The trace's own answer, amounts, ends and reports are not rewritten; a report says a look
   only as it already did, from the short trace's own page.

Code: `lib/autoLook.ts` (`autoLookLead`, `autoLookLine`, `beginLook`, kept by the trace's own result),
`components/AutoLook.tsx` (`startAutoLook` called by both trace pages, `AutoLookLine` in the Story). Tests:
`lib/autoLook.test.ts`; `e2e/story.e2e.mjs` on the demo's `&sweep=1`, which makes the made-up Ethereum
trace's largest end a deposit address no label names.

## Addendum (2026-12-21): further back from a service, backward

A backward trace that ends at a service (a label, or "Likely service (busy wallet)") offered nothing: the
details said only that the source's records are the way on. An investigator may still want the wallet's own
sources. Decision 4's mark and warning apply backward too:

1. At a backward end at a service the lead's details and the Story offer "Trace further back anyway": the
   transfers that address made on the way, with the traced share (Bitcoin: the coin it spent). The button's
   own words say before it is pressed that a service pools many customers' funds, so what lies behind its
   wallet is an allocation, not a link, and the result shows the wallet's own sources. Never at a mixer, and
   not where the address has more movements than the trace's history limit reads (the page says so there and
   offers the form with the limit to raise, as forward).
2. The trace it starts carries `via=service`, as does every continuation from it. Its Story and its reports
   say first "Traced further back past a service": what lies behind is where the service's wallet got money
   from, not where the traced money came from as separate coins; each source a lead at most; the service's
   records say whose account sent the payment.

No rule of the engine changed. Tests: `components/DetailsPanel.test.ts`, `e2e/story.e2e.mjs`.

## Addendum (2026-12-21): a holder is named only where one party took nearly all of it

Decision 2 named any address labelled as an exchange one step on as the service that likely runs the
deposit address, and with several said "one of them likely runs" it. That reasoning holds for a sweep and
for nothing else: a service gathers a deposit into a wallet of its own, so one party takes nearly all of
it. A payment split among several recipients is not that. A service paying its customers looks the same,
and the exchanges among the recipients are where other people withdrew to. A reader would send a records
request to the wrong company.

1. The look names a likely holder only where one labelled exchange took at least 90% of what the short
   trace followed, one step on (`SWEEP_HOLDER_PERCENT` in `lib/nextSteps.ts`).
2. Otherwise it says who was paid, each with its share, and that this does not show who runs the deposit
   address; the service stays unnamed. The one line under the headline says the same ("paid on to several
   places"), and the result is not marked as reached.
3. An end's own "What you can do now" on such a short trace follows the same rule: the exchange is asked
   about its own deposit, never as the holder of the address before it.

No rule of the engine changed. Tests: `lib/nextSteps.test.ts`, `lib/autoLook.test.ts`.

## Addendum (2026-12-22): the look in the reports
What the look one step past a sweep found is printed in the short and the full report, under the answer and marked
as its own short trace. It was on the screen only, so the page handed over said less than the page read.
