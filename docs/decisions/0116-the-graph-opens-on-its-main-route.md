# 0116: The graph opens on its main route, straight across

**Status:** Accepted (2026-12-23). The owner chose it from a comparison of three layouts on recorded traces: "the
main path, with every route one click away". Replaces the counts of ADR-0089's addendum ("+57 addresses" along
several main routes) and the opening of large graphs in ADR-0082.

## Context
- A graph of a few points was read at a glance. A crowded one opened on a part of itself: small flows hidden,
  the rest wider or higher than the window, the main route bending through it. The answer had to be looked for.
- Three layouts were drawn from the same recorded traces (91, 355, 14 and 7 addresses): the main path straight
  across, a card at every point with all ends in one column, and every step a column.

## Decision
1. **The main route runs straight across**, from the start to the answer's own end, with the amount and the day on
   each line. Everything else stands under it, never above it, so nothing is mistaken for it
   (`app/ui/src/lib/mainRows.ts`). Going backward the start is at the right.
2. **A trace of more than 40 addresses, or of more than 25 drawn points, opens on that route alone**
   (`opensOnMainRoute`). Beside it are drawn: its start, the ends that branch off it with 1% of the money or more,
   whatever a warning is about, and the largest end of a trace followed from here. The rest is in groups that say
   how many addresses, how much money, how many ends and how many of those have a label. Nothing is left out
   without being counted: "+5 smaller" on a point counts the branches too small for a group of their own.
3. **"Show every route" draws all of it** under the same straight route; "Main route only" goes back. The choice is
   kept with the view. In a very large trace the smallest flows start hidden there, and the line above says so.
4. **A group opens one whole route at a time**, the one to its largest end, not one step.
5. **Several unnamed ends of the same kind paid by one point are one stack** ("17 likely services"). A labelled
   end is never put in a stack with another name, nor is a point a warning is about.
6. **A small trace shows every route at once, as before.** Its main route is straight too, where the whole is
   still read without zooming; where it is not, it keeps the places it had.
7. Lines turn in the gap between two columns, never through a caption.

## What was checked
- On every demo trace, alone and with every route: the main route is level, everything else is at least 70 px under
  it, no point or caption lies on another (`mainRows.test.ts`). 3,000 points are placed in under a tenth of a second.
- `e2e/drawn.e2e.mjs` holds the least amounts and names each demo trace prints: none was lowered.
- `e2e/graph.e2e.mjs`: choosing a lead still never moves what is drawn, with one exception. Beside the main route
  alone, a longer route may set the columns, and what is under the route, further apart; the route itself stays level.
- The route drawn is the one the Story and the Route tab tell. This changes no amount, share or verdict.

## Not done
- The ends in one column and cards at every point were not taken: they need a wider window than most people have.

## Addendum (2026-12-23): the reports' graph, the same way
1. "The flow of funds" in the PDF and HTML reports is drawn as the Graph tab opens the trace: the main route
   straight across in the route's colour, with its amounts and days, everything else under it, and a crowded trace as
   its main route with the rest in counted groups (`app/ui/src/lib/reportGraph.ts`, heights from `rowsByColumn` in
   `mainRows.ts`). The caption says which of the two it is. Replaces the dagre layout of ADR-0058 point 3.
2. On paper nothing can be hovered or moved, so lines run level and turn square, in the gap between two columns; every
   amount stands over a piece of line that is its own, never over the main route when it is not the main route's.
3. The days are left off where the picture would otherwise be too wide for an upright page.
4. A graph with no room left on its page opens the next one, and the text goes on before it: no page is left half
   empty. (Wide graphs already waited for a page on its side.)
5. Checked on the 24 demo traces, short and full report, with and without the details for page one: no report is
   longer than before, no short report over two pages or with fewer steps or services, and four full ones are a page
   shorter. A trace of a very long route is still small print on a page on its side.

## Addendum (2026-12-23): the start and the end both in view
1. A main route longer than the canvas at a readable size opened on its end, the start out of view (ADR-0082,
   ADR-0089); the same after "Show every route" or with "Group small branches" unticked. It is now shown whole, from
   the start to the end, and its names are drawn over it at 12 px, as a small graph already did.
2. Down to a zoom of 0.15 (`MIN_ROUTE_ZOOM` in `app/ui/src/lib/graph.ts`), about 30 steps on a usual
   window. A longer route still opens on its end, and the line above the graph says so.
3. `e2e/drawn.e2e.mjs` checks three crowded traces at 1440, 1280 and 1024 px, as opened, with every route and
   ungrouped: the start and the end whole on the canvas, no name under 12 px.

## Addendum (2026-12-24): lines that leave at the address, amounts that stay readable
An old-against-new comparison found eight places where the build before this decision was better. What changed:
1. A side line leaves and reaches a point of the main route on the point itself, a little under the main line, runs
   level beside it and then turns (`app/ui/src/components/graph/ways.ts`). Before, it ran on the main line's own level and seemed
   to leave or join that line half way, which no transfer does. The same in the reports' graph, and beside any other
   line that reaches a point on the same side. Two lines that share no point never run along each other.
2. No line runs through another line's amount: the amount goes over the level piece at one end, or the line turns
   elsewhere (`lines.ts`). The lines of a comb turn at one place. What the routing decided is kept when the drawing's
   classes change, so choosing a route no longer turns an amount on its side.
3. Beside the main route alone, a line for several transfers says how much as well as how many.
4. A small graph that changes (a group opened, a branch hidden, Undo) is shown whole again.
5. The largest line of a trace followed on from the main route's end goes straight on, level with it.
6. "Group small branches" unticked while only the main route is drawn hides the usual smallest flows, as before this
   decision; "Show smaller flows" brings them.
7. The two-page report's graph is drawn at the largest of a few sizes that fits, not at the smallest at once. On
   Colonial Pipeline it is still smaller than it was before this decision: the main route's days and the room under
   it take height, and a larger picture would cost a step of the route or a third page.
8. `e2e/lines.e2e.mjs` checks 1 to 6 on six demo traces, three of them also after a change.

## Addendum (2026-12-27): a graph too wide to read is wrapped into blocks
1. "Show every route" on a payment to 117 addresses drew one column of about ninety points: fitted to the window, four or five of them
   could be read, and the rest was found by scrolling. Where a column would be taller than the canvas can show, its points now stand in
   blocks beside each other (`placeWrapped` in `app/ui/src/lib/mainRows.ts`), with a corridor of `CORRIDOR` between blocks for the lines.
2. The lines to a block run through its corridor and enter each point from the side, as before; none runs through a point or an amount.
3. The graph opens on all of it (down to `WRAPPED_ZOOM`), so every ending is in view at once: colour and size say what is there, and a
   closer look brings the names. The main route alone, and every graph that fitted before, are drawn as they were.
4. `lib/mainRows.test.ts` and `e2e/drawn.e2e.mjs` hold it, the second at three widths.
