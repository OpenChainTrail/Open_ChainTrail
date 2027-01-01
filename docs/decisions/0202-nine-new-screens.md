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
6. **No explanations, plain statements:** a page says what is known and how sure that is, never why the app is right. No "we" or
   "our", no "OpenChainTrail thinks"; past tense for what money did, present tense for what something is. "Likely" goes with Medium,
   "possibly" with Low. The level stands beside every name.
7. **A label's caution is one line of a few words** (`shortCaution` in `lib/labelBasis.ts`), the weightiest point first. The whole
   text is under "Details" on the address's page, in the tooltip elsewhere, and in every file saved.
8. **Compared wallets** (0115): one sentence, who holds them, the level, and the picture. Wallets with a link stand under each other.
   A double line: both signed. An arrow: money went there (`ConnectLinkView.payer`). Violet connects the two, grey connects nobody.
   Each line carries its name and date. The list of links and what was shared but not counted are folded below.
9. **Pictures are drawn on white** in the light theme (`--canvas`).
10. Pages other than the start page and a trace load when they are opened, so the first screen's file stays well under its limit.
11. A wallet the money went through is "on the route"; with a label of crime or a sanctions list it is a "flagged wallet on the
    route", the words of the report.

## Consequences
- No trace, amount or name changes. Reports and saved files share the shorter sentences.
- A comparison's answer also says who paid whom; an older one without it is drawn without an arrow.
- On a low window the list of places lies under the picture, no longer on the first screen; the answer's sentence and the head of the
  picture always are (`e2e/layout.e2e.mjs`, `e2e/story.e2e.mjs`).
- The parked views (River, 3D, Route) still bring their row of tabs back when switched on.
