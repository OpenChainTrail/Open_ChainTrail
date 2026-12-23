// Lines bent round the points and amounts they would cross.

import type { Core, EdgeSingular, Position } from "cytoscape";
import { MIN_READABLE_ZOOM, PAD, REFERENCE_CANVAS, STEEP_LABEL_RAD, type Tilted, amountOn, tiltedMeet, untilted } from "../../lib/graphFit";
import { UNDER_MAIN } from "../../lib/mainRows";
import { atTrueSize } from "./draw";
import { combFits, inRows } from "./arrange";
import { isSmall } from "./view";

/** Beside a straight main route a side line leaves its point level and turns within this of the
 * middle of a gap between two columns. */
const TURN_ROOM = 44;
/** How far apart two lines that turn in one gap are drawn, where the amount of one is in the other's way. */
const TURN_APART = 34;
/** Side lines between two points no further apart up or down than this run straight. */
const NEARLY_LEVEL = 12;

/** The points a line's curve is drawn through: from `s` by the control points to `t`, as Cytoscape
 * joins them (a quadratic to each control point, meeting half way to the next). */
function alongCurve(s: Position, ctrls: readonly Position[], t: Position, step: number): Position[] {
  if (ctrls.length === 0) return Array.from({ length: Math.round(1 / step) - 1 }, (_, i) => ({ x: s.x + (t.x - s.x) * (i + 1) * step, y: s.y + (t.y - s.y) * (i + 1) * step }));
  const out: Position[] = [];
  const each = Math.max(6, Math.round(1 / step / ctrls.length));
  ctrls.forEach((c, i) => {
    const a = i === 0 ? s : half(ctrls[i - 1]!, c);
    const b = i === ctrls.length - 1 ? t : half(c, ctrls[i + 1]!);
    for (let k = i === 0 ? 1 : 0; k < each; k++) {
      const u = k / each;
      out.push({ x: (1 - u) * (1 - u) * a.x + 2 * (1 - u) * u * c.x + u * u * b.x, y: (1 - u) * (1 - u) * a.y + 2 * (1 - u) * u * c.y + u * u * b.y });
    }
  });
  return out;
}
const half = (a: Position, b: Position) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

/** Control points as Cytoscape takes them: how far along the line from `s` to `t`, and how far off it. */
function turnsOf(s: Position, t: Position, ctrls: readonly Position[]) {
  const [dx, dy] = [t.x - s.x, t.y - s.y];
  const len = Math.hypot(dx, dy) || 1;
  return {
    "control-point-weights": ctrls.map((p) => ((p.x - s.x) * dx + (p.y - s.y) * dy) / (len * len)).join(" "),
    "control-point-distances": ctrls.map((p) => (-(p.x - s.x) * dy + (p.y - s.y) * dx) / len).join(" "),
  };
}

/** How far above the middle of a turned line its amount stands: clear of the arrow there. */
const turnedDy = (e: EdgeSingular) => Number(e.data("labelDy") ?? -8) - Math.round(9 * Number(e.data("arrowScale") ?? 1));

/** Where lines may turn between two columns: the middle of each gap between their captions, then
 * beside it where the gap has the room. From left to right. */
function gapsOf(cy: Core): number[][] {
  const spans = cy
    .nodes()
    .map((n) => {
      const b = n.boundingBox({ includeLabels: true, includeOverlays: false });
      return { a: b.x1, b: b.x2 };
    })
    .sort((p, q) => p.a - q.a);
  const out: number[][] = [];
  let end = spans[0]?.b ?? 0;
  for (const s of spans) {
    const mid = (s.a + end) / 2;
    if (s.a > end) out.push([0, -TURN_APART, TURN_APART].filter((d) => Math.abs(d) < (s.a - end) / 2).map((d) => mid + d));
    end = Math.max(end, s.b);
  }
  return out;
}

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
  const labelBox = (e: EdgeSingular, ctrls: readonly Position[]): Tilted | null => {
    const label = String(e.data("label") ?? "");
    if (!label || !e.style("label")) return null;
    const s = e.source().position();
    const t = e.target().position();
    const n = ctrls.length;
    const ctrl = ctrls[(n - 1) / 2];
    const mid = n === 0 ? undefined : ctrl ? { x: (s.x + 2 * ctrl.x + t.x) / 4, y: (s.y + 2 * ctrl.y + t.y) / 4 } : half(ctrls[n / 2 - 1]!, ctrls[n / 2]!);
    return amountOn(label, n > 1 ? turnedDy(e) : Number(e.data("labelDy") ?? -8), s, t, mid);
  };
  /** The upright box round it, for the grid. */
  const round = (l: Tilted): Box => {
    const hw = l.hw * Math.abs(Math.cos(l.a)) + l.hh * Math.abs(Math.sin(l.a));
    const hh = l.hw * Math.abs(Math.sin(l.a)) + l.hh * Math.abs(Math.cos(l.a));
    return { x1: l.x - hw, x2: l.x + hw, y1: l.y - hh, y2: l.y + hh };
  };

  /** How badly a route collides: the amount over a node or another amount counts most, then
   * each point of the line inside a node or label. Stops counting at `limit`. */
  const cost = (e: EdgeSingular, ctrls: readonly Position[], limit = Infinity) => {
    const s = e.source().position();
    const t = e.target().position();
    const own = [e.source().id(), e.target().id()];
    const ownLabels = own.map((id) => labels.get(id)!).filter(Boolean);
    const lb = labelBox(e, ctrls);
    let c = 0;
    if (lb) {
      // Beside another point's caption is no collision: the room kept around it is for lines.
      const near = round(lb);
      c += 20 * bodies.within(near).filter((b) => !own.includes(b.item) && tiltedMeet(lb, untilted(grow(b.box, -6)))).length;
      c += 20 * placed.within(near).filter((b) => tiltedMeet(lb, b.item)).length;
      // Nor on the labels of its own two nodes (a short line from a labelled start node).
      c += 20 * ownLabels.filter((b) => tiltedMeet(lb, untilted(grow(b, -2)))).length;
    }
    const line = alongCurve(s, ctrls, t, 1 / 60);
    const ends = Math.round(line.length / 20);
    for (let k = ends; k < line.length - ends && c < limit; k++) {
      const p = line[k]!;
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
    e.removeStyle("curve-style control-point-distances control-point-weights edge-distances text-margin-y");
    // Amounts follow the line when it is nearly level; on steeper lines they stay level,
    // so they are never read at a slant.
    const s = e.source().position();
    const t = e.target().position();
    // A comb between two points too close for its turn (one was dragged there) runs straight.
    if (!e.isLoop() && (e.hasClass("fan-in") || e.hasClass("fan-out")) && !combFits(e)) e.style("curve-style", "straight");
    const steep = Math.abs(Math.atan2(t.y - s.y, Math.abs(t.x - s.x))) > STEEP_LABEL_RAD;
    if (steep !== e.hasClass("flat")) e.toggleClass("flat", steep);
  });
  const gaps = inRows(cy) ? gapsOf(cy) : null;
  /** The main route alone is drawn: every side line leaves it in the same curve. */
  const curved = cy.scratch("_mainOnly") === true;
  /** Beside a straight main route: the clearest way that leaves a point level, turns between two
   * columns and arrives level; where a caption is in every such way, by a level of its own between
   * two turns. None for a level line, nor, where every route is drawn, for one that has an amount and is clear as it is. */
  const sweep = (e: EdgeSingular, straight: number): { ctrls: Position[]; best: number } | null => {
    const [s, t] = [e.source().position(), e.target().position()];
    if (Math.abs(s.y - t.y) < NEARLY_LEVEL && straight === 0) return null;
    if (straight === 0 && e.data("label") && !curved) return null;
    const between = gaps!.filter(([x]) => x! > s.x && x! < t.x);
    if (between.length === 0) return null;
    const turn = (x: number, y1: number, y2: number): Position[] => [
      { x: x - TURN_ROOM / 2, y: y1 },
      { x, y: y1 },
      { x, y: y2 },
      { x: x + TURN_ROOM / 2, y: y2 },
    ];
    let ctrls: Position[] = [];
    let best = Infinity;
    const attempt = (c: Position[]) => {
      const k = cost(e, c, best);
      if (k < best) [ctrls, best] = [c, k];
      return best === 0;
    };
    // The turn beside the point off the main route first: the line then runs under or along what it passes.
    const order = Math.abs(s.y) < Math.abs(t.y) ? between : [...between].reverse();
    if (Math.abs(s.y - t.y) >= NEARLY_LEVEL) for (const x of order.flat()) if (attempt(turn(x, s.y, t.y))) return { ctrls, best };
    if (between.length > 1) {
      const [first, last] = [between[0]![0]!, between[between.length - 1]![0]!];
      const from = Math.max(s.y, t.y);
      for (let k = 1; k <= 12; k++) for (const y of [from + 30 * k, from - 30 * k]) if (y > UNDER_MAIN / 2 && attempt([...turn(first, s.y, y), ...turn(last, y, t.y)])) return { ctrls, best };
    }
    return best < straight || (best === straight && (curved || !e.data("label"))) ? { ctrls, best } : null;
  };
  // Combs and loops keep their shape; their amounts are fixed obstacles.
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) {
      const b = e.boundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false });
      if (b.w > 1 && b.h > 1) placed.add(b, untilted(b));
    }
  });
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) return;
    let ctrls: Position[] = [];
    let best = cost(e, []);
    const swept = gaps ? sweep(e, best) : null;
    if (swept) {
      ({ ctrls, best } = swept);
      e.style({ "curve-style": "unbundled-bezier", "edge-distances": "node-position", "text-margin-y": turnedDy(e), ...turnsOf(e.source().position(), e.target().position(), ctrls) });
      e.addClass("flat");
    }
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
        const k = cost(e, [p], best);
        if (k < best) {
          best = k;
          bend = c;
          ctrls = [p];
          if (k === 0) break;
        }
      }
      // Same sign convention as Cytoscape: distance along the left-hand normal of
      // source→target (checked in the browser).
      if (bend !== 0) e.style({ "curve-style": "unbundled-bezier", "edge-distances": "intersection", "control-point-distances": bend, "control-point-weights": 0.5 });
    }
    const lb = labelBox(e, ctrls);
    if (lb) placed.add(round(lb), lb);
  });
}
