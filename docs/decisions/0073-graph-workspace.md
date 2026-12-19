# 0073: A workspace on the graph and the 3D view

**Status:** Accepted (2026-12-19: the owner asked for the graph, in 2D and 3D, to be interactive,
"opening closing expanding highlighting etc.… as they wish", and chose the order: this stage and
"Follow from here" first, then snips into the report, then a first-person view; the plan they read
is the "Graph workspace" plan of 2026-12-19).

## Context
The Graph tab let a person choose a lead, open or close a small-branch group, drag points and
search; the 3D view let them choose a point and fly to the main routes. Neither let them shape
what they look at: hide a branch they have finished with, look at the routes through one point
only, keep a route lit while choosing others, or put a note of their own on a point. Commercial
tools have a menu on every point for this (open, collapse, focus, highlight, colour); the
investigator reviewers of reviews 4 and 5 worked around its absence with the "Hide flows under"
slider, which hides by size, not by choice.

What a person does to the picture must never read as something the trace found. ADR-0043 and
ADR-0054 already hold the 3D view to "display only"; this record holds the workspace to the same.

## Decision
1. **One menu on every point, in both views** (`lib/pointMenu.ts`, `components/PointMenu.tsx`).
   A right-click on a point, a long press on a touch screen, or the Menu key or Shift+F10 on the
   chosen one, opens "What to do with {name}". A right-click or a long press does not choose the
   point: choosing a lead moves the view to its
   route, and the menu must open where the person pointed. Its groups, in this order:
   - the view: "Highlight its route", "Show only its routes", "Hide what follows it" (not for the
     start, nor a point nothing follows), and their undoing; on the graph "Pin it here" and
     "Close its group" (a point shown out of an opened group); in 3D "Fly to it";
   - the person's mark: "Mark red", "amber", "green", "blue", "Remove the mark"; with a case open,
     "Add a note…" or "Edit your note…", the case's own note on that address or transaction
     (shown on the card as "Your note", printed in a case report as the person's words);
   - work: the next trace from it (the link the point's details offer), "Add to a finding…"
     with a case open, "Open address", "Copy the address" or "Copy the transaction id".
   A group of small branches has one item, "Open the group". The menu is a menu to a screen
   reader (menu items, the marks as radio items), opens on its first item, walks with the arrow
   keys, Home and End, and closes on Escape, Tab or a press outside, giving focus back.
2. **What the person hides** (`lib/workspace.ts`, `leftOut`). "Hide what follows it" hides every
   point reached only through that point, in the trace's own direction (forward: what it paid
   on; backward: where its funds came from). The point stays, captioned "+{amount} hidden by
   you" (the amount that moved on from it). "Show only its routes" keeps the routes from the
   start through that point and hides the rest. The start is never hidden, nor the chosen lead's route or the points a search found. The
   view note says "{n} hidden by you" beside what the slider hides, and the workspace bar above
   the view counts the hidden branches. Hiding never changes a lead, an amount, the accounting,
   the Story, the Route table or a report: they keep every point.
3. **A highlighted route.** "Highlight its route" lights the routes from the start to that point
   in the graph and in 3D, in place of the chosen lead's route, until it is stopped or a lead is
   chosen.
4. **Marks are the person's own notes, never labels.** Four colours, each with its word, shown as
   a ring on the graph and a halo in 3D, and in words: "Marked red by you" on the point's card
   and in 3D's floating name (which a marked point always has), "marked red by you" in the name
   the graph speaks. A mark states nothing about who holds the address; it is not in a report, an
   export, the evidence bundle or the graph's PNG (the mark rings are taken off before the picture
   is made). Labels and findings stay where they are.
5. **Kept with the view.** Hidden branches, "only", the lit route and the marks are part of the
   board's view state: kept in the browser history and, in a case, with the trace's saved view
   (at most 500 points each; ids the trace does not hold are dropped when read). "Show everything"
   clears what is hidden and lit and keeps the marks. A pin (a dragged point, or "Pin it here")
   keeps the point where it stands while points are opened or hidden, until "Lay out again", and
   is kept with the view too (its place on the graph, at most 500). The 3D view has no pins: its
   places are the Deep Orbit layout's (ADR-0054), where a ring is a hop.
6. **Undo and redo.** Every change to the workspace or to the opened groups is a step: "Undo" and
   "Redo" in the workspace bar, Ctrl+Z (⌘Z), Ctrl+Shift+Z or Ctrl+Y on the board outside a text
   field, the last 100 steps, each said in words ("Undone: hide what follows a point"). A drag is
   not a step.
7. **One search for both views.** The graph's Find is in 3D's bar too, and flies to what it finds.
   It takes an address, a transaction id, a label or an amount: "16.9" finds the points that
   received or sent an amount of the traced asset beginning with it (16.9 or 16.95, never 116.9),
   one to the last digit first; an amount is matched by its value, not as text in a caption.

## Not in this stage
- "Follow from here": a new trace from a point, joined to this one on the same board, needs its
  own record (ADR-0074), because a joined trace is a second trace's result shown on the first.
- Snips: pictures of the view with a caption, ordered into a report (ADR-0075).
- A first-person view in 3D (ADR-0076).

## Consequences
- Display only: no rule of TRACING.md, no lead, amount, label or claim changes; the reports and
  exports are as before (the graph's PNG without the marks).
- `lib/shortcuts.ts` lists the menu key and undo; the browser checks (`e2e/workspace.e2e.mjs`)
  open the menu in both views, hide and undo, mark, pin, highlight and keep the workspace across a
  reload.
- A view state with a workspace is larger; 500 ids each keep it far under the case file's limit
  for a saved view.
