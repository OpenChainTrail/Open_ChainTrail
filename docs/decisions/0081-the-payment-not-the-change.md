# 0081: Trace the payment, not the change

Status: Accepted (2026-12-20)

## Context

A Bitcoin transaction a victim made usually has two outputs: the payment to the scammer and the victim's
own change. The transaction page already marks the likely change ("Output #2 is likely change returned to
the sender", ADR-0038). Its main button, "Trace where it went", traced every output all the same. In an
outside test, the button would have followed all three outputs, 0.6066 BTC, of which 0.5363 BTC was the
output the same page called likely change. The trace, and the handover report made from it, would have been
many times the loss and would have followed the victim's own coins. The right action, "Trace this output" beside the scammer's address,
was a small link further down the page, and nothing warned. The trace form did not warn either when its
"Output #" was left at "all".

## Decision

Display only: the change rule, its confidence and the trace are unchanged.

1. **The transaction page asks "Which address did you pay?"** when it finds a likely change output. Each
   other output with an address gets its own button, up to four: "Trace the payment to bc1q… (amount)",
   which traces that output alone. The first is the main button. The page says why, in one sentence, with
   the change's basis ("Inferred") and confidence. "Trace every output, the likely change too" and "Trace
   where it came from" stay beside them as secondary choices. Without likely change the page is as before.
2. **The trace page warns when every output is asked for** (`components/ChangeWarning.tsx`): a forward
   trace with "Output #" and "or paid to address" both empty, of a transaction with likely change. The
   warning names the change output and its amount, says that tracing every output follows it too and
   counts it as traced funds, and offers a trace of each payment output, up to three. It stands in the
   form's own row: under the form before a run, under the folded form after one. It goes away once an
   output or an address is given.
3. The warning reads the transaction once per app session (`btc_tx`, the host the trace reads anyway). It
   shows only an answer for the id in the form, never one read for an id typed before.

## Consequences

- A victim's obvious button traces their payment, not their payment and their change.
- A whole-transaction trace is still one click away, and it says plainly what it includes.
- The change rule can be wrong (it is an inference). The page says so, and every output keeps its own
  "Trace this output".

## Addendum (2026-12-21): Ethereum and Tron transaction pages

An account transaction's page had two small links for tracing. It now opens with one box, "Follow this
payment" (or "Which payment do you want to follow?" where the transaction moves several amounts), a row per
transfer with "Follow it" and "Where it came from"; with exactly one transfer the button has the focus. Several
transfers of one asset can be ticked and traced together as one trace (ADR-0095); ticks of different assets
are refused in plain words (`lib/txStarts.ts`, `FollowBox` in `views/AccountTxView.tsx`).
