# 0064: The headline names the main end

**Status:** Accepted (2026-12-18: the owner started package B of the plan for independent review 4,
"headlines that name the main end", with a decision record; the points below are that record).

## Context
The Story's headline (`storyAnswer` in `app/ui/src/lib/story.ts`) is the first thing a reader sees,
and often the only thing: a victim or a reader of the report copies it into a file. It is also the first block
of every report. Until now it was built by two shortcuts:

- the exchanges' group led whenever any exchange was reached, however small its share;
- a labelled stop (a lead at an address a label names, where the label did not make the end) was
  said before everything else once it held 1% of the traced amount.

Independent review 4 (2026-12-18) found what these do on real traces:

- **WannaCry, forward.** The headline read "2.26% reached a service a label calls 'Crypto.com'
  (possibly, to be confirmed)": 0.2187 BTC on a low-confidence label, ten hops and four years
  after the cash-out. The trace's real result, 90% at services with 79% at one wallet, stood two
  lines lower. The same shortcut put "0.78% reached exchanges" above "88.47% reached services"
  on a recorded demo trace.
- **Colonial Pipeline, forward.** The headline said "84.92% reached … the FBI's Subject Address",
  the bar under it "99.92% Not followed", and the details of that address "Not followed". All
  three are true (the trace stopped at its hop limit at a labelled address), but they read as a
  contradiction.
- **A Tron trace, backward.** The headline was "71.71% was not traced further back", while what
  the trace did establish (the address everything passed through) was in smaller print below.

## Decision
The headline says the trace's result in the order of its size. It is display only: no rule of
TRACING.md, no lead, amount or label changes.

1. **The first point is the largest group of ends**, whatever it is (exchanges, services, not
   followed, still held …), with its share. A smaller group never leads because it is better news.
2. **A labelled stop is said with the first point only when it lies in that group and is at least
   half of it.** Where it is the whole of a group of services found by behaviour, its sentence is
   the group's ("X% reached a service … a label calls its address 'Gemini' … possibly Gemini, to
   be confirmed"). Where it lies in "not followed", it is said after the group's sentence and as
   part of it: "99.92% was not followed further. Of that, 84.92% of the traced amount stopped at
   an address labelled '…'." The headline, the bar and the details then say one thing.
3. **One second point** follows when the exchanges, or a labelled stop, hold at least
   `SECOND_SHARE` (10%) of the traced amount outside the first point: the larger of the two.
   Below that they are in the bars and lists, not in the headline. 10% is the share the review
   proposed and the share the backward summary already uses for a pass-through
   (`PASS_THROUGH_MIN_PERCENT`).
4. **A backward trace whose largest group is "not traced further back"** opens with what the
   funds passed through, when the trace read that (`backwardSummary`: addresses that carried at
   least 10% of the traced amount), then says how much was not traced further back.
5. The short form on screen (ADR-0055) is the same points in their short forms; every share in it
   is a share the full headline states. A label is still "labelled" or "a label calls", a service
   found by behaviour with a low-confidence label still "possibly, to be confirmed".
6. "The largest part" of what was not followed is counted by place: several leads at one address
   are that address's part together.

## What this does not do
- It does not hide a small named end: it stays in its bar, in the leads and in the reports' tables.
- It does not rank by confidence or by how useful an end is to the reader; only by share. A
  reader's next step is "What you can do now" (ADR-0048), not the headline's order.
- It does not change which address the Story's route is told for.

## Consequences
- A trace that reached an exchange with a small part of the funds no longer opens with the
  exchange. The exchange is the second sentence from 10% up.
- The recorded demo traces read differently; their tests (`story.test.ts`) state the new wording,
  with one test per case of the review.
- Reports print the same headline (`reportParts.ts`), so they change with it.

## Addendum (2026-12-22): contracts, and documented cases
1. **An end at a contract no label names is its own group**, "Paid into a contract". It was counted under "services
   no label names (an exchange or similar)": a swap router read as an exchange, and a reader would have looked for a
   company to write to. The engine's rule and the lead are unchanged; one a label may name stays among the services,
   where the label is said. Whoever runs a contract can still be asked, so the records request keeps it.
2. **A documented case whose document names an address on the way back, and none of the ends, says that address
   first**, then how far back the trace got. The point of such a trace is the address the document speaks of; its
   limit came first and read as a failure. Every other backward trace keeps the order above.
3. **One count of steps.** Where the leads and the reports count one step more than the transfers the Story tells
   (the transaction that showed what the end is), the Story says so in the same sentence.

The same name is used everywhere a lead is listed (the results panel, its details, the reports, the exports, a
case's page): `leadCategory` in `lib/leadNames.ts` says "Contract" where the lists said "Unidentified service". A lead
that stopped at the step limit has no second count of steps in the route's first line: the limit is said under it.
