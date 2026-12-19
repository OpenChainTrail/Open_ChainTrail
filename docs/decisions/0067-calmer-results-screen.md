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
   at a size to read. Show the whole graph". The opening view is worked out again when the canvas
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
6. **Targets of at least 24 px** (WCAG 2.2, 2.5.8): Copy, a glossary word, a link-like button, a
   fold's line, a note's close button, and the results panel's hide arrow (its bar is 24 px wide).
   By padding, never bigger text; a word inside a sentence keeps the sentence's line height.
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

## Consequences
- More of the screen is plain text at a readable size; some panels are longer and scroll more.
  At 1024 px the results summary puts each kind's amount under its name (a container query on the
  panel's own width), so "Not followed · 2 leads" no longer breaks over three lines.
- On a large trace the graph no longer opens as a whole picture with captions too small to read;
  the line over it and "Fit" give the whole picture in one press.
- The browser checks assert the new opening (zoom between 11/13 and 14/13, the start in view, the
  line when only the main route is shown) instead of the old floor of 0.8 and ceiling of 1.6.
- Display only: nothing here changes a trace, a lead, a verdict or what a report states.
