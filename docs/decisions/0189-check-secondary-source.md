# 0189: "Verify facts" is "Check secondary source", at Advanced only

Accepted, 2026-12-31. Changes the words and the place of ADR-0016, ADR-0089 and ADR-0093; what is checked, and how, stays.

## Why
The owner: a trace already reads the chain, so a button beside every answer that offers to verify it "sounds like we're
wrong". A person who only needs an answer has no use for it. Somebody who works with the data may want a second source.

## What was decided
- **The button is at the Advanced level only**, with its time and its offers, and is called "Check secondary source". One
  exception: a trace that came in with somebody else's case file shows it at every level, for what it shows is what the
  file said.
- **The words compare two sources; they don't judge the answer.** "Two sources agree on every fact", "Two sources agree;
  2 facts could not be confirmed", "No second source could confirm a fact". In a report: "Second source: agrees", "not
  asked", "agrees on the answer", "agrees in part".
- **A difference is said plainly at every level**, in red and before the answer: "The sources differ on 1 fact the trace
  used. Do not rely on this trace: run it again."
- **Less than everything is never said as everything**: a check of the answer's facts or of the payment alone says so,
  and what a source could not confirm is listed.
- "Report to hand over" still asks a second source before it is saved, and can be saved without waiting. A report nobody
  asked a second source for says "not asked" and gives no advice about it; its file name adds nothing.
- The check itself, its use in our tests and in the release gate (ADR-0015) do not change. In code, comments and older
  records it is still "Verify facts" and `verify`.
