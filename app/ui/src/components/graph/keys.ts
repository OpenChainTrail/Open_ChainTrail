// The keys on the graph: arrows move along the money (right: where it went, left: where it came
// from, up/down: neighbours in the same column), Escape clears. Each move is announced.

import type { KeyboardEvent } from "react";
import type cytoscape from "cytoscape";
import type { Core } from "cytoscape";
import { isGroupId } from "../../lib/graph";
import { graphKey } from "../../lib/shortcuts";
import { MARK_WORDS } from "../../lib/workspace";
import { placeOf } from "./draw";
import { type GraphControls, type Shared, ZOOM_STEP } from "./shared";

/** The point an arrow key goes to: along the largest amount, or the nearest in the same column. */
function neighbour(g: Shared, cy: Core, key: string): cytoscape.NodeSingular | undefined {
  const selected = g.now.selected;
  const current = selected?.type === "node" ? cy.getElementById(selected.id) : cy.collection();
  if (current.empty() || !current.isNode()) {
    // From nothing chosen the walk begins where the money does, never at the far end of a route.
    const start = cy.nodes(".seed");
    return (start.nonempty() ? start : cy.nodes()).first() as cytoscape.NodeSingular;
  }
  const n = current as cytoscape.NodeSingular;
  const p = n.position();
  const byAmount = (edges: cytoscape.EdgeCollection, end: "source" | "target") => {
    let best: cytoscape.EdgeSingular | undefined;
    edges.forEach((x) => {
      if (!x.isLoop() && (!best || Number(x.data("amount") ?? 0) > Number(best.data("amount") ?? 0))) best = x;
    });
    return best ? (end === "source" ? best.source() : best.target()) : undefined;
  };
  if (key === "ArrowRight") return byAmount(n.outgoers("edge"), "target");
  // Not to the payer beside a one-point trace: it is no point of the trace.
  if (key === "ArrowLeft") return byAmount(n.incomers("edge").not(".payer"), "source");
  const up = key === "ArrowUp";
  let gap = Infinity;
  let next: cytoscape.NodeSingular | undefined;
  cy.nodes().forEach((m) => {
    const q = m.position();
    if (m.id() === n.id() || m.hasClass("payer") || Math.abs(q.x - p.x) >= 80 || (up ? q.y >= p.y : q.y <= p.y)) return;
    if (Math.abs(q.y - p.y) < gap) {
      gap = Math.abs(q.y - p.y);
      next = m;
    }
  });
  return next;
}

export function onGraphKey(g: Shared, controls: GraphControls | null, e: KeyboardEvent<HTMLDivElement>, say: (words: string) => void) {
  const cy = g.cy;
  if (!cy) return;
  const selected = g.now.selected;
  if (e.key === "Escape" && ((g.now.several?.length ?? 0) > 0 || g.now.choosing)) {
    g.now.onSeveralDone?.();
    say("No points are chosen together any more");
    return;
  }
  // Space takes the selected point among several, or out of them (ADR-0146).
  if (e.key === " " && selected?.type === "node" && g.now.onSeveral) {
    e.preventDefault();
    const n = cy.getElementById(selected.id);
    if (n.empty() || n.hasClass("payer") || n.hasClass("seed")) say("The start is always drawn");
    else {
      say(g.now.several?.includes(selected.id) ? "Taken out" : "Chosen together with the others");
      g.now.onSeveral([selected.id], false);
    }
    return;
  }
  if (e.key === "Escape") {
    g.now.onSelect(null);
    say("Selection cleared");
    return;
  }
  // Enter opens a selected group or run of addresses.
  if (e.key === "Enter" && selected?.type === "node" && isGroupId(selected.id) && g.now.onOpen) {
    e.preventDefault();
    g.now.onOpen(selected.id);
    say("Opened");
    return;
  }
  // F and R act only here, with the graph in focus, so typing elsewhere never sets them off.
  const letter = graphKey(e);
  if (letter === "frame") {
    e.preventDefault();
    // What is selected in the graph, or the place the selected lead ends at.
    const shown = selected?.id ?? g.now.focusId;
    if (shown && controls?.focus(shown)) say("The selection is in view");
    else {
      controls?.fit();
      say("The whole graph is in view");
    }
    return;
  }
  if (letter === "closer" || letter === "further") {
    e.preventDefault();
    controls?.zoom(letter === "closer" ? ZOOM_STEP : 1 / ZOOM_STEP);
    say(letter === "closer" ? "Closer" : "Further away");
    return;
  }
  // The menu key or Shift+F10: the selected point's menu (ADR-0073).
  if ((e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) && selected?.type === "node" && g.now.onMenu) {
    e.preventDefault();
    const at = placeOf(cy, selected.id);
    if (at) g.now.onMenu(selected.id, at);
    return;
  }
  if (letter === "relayout") {
    e.preventDefault();
    controls?.relayout();
    say("The graph is laid out again");
    return;
  }
  if (!["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"].includes(e.key)) return;
  e.preventDefault();
  const next = neighbour(g, cy, e.key);
  if (!next) {
    say(e.key === "ArrowRight" ? "No further step" : e.key === "ArrowLeft" ? "This is where the funds start" : "No more in this column");
    return;
  }
  g.now.onSelect({ type: "node", id: next.id() });
  // The graph stays where it is, as under a click: only a point out of the picture is brought in.
  controls?.reveal(next.id());
  const mark = g.now.marks?.[next.id()];
  say(String(next.data("said") ?? next.data("label") ?? next.id()).replace(/\n/g, ", ") + (mark ? `, marked ${MARK_WORDS[mark].toLowerCase()} by you` : ""));
}
