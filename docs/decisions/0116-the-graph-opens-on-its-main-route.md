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
- The graph in the reports keeps its own layout (ADR-0058).
- The ends in one column and cards at every point were not taken: they need a wider window than most people have.
