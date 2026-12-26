# 0145: One end is said before a sum of scraps

**Status:** Accepted (2026-12-26). Adds to 0064, 0077 and 0141.

## Context
The answer opens with the largest group of ends (ADR-0064). "Not followed further" is a group too, and it adds up every branch the
trace left. One trace of a Binance withdrawal opened with "46.75% was not followed further": fifty-four small branches. A single address had
taken 40.69% of the money, and the answer said so second.

The look one step past a sweep, which the app makes by itself (ADR-0077), had the same blind spot: it was made only where the first end of
the first group was a sweep of deposits, so the 40.69% end stayed without the name that one step more would have shown.

## Decision
1. **Order.** In a forward trace, where "not followed" is the largest group but holds no more than half of the money, a label names
   no stop in it and no address on the way (ADR-0141), and a single end is larger than every single branch in it and at least the share a
   second sentence needs, that end's group is said first, here and in the bars.
2. **The look past a sweep** is made at the answer's largest ends in order, a few at most, not only at the first. What it finds
   stays a lead: no name is given to the end itself.
3. No amount, share, lead or stop of a trace changes. The sum of what was not followed keeps its bar and is said next.

**With it, in the words and marks of an answer:**
- A name says where it comes from wherever it is shown: the label of the address the payment came from, and the party that gave a name to a grouping.
- The short report says a swap or a bridge on its route, as the full one does.
- The screen has one dark button, "Report to hand over". Two different things were called "Copy" by the same name; now each says what it copies.
- A contract nobody names has a colour and an icon of its own, apart from a busy wallet's.
- A case's notes and bookmarks go into a trace's report only where a tick asks for them, and opening somebody else's saved trace asks nobody about an address until
  a button is pressed.
