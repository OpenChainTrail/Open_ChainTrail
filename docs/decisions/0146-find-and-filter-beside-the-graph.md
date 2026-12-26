# 0146: Every place the money ended, in a list beside the graph, and several points at once

**Status:** Accepted (2026-12-26). The owner chose it from pictures of four ways. Adds to 0073, 0080 and 0116.

## Context
A crowded trace opens on its main route with the rest in counted groups (ADR-0116). That reads well, but work on what is in the groups was
slow. Tried on the demo's traces of 117, 270 and 355 addresses:
- A group opened one route a click. It took 19 clicks to open the groups of the largest trace, and one said "+232" still after ten.
- A group said "3 with a label" and never which.
- "Find in graph" said "1 of 37: Enter for the next", one point after another, and its routes piled up.
- Hiding and marking worked on one point at a time.

## Decision
1. **"Find and filter"**, a second tab of the results panel beside the Graph and 3D tabs, in a trace with six or more places the money ended
   (`LIST_FROM`). It lists every one, once: name, address, amount, share, and whether the name is a label or inferred, with its confidence.
   A search takes a name, an address or an amount; the kinds are those of the answer's bars, so a kind adds up to its bar.
2. **A tick draws a route.** Every place ticked is drawn with its own route, lit, whatever group it was in, in any order. The list stays as it is.
   What is ticked is added up, and one press shows only those routes, hides them, gathers them into one point or marks them.
3. **A group opens the list** on what is in it, where two or more places are. Opening its largest route is still a button there.
   "Find in graph" hands its matches over ("List them").
4. **Several points on the graph itself:** Shift and a drag draws a box, Shift and a click adds or takes out one, Space does it from the keyboard,
   and "Select several" makes a plain drag do it. The same four actions stand in the tools' place, so the graph does not move.
5. **Each action is one step** that Undo takes back, kept with the trace like the rest of the workspace (ADR-0073). More than 500 points in one
   are refused whole, never cut.
6. **Nothing about the trace changes.** No amount, lead, share or stop moves. A point hidden leaves "+X hidden by you" where the money left, and a
   point gathered says "gathered by you", so neither reads as the app's own finding. The start is never hidden or gathered.

## Consequences
- Which part of a trace is drawn has three more reasons (`these`, `gone`, `gather` in `lib/workspace.ts`). `lib/graph.ts` applies them; the rules of what
  is listed are pure (`lib/ends.ts`) and tested on every demo trace: each place once, and the amounts add up to the bars.
- A trace with fewer places keeps its panel. One the graph opens whole keeps its shorter toolbar too: there Shift and a drag do what "Select several" does.
- The list is loaded when it is first opened.
- Not taken: starting on kinds of ends alone, which the River tab nearly does.

## Addendum (2026-12-26): a tick behind something hidden goes with it
Hiding a wallet, or what follows it, takes the ticks off every end whose drawn route goes through it (`behind` in `lib/ends.ts`): they
stayed in the graph with no line to them.
