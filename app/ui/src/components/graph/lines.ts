// Lines bent round the points and amounts they would cross.

import type { Core, EdgeSingular, Position } from "cytoscape";
import { MIN_READABLE_ZOOM, PAD, REFERENCE_CANVAS, STEEP_LABEL_RAD, type Tilted, amountOn, tiltedMeet, untilted } from "../../lib/graphFit";
import { atTrueSize } from "./draw";
import { combFits } from "./arrange";
import { isSmall } from "./view";

/** How far past the points and captions of a small graph a curved line may reach: less than the
 * room the view keeps around the graph (`PAD`) at the smallest readable size. */
const CURVE_REACH = 14;

/**
 * Edges that would cross another node or label, or whose amount would land on another
 * amount, are bent: try curves of growing depth on either side and keep the first that is
 * clear. Larger flows are placed first, so they stay straight. Fans (combs) and loops keep
 * their own shape; their amounts count as already placed.
 */
export function routeAroundNodes(cy: Core) {
  return atTrueSize(cy, () => routeAroundNodesNow(cy));
}
function routeAroundNodesNow(cy: Core) {
  type Box = { x1: number; y1: number; x2: number; y2: number };
  const grow = (b: Box, d: number): Box => ({ x1: b.x1 - d, y1: b.y1 - d, x2: b.x2 + d, y2: b.y2 + d });
  const inside = (p: Position, b: Box) => p.x > b.x1 && p.x < b.x2 && p.y > b.y1 && p.y < b.y2;
  const overlaps = (a: Box, b: Box) => a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2;

  // Spatial grid: each check looks only at boxes near it (large graphs froze for seconds).
  const CELL = 160;
  class Grid<T> {
    private cells = new Map<string, { box: Box; item: T }[]>();
    add(box: Box, item: T) {
      for (let x = Math.floor(box.x1 / CELL); x <= Math.floor(box.x2 / CELL); x++)
        for (let y = Math.floor(box.y1 / CELL); y <= Math.floor(box.y2 / CELL); y++) {
          const k = `${x},${y}`;
          (this.cells.get(k) ?? this.cells.set(k, []).get(k)!).push({ box, item });
        }
    }
    at(p: Position) {
      return this.cells.get(`${Math.floor(p.x / CELL)},${Math.floor(p.y / CELL)}`) ?? [];
    }
    within(box: Box) {
      const out: { box: Box; item: T }[] = [];
      for (let x = Math.floor(box.x1 / CELL); x <= Math.floor(box.x2 / CELL); x++)
        for (let y = Math.floor(box.y1 / CELL); y <= Math.floor(box.y2 / CELL); y++)
          for (const e of this.cells.get(`${x},${y}`) ?? []) if (overlaps(e.box, box)) out.push(e);
      return out;
    }
  }
  const bodies = new Grid<string>();
  const labels = new Map<string, Box>();
  cy.nodes().forEach((n) => {
    bodies.add(grow(n.boundingBox({ includeLabels: true, includeOverlays: false }), 8), n.id());
    labels.set(n.id(), grow(n.boundingBox({ includeNodes: false, includeLabels: true, includeOverlays: false }), 4));
  });
  const placed = new Grid<Tilted>();

  /** Where the edge's amount would be drawn (rotated with the line, lifted above it). */
  const labelBox = (e: EdgeSingular, ctrl: Position | null): Tilted | null => {
    const label = String(e.data("label") ?? "");
    if (!label || !e.style("label")) return null;
    const s = e.source().position();
    const t = e.target().position();
    const mid = ctrl ? { x: (s.x + 2 * ctrl.x + t.x) / 4, y: (s.y + 2 * ctrl.y + t.y) / 4 } : undefined;
    return amountOn(label, Number(e.data("labelDy") ?? -8), s, t, mid);
  };
  /** The upright box round it, for the grid. */
  const round = (l: Tilted): Box => {
    const hw = l.hw * Math.abs(Math.cos(l.a)) + l.hh * Math.abs(Math.sin(l.a));
    const hh = l.hw * Math.abs(Math.sin(l.a)) + l.hh * Math.abs(Math.cos(l.a));
    return { x1: l.x - hw, x2: l.x + hw, y1: l.y - hh, y2: l.y + hh };
  };

  /** How badly a route collides: the amount over a node or another amount counts most, then
   * each point of the line inside a node or label. Stops counting at `limit`. */
  const cost = (e: EdgeSingular, ctrl: Position | null, limit = Infinity) => {
    const s = e.source().position();
    const t = e.target().position();
    const own = [e.source().id(), e.target().id()];
    const ownLabels = own.map((id) => labels.get(id)!).filter(Boolean);
    const lb = labelBox(e, ctrl);
    let c = 0;
    if (lb) {
      // Beside another point's caption is no collision: the room kept around it is for lines.
      const near = round(lb);
      c += 20 * bodies.within(near).filter((b) => !own.includes(b.item) && tiltedMeet(lb, untilted(grow(b.box, -6)))).length;
      c += 20 * placed.within(near).filter((b) => tiltedMeet(lb, b.item)).length;
      // Nor on the labels of its own two nodes (a short line from a labelled start node).
      c += 20 * ownLabels.filter((b) => tiltedMeet(lb, untilted(grow(b, -2)))).length;
    }
    for (let k = 3; k <= 57 && c < limit; k++) {
      const u = k / 60;
      const p = ctrl
        ? {
            x: (1 - u) * (1 - u) * s.x + 2 * (1 - u) * u * ctrl.x + u * u * t.x,
            y: (1 - u) * (1 - u) * s.y + 2 * (1 - u) * u * ctrl.y + u * u * t.y,
          }
        : { x: s.x + (t.x - s.x) * u, y: s.y + (t.y - s.y) * u };
      // An edge may touch its own nodes, but not run through their labels.
      if (ownLabels.some((b) => inside(p, b))) c += 1;
      if (bodies.at(p).some((b) => !own.includes(b.item) && inside(p, b.box))) c += 1;
      // Nor through an amount that has its place.
      if (placed.at(p).some((b) => tiltedMeet(b.item, { ...p, hw: 0, hh: 0, a: 0 }))) c += 1;
    }
    return c;
  };

  // What a curve may reach: the points and their captions, and around them the room that is left
  // on the canvas a small graph is laid out for (lib/graphFit.ts), so that the whole drawing still
  // opens at a readable size. A larger graph is not held to it: it does not open whole anyway.
  const nb = cy.nodes().boundingBox({ includeLabels: true, includeOverlays: false });
  const roomX = Math.max(0, (REFERENCE_CANVAS.width - PAD.left - PAD.right) / MIN_READABLE_ZOOM - nb.w) / 2;
  const roomY = Math.max(0, (REFERENCE_CANVAS.height - PAD.top - PAD.bottom) / MIN_READABLE_ZOOM - nb.h) / 2;
  const frame = isSmall(cy)
    ? { x1: nb.x1 - roomX - CURVE_REACH, x2: nb.x2 + roomX + CURVE_REACH, y1: nb.y1 - roomY - CURVE_REACH, y2: nb.y2 + roomY + CURVE_REACH }
    : { x1: -Infinity, x2: Infinity, y1: -Infinity, y2: Infinity };
  const edges = cy.edges().sort((a, b) => Number(b.data("amount") ?? 0) - Number(a.data("amount") ?? 0));
  edges.forEach((e) => {
    e.removeStyle("curve-style control-point-distances control-point-weights");
    // Amounts follow the line when it is nearly level; on steeper lines they stay level,
    // so they are never read at a slant.
    const s = e.source().position();
    const t = e.target().position();
    // A comb between two points too close for its turn (one was dragged there) runs straight.
    if (!e.isLoop() && (e.hasClass("fan-in") || e.hasClass("fan-out")) && !combFits(e)) e.style("curve-style", "straight");
    const steep = Math.abs(Math.atan2(t.y - s.y, Math.abs(t.x - s.x))) > STEEP_LABEL_RAD;
    if (steep !== e.hasClass("flat")) e.toggleClass("flat", steep);
  });
  // Combs and loops keep their shape; their amounts are fixed obstacles.
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) {
      const b = e.boundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false });
      if (b.w > 1 && b.h > 1) placed.add(b, untilted(b));
    }
  });
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) return;
    let ctrl: Position | null = null;
    let best = cost(e, null);
    if (best > 0) {
      const s = e.source().position();
      const t = e.target().position();
      const len = Math.hypot(t.x - s.x, t.y - s.y) || 1;
      const nx = -(t.y - s.y) / len;
      const ny = (t.x - s.x) / len;
      const mid = { x: (s.x + t.x) / 2, y: (s.y + t.y) / 2 };
      // The first clear curve, else the one that collides least (gentler curves win ties).
      let bend = 0;
      for (const c of [50, -50, 90, -90, 140, -140, 200, -200, 270, -270]) {
        const p = { x: mid.x + nx * c, y: mid.y + ny * c };
        // A curve never makes the drawing larger than its points and captions: a line bowed out
        // past them made a small graph too large to be read whole (its furthest point is half
        // way to the control point).
        const far = { x: mid.x + (nx * c) / 2, y: mid.y + (ny * c) / 2 };
        const half = e.numericStyle("width") / 2 + 2;
        if (far.x - half < frame.x1 || far.x + half > frame.x2 || far.y - half < frame.y1 || far.y + half > frame.y2) continue;
        const k = cost(e, p, best);
        if (k < best) {
          best = k;
          bend = c;
          ctrl = p;
          if (k === 0) break;
        }
      }
      // Same sign convention as Cytoscape: distance along the left-hand normal of
      // source→target (checked in the browser).
      if (ctrl) e.style({ "curve-style": "unbundled-bezier", "control-point-distances": bend, "control-point-weights": 0.5 });
    }
    const lb = labelBox(e, ctrl);
    if (lb) placed.add(round(lb), lb);
  });
}
