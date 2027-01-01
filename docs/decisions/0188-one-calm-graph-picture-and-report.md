# 0188: One calm graph, a plain picture, shorter reports

**Status:** Accepted (2026-12-31). Adds to ADR-0074, ADR-0116 and ADR-0061; changes ADR-0167 and ADR-0081's words and the graph's picture.

## Context
The owner traced a payment in the test copy and followed it on three times. The graph became a staircase with amounts over each other
and arrows pointing down where the money went on to the right; the saved picture was half text; the short report explained itself at the end
instead of at the start; the transaction page spoke of outputs, scores and rules to everyone.

Causes in the graph: a trace of 2 or 3 steps opens with every route, and stayed so when a trace followed on brought hundreds of
points; the straight route ended where the first trace ended; and the arrow on a line with corners stood on its middle, which is the short upright piece.

## Decision
**Graph**
1. The straight main route goes on through each trace followed from its end (`lib/mainWay.ts`), each by the way to its own answer. One followed from
   a point beside the route leaves it as it is. Rounds the money made back to the start are side routes.
2. A graph that grows past the size a trace opens whole goes over to its main route, unless the person chose what is drawn.
3. A line with corners has its arrow at the point it reaches.
4. After a trace joins, the whole way is shown where it can be read (`JOINED_ZOOM`), also when the window changes size.
5. A caption tied to its point by a line stands at most 130 px off. Past that its name is under the pointer.

6. Every kind of label has its own picture, on the graph, in its legend, in the lists and in the reports (`lib/glyphs.ts`). "?" is a service nobody can name.
7. "Full screen" shows the graph alone, larger on a large screen, with the chosen point's panel beside it; Esc goes back (`board/fullScreen.ts`).
8. With 30 points or more a name takes the place that covers the fewest lines, and a bare address's only a clear one. A followed trace's
   number stands where it begins, not on every name.

**Saved picture of the graph**

9. Only the graph, the logo in the right corner, and one small line in the left: "Names are leads, not proof", with "DEMO",
   "Trace not complete" or "From an imported case file" before it where that is so. All the rest is in the reports and data files.

**Short report**

10. It opens with what it is and how far to rely on it, in three lines; "How to read this" at the end is gone. Where page one would lose an
   address to ask about for it, the heading goes and the words stay.
11. The steps of a route are numbered on their arrows, in the PDF, HTML and Excel reports. Steps left out keep their numbers.

**Full report**

12. Answers and facts. A place says what it is, how sure that is, how much and when, and in one line why; its cautions stay. A trace's part ends with
    "Details": what was read, fees, price used, version. All evidence, the data source and both fingerprints are in the CSV file and the evidence
    bundle. A case report leaves the method and its accuracy out until ticked.

**Bitcoin transaction page**

13. It says in one sentence which address is likely the sender's change, and in another what the transaction looks like ("This looks
   like a peel chain"). An address shows its name, then what is thought of it, then the address, and one action, "Follow this money".
   Advanced adds output and block numbers, amounts to the last satoshi and one line of signs.

**How the app decides**

14. "Why am I seeing this?" is at Advanced only, on every page (changes ADR-0036). Standard keeps "likely", "possibly", "inferred" and the confidence beside every guess,
    so nothing worked out reads as a fact.

**The answer page**

15. What to do is said once, in plain steps, at both levels. "More you can do" holds only buttons and what was found past the end.
    The ways to find a name, and to suggest one, are in that end's own details.
16. "Good to know" is one line per caution with nothing to open (changes ADR-0167), but for records: two look-alike addresses, a court
    document's claims, who a swap paid, listing dates, the payments a trace starts from. What a trace cannot know is in the reports.
17. Advanced adds data and tools, never the text taken out: who uses it knows the terms.

## Consequences
- A followed trace's own numbers still stand in its own list: joining them on one line adds nothing up.
- A picture no longer names the trace's settings or amounts. Who needs them hands over a report.
