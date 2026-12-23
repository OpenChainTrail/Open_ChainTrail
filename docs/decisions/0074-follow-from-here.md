# 0074: Follow from here: one board that grows

**Status:** Accepted (2026-12-19: stage 2 of the graph workspace plan the owner read and chose,
"one graph that grows as you investigate"; the plan said it needs a record of its own because a
board, and a report, then show more than one trace).

## Context
Where a trace stops (an unexplored branch at its hop limit, an exchange's deposit, a point it
could not say more about), the details offer the next trace: "Trace onward from here", "Trace
further back" or "Trace onward through this service" (`nextTrace` in `components/DetailsPanel.tsx`).
That trace follows only the share of the funds this one followed there, keeps any mixing, and
names where it came from (`continued_from`), so its amounts are comparable with this one. But it
opens on a page of its own: the person loses the picture they were building, and two traces of one
investigation are never seen together. Commercial tools grow one graph as the analyst expands
points; reviewers called it the step they are praised for.

A second trace shown on the first is where a guess could pass for a fact: its leads are not the
first trace's, its rule ran again from a new seed, and a reader must always tell the app's first
trace from the person's later steps.

## Decision
1. **What it is.** "Follow from here, on this board" (worded "Follow from here" when first written; the link beside it reads "Start a new trace from here (new page)"), in a point's menu (ADR-0073) and on its card beside the
   next trace's link, at a lead's point (an end or a stopped point) wherever the details offer a
   next trace there (the same rules: never at a point at rest, mined, burned or at a mixer; through
   a service with the same caution). A point on the way is not offered it: the trace already goes
   on from there, and a second trace would draw the same way twice. It starts that very trace (the
   same request the link would open, `share`, `mixed` and `from` included), through `lib/tasks.ts`
   like any trace, so the strip lists it and its own page joins it; when it ends its result is
   joined to this board. The link that opens it on its own page stays, named "…, on its own page".
2. **A trace of its own.** A followed trace is a trace like any other: its own engine run, rule,
   limits, leads, accounting, record and "Verify facts". Nothing of the first trace changes: not a
   lead, an amount, the accounting, the Story, the Route table or River, its report's answer and
   bars, its evidence bundle. The point it was followed from stays what the first trace says it is
   (an unexplored branch stays unexplored there), with one line: "Followed on by you: trace 2".
3. **Drawn where it starts.** On the Graph and in 3D the followed trace's points and transfers are
   drawn on from that point: its start is that point, its other points are its own (an address the
   first trace also reached is drawn twice, once in each, never merged: each trace's amounts are its
   own). Its transfers are dotted (a change, swap or bridge in it keeps its own pattern; in 3D its
   lines are dashed as change is), its points carry its number before their names ("②") and say
   "trace 2, followed on by you" when spoken, and their cards open with "In trace 2, followed on by
   you from {point}"; the legend says what the dotted lines are. Its hops are counted on from that
   point (3D's rings stay the hop from the first trace's start). A trace that has just joined is
   brought into view with its point.
4. **Its leads apart.** The leads panel lists the first trace's leads as before, then each followed
   trace as its own section: "Trace 2, followed from {point}: {its answer}", with its leads, its
   accounting and its own "Verify facts". Choosing one of its leads draws its route through both
   traces. The headline, the bars and the Story are the first trace's only.
5. **Close.** Each section has "Close", which takes the followed trace out of the board (and any
   followed from it). It is not an undo step: the work it ran is not undone, and the trace is still
   in the recent traces.
6. **One more from a followed trace.** A point of a followed trace can be followed too; the new one
   is numbered after the others and joins at that point. At most 8 followed traces on one board.
7. **Kept with the view.** The board's view state lists what was followed: the point (by its id in
   the joined graph) and the trace's request, in order. On opening again each is taken from the
   traces this window still holds (`*_trace_recall`); one that is no longer held is a section that
   says so, with "Follow again", which asks before tracing, as a reopened link does
   (`asksBeforeRetrace`; the demo traces again at once). Each section has its own "Save to case",
   which saves that trace into a case as a trace of its own (its record names where it was continued
   from, and it keeps no board view of its own); the first trace's "Save to case" keeps the board's
   view, so the case's saved view lists what was followed and reopens it as above. Numbers are not
   given again on one board: a closed trace 2 leaves the next one trace 3, so the person's marks on
   trace 2's points never pass to another trace.
8. **In the reports.** A report made from the board prints the first trace as now, then each
   followed trace after it, as its own part: "Trace 2: followed from {point} by the person making
   this report", with its own answer, route, leads, accounting and the state of its facts check,
   and on the cover "and N traces followed on from its points by the person making this report".
   The accuracy and label pack parts cover all of them. The Excel workbook's report sheet has the
   same parts, and its data sheets list each followed trace's leads, transfers and labels after the
   first trace's, a "trace" column saying whose. The short report (ADR-0061) stays the first
   trace's, with one line naming the traces followed from it and that the full report has them. The
   evidence bundle stays a trace's own: a followed trace's is made from its own page. The graph's
   PNG shows the board as drawn, and its note says what the dotted part is.

## Not in this stage
- Following from a point of an imported case's trace before its facts are checked here.
- Joining two traces that were run apart (only a trace followed from a point joins).

## Consequences
- `components/Follows.tsx` holds the followed traces of a board (`useFollows`: start, recall,
  close, the joined board) and draws each one's section; `lib/follow.ts` makes a followed trace's
  request and strip key exactly as its own page does (the Bitcoin form's reading moved to
  `lib/btcForm.ts` for it); `lib/factCheck.ts` is "Verify facts" for any trace on a board, the
  first one's and each followed one's. `e2e/follow.e2e.mjs` checks it in the browser.
- `lib/join.ts` makes the board's graph for the Graph and 3D views from the first trace and the
  followed ones (ids of a followed trace's points prefixed with its number, its start mapped to the
  point it was followed from), tested on the recorded traces: every point and transfer of each
  trace is in it once, no amount changes, and the first trace's leads keep their numbers.
- The reports' writers (PDF, HTML, Excel) get no new kind of block: a followed trace is printed
  with the blocks a trace already has.

## Addendum (2026-12-23): undo

Following a trace and closing one are steps to undo and do again, like a mark; the trace comes back under its own number.
One the app followed by itself is no step, and undoing an earlier one leaves it. Points a chosen lead of a closed trace had
kept on the graph go with that trace: they stopped the page.
