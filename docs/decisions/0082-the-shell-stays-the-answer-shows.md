# 0082: The shell stays put, and the graph opens on the answer

Status: Accepted (2026-12-20)

## Context

An outside test of the trace board found four things, measured:

- **The window scrolled the whole app away.** A turn of the mouse wheel over the header of a trace board,
  choosing a lead after scrolling the results, or arrowing through the graph moved the window itself by
  137 to 600 px. The header and tabs left the screen and an empty band filled the bottom of it. The page was
  2,189 px tall in a 900 px window: a visually hidden span (`.sr-only`, `position: absolute`) in the lead
  list had no positioned ancestor inside the scrolling results panel, so it was placed against the page
  and stretched it, though the panel clipped it from view.
- **The Graph opened without its end.** When the whole graph was too large to read, the opening view
  (ADR-0067 point 2) showed "the start and the first part of the main route": the main route's end, the
  answer, was cut at the canvas edge ("Likely Exa…"). Its note sat on the canvas, over the top row of
  points, under the line that counts the hidden points.
- **"Not followed" was the faintest thing on screen.** Its colour, `--n-unexplored` #9aa7b1, is 2.18:1 on
  the light paper, below the 3:1 that WCAG 1.4.11 asks of marks that carry meaning, though not-followed
  ends are often the largest share of a trace. Points out of the chosen route were drawn at 0.28 opacity,
  nearly invisible in the dark theme.
- **Captions were drawn down to 7 px** on screen before they were hidden.

## Decision

Display only: no trace, rule or report changes.

1. **The shell never scrolls as a whole.** `.app` clips what it holds (`overflow: hidden`, a containing
   block), and each scrolling panel is a containing block for what it holds (`.side-scroll`,
   `.side-details`, `.under-pane`: `position: relative`), so nothing inside one can stretch the page.
   A browser check turns the wheel over the header after choosing a lead and asks that the window has not
   moved and that the page is the window's height.
2. **The Graph opens on the whole main route.** The whole graph if its captions stay readable, as before;
   else the start and the main route at a readable size, as before; else, new, the whole main route,
   start to end, at a size where captions are still 10 px or more; and only when even that is too small,
   the end of the main route and the part before it, at a readable size, the answer at the canvas edge it
   ends at. The opening view's lead, the answer's (ADR-0080), is always on screen; the start may then be
   off it, and the note says so.
3. **One line above the graph, never over it.** What the opening view shows ("The end of the main route
   and the part before it, at a size to read. Show the whole graph") comes first in the same line that
   counts what the graph leaves out, above the canvas, closed for the board with its ×. The canvas works
   its opening view out again when the line comes or goes (it already did for every strip around it).
4. **Marks that carry meaning are 3:1 or more.** `--n-unexplored` is #73818d in the light theme (3.29:1 or
   more on the paper and every surface) and #6b7c8b in the dark one (3.19:1 or more); the report's
   colour follows the light theme. Points and lines out of the chosen route are drawn at half strength
   (`DIM_SHAPE_OPACITY`, 0.5; their labels keep 4.5:1, as before).
5. **Captions under 9 px on screen are hidden** rather than drawn as a blur (`MIN_CAPTION_PX`); every view
   the app works out keeps them at 10 px or more.

## Consequences

- A turn of the wheel anywhere scrolls the panel under it, or nothing.
- On a long trace the Graph opens with its answer on screen, though not always with its start; "Show the
  whole graph" is in the line above it.
- Not-followed points and dimmed points are easier to see; the colours still say nothing a word beside
  them does not.

## Addendum (2026-12-21): the Route table and the id field

- The Route table cut its last columns off at 1024 and 1280 px with nothing saying so. In a narrow panel its
  cells are set smaller and the time goes under the date; where columns are still out of sight, a line above
  the table says "More columns to the right: scroll the table sideways" and the table's right edge is marked
  (`useMoreRight` in `components/RouteView.tsx`).
- The trace forms' transaction id field is as wide as an id (64 characters) where the row has the room, and
  takes a row of its own where it has not, so the whole id can be read and checked.

## Addendum (2026-12-21): narrow and short windows

- From 901 to 1099 px wide the results panel starts folded to its bar, so the picture has the room. The bar says
  what is waiting; the person's own choice is kept and wins, and an error or a failed check still opens the panel
  (`sideIsHidden` in `lib/layout.ts`).
- In a window 560 px high or less (200% zoom on a laptop) the page scrolls: the banner, the header and the trace's
  line go up out of the way, and the board has a window's height of its own. Choosing a picture brings it into view.
  This is the one case where the shell scrolls with a wide window; stacked windows (900 px and less) did already.
- The graph's overview is not shown while the whole graph is in view, and never lies on a point.

## Addendum (2026-12-23): a large graph whole, one meaning for amber, the legend beside the graph

- **A large graph shown whole keeps its main routes.** Where the graph would draw more points than can be read
  (`READABLE_NODES`) at the slider's setting, the starts, the ways to the largest ends and every end with a warning are
  drawn one by one, and what leaves them is gathered where it leaves: one point saying how many it stands for, how much
  went into it and how many of them a label names ("+57 addresses"). It opens a step at a time. Every point is drawn or
  counted in exactly one of them (`lib/bundles.ts`, checked on the large demo traces). "Group small branches" off draws
  every point as before, and the view a trace opens on never has them.
- **Least sizes on screen.** Too far out for captions, the start, the main routes and the counts keep a size that can be
  seen, a main line stays as thick as its share says, and the rest is thin (`overview` in `lib/graph.ts`). Sizes
  change in steps while the view zooms, not at every turn of the wheel. Where things stand and what fits is always
  worked out at their own sizes (`atTrueSize`).
- **Amber is a caution and nothing else.** The main route is violet with a band along it, what is chosen has a heavy ring
  in the ink of the page, and an end not followed at an address a label names is rose with a name tag inside, in the
  graph, the overview, the bars, River, Route map, 3D and the reports. `lib/colours.test.ts` holds their contrast (3:1,
  4.5:1 as text), their distance from each other for a colour-blind eye, and the list of what may use amber. A person's
  own amber mark and the logo's dot stay. Earlier records that say "amber" for a route or a choice describe the old look.
- **The open legend is a strip under the graph** (since ADR-0203 it stands on an empty part of the graph, else over the results panel,
  and is a strip only where neither has room), never over anything drawn, with only the marks on the graph now; the graph fits the
  room that is left, as it does after "Fit" when the canvas changes size.
- **Names and amounts off the chosen route** are nearly as dark as the others (`DIM_TEXT_OPACITY`); only shapes and lines fade.
- **On the Route tab the results panel starts folded under 1440 px** (`FOLDED_ROUTE_WINDOW`), as it does everywhere under
  1100: beside it each cell of the table took two or three lines. The person's own choice wins.
