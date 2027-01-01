// Lines bent round the points and amounts they would cross.

import type { Core, EdgeSingular, Position } from "cytoscape";
import { labelHeight, labelWidth } from "../../lib/graph";
import { MIN_READABLE_ZOOM, PAD, REFERENCE_CANVAS, STEEP_LABEL_RAD, type Tilted, amountOn, tiltedMeet, untilted } from "../../lib/graphFit";
import { CORRIDOR, UNDER_MAIN } from "../../lib/mainRows";
import { atTrueSize } from "./draw";
import { combFits, inRows } from "./arrange";
import { isSmall } from "./view";
import { WAY_STYLES, type Way, alongPieces, halfAt, meetsAt, pieceBox, ptsOf, runTogether, wayStyle } from "./ways";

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
    if (s.a > end) out.push([0, -TURN_APART, TURN_APART, -TURN_APART / 2, TURN_APART / 2].filter((d) => Math.abs(d) < (s.a - end) / 2).map((d) => mid + d));
    end = Math.max(end, s.b);
  }
  return out;
}

/** What the lines' routing adds to a line's classes: kept while the drawing's own change. `flat`: its
 * amount stands level; `at-src`, `at-tgt`: over the level piece at that end;
 * `turned`: the line has corners, so its arrow is at the point it reaches: on its middle, the short upright piece,
 * it pointed down where the money goes on to the right. */
export const ROUTED = ["flat", "turned", "at-src", "at-tgt"];

/** Where a line's amount stands: at its middle, or over the level piece at its first or last point. */
type Spot = "mid" | "src" | "tgt";
/** Room kept beside an amount over a level piece: the point at one end, the turn at the other. */
const SPOT_ROOM = 14;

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
  /** Every piece of a line that has its place, beside a straight main route. */
  const wires = new Grid<{ piece: readonly [Position, Position]; width: number; ends: string[] }>();
  const gaps = inRows(cy) ? gapsOf(cy) : null;
  const fanned = (e: EdgeSingular) => e.hasClass("fan-in") || e.hasClass("fan-out");

  /** Where the edge's amount would be drawn (rotated with the line, lifted above it). */
  const labelBox = (e: EdgeSingular, ctrls: readonly Position[]): Tilted | null => {
    const label = String(e.data("label") ?? "");
    if (!label || !e.style("label")) return null;
    const s = e.source().position();
    const t = e.target().position();
    const ctrl = ctrls[0];
    return amountOn(label, Number(e.data("labelDy") ?? -8), s, t, ctrl && { x: (s.x + 2 * ctrl.x + t.x) / 4, y: (s.y + 2 * ctrl.y + t.y) / 4 });
  };
  /** How far along its level piece an amount stands: the middle, a little off the arrow head of a comb. */
  const spotAt = (a: Position, b: Position, spot: Spot) => Math.abs(b.x - a.x) / 2 + (spot === "tgt" ? 3 : 0);
  /** The same on a way with corners, always level; undefined where the piece is too short for it. */
  const spotBox = (e: EdgeSingular, way: Way, spot: Spot): Tilted | null | undefined => {
    const label = String(e.data("label") ?? "");
    if (!label || !(e.style("label") || e.style("source-label") || e.style("target-label"))) return null;
    const pts = ptsOf(way);
    const [hw, hh, dy] = [labelWidth(label) / 2, labelHeight(label) / 2, Number(e.data("labelDy") ?? -8)];
    if (spot === "mid") {
      const m = half(pts[pts.length / 2 - 1]!, pts[pts.length / 2]!);
      return { x: m.x, y: m.y + turnedDy(e), hw, hh, a: 0 };
    }
    const [a, b] = spot === "src" ? [pts[0]!, pts[1]!] : [pts[pts.length - 1]!, pts[pts.length - 2]!];
    if (Math.abs(b.x - a.x) < 2 * hw + SPOT_ROOM) return undefined;
    return { x: a.x + Math.sign(b.x - a.x) * spotAt(a, b, spot), y: a.y + dy, hw, hh, a: 0 };
  };
  /** The upright box round it, for the grid. */
  const round = (l: Tilted): Box => {
    const hw = l.hw * Math.abs(Math.cos(l.a)) + l.hh * Math.abs(Math.sin(l.a));
    const hh = l.hw * Math.abs(Math.sin(l.a)) + l.hh * Math.abs(Math.cos(l.a));
    return { x1: l.x - hw, x2: l.x + hw, y1: l.y - hh, y2: l.y + hh };
  };

  /** How badly a route collides: the amount over a node or another amount counts most, then
   * each point of the line inside a node or label. Stops counting at `limit`. */
  const cost = (e: EdgeSingular, line: readonly Position[], lb: Tilted | null, limit = Infinity, way?: Way) => {
    const own = [e.source().id(), e.target().id()];
    const ownLabels = own.map((id) => labels.get(id)!).filter(Boolean);
    let c = 0;
    if (way) {
      // Along another line that leaves another point and reaches another: the two would be read as one.
      const pts = ptsOf(way);
      for (let k = 0; k + 1 < pts.length; k++) {
        const piece = [pts[k]!, pts[k + 1]!] as const;
        c += 8 * wires.within(round(pieceBox(...piece, 14))).filter(({ item: w }) => !w.ends.some((id, end) => id === own[end]) && runTogether(piece, w.piece)).length;
      }
    }
    if (lb) {
      // Beside another point's caption is no collision: the room kept around it is for lines.
      const near = round(lb);
      c += 20 * bodies.within(near).filter((b) => !own.includes(b.item) && tiltedMeet(lb, untilted(grow(b.box, -6)))).length;
      c += 20 * placed.within(near).filter((b) => tiltedMeet(lb, b.item)).length;
      // On a line that is not its own it reads as that line's.
      if (gaps) c += 6 * wires.within(near).filter(({ item: w }) => tiltedMeet(lb, pieceBox(...w.piece, w.width))).length;
      // Nor on the labels of its own two nodes (a short line from a labelled start node).
      c += 20 * ownLabels.filter((b) => tiltedMeet(lb, untilted(grow(b, -2)))).length;
    }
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
  const settle = (e: EdgeSingular, pts: readonly Position[], lb: Tilted | null) => {
    if (lb) placed.add(round(lb), lb);
    if (!gaps) return;
    const width = Number(e.data("width") ?? 1);
    for (let k = 0; k + 1 < pts.length; k++) {
      const piece = [pts[k]!, pts[k + 1]!] as const;
      wires.add(round(pieceBox(...piece, width)), { piece, width, ends: [e.source().id(), e.target().id()] });
    }
  };
  const straightCost = (e: EdgeSingular, ctrls: readonly Position[], limit = Infinity) =>
    cost(e, alongCurve(e.source().position(), ctrls, e.target().position(), 1 / 60), labelBox(e, ctrls), limit);
  // The straight main route has its place first, then the largest flows.
  const first = (e: EdgeSingular) => (gaps && e.data("main") ? 1 : 0);
  const edges = cy.edges().sort((a, b) => first(b) - first(a) || Number(b.data("amount") ?? 0) - Number(a.data("amount") ?? 0));
  edges.forEach((e) => {
    e.removeStyle(`curve-style control-point-distances control-point-weights edge-distances text-margin-y target-text-offset ${WAY_STYLES}`);
    e.removeClass("turned at-src at-tgt");
    // Amounts follow the line when it is nearly level; on steeper lines they stay level,
    // so they are never read at a slant.
    const s = e.source().position();
    const t = e.target().position();
    // A comb between two points too close for its turn (one was dragged there) runs straight.
    // So does a level one: it has no turn to make, and in a small view the turn's place can lie inside the start's own mark,
    // where the library then draws no line at all.
    if (!e.isLoop() && fanned(e) && (!combFits(e) || Math.abs(s.y - t.y) < 1)) e.style("curve-style", "straight");
    const steep = Math.abs(Math.atan2(t.y - s.y, Math.abs(t.x - s.x))) > STEEP_LABEL_RAD;
    if (steep !== e.hasClass("flat")) e.toggleClass("flat", steep);
  });
  /** The main route alone is drawn: every side line leaves it in the same curve. */
  const curved = cy.scratch("_mainOnly") === true;
  // Side routes in blocks beside the first (lib/mainRows.ts): a line from the start to one of them runs level under the
  // names of the main route, down beside the block, and level to its point.
  const wrapped = (cy.scratch("_wrapped") as Map<string, number> | undefined) ?? new Map<string, number>();
  const blockOf = (e: EdgeSingular): { k: number; out: boolean } | null => {
    const [s, t] = [e.source(), e.target()];
    const out = s.data("main") && !t.data("main");
    const k = wrapped.get((out ? t : s).id());
    return gaps && k !== undefined && Boolean(s.data("main")) !== Boolean(t.data("main")) ? { k, out } : null;
  };
  const last = Math.max(0, ...wrapped.values());
  /** By block: the side its lines come from, clear of every caption of it. */
  const besides = new Map<number, number>();
  const names = Math.max(0, ...cy.nodes("[main]").map((n) => n.boundingBox({ includeLabels: true, includeOverlays: false }).y2));
  if (last > 0)
    edges.forEach((e) => {
      const b = blockOf(e);
      if (!b) return;
      const [n, from] = b.out ? [e.target(), e.source()] : [e.source(), e.target()];
      const box = n.boundingBox({ includeLabels: true, includeOverlays: false });
      const dir = Math.sign(n.position().x - from.position().x) || 1;
      const label = labelWidth(String(e.data("label") ?? ""));
      const x = dir > 0 ? Math.min(box.x1, n.position().x - n.outerWidth() / 2 - label - SPOT_ROOM) - TURN_APART / 2 : Math.max(box.x2, n.position().x + n.outerWidth() / 2 + label + SPOT_ROOM) + TURN_APART / 2;
      const at = besides.get(b.k);
      besides.set(b.k, at === undefined ? x : dir > 0 ? Math.min(at, x) : Math.max(at, x));
    });
  /** Where the lines of one comb turn, the same for all of them: as far out as the widest of their
   * points takes it. By the point they share. */
  const trunks = new Map<string, number>();
  const trunkOf = (e: EdgeSingular) => {
    const turn = Math.abs(Number(e.data("turn") ?? 0));
    const [s, t] = [e.source(), e.target()];
    return e.hasClass("fan-in") ? { key: `in ${t.id()}`, x: s.position().x + s.outerWidth() / 2 + turn } : { key: `out ${s.id()}`, x: t.position().x - t.outerWidth() / 2 - turn };
  };
  if (gaps)
    edges.forEach((e) => {
      if (e.isLoop() || !fanned(e) || e.data("main") || !combFits(e) || blockOf(e)) return;
      const { key, x } = trunkOf(e);
      const at = trunks.get(key);
      trunks.set(key, at === undefined ? x : e.hasClass("fan-in") ? Math.max(at, x) : Math.min(at, x));
    });
  type Swept = { way: Way; spot: Spot; lb: Tilted | null; best: number };
  /** Beside a straight main route: the clearest way that leaves a point level, turns between two
   * columns and arrives level; where a caption is in every such way, by a level of its own between
   * two turns. None for a level line, nor, where every route is drawn, for one that has an amount and is clear as it is. */
  const sweep = (e: EdgeSingular, straight: number): Swept | null => {
    const [sn, tn] = [e.source(), e.target()];
    const [s, t] = [sn.position(), tn.position()];
    const block = blockOf(e);
    if (block) return toBlock(e, block);
    // (Between two points off the main route a step this small would only be a kink in the line.)
    if (Math.abs(s.y - t.y) < (sn.data("main") || tn.data("main") ? 1 : 2) * NEARLY_LEVEL && straight === 0) return null;
    if (straight === 0 && e.data("label") && !curved) return null;
    // Money that goes back a column: the same way, the other way round.
    const dir = t.x < s.x ? -1 : 1;
    const between = gaps!.filter(([x]) => x! > Math.min(s.x, t.x) && x! < Math.max(s.x, t.x));
    if (dir < 0) between.reverse();
    const trunk = fanned(e) ? trunks.get(trunkOf(e).key) : undefined;
    // No gap between the captions of the two columns: where the comb at one of its points turns, else half way.
    if (between.length === 0 && trunk === undefined) {
      const room = Math.abs(t.x - s.x) - (sn.outerWidth() + tn.outerWidth()) / 2;
      if (room < 2 * TURN_APART) return null;
      const comb = trunks.get(`out ${sn.id()}`) ?? trunks.get(`in ${tn.id()}`) ?? (dir < 0 ? trunks.get(`out ${tn.id()}`) : undefined);
      const x = comb ?? (s.x + t.x) / 2;
      between.push([x, x - TURN_APART / 2, x + TURN_APART / 2]);
    }
    if (between.length === 0 && trunk === undefined) return null;
    const [su, tu] = [meetsAt(sn, e, trunk !== undefined, dir < 0), meetsAt(tn, e, trunk !== undefined, dir < 0)];
    const from = { x: s.x + dir * halfAt(sn, su), y: s.y + su };
    const to = { x: t.x - dir * halfAt(tn, tu), y: t.y + tu };
    // The amount over the piece that is the line's own, at the end off the main route, else at the middle.
    const spots: Spot[] = fanned(e) ? [e.hasClass("fan-in") ? "src" : "tgt"] : sn.data("main") ? ["tgt", "mid"] : tn.data("main") ? ["src", "mid"] : ["mid", "tgt", "src"];
    let found: Swept | null = null;
    const attempt = (corners: Position[]) => {
      const way = { from, corners, to };
      if (dir * (corners[0]!.x - from.x) < 4 || dir * (to.x - corners[corners.length - 1]!.x) < 4) return false;
      const line = alongPieces(ptsOf(way), 8);
      for (const spot of spots) {
        const lb = spotBox(e, way, spot);
        if (lb === undefined) continue;
        const k = cost(e, line, lb, found?.best, way);
        if (k < (found?.best ?? Infinity)) found = { way, spot, lb, best: k };
        if (k === 0) return true;
      }
      return false;
    };
    const turn = (x: number, y1: number, y2: number): Position[] => [
      { x, y: y1 },
      { x, y: y2 },
    ];
    if (trunk !== undefined && attempt(turn(trunk, from.y, to.y))) return found;
    // The turn beside the point off the main route first: the line then runs under or along what it passes.
    const order = Math.abs(s.y) < Math.abs(t.y) ? between : [...between].reverse();
    if (Math.abs(s.y - t.y) >= NEARLY_LEVEL) for (const x of order.flat()) if (attempt(turn(x, from.y, to.y))) return found;
    if (between.length > 1) {
      const [first, last] = [between[0]![0]!, between[between.length - 1]![0]!];
      const low = Math.max(s.y, t.y);
      for (let k = 1; k <= 12; k++) for (const y of [low + 30 * k, low - 30 * k]) if (y > UNDER_MAIN / 2 && attempt([...turn(first, from.y, y), ...turn(last, y, to.y)])) return found;
    }
    const best = (found as Swept | null)?.best ?? Infinity;
    return curved || best < straight || (best === straight && !e.data("label")) ? found : null;
  };
  const toBlock = (e: EdgeSingular, { k, out }: { k: number; out: boolean }): Swept => {
    const [start, n] = out ? [e.source(), e.target()] : [e.target(), e.source()];
    const [a, b] = [start.position(), n.position()];
    const dir = Math.sign(b.x - a.x) || 1;
    const under = meetsAt(start, e, true);
    const [from, to] = [{ x: a.x + dir * halfAt(start, under), y: a.y + under }, { x: b.x - (dir * n.outerWidth()) / 2, y: b.y }];
    // The first way down is the one the lines to the first block take, else half way to the next column.
    const own = [...trunks].find(([key]) => key === `${out ? "out" : "in"} ${start.id()}`)?.[1];
    const near = gaps!.map(([x]) => x!).filter((x) => dir * (x - a.x) > 0).sort((p, q) => dir * (p - q))[0];
    const down = own ?? near ?? from.x + dir * TURN_APART;
    const level = names + CORRIDOR * (last - k + 1);
    const beside = besides.get(k)!;
    const corners = [{ x: down, y: from.y }, { x: down, y: level }, { x: beside, y: level }, { x: beside, y: to.y }];
    const way: Way = out ? { from, corners, to } : { from: to, corners: corners.reverse(), to: from };
    const spot: Spot = out ? "tgt" : "src";
    return { way, spot, lb: spotBox(e, way, spot) ?? null, best: 0 };
  };
  /** Draws a straight line with its amount beside one of its points, where that is clear. */
  const atOneEnd = (e: EdgeSingular, straight: number): boolean => {
    const [sn, tn] = [e.source(), e.target()];
    const [s, t] = [sn.position(), tn.position()];
    const label = String(e.data("label") ?? "");
    if (!label || !e.style("label") || t.x < s.x) return false;
    const [hw, hh] = [labelWidth(label) / 2, labelHeight(label) / 2];
    const line = alongCurve(s, [], t, 1 / 60);
    for (const [spot, n, dir] of [["src", sn, 1], ["tgt", tn, -1]] as const) {
      const x = n.position().x + dir * (n.outerWidth() / 2 + SPOT_ROOM / 2 + hw);
      if (dir * ((spot === "src" ? t : s).x - x) < hw + SPOT_ROOM) continue;
      const lb = { x, y: s.y + ((t.y - s.y) * (x - s.x)) / (t.x - s.x) + Number(e.data("labelDy") ?? -8), hw, hh, a: 0 };
      if (cost(e, line, lb, straight) > 0) continue;
      e.data("spotOffset", hw + SPOT_ROOM / 2);
      e.addClass(`flat ${spot === "src" ? "at-src" : "at-tgt"}`);
      settle(e, [s, t], lb);
      return true;
    }
    return false;
  };
  /** Draws a line that way, its amount where it was found clear. */
  const take = (e: EdgeSingular, { way, spot, lb }: Swept) => {
    e.style({ ...wayStyle(e, way), ...(spot === "mid" || !lb ? { "text-margin-y": turnedDy(e) } : {}) });
    e.addClass("flat turned");
    if (lb && spot !== "mid") {
      const pts = ptsOf(way);
      const [a, b] = spot === "src" ? [pts[0]!, pts[1]!] : [pts[pts.length - 1]!, pts[pts.length - 2]!];
      e.data("spotOffset", spotAt(a, b, spot));
      e.addClass(spot === "src" ? "at-src" : "at-tgt");
    }
    settle(e, ptsOf(way), lb);
  };
  // A step of the main route is straight; one that passes a point of it, or goes back, bends over it.
  const mainAt = cy.nodes("[main]").map((n) => n.position().x);
  const isStep = (e: EdgeSingular) => {
    const [a, b] = [e.source().position(), e.target().position()];
    return Boolean(e.data("main")) && !e.isLoop() && !fanned(e) && a.x < b.x && Math.abs(a.y - b.y) < 1 && !mainAt.some((x) => x > Math.min(a.x, b.x) + 1 && x < Math.max(a.x, b.x) - 1);
  };
  if (gaps) edges.forEach((e) => void (isStep(e) && settle(e, [e.source().position(), e.target().position()], labelBox(e, []))));
  // An amount at the end of a comb's line that would stand on the loop of the point it left moves on, up to the point it reaches.
  const drawn = edges.toArray() as EdgeSingular[];
  const loops = drawn.filter((e) => e.isLoop()).map((e) => e.boundingBox({ includeNodes: false, includeLabels: false, includeOverlays: false }));
  drawn.filter((e) => e.hasClass("lbl-tgt")).forEach((e) => {
    const b = e.boundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false });
    const on = loops.filter((l) => l.w > 1 && b.w > 1 && overlaps(l, b));
    if (on.length === 0) return;
    const offset = Number(e.data("stubOffset") ?? 0);
    // A round point leaves its box's corner free: the words may stand two pixels over the box. How wide
    // they are drawn differs a little between browsers.
    const least = e.target().outerWidth() / 2 + b.w / 2 - 2;
    const move = Math.max(...on.map((l) => l.x2)) - b.x1;
    if (e.target().position("x") > e.source().position("x") && offset - move >= least) e.style("target-text-offset", Math.max(least, offset - move - 2));
  });
  // Combs and loops keep their shape; their amounts are fixed obstacles. Beside a straight main route
  // a comb is drawn with corners, its lines turning together.
  edges.forEach((e) => {
    if (gaps && !e.isLoop() && fanned(e) && !e.data("main") && combFits(e)) {
      const swept = sweep(e, Infinity);
      if (swept) return take(e, swept);
    }
    if (e.isLoop() || fanned(e)) {
      const b = e.boundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false });
      if (b.w > 1 && b.h > 1) placed.add(b, untilted(b));
    }
  });
  edges.forEach((e) => {
    if (e.isLoop() || fanned(e)) return;
    if (gaps && isStep(e)) return;
    let ctrls: Position[] = [];
    let best = straightCost(e, []);
    const swept = gaps && !e.data("main") ? sweep(e, best) : null;
    if (swept) return take(e, swept);
    // A nearly level line with something on its middle: its amount nearer to one of its points.
    if (gaps && best > 0 && Math.abs(e.source().position().y - e.target().position().y) < NEARLY_LEVEL) {
      const beside = atOneEnd(e, best);
      if (beside) return;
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
        // Never rounder than it is long: a short line swung over its neighbours and back.
        if (gaps && Math.abs(c) > len) continue;
        const p = { x: mid.x + nx * c, y: mid.y + ny * c };
        // A curve never makes the drawing larger than its points and captions: a line bowed out
        // past them made a small graph too large to be read whole (its furthest point is half
        // way to the control point).
        const far = { x: mid.x + (nx * c) / 2, y: mid.y + (ny * c) / 2 };
        const half = e.numericStyle("width") / 2 + 2;
        if (gaps && !e.data("main") && far.y < 0) continue; // nothing but the main route's amounts stands over it
        if (far.x - half < frame.x1 || far.x + half > frame.x2 || far.y - half < frame.y1 || far.y + half > frame.y2) continue;
        const k = straightCost(e, [p], best);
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
    const [s, t] = [e.source().position(), e.target().position()];
    settle(e, [s, ...(ctrls.length > 0 ? alongCurve(s, ctrls, t, 1 / 10) : []), t], labelBox(e, ctrls));
  });
}
