# 0061: A short report beside the full one

**Status:** Accepted (2026-12-18). Adds to ADR-0014 (PDF reports), ADR-0047 (the answer first) and
ADR-0058 (report design).

## Context
The independent review of 2026-12-18 had a first-time user save a report on two small traces: 24
pages. Its verdict: a professional reader could work from it, but a victim will hand over two pages more
readily than twenty-four, and the warning that the facts were not checked was not in plain words. It
asked for a short report to hand over: the answer, the route, the records table and how to read it.
The owner approved it (package F of the review plan).

The full report is long because it is complete: every lead with its basis and path, every transfer,
the rules, the facts check, the limits. None of that may be lost, so the short report cannot replace
it.

## Decision
1. **"Save short report (PDF)"** in a trace's Export menu, beside "Save report (PDF)". One trace, two
   pages (`SHORT_PAGES`). The full report is unchanged.
2. **What it holds, in this order:** the cover; what the trace could not finish (the same warnings,
   which no report leaves out); the four key figures; the answer with its share bars; the route to the
   largest exchange or service the trace reached (the one a records request goes to; without one, the
   largest lead); "Who to ask for records", one row per service with how it is known, its address, the
   first transfer into it, the time and the traced amount with its basis; "How to read this".
3. **Nothing new is stated.** The blocks are the full report's own (`statBlocks`, `answerBlocks`,
   `routeSteps`, the same sentence per service as its records table), so a label is still called a
   label, an inferred service inferred, an allocated amount allocated. Where the short report shows
   less (fewer route steps, one transfer per service, fewer services) it says how much more the full
   report holds. A test compares the shared blocks of both reports on every recorded trace.
4. **The facts check in plain words.** A panel answers "Were the facts checked?" with the key figure's
   own verdict, and says what to do: not checked, press "Verify facts" and save again; wrong facts,
   run the trace again before handing anything over. No button in the menu: the check is one click
   away on the same board, and a report that waits for a live check of several minutes would not be
   the quick export it is.
5. **Fitting two pages.** `SHORT_FITS` lists how many route steps and services to show, roomiest
   first; the export lays the report out with each in turn and keeps the first that fits. A test lays
   out every recorded trace and requires two pages at most.
6. **PDF only, one trace only.** It is a page to print and hand over. HTML and Excel carry the full
   report; a case with several traces has the case report, whose parts can be left out.
7. **A look-alike address at the start** (ADR-0059) is a caution the short report keeps: the fact, both
   addresses in full, the inferred reading and what it does not establish. Only its list of movements
   is left to the full report.
8. No pictures of the graph or the scene: a wide graph takes a page of its own (ADR-0058).

## Consequences
- No new block kind, so the three writers (ADR-0037) are untouched.
- A reader of only the short report sees one route and the first transfer per service. Its last
  paragraph says so and asks to hand over both reports.
- Not done: a short report on a whole case; a choice of which route it pictures (it follows the
  largest service; the lead details on screen show any other).

## Addendum (2026-12-22): fuller pages, and the graph where it fits
- "Who to ask for records" comes before the main route: it is what the reader does next, and its table
  fills the first page, which a route kept whole left half empty.
- The trace's graph is in the short report where it can be read on an upright page and the two pages
  have room for it: on the first page after the services, or at the end (`shortPdf` in
  `lib/pdfExport.ts` tries both before it leaves it out). A wide graph stays in the full report only.
- The line for people who use a screen reader is at the end of every PDF, no longer under its cover.
- In the full report a graph on a page of its own waits until a table has ended: it cut the records
  table in two. Rows of one service that go on on a new page name the service again ("continued"), and a
  table's header is never alone at the foot of a page.
- A report made in the demo says so in its title (so on its cover, on every page and in the file's title),
  in its file name and right under its cover, in every format (`finishReport`, `lib/demo.ts`).
- A check that could confirm no fact is "Not checked", never "Partly checked. No wrong fact was found"
  (`verdict` kind `nothing`; the activity log keeps `confirmed`). This held outside the demo too, when no
  source answered.

## Addendum (2026-12-23): the payment first, both amounts, the graph
- Every report opens with the payment as the chain has it: date and time, amount, from, to, transaction id
  (`lib/reportPayment.ts`). The service says who paid (`start_payment.rs`, `start_payers`). A Bitcoin transaction spends
  from many addresses together, so all are counted and none is called the sender. A trace saved before this says the
  payer is not recorded in it.
- Beside an allocated amount stands the "whole transfer on chain", only where the two differ: a reader who looks the
  transaction up finds that number, and it is the one to quote in a records request.
- A label of low confidence says "(Low)" beside its name in routes, graphs and their pictures.
- Where the address paid is itself a busy wallet it is the first to ask about, not identified; a trace that did not get
  past it says so instead of counting "0 transfers".
- The graph is tried closer together, and with the closing guide in its short form, before it is left out. It is still
  left out where its words would be too small to read or two pages have no room.
- On Bitcoin that amount is said as the "whole output on chain, from all senders together": a transaction's senders
  pay its outputs together, and the route names one of them.
- The route pictured is the largest service's where at least a tenth of the traced amount reached it, else the answer's
  own end (a 0.21% service was "the main route"). Its title says the place's whole share where several ways lead there.
- Without room for the service table, the largest service is still named in full: address, amount, first transaction.
- A warning or an answer is never cut by a page break while there is room for it on two pages, one line of a paragraph
  never stands alone, and a heading always has the start of its part under it (`startHeight` in `lib/pdf.ts`).
- No box and no row of bars is cut while the route can still show two steps (`ROUTE_STEPS_KEPT`); after that the answer
  may go over the page, and a warning only where nothing else holds the report to two pages.

## Addendum (2026-12-23, second): room on page one
The payment block had pushed other things off page one. What a report gives up for room, and what it no longer does:
- **On page one, in this order:** the payment, the key figures, the freeze notice (ADR-0084), a busy address paid
  (ADR-0066), the answer. The freeze notice says first what to do, then what was read; what a reading is worth stands
  under it in small print. The full report has the same order.
- **Said once:** the traced amount is no key figure where the payment above states it (`amountAbove`); the busy address
  is not printed again under a payment to it; the full report's cover does not repeat the address and the transaction.
- **The answer's sentence, its bars and the words under them are one piece** (`startHeight`, `barsHeights` in
  `lib/pdf.ts`). Where they must go over the page, the sentence keeps its largest bar. A row's names stand beside its
  share, a long list under its bar. Words under a table stay with its last row.
- **Never given up:** the box that says whether the facts were checked, and the largest service by name, address and
  transaction beside a busy address.
- **Both amounts in a table** are a short mark, "of a 69.60 BTC output"; what it means is said once, over the table.
- **The route pictured** is the answer's where its end took more than three times what the largest service did
  (`ROUTE_ANSWER_TIMES`): an 11.81% route stood under an answer of 71.71%.

## Addendum (2026-12-23): one word for one count

- "Step" is the trace's own count (Route tab, tables, workbook). A route is counted in transfers everywhere else.
- A backward answer that has named its places and their shares says why the trace stopped, never a second total.
- The full report's graph note names the transfer table where the report prints every transfer, else the workbook.
