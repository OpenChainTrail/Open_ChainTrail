# 0047: Reports open with the answer and a picture of the route

**Status:** Accepted (2026-12-13). Amends ADR-0014 (PDF reports) and ADR-0036 stage 5 (case reports).

## Context
The independent review of 2026-12-13 (suggestion 5; the designer's, the investigator's m4 and the
first-time user's notes) read the reports as a police officer or prosecutor would. Page 1 held the
reading guide, the trace's settings and the record of what it was made with; the answer to "where did
the money go?" came pages later, in a table of leads. The route was text (a path of transaction ids),
what to ask a service for was only on screen ("For a records request"), every transfer was only in the
Excel workbook, and the list of every label pack with its digest ran to pages in every trace's report.

## Decision
1. **The answer first.** A trace report opens, after its heading and any warning, with "The answer":
   the Story tab's own sentence (`storyAnswer` in `lib/story.ts`, ADR-0041: no new wording) and a bar
   per outcome as a share of the traced amount, with what is not followed (fees, small branches) as its
   own bar. A case report opens with every readable saved trace's answer, before the case's details
   (what was left out of it is still said first of all). These are always in the report.
2. **A picture of the main route.** Under the answer, "The main route": the route to the largest lead,
   and to the largest exchange or service when that is another lead (at most two), as boxes and arrows
   from the start to the end (`lib/reportParts.ts`, from `routeTable`). Transfers between the same two
   points in the same asset are one arrow with their total, how many, the time span and the first
   transaction. An arrow is solid when the transfer and its amount are on-chain facts and dashed when
   something in it is not: an inferred step (change), a swap or cross-chain link, or an amount
   allocated under the trace's rule; the legend under the picture says so. Points do not join where the
   funds took more than one way: the picture shows a gap. At most 10 arrows; how many more transfers
   the route has is said, all are in the transfer table. Drawn with pdf-lib in the PDF (vector, not a
   screenshot), as inline SVG in the HTML file (no script, no link, nothing loaded; a test checks
   every tag), and as a route table in the Excel report sheet: a drawing does not fit a sheet's cells,
   and a table there can be sorted and copied.
3. **Into the body.** Two new parts the investigator can leave out of a case report: "For a records
   request" (for each exchange or service reached, largest first: how it is known, with "owner not
   named: identify it first" for a service detected by behaviour; its address; each transfer into it,
   oldest first, with transaction, time and traced amount and its basis) and "Transfers" (every
   transfer by hop, the first 150 of a long trace; all are in the workbook's Transfers sheet, which
   now follows this part rather than "Lead details"). A case report has 12 parts to choose from.
4. **The appendix shrinks.** "Labels seen on the way" already lists only the labels that matched, with
   source and basis. The pack list becomes "Label pack digests": one line naming each pack by id and
   the first 12 characters of its digest; the record keeps the combined label-data digest, and the full
   digests stay in the case file and the trace's export.
5. Nothing changes in what a report states: every amount is exact (the BigInt helpers), every lead and
   label keeps its basis, and the reading guide follows the answer and the route in a one-trace report.

## Consequences
- Page 1 of a trace report shows the answer, its bars and the main route; the records request
  follows. The reports are longer by the transfer table where it is printed.
- A new block kind (`bars`, `route`) is in all three writers, as ADR-0037 requires.
- Not done: the picture of the whole graph (the route is the part a reader acts on); the 3D scene as a
  picture stays later (ROADMAP).
