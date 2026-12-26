# 0153: The Story says what to do once, and a backward trace starts with its origin

**Status:** Accepted (2026-12-26). Changes 0041, 0048 and 0089 for the Story tab.

## Context
Under the answer stood up to four lists of what to do: buttons under the answer, buttons at the end of the route, "What to give them", and "What
you can do now". Some said the same thing in other words, and two dark buttons competed. A backward trace listed its steps from the payment asked
about and put the origin, which is the answer, under the last one. The answer was words only; the bars that show shares stood in the side panel.

## Decision
1. **One line of actions** under the answer. "Copy what to report" is the dark button where there is something to report; "Report to hand over"
   is the plain one beside it. What takes more reading ("What to give them", what the end means, the ways to find a name) is folded, and open
   only where nothing above says it already.
2. **Backward, the origin stands first** with its flag, amount and basis; the steps follow it in the order the money moved; the payment asked
   about is the last line. What can be done about the origin comes after the route.
3. **Each outcome line has its share as a bar**, in the colour its points have on the graph.
4. **A busy wallet without a name says how busy it is** (its count of transactions, as the engine read it): it still names nobody.
5. **Outside the Story:** a chosen point's details no longer push "Save to case", the report and "Verify facts" out of view; Escape closes the
   details; the graph has + and −; the case page lists saved traces before the notes.

## Consequences
- On the five start-page examples the Story has 7 to 20% fewer words and is up to 41% shorter on a 1440 px window.
- Nothing is lost: every sentence taken from the first view is in a fold or was said twice. The reports are unchanged.
- `e2e/story.e2e.mjs` checks that one button is dark and that the origin comes before the steps.
