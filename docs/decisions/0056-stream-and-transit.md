# 0056: The River as a Stream, and a transit map on the Route tab

**Status:** Proposed (2026-12-17)

## Context
The owner found the River tab (ADR-0041 point 7) "bland and confusing", in the same words as the
first 3D scenes that Deep Orbit replaced (ADR-0054), and asked for livelier, clearer pictures in
Deep Orbit's look. Three concepts were tried on recorded traces in a prototype that also works on
a phone: Stream (the river with moving bits), Prism (a full-width row per step) and Transit (a
metro map of the routes). The owner chose Stream for the River tab and Transit for the Route tab.

Both are layouts of the graph the board already has. As with Deep Orbit, a picture that moves and
glows is where a tool most easily says more than it knows, so this record says what each picture
may state.

## Decision
1. **The River is drawn as the Stream.** The layout is unchanged (`riverLayout` in `lib/river.ts`:
   a column per step, a band as wide as its share, the grouping of small points and of ends beyond
   the largest ten, lines back to an earlier step counted). It is drawn on the night panel
   (`.night` in `styles.css`: Deep Orbit's sky and kind colours, in both themes; since ADR-0065 in the dark theme only), bands shaded
   from the kind of their source to the kind of their target, the chosen lead's way in amber.
2. **Bits.** Small lights ride every band the way the money moved, more of them on a band that
   carried a larger share (`riverBitCount`, by the square root of the share, one to
   `RIVER_BITS_MOST`). They are drawn on a canvas over the picture (`components/FlowBits.tsx`),
   hidden from assistive technology and never a target of the pointer. Their speed is the same
   everywhere. **The lights, their speed and the glow state nothing**: not time, pace, risk or
   confidence, and the fold under the strip says so. "Stop motion" holds them still; with "reduce
   motion" set they start still.
3. **The answer first.** Above the river a strip shows where the traced amount ended, largest
   first, and names the three largest ends with their shares (`riverEnds`). The shares are the
   leads' own amounts, gathered by the point they end at, so the strip says what the report says;
   an end named by a label and one named "Likely …" are different points and stay apart. A name
   in the strip chooses its lead. Fees and small branches are the unnamed rest of the strip.
4. **Little text (ADR-0055).** The intro line, the colour legend and the notes under the river are
   gone from the screen. Ends are named on the picture with their share; in the strip and on the map a
   kind is told by its small picture (`lib/glyphs.ts`) as well as its colour. "How to read this" is a fold holding the
   direction, what a width means, the notes about grouped points and lines not drawn, and that
   widths after mixing or a swap are shares by the allocation rule, not the same coins.
5. **An end on the way** (a lead at a point the money also passed) is named with what ended
   there, not with what passed.
6. **Narrow panes.** Under `RIVER_VERTICAL_BELOW` pixels the river runs from top to bottom; only
   the first and last rows are named, and every point keeps its description for hover and
   assistive technology.
7. **A transit map on the Route tab.** Above the table the tab draws one line for each of the
   `TRANSIT_MAX_LINES` largest ends, between the start of the trace and the end, thicker when it
   carried more, in the colour of the end's kind (`lib/transit.ts`, `components/TransitMap.tsx`).
   Lines that share a stretch run side by side; a station is a point of the trace. The end of a
   line is a button that chooses its lead: its line is lit, the others dimmed, and the table
   under the map is that route. The leads not drawn are counted beside the title.
8. **What a line is.** A line follows the lead's own way back to the start (`leadPath`), a step
   nearer the start each time, and where that way splits it takes the transfer that carried most.
   It is one track through a route that can have several: the fold says so, and the table and the
   Graph show every transfer. A line's width is the share that ended at its end, not what each
   stretch carried. Every stretch is a transfer of the trace in the direction the money moved (a
   test holds this on every recorded trace).
9. **Unchanged:** the Route table and its words, the shared selection, the River's and Route's
   places among the tabs, and exports (neither picture is in a report).

10. **A fault found on the way.** `riverLayout` turned the lines of a backward trace round, though
    the model already gives them the way the money moved, so a backward river had points and no
    bands. Fixed here, with a test that a backward river's bands reach the start.

## Not in this decision
- Prism, the third concept: not adopted.
- "Follow the money" on these two tabs: the Story and the 3D scene have it.
- The Graph tab's look.

## Consequences
- `RiverView.tsx` is rewritten on the same layout; its classes for bands and ends are kept, so the
  browser checks of the river still hold, with new ones for the strip, the fold, the bits and the
  map (`e2e/story.e2e.mjs`).
- The night palette is written twice in `styles.css` (`.scene` and `.night`); one should take the
  other's when either changes.
- The bits redraw each frame: a few hundred small circles at most (`RIVER_BITS_MOST` per band).
