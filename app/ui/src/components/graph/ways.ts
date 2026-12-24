// Ways with corners beside a straight main route (ADR-0116): from one point to another, level and
// upright by turns. A side line leaves and reaches a point of the main route on the point itself,
// under the main line, so that it is never read as joining the line half way.

import type { EdgeSingular, NodeSingular, Position } from "cytoscape";
import type { Tilted } from "../../lib/graphFit";

/** From `from` by the corners to `to`: where the line is drawn, on the outlines of its two points. */
export interface Way {
  from: Position;
  corners: Position[];
  to: Position;
}

/** How round a corner is drawn. */
const CORNER = 14;
/** Between the main line and a side line that leaves the same point under it. */
const UNDER_GAP = 5;

/** How far under the middle of a point a line with corners meets it (over it where negative): under the
 * main line on a main point, and beside any other line that reaches the point on the same side, so
 * that neither is read as part of the other. The lines of one comb (`comb`) share their way; one that
 * goes back a column (`back`) stands a little further off. */
export function meetsAt(n: NodeSingular, e: EdgeSingular, comb: boolean, back = false): number {
  const width = (x: EdgeSingular) => Number(x.data("width") ?? 1);
  const least = (line: number) => Math.min((back ? 0.42 : 0.36) * n.outerHeight(), (line + width(e)) / 2 + UNDER_GAP * (back ? 2.4 : 1));
  if (n.data("main")) return least(Math.max(0, ...n.connectedEdges("[main]").map(width)));
  if (comb) return 0;
  const other = (x: EdgeSingular) => (x.source().id() === n.id() ? x.target() : x.source()).position();
  const at = n.position();
  const side = Math.sign(other(e).x - at.x);
  const beside: EdgeSingular[] = [];
  n.connectedEdges().forEach((x) => {
    if (x.id() !== e.id() && !x.isLoop() && Math.sign(other(x).x - at.x) === side) beside.push(x);
  });
  if (beside.length === 0) return 0;
  return Math.sign(other(e).y - at.y) * least(Math.max(...beside.map(width)));
}

/** Half the width of a point's shape at a height under its middle. */
export function halfAt(n: NodeSingular, under: number): number {
  const [w, h] = [n.outerWidth() / 2, n.outerHeight() / 2];
  const k = Math.min(1, Math.abs(under) / h);
  switch (n.style("shape")) {
    case "ellipse":
      return w * Math.sqrt(1 - k * k);
    case "diamond":
      return w * (1 - k);
    case "triangle":
      return (w * (1 + Math.sign(under) * k)) / 2;
    case "hexagon":
      return w * (1 - k / 2);
    case "concave-hexagon":
      return w * (0.7 + 0.3 * k);
    default:
      return w;
  }
}

/** The corners as Cytoscape takes them, and where the line meets a main point. */
export function wayStyle(e: EdgeSingular, way: Way): Record<string, string | number> {
  const [s, t] = [e.source().position(), e.target().position()];
  const [dx, dy] = [t.x - s.x, t.y - s.y];
  const len = Math.hypot(dx, dy) || 1;
  const meets = (p: Position, n: Position) => `${p.x - n.x}px ${p.y - n.y}px`;
  return {
    "curve-style": "round-segments",
    "edge-distances": "node-position",
    "segment-weights": way.corners.map((p) => ((p.x - s.x) * dx + (p.y - s.y) * dy) / (len * len)).join(" "),
    "segment-distances": way.corners.map((p) => (-(p.x - s.x) * dy + (p.y - s.y) * dx) / len).join(" "),
    "segment-radii": CORNER,
    "source-endpoint": meets(way.from, s),
    "target-endpoint": meets(way.to, t),
  };
}
/** Every style `wayStyle` sets. */
export const WAY_STYLES = "segment-weights segment-distances segment-radii source-endpoint target-endpoint";

export const ptsOf = (w: Way): Position[] => [w.from, ...w.corners, w.to];

/** Points along straight pieces, about `step` apart. */
export function alongPieces(pts: readonly Position[], step: number): Position[] {
  const out: Position[] = [];
  for (let i = 0; i + 1 < pts.length; i++) {
    const [a, b] = [pts[i]!, pts[i + 1]!];
    const n = Math.max(1, Math.round(Math.hypot(b.x - a.x, b.y - a.y) / step));
    for (let k = i === 0 ? 1 : 0; k < n; k++) out.push({ x: a.x + ((b.x - a.x) * k) / n, y: a.y + ((b.y - a.y) * k) / n });
  }
  return out;
}

/** A piece of a drawn line as a thin box, to tell whether an amount lies on it. */
export function pieceBox(a: Position, b: Position, width: number): Tilted {
  return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, hw: Math.hypot(b.x - a.x, b.y - a.y) / 2, hh: width / 2, a: Math.atan2(b.y - a.y, b.x - a.x) };
}

/** Whether two pieces run along each other: both level or both upright, closer than two lines are told apart. */
export function runTogether(a: readonly [Position, Position], b: readonly [Position, Position]): boolean {
  const along = (p: Position, q: Position) => (Math.abs(p.y - q.y) < 0.5 ? "x" : Math.abs(p.x - q.x) < 0.5 ? "y" : null);
  const d = along(...a);
  if (d === null || along(...b) !== d) return false;
  const o = d === "x" ? "y" : "x";
  if (Math.abs(a[0][o] - b[0][o]) > 7) return false;
  return Math.min(Math.max(a[0][d], a[1][d]), Math.max(b[0][d], b[1][d])) - Math.max(Math.min(a[0][d], a[1][d]), Math.min(b[0][d], b[1][d])) > 8;
}
