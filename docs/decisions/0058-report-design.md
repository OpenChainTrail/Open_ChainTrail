# 0058: Reports that read like a finished document, with the graph in them

**Status:** Accepted (2026-12-18). Amends ADR-0014 (PDF reports), ADR-0036 stage 5 (case reports) and
ADR-0047 (the answer first); takes up the "scene as a picture in reports" left open by ADR-0043/0054.

## Context
The owner asked for reports that are "cleaner and easier read": layouts, bold, colour, type sizes,
spacing and underlining used with intent, the trace's 2D and/or 3D graphs in the report, every piece
of information kept, and a result better than what commercial tools hand out. The reports until now
said everything (ADR-0047 put the answer first) but looked like a grey form: one ink, one grey, text
set tight, no picture of the whole trace.

What the commercial tools publish about their exports is thin (their documentation sits behind a
licence): the vendors' own pages describe a graph exported as an image or PDF, transfers as CSV, and
notes on the graph; smaller screening tools hand out a PDF with a cover, a score, a graph snapshot, a
counterparties table and a methodology page. Guidance on presenting blockchain findings asks for a
fixed set of sections, raw identifiers and retrieval times so a reviewer can rebuild every view. None
publishes a report in which each lead carries its basis, the method's measured error rates are
printed, and the facts check is stated. Ours already had those; it lacked the look and the picture.

## Decision
1. **A cover and key figures.** A report opens with a band in the app's ink naming what it is and what
   it is about, and a strip of facts (chain, direction, traced, made; a case: traces, findings, dates).
   Under it, four key figures as tiles: the traced amount, the largest outcome with its share, how much
   was followed (transfers, leads, hops, dates), and whether the facts were checked. Each repeats, in
   the report's own words and exact amounts, something a part below says in full; none is a new
   statement. The facts tile never reads "Checked" unless a check passed (`factsFigure`).
2. **The answer set apart, in colour.** The Story's sentence stands in a tinted panel. The shares are
   one strip across the page and a row per outcome, each in its outcome's colour (the app's colours for
   exchange, service, mixer, flagged, at rest, not followed; `reportStyle.ts`), always with its words:
   colour never carries a meaning alone.
3. **The graph in the report.** After the main route, "The flow of funds": the trace's graph as the
   Graph tab draws it (`buildDisplay` with the tab's own default of what is too small to draw: the same
   points, groups, runs, labels and amounts), laid out left to right with dagre (since 2026-12-23
   with its main route straight across, ADR-0116 addendum) and written as vectors
   (`reportGraph.ts`): pdf-lib paths in the PDF, inline SVG in the HTML file. Shapes and colours by
   kind as on the graph, with a key of the kinds drawn; a dashed outline for an inferred
   identification, an outer ring for a name from a label, a dark outline for a lead, dashed and dotted
   lines for change, swaps and cross-chain links, each named under the picture where it appears. The
   caption says how many points are drawn, grouped and not drawn, and that every transfer is in the
   table. A graph too wide to read on an upright page gets a page on its side (landscape), placed where
   the text next turns the page so no page is left half empty.
4. **The 3D scene as a picture.** Where the computer can draw it (WebGL), the report carries a picture
   of the trace's Deep Orbit scene from its home view, still, with its names (`scenePng`,
   `lib/scenePicture.ts`): a PNG embedded in the PDF and written into the HTML file as data. Where it
   cannot, the report goes without it and says nothing: the picture is display only (ADR-0054), and
   its caption says so. The HTML file's policy gains `img-src data:` and nothing else; it still loads
   nothing and runs nothing.
5. **Type, tables, panels.** Headings in three clear sizes, the first with a rule and an accent
   underline, the second in the trail colour; more room between parts; tables with a dark header, a
   tint on every second row and, where a cell starts with a name, the name in bold over quieter lines;
   warnings in a red panel, the investigator's words in the amber one as before; a running head and
   "Page n of m" on every page. A case report gains a contents list with the page of each part (the
   report is laid out twice: once to learn the pages), as links in the HTML file.
6. **Excel.** The workbook keeps tables: the cover and key figures are rows, and where the PDF has a
   picture the sheet says that the picture is in the PDF and HTML reports and that everything it draws
   is in the workbook's rows.
7. Nothing changes in what a report states: the same sentences, exact amounts and bases, the same
   parts to leave out, the same warnings that no choice leaves out.

## Consequences
- New block kinds (`cover`, `stats`, `callout`, `graph`, `image`, `contents`) in all three writers
  (ADR-0037), with tests: the picture holds exactly the Graph tab's points and words, the HTML file's
  tags and attributes stay on an allow-list, a picture is only ever `data:image/png`, a link only goes
  to a part of the same page.
- A one-trace report is one to three pages longer (the graph, the scene).
- The scene picture differs by computer (no WebGL, no picture), so two reports of one trace can differ
  by that page. The graph does not: it is computed, not captured.
- Not done: a choice of which pictures to print; the River and Timeline as pictures; a 3D picture with
  the selected route lit.
