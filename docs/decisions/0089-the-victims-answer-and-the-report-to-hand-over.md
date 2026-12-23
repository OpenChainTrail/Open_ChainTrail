# 0089: The victim's answer in their own money, and the one report to hand over

Status: Accepted (2026-12-20)

## Context

An outside review watched a person who had been scammed use the app, and a designer checked the screens.
What they found, in short:

- The Story's answer was in shares: "87.60% reached services: 84.26% at ones no label names …". The person
  read it three times and still asked what had happened to their 2,000 USDT.
- The Story opened with four paragraphs, and the results panel beside it repeated the leads in full.
- The Export menu had eight save buttons, two of them PDFs, and nothing said which one to hand over.
- A Tron transaction id pasted under the Trace page's default chain, Bitcoin, gave "Not found on the
  blockchain (check for a typo)". The id was right; the chain was wrong.
- The start page said nothing to a person who had just been scammed about where a transaction id is.
- "Label an exchange from your own withdrawal" (ADR-0050, ADR-0086) sat in a fold of "What you can do now".
- Five tabs at the Standard level, two of them pictures (River and 3D), were more than a first visit needs.
- The graph's captions shrank to 7 to 9 px when the whole graph was shown. Cytoscape's own
  "min-zoomed-font-size" goes by texture levels in powers of two, so ADR-0082's 9 px floor still drew captions
  down to half their size.
- At 1024 and 1280 px the Route tab's amount column was cut off beside the results panel.
- Contrast: the Story's "Route to" list in the dark theme was 2.05:1 (the browser drew the page's light text on
  a white box); the grey zeros of an amount inside a dark button 2.74:1 (2.02:1 dark); placeholders used the
  browser's own grey.
- Reports: a case report gave a page to its notes alone; the appendix listed every label pack's digest, more
  than a hundred rows that bore on nothing in the trace; a trace's Excel workbook printed on 23 pages (24 for a
  case), its tables cut across them.

## Decision

1. **The answer in the person's money** (`lib/storyMoney.ts`). Where a trace starts from the person's own
   payment (forward, the whole payment, not taken on from another trace: no share, no mixing, no trail it
   continues, no look past a service, `fromOwnPayment`), the Story's headline is the largest end in the
   payment's own asset: "About 1,685 of your 2,000 USDT reached addresses labelled or detected as exchanges."
   Then one sentence: "That is 84.26% of your payment; 250 USDT (12.50%) … and 65 USDT (3.25%) …".
   - Nothing new is worked out: each amount is a bar's seed equivalent (ADR-0064's bars, in their order), or,
     for services some named and some not, a part of that bar, used first only where no other bar is larger.
     Amounts are said as "about", four significant digits, whole units from 1,000 (integer maths only).
   - The words keep what is certain apart from what is not: "labelled or detected as exchanges", "wallets that
     behave like a service … no label names them", "a label calls it “X” (possibly, to be confirmed)", "stopped
     at an address labelled “X” (not followed further)". Where amounts are shares, a chip beside the line says
     "Amounts are shares" and opens its sentence (`sharesNote`); under the Poison rule every amount is said
     "up to" and the chip says "Amounts are upper bounds".
   - "Your" only at the Standard level and never for a documented case the start page offers (`lib/documented.ts`,
     a test keeps the list equal to the start page's cards): there it is "the 75 BTC paid".
   - A backward trace and a trace past a service keep the answer in shares. The full answer in shares stays in
     the fold "More about this answer". Reports keep their answer as it was (their wording is the reports' own
     decision, ADR-0047 and ADR-0064).
2. **The Story opens on one headline and one sentence.** The rest is in folds: the full answer, the start's
   label and sanctions listings ("More about this answer"), what a busy start means (`BusyStart`). At an end no
   label names, the end's own buttons offer "Name the exchange from your own withdrawal" beside the next step.
   Beside the Story, at the Standard level, the results panel shows the actions (Save to case, Report to
   hand over, Verify facts), the check's progress and result, one line with the traced amount, and the leads in a
   fold ("The 4 leads, one by one"); the other tabs and the Advanced level show the panel as before.
3. **"Report to hand over (PDF)"** (`lib/handoverReport.ts`, `components/board/handover.tsx`), first in the
   results panel, where "Save report (PDF)" was, and first in the Export menu under "To hand over", with
   "Details for page one". One press runs "Verify facts" through `lib/tasks.ts` (listed at the bottom of every
   page, it goes on when the page is left, and joins a check already running for the trace), and when the
   check ends saves the short report (ADR-0061) with the check's result printed. The line under the actions
   shows the check's progress, "Save it now, without the check" (that copy says its facts were not checked;
   the checked one follows) and "Do not save it when the check ends". Where the facts are checked already it
   saves at once; where the trace kept no record of its facts it saves at once and says why it is unchecked.
   The check is given to the store as `ReportCheck` (`done`, `start`): a quicker check of the facts the answer
   rests on can take its place without changing the store.
4. **The Export menu says which one to hand over.** Its groups: To hand over, Full reports ("Save full
   report (PDF)", HTML, Excel, the 3D picture choice), Data, Evidence, Picture. "Save short report (PDF)" is
   gone: the handover report is that report, its facts checked.
5. **"Not found" offers the other chains** (`lib/otherChains.ts`, `components/OtherChains.tsx`). Under a not-found
   on a trace page, where the id's shape fits other chains (64 hex digits: Bitcoin and Tron; 0x and 64: Ethereum
   and its rollups), one button, "Look it up on Tron", asks each in turn and opens the transaction page of the
   one that has it. It is a button, never automatic: the line under it names the hosts each lookup tells, from
   `lib/privacy.ts`, with a link to "Who sees your lookups". No new host.
6. **"Were you scammed? Start here"** on the start page (`components/ScamStart.tsx`): three steps (find the
   transaction id in the wallet's history or the exchange's withdrawals; paste it and press Look it up; press
   "Report to hand over" and give the file with your own records), and a fold with two made-up drawings of
   where the id is and what it looks like.
7. **Tabs at the Standard level: Story, Graph and Route, then River and 3D under "More views"** on the same row
   (`STANDARD_MORE_VIEWS`, `moreViews` in `lib/boardView.ts`; `components/board/Tabs.tsx`). They stay tabs in the
   one tab list (arrow keys, Home and End as before), quieter, after a label that each describes. The owner
   values both pictures, so they stay one click away at the Standard level and are not moved to Advanced; the
   label tells a first visit which three tabs carry the answer. Advanced shows all six tabs as before. The docs'
   lists are written by `tools/check_architecture.py --write` (`<!-- tabs:standard-more -->`).
8. **Graph captions are never drawn under 11 px** (amends ADR-0082 point 5). The canvas hides captions and
   amounts itself, by the zoom (`captionsShown` in `lib/graph.ts`: the stylesheet without them while the zoom
   would draw them under 11 px; they keep their room, so views and layout are unchanged). Amounts are drawn at
   13 graph units, as captions are. Every view the app works out keeps them at 11 to 14 px: ADR-0082's whole
   main route at 10 px is dropped (a route that long opens from its end). Where the person shows the whole of a
   large graph, the line above it says "At this size names and amounts are not drawn: point at one to read it,
   or zoom in", and the caption of the point or amount under the pointer, else of the selected point (the
   keyboard's way), is shown over the graph at the page's text size. A picture of the graph (PNG, a snip) has
   every caption, whatever the zoom.
9. **The Route table shows the amount second**, after the hop, so a board narrower than the table still shows
   it; below 1100 px the date goes over the time, and the table fits beside the results panel at 1280 px.
10. **Contrast.** Every list box takes the app's colours (`select`: surface, ink, the field border); every
    placeholder the muted text's colour; the zeros and unit of an amount inside a dark button take the button's
    text at 78% (9.4:1 light, 6.6:1 dark).
11. **Slimmer reports.** (a) A PDF page break never leaves a page less than a third full: the next part goes
    on below a rule (`NEAR_EMPTY` in `lib/pdf.ts`), unless a figure waits for its page. (b) The appendix of
    label packs lists only the packs whose labels the trace shows (`usedPacks`: the labels it met, its ends', its
    start's); the others are counted, and every pack's id and full digest stays in the trace's JSON export, its
    evidence bundle and under the label data digest. (c) Every Excel sheet prints fitted to the page width,
    landscape where wider than an upright page, the header row (and, on a sheet too wide for one page, the
    first column) on every page, a page per 200 characters of width at most, each page numbered
    (`printsLandscape`, `pagesWide`, `printTitles` in `lib/xlsx.ts`).

## Consequences

- The person reads what happened to their money in their money, and the words still say what is a label, an
  inference or a share. The full answer in shares is one click away; reports are unchanged in their answer.
- The report to hand over is one button, and its facts are checked before it is saved unless the person
  chooses not to wait.
- A Tron id under Bitcoin finds its chain in one press, and the person is told who is asked first.
- River and 3D are one click away at the Standard level, as before, under a label.
- On a large graph shown whole, no caption is drawn too small to read; names are read one at a time.
- Printed workbooks: 23 pages for a trace's (24 for a case's) became 11 for each; the data sheets of up to 28
  columns print a page across per 200 characters, the first column on each, rather than at a size no one can
  read (fitted to one page across, they printed on 5 pages, too small to read).

## Addendum (2026-12-21): the route the report draws, its first page, and links

- **The main route is one path, in order.** The reports' "main route" used to print the first rows of the
  route's table, which mixed several paths, and then "N more transfers on this route: see the transfer table",
  a table the short report does not have. It now draws the largest single path of the lead (`routeWays`' first
  way, as the Story tells it), each step following the one before (`waySteps`, `routeSteps` in
  `lib/reportParts.ts`). A path longer than the picture holds (`ROUTE_STEPS`, 24) keeps its first and last
  steps and says in the gap how many steps are left out and where they are. One note says that this is the
  largest single path, how many other paths and transfers the traced funds also took, and where they are:
  "in the full report" in the short report, "in the transfer table" in the full one, the workbook's Transfers
  sheet where the table is cut. Where two pages cannot hold even one step drawn, the short report says the
  route in one sentence. Nothing is stated that the route table does not state.
- **Page one's details are asked once.** The first press of "Report to hand over" on a trace opens "Details
  for page one" before the report is made, with "Skip: make the report without them" beside "Keep these and
  make the report" (`asksAboutFirst` in `lib/reportAbout.ts`, `components/board/handover.tsx`). It is asked once
  for a trace; the Export menu's sheet stays the place to change them. Details given before the trace is saved
  are carried into the case it is saved to, unless that case already has its own (`carryAbout`).
- **A link asks before it traces.** A trace page opened by a link, a bookmark or the address bar, with nothing
  the person pressed in this window, shows the form filled in and one "Trace" button and sends nothing until it
  is pressed, also when the result is still in memory under another form of the link; a press inside the app
  traces at once as before (`lib/linkIntent.ts`, `asksBeforeRetrace` in `lib/formFold.ts`). The program keeps
  the last 16 finished traces, as many as it keeps facts for, and among them a trace whose facts were checked
  is the last to be dropped (`recent.rs`, `evidence.rs`).

## Addendum (2026-12-21): the pictures read whole, the Story has the room

- **A graph of up to 25 points opens whole with its names.** The layout closes its rows, then its columns, only as
  far as the whole graph then fits a 1440 px window's canvas with captions at 11 px or more (`layoutToFit` in
  `lib/graphFit.ts`). The spacing depends on the graph alone, never on the window. Where the view is still too small,
  the captions that matter most (the start, the main route, the largest ends, the point chosen) stand over the graph
  at a readable size, clear of each other; any other is read by pointing at it, and the line above says so. This
  replaces "no caption is drawn" above. One layout engine is used for every size (`cytoscape-dagre` is gone).
- **The Story has the board's width at the Standard level.** The results panel is a slim bar under it with Save to
  case, the report, Verify facts, the start and the leads in a fold. A wide window shows the answer on the left and
  the route to its end on the right. The Advanced level keeps the panel beside the Story.
- **One fold under the answer.** Everything the answer leaves out is in "More about this answer". A mark that opens
  nothing is flat; what opens has the link colour and an arrow.
- **At a service's own address the request comes first.** The main button copies the details for the exchange or the
  service (the Story) or goes to the records request (a point's details). Tracing on through the service and
  "Follow from here" stay, as quiet buttons. Past a service nothing changes: no request is offered there (ADR-0077).
- **The buttons of Route, River and 3D** are the app's own small button. In the light theme the 3D view's lines are
  two pixels wide and nothing on screen is fainter than 3:1; a report's 3D picture is unchanged.

## Addendum (2026-12-22): one press, one file
1. **Report to hand over** saves one file per press. It was one after the quick check and a second, under the same
   name, after the full check.
2. Where the check would take more than three minutes (`ASK_OVER` in `lib/handoverReport.ts`) the button asks first:
   check now, or save without the check. Nothing long starts from a press that asked for a file.
3. The file's name says how far its facts were checked (`checkInName` in `lib/pdfExport.ts`), so two files made at
   different times are never one name with two contents.
4. A trace that could not read a too busy wallet is a finished result: it is kept, opened again and reported, with
   its limit said once.

## Addendum (2026-12-22): the graph as a place to work, one thing at a time at Advanced

- **No caption under 12 px at "Fit"** (it was 11). Where a small graph has no room, its lines say less, never in
  smaller letters. First the amounts of sloping lines move in beside the captions, as close as they stay clear of them
  (`amountsClear` in `lib/graphFit.ts`); then the number of transfers goes under the amount; last an amount that one of
  the line's two points already says is left out (`leanEdge` in `lib/graph.ts`, `layOut` in
  `components/GraphCanvas.tsx`). The number of transfers is never left out: seven payments do not read as one. Pointing
  at a line shows all of it on one line. Where the view is too small for the graph's own captions, the names over it go
  first to the chosen point and the start, then to the points a label names, a warning before the rest
  (`namedPoints`), and a name makes room for another where it has a second place (`placeCaptions`). What every demo
  trace prints at 1440, 1280 and 1024 px has fixed floors in `e2e/drawn.e2e.mjs`. A
  graph of up to 12 points is drawn at up to 16 px and moved apart to use the canvas (`maxFitZoom`, `spread` in
  `lib/graphFit.ts`). The start's caption says its address once.
- **A point carries its first actions.** The point chosen or pointed at has a small bar beside it (Follow or Trace,
  Hide, Mark, Address, More), made from the point's own menu (`pointBar` in `lib/pointMenu.ts`,
  `components/PointBar.tsx`), so the two never disagree. It stands clear of the point and its name, goes with it, comes
  with a tap, and is one stop of the Tab key after the graph. A point that can be followed further carries a "+"; an
  end of the same kind whose history is past the trace's limit a hollow mark with a stroke, the reason on it and in the
  bar ("Too busy"). "Mark" opens the colours alone.
- **At Advanced the results panel shows one thing at a time, in one scrolling area:** the list, or in its place the
  details of what was chosen, with "Back to results" over them; the raw data opens at its full height. A trace opens on
  the list. The Standard level keeps its two parts.
- **A trace of three points or fewer, or of one step, says on the River and 3D tabs that they add nothing**, with "Draw
  it anyway" (`smallForPictures` in `lib/river.ts`). At Advanced the picture is drawn at once, under that line.
- **Ends with the same name keep their short address** on the Route map, the River and the Timeline (`lineName` in
  `lib/names.ts`).

## Addendum (2026-12-22): names tied to their points, and a step undone

- **A name with no room by its point stands further off, tied to it by a thin line** (`placeCaptions` in
  `lib/graphFit.ts`). The chosen point, the start, the answer's own end, a labelled point and the main route
  (`CaptionItem.key`) get this place at once, before lesser names take the room; then up to 12 others, near by only. No
  such line crosses another name or line, or another point large enough to be told apart. The answer's own end comes
  right after the start.
- **A step undone finds every point where it was** (`stood` in `components/GraphCanvas.tsx`): "Undo" or "Show
  everything" after "Show only its routes" gives the same picture again. Points placed beside others keep the length a
  comb of lines needs, else the graph is laid out anew.
- **No name or amount goes under a "+" or "too busy" mark** (`markBoxes` in `components/PointBar.tsx`), the open legend
  is over the marks, and a graph that opens at the end of its route shows the start whole or not at all.
- **A point that holds a quarter of the money or more is named with its amount** before the many small ends, a group of
  small branches too (`LARGE` in `components/GraphCanvas.tsx`); it rather stands further off than without its amount.
  An address the money only passed through comes after an end of the same kind, and a smaller one after every end.
- **The bar of a point only pointed at closes when other points are drawn**; a chosen point keeps its bar.

## Addendum (2026-12-23): the way on, and a headline that names the exchange

- **Where 10% or more of the money stopped at the trace's own limit** (steps, or how much it reads), the Story has one
  button that traces the same start again with a higher limit (`goOn` in `lib/goOn.ts`): one result, one accounting,
  what was read before taken from the cache. A stop at a labelled address and a part past a payout chain do not count.
  The demo holds recordings, so there the button says it is not in the demo.
- **The headline names the exchange** where every end in it is at one (`oneExchange` in `lib/story.ts`), "labelled" and
  "likely … (inferred)" kept apart. It prints no cut-off address: the addresses are in the box and the route under it.
- "Almost all of" is said from 99.9%, where two amounts side by side read as money missing.
- **A label read from the case's own document is said to be that document's word**, not a second source
  (`sameDocumentNote` in `lib/documented.ts`: a court label at the end and another court label of the trace name the
  same document).

## Addendum (2026-12-23): fewer questions, and the workbook's look
- The name and the reference kept for a trace in a case are offered in the form for the next one. The own address and
  what happened never are: they belong to one payment.
- While that form is open, the place of the check's progress says that it waits for the answer.
- The Excel report sheet has the PDF's look (`LOOKS` in `lib/xlsx.ts`, colours from `lib/reportStyle.ts`).
