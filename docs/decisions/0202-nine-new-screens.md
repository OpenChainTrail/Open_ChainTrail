# 0202: Nine screens drawn anew

**Status:** Accepted (2027-01-01). The owner saw every page drawn first and chose to have all nine built. Replaces the layouts of 0089
(the results panel's first buttons), 0167 (the order of the answer page) and 0186 (the two tabs at Standard).

## Context
Each screen had grown on its own: many boxes inside boxes, several buttons of equal weight, and on the answer page words before any
picture. A new visitor had to read to find out where to look.

## Decision
1. **One frame for every page:** one top bar; content at most 1200 px wide; one large heading; parts kept apart by space and a thin
   line instead of boxes; one dark main button at a time.
2. **The answer page** says the answer in one sentence, then draws the largest route as a picture: who was paid, each step with its
   amount and date, and where it ended, every mark of a label, an inference or a share beside the name it belongs to. Under it stand
   where the money is and what to do now. The steps in words open with "Step by step". Where the picture would be cramped it stands
   upright, decided by its measured width and not by the window's.
3. **No tabs at Standard:** "Open the full graph" and "Back to the answer" lead between the two. Advanced keeps Story, Graph and Timeline.
4. **A transaction** is drawn as money going from one side to the other, each receiver with its own "Follow this money". Where one
   part is likely change the page asks "Which address did you pay?". More receivers than can be drawn stay a list.
5. **Addresses, compared wallets, cases, labels and settings** use the same rows, headings and side column. Settings is one page with a
   menu of its parts; a key's box opens from its row.
6. Nothing that warns was taken out. What a page no longer shows at first is one click away.
7. Pages other than the start page and a trace load when they are opened, so the first screen's file stays well under its limit.

## Consequences
- No trace, amount, name, report or saved file changes.
- On a low window the list of places lies under the picture, no longer on the first screen; the answer's sentence and the head of the
  picture always are (`e2e/layout.e2e.mjs`, `e2e/story.e2e.mjs`).
- The parked views (River, 3D, Route) still bring their row of tabs back when switched on.
