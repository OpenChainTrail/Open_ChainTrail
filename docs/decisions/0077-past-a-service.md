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
