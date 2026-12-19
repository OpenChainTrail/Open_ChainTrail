# 0067: A calmer results screen: one type scale, a graph that opens readable, details on choice

**Status:** Accepted (2026-12-19: the owner asked for the fifth review's visual-design findings to
be resolved before anything else, with a release only once an independent reviewer scores the app
8.5 or more; visual design was scored 7).

## Context
Independent review 5 (2026-12-19, designer's report) scored visual design 7: accessibility close
to best in class, but a results screen that is small, dense and uneven:

- 27 text sizes on one trace screen, the commonest 13.6 px, a fair amount between 10.9 and 12.8 px.
  The six steps added before the review (`--text-xs` 0.78rem to `--text-xxl` 1.1rem) were too close
  together and too small, and an address or amount in the mono face was drawn at 0.92 of the text
  around it, which doubled the sizes in use.
- The graph chose its zoom per trace with a floor and no ceiling that suits text: captions ranged
  from 9.6 px (a 270-address trace) to 20.8 px (a three-point trace). At 1024 px the Colonial graph
  opened with its start off the left edge; at the Advanced level a point's amount was cut by the
  pane's edge; the overview box sat on points.
- At the Standard level a lead was chosen on opening and its details took the top of the results
  panel, so two scrolling panes shared the column; with 356 clickable things and 22 fold-outs on
  one screen, most of them out of sight in closed folds or scrolled away.
- Small targets (Copy 19 px high, the panel's hide arrow 13 px wide, glossary words 19 to 20 px),
  and two repeated accessibility-checker findings on every trace tab: rows, river ends and route
  ends whose spoken name does not begin with what they show, and a button inside a fold's line.

## Decision
1. **One type scale of six steps, body text 15 px** (`styles.css`): 13, 14, 15, 17, 20 and 26 px
   (`--text-xs` to `--text-xxl`). Body text is 15 px (`--text-m`, the page's own size); secondary
   lines 14; marks and captions 13, the smallest. An address or amount in the mono face is drawn at
   the size of the text around it. Every `font-size` in the stylesheet is a step; the exceptions are
   the start page's heading and the 3D scene's floating names (12 px, they float over a picture).
   `styles.test.ts` holds this. Headings map onto the scale (h1 26, h2 20, h3 17).
2. **The graph opens readable** (`components/GraphCanvas.tsx`, `openingView`). A point's caption
   is drawn at 13 px of the graph's units; every view the app works out (opening, a chosen lead, F)
   keeps captions between 11 and 14 px on screen (zoom 11/13 to 14/13). On opening:
   - the whole graph, captions included, with a margin, if that keeps them at 11 px or more;
   - else the start and the main route (the chosen lead's), if they fit at that size;
   - else the start at the edge it starts from (left going forward, right going back) with as
     much of the route as fits.
   When it is not the whole graph, one line says so over the graph: "The start and the main route,
   at a size to read. Show the whole graph", or, in the last case, "The start and the first part
   of the main route, …". The opening view is worked out again when the canvas
   changes size, until anything else moves the view. "Fit" still shows the whole graph however
   small, as an overview; the investigator's own wheel zoom keeps its range.
3. **The overview box stays off the points** (`lib/minimap.ts`, `overviewPlace`): the bottom right
   corner if no point (caption included) is under it, else the top right; if both have points it
   stays at the bottom and is drawn faint, solid under the pointer. On a canvas under 560 × 340 px
   (a narrow window, 200 % zoom) it is not drawn; Fit and Start find everything.
4. **Details on choice at the Standard level** (`components/TraceBoard.tsx`). The strongest lead is
   still chosen on opening (the Story tells its story and the graph lights its route), but its
   details open in the results panel only once the investigator chooses something (a lead, a point,
   a transfer, Start, Find); until then the list has the whole panel. Close hides them again.
   Whether they were open is kept with the view (`ViewState.details`). The Advanced level always
   shows them, as before.
5. **Fewer things on screen at once.** At the Standard level the accounting, the labelled
   addresses passed through and what the trace read are one fold, "How it adds up, and what the
   trace read" (open by itself when a limit or a failed check changed the result, as "What the
   trace read" was). The list of small branches is drawn only once its fold is opened (a large
   trace has hundreds, each a link). On the SDNY demo at the Standard level the clickable things
   counted on the page went from 343 to 73 and the text sizes from 17 to 6.
6. **Targets of at least 24 px** (WCAG 2.2, 2.5.8): Copy, a glossary word, a link-like button,
   every fold's line (`summary`), a note's close button, an address or transaction link, the Why
   box's "About this test", and the results panel's hide arrow (its bar is 24 px wide). By
   padding, never bigger text; a word inside a sentence keeps the sentence's line height. On the
   three traces measured (SDNY, Exchange 10, Colonial; both levels) no button, link or fold line
   is under 24 px high.
7. **Names begin with what is shown.** A lead's row has no aria-label: its own words name it, and
   they carry its marks (the confidence is read "Medium confidence"). An end in the River or the
   Route map is named starting with its share and name as drawn, then its marks and amount
   (`endSpoken`). No fold's line holds a button ("Labelled addresses passed through" puts its
   glossary word inside the fold).
8. **The tabs in the order an investigator uses them**: Story, Graph, Route, River, 3D (Timeline
   last at Advanced; `levelViews` in `lib/boardView.ts`): the answer, then the evidence, then the
   pictures. On a trace of more than 60 points the River and the 3D view open on "Main routes only"
   (the eight largest ends, each with its own way from the start: `opensOnMainRoutes`,
   `mainRouteNodes` in `lib/river.ts`), with a line saying how many points are shown and a button
   for all of them; the River had no such button before.
9. **Motion as it was left** (`lib/motion.ts`): "Stop motion" in the River, the Route map or the 3D
   view is kept for the others and for the next trace. The Route map, whose table is the tab's
   main content, starts still until motion is asked for. With the system's "reduce motion" on,
   every view starts still whatever was chosen.
10. **The 3D view's names** (`components/Scene3D.tsx`): a name and its amount are two parts, and
    only the name is cut short; an amount is always drawn whole. A name stands above its point,
    clear of the point's drawn body; where that would cover another point or name it stands
    under it, and where both would, it is not drawn (the chosen or pointed-at point is always
    named). The legend and how to move the scene are one closed "Legend" line, as on the Graph
    tab (its state remembered).
11. **An error where it arose.** A failed look-up from the start page's box is said under the box,
    which is marked invalid and described by the message; the top bar's search keeps its line
    under the bar. In a window under 860 px (a narrow window, 200 % zoom) the top bar's search is
    a "Search" button that opens the box on a line of its own; Escape or leaving it empty closes it.
12. **Reports.**
    - A route in a PDF is kept on one page with its heading and the key under it, when it fits on
      a page at all.
    - The 3D picture goes in only when asked for. This replaces ADR-0058's picture in every
      report: it states nothing the graph does not and took half a page of a formal report. The
      choice is ADR-0068 point 10's, made on another branch at the same time and kept as the one
      switch when the two were merged: "Add a picture of the 3D view to reports" in a trace's
      Export menu and under a case report's parts (`lib/scenePref.ts`), off until chosen and
      remembered on this computer, for the PDF and the HTML report alike.
    - The label pack digests are an appendix table at the report's end (pack, the first 16
      characters of its SHA3-256, and in a case report the traces made with it), not a paragraph
      after each trace. A one-trace report still says in one line, after its notes, how many packs
      it was made with (ADR-0068 point 10); a case report names them in the appendix only.
    - pdf-lib writes no structure tags, so the PDF cannot be tagged here; the cover says so and
      names the HTML report, which has the same content with real headings and tables. The HTML
      report's headings never skip a level (an h2 before the first trace looks as an h3 did).
    - The Excel workbook's first sheet holds the report's answer and key figures (cover, what was
      left out, the details for page one of ADR-0068 point 9, each trace's warnings, key figures
      and answer, in the report's words), its title
      row kept in view; the prose stays in the PDF and the HTML report. This replaces ADR-0037's
      whole report on the first sheet (141 rows of prose, 31 printed pages); the data sheets are
      as they were.
13. **Smaller things.** An amount of an asset with more than 8 decimals shows its decimals past the
    sixth faint (every digit still there); the case-save time is 24-hour UTC as every other time;
    "Recently opened" lists a thing once however its link was written; Settings has a gear in the
    top bar (also under More); fields and row buttons stand on the same line as the words beside
    them. Where several leads end at one point, the Route map's end gives their share together and
    says so ("16.90%, 2 coins"), and the route below says its lead is one of them ("one of 2 coins
    here, 16.90% together"), so the map and the table no longer read as two answers; the map gives
    its outermost ends' words the room they take at the type scale's sizes, on two lines where the
    map is narrow, so none runs past its edge. The slashed zero stays in running text: both zero forms of the app's typeface are
    slashed and it has no feature to switch them, so only another typeface would change it.

## Consequences
- More of the screen is plain text at a readable size; some panels are longer and scroll more.
  At 1024 px the results summary puts each kind's amount under its name (a container query on the
  panel's own width), so "Not followed · 2 leads" no longer breaks over three lines.
- On a large trace the graph no longer opens as a whole picture with captions too small to read;
  the line over it and "Fit" give the whole picture in one press.
- The browser checks assert the new opening (zoom between 11/13 and 14/13, the start in view, the
  line when only the main route is shown) instead of the old floor of 0.8 and ceiling of 1.6.
- A reader of the Excel workbook alone no longer has the method, the lead details or the notes:
  the first sheet says they are in the PDF and the HTML report.
- Display only: nothing here changes a trace, a lead, a verdict or what a report states (the
  reports state the same things, laid out differently; the 3D picture stated nothing).
