# 0185: Route, River and 3D are parked

**Status:** Accepted (2026-12-31). Changes ADR-0043, ADR-0048, ADR-0054, ADR-0056, ADR-0076 and ADR-0089 in what is shown.

## Context
The owner tried the app on their own traces. River and 3D were "a lot of noise for no real gain", and the Route tab was "not adding
anything real". All three draw again what the Story says and the Graph shows. They may come back after more work; until then
the effort goes into one good picture, the Graph.

## Decision
1. **The tabs are Story and Graph, and at Advanced also Timeline.** Nothing stands under "More views".
2. **Parked, not deleted.** The code of the three stays with its tests. `PARKED_VIEWS` in `lib/boardView.ts` names them, and a
   key in the window's local storage (`chaintrail-parked-views`) shows them to whoever works on them. The app names that key
   nowhere. Their browser checks run with it; `tabs.e2e.mjs` checks what people see.
3. **The list of a route's transfers stays.** It was the lower half of the Route tab and the only place on screen that says for
   each transfer in order how its amount is known. "Every transfer on this route" opens it under the Story; a transfer chosen
   there is shown on the Graph. At Advanced it can still stand under the graph.
4. A view kept in a saved case or chosen earlier opens as the Story (at Advanced the last choice falls back to the Graph).
   Nothing in a saved file changes.
5. The 3D picture in reports goes with its view. A picture already kept in a case stays there.

## Coming back
One view at a time, when it shows something the Story and the Graph do not, and the owner has seen it.

## Consequences
- The parked code still costs build size (3D is loaded only when opened) and test time. If none has come back by the first
  release after 0.1, decide whether to delete it.
