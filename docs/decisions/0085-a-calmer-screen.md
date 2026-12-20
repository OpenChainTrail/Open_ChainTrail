# 0085: A calmer screen

Status: Accepted (2026-12-20)

## Context

An outside test of the Standard level looked at the screens a first-time user sees and measured what
got in their way:

- **River.** Names were placed at fixed spots and cut to a fixed number of characters, so on a busy trace
  they printed over each other or ran off the edge. Bands crossed: on the large Bitcoin recording the
  weighted crossings were 903, on the Ethereum forward synthetic trace 165. With motion stopped (or the
  system's "reduce motion" on) the moving lights still sat on the bands as dots.
- **Export menu.** Twelve items in one list, the options of one item beside another's. A trace could be
  saved as PDF, Excel or JSON, but as HTML only inside a case report.
- **Glossary and Labels.** Every word's longer text and every pack's source note were open: 4,267 words on
  the Glossary page and 3,025 on the Labels page before anything was asked for.
- **1024 × 768 with a case open.** The board of a saved trace began 292 px down the window: the case chip
  repeated the breadcrumb, and the saved-trace and imported-trace notes were paragraphs.
- **Route table.** At 1440 px with the results panel open, the "How the amount is known" column was cut and
  the table scrolled sideways. At 360 px the folded trace form and the Story's "Route to" list widened the
  page.
- **Report graph.** Names print at a size that can be read even when the graph is scaled down, which the
  layout had not spaced for, so on a large trace they printed over each other. The short report's cover
  gave the start only as the heading gave it, shortened where the heading came from a case.
- **Small things.** The motion button had three wordings; Settings was marked as the current page twice;
  each documented case's card was a link whose name was a whole paragraph; the page behind the Help sheet
  lightened in the dark theme instead of dimming; the key setup opened on the start page scrolled under
  the top bar's edge; a full address in the details panel left its last character beside "Copy".

River and 3D stay at the Standard level (`levelViews`, ADR-0048): the fixes make them calmer, not fewer.

## Decision

1. **River (`lib/river.ts`, `components/RiverView.tsx`).**
   - Columns by longest path, so a move within one hop (a swap at the same address) has its own column.
   - Bands are ordered by a few rounds of relaxation toward the bands they join (`RIVER_RELAX_ROUNDS`),
     largest first; `riverCrossings` measures the result. Every recording tested now has no crossings.
   - Names are placed by `placeLabels`: each wants one of a few spots by its column, and is never put over
     another name, a bar or outside the picture; a name that has no room is shortened, then left with its
     share only. The share is always shown. Text is measured with the loaded fonts, with a halo of the
     ground colour.
   - With motion stopped the lights are not drawn at all, on River and on Route's map.
2. **Export menu (`components/TraceBoard.tsx`).** Four headed groups: Reports (short PDF, full PDF, HTML,
   Excel, with the page-one details and the 3D picture choice under them), Data (JSON, CSV), Evidence (the
   bundle and its two options) and Picture (PNG and the investigator's pictures). "Save report (HTML)"
   saves one trace's full report as one HTML file (`exportTraceHtml` in `lib/htmlExport.ts`, the same
   blocks as the PDF; the PDF's untagged-file note points to it).
3. **Short form first (ADR-0055).** A Glossary word shows its meaning; its longer text and "See also" open in
   place ("More about …"), already open for the word a link asked for or a search found inside. The Labels
   page keeps its credits and "Label an exchange from your own withdrawal" in view and folds the list of
   packs, with a "Find a source" filter. Nothing is removed.
4. **Less chrome at 1024 × 768.** The case chip is not shown on the case's own pages (the breadcrumb names
   it); the saved-trace note is one line ("Saved trace, not updated: … funds may have moved and labels may
   have changed since.") with how it was made in a fold; the imported-trace note is one line with its
   "Verify facts" button. The top bar and the trace form take less padding below 1280 px wide or 820 px
   high. Nothing is hidden.
5. **Narrow boards.** Below 1100 px of board width the Route table moves "How the amount is known" under the
   amount instead of cutting it. Nothing on the page is wider than a 360 px window: the view tabs scroll on
   their own, and the workspace's column can shrink.
6. **Report graph (`graphText` in `lib/reportGraph.ts`).** The words are placed in order (the start, the
   trace's ends, labelled points, the rest), each where it covers no point and no other word; a point with
   no room keeps its first line or none, an amount with no room is left out, and the caption says how many
   points lost words ("every point is in the tables"). Words sit on the paper's colour. The short report
   prints the start in full under its cover, as the full report's "What was traced" does.
7. **Small things.** One wording, "Start motion" / "Stop motion", in every view; only the gear is marked on
   Settings, as a whole ring; a case card's name is "Run trace: <case>" with its sentences as description;
   a sheet dims the page in both themes (`--scrim`); the key setup scrolls in clear of the top bar; a full
   address in the details panel wraps in its own column with "Copy" beside its first line.

## Consequences

- Measured after the change: weighted River crossings are 0 on every recording (903 and 165 before); the
  Glossary shows 2,455 words and the Labels page 399 before anything is opened; the board of a saved trace
  at 1024 × 768 begins about 200 px down; the Route table fits beside the results panel at 1440 px.
- A River name can be shortened or left out on a crowded picture; its share is always there, and the
  details and the Route tab give the full name.
- On a large report graph some smaller points' words are left out of the picture and the caption says so;
  the tables keep every point.
- The checks: unit tests for crossings, label placement and the graph's words; browser checks for the River
  names, no lights at rest, the Route table's width, the 360 px page, the Export groups and the HTML report,
  the 1024 × 768 board, the folded Glossary and Labels pages, the card names, Settings marked once and the
  key setup's place.
