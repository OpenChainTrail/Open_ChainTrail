// How the trace graph is laid out so that it can be read whole, and which captions are drawn when
// it cannot (ADR-0089, addendum of 2026-12-21). Pure functions, unit-tested on every demo trace.
//
// 1. Spacing. The layout keeps its usual room between columns and rows where the whole graph then
//    fits the canvas of a 1440 px window with its captions at `MIN_CAPTION_PX` or more. Else the
//    rows and then the columns come closer, only as far as that takes, each column no closer to
//    the next than its captions and the amounts between them need. The result depends on the graph alone, never on the window, so a trace is always drawn the
//    same way.
// 2. Captions. Where the view is still too small for every caption, those that matter most (what
//    is chosen, the start, the main route, the largest ends) are drawn at a readable size
//    wherever they are clear of each other, of every point and of the canvas's edge.
//
// Display only: neither a place nor a caption left out states anything about the trace.

import { CAPTION_UNITS, MIN_CAPTION_PX, labelHeight, labelWidth } from "./graph";
import { layoutAnswer } from "../components/layoutWork";
import { type Rows, placeRows, placeWrapped } from "./mainRows";

export interface Box {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** An amount as it is drawn on its line: turned with it, about its own middle. */
export interface Tilted {
  x: number;
  y: number;
  /** Half its width and height, before it is turned by `a` (radians). */
  hw: number;
  hh: number;
  a: number;
}

/** Amounts on lines steeper than this (30°) are drawn level. */
export const STEEP_LABEL_RAD = Math.PI / 6;

/** Where the amount of a line from `s` to `t` stands, `dy` above its middle (or above `mid`). */
export function amountOn(label: string, dy: number, s: { x: number; y: number }, t: { x: number; y: number }, mid = { x: (s.x + t.x) / 2, y: (s.y + t.y) / 2 }): Tilted {
  const slope = Math.atan2(t.y - s.y, Math.abs(t.x - s.x)) * (t.x < s.x ? -1 : 1);
  return { x: mid.x, y: mid.y + dy, hw: labelWidth(label) / 2, hh: labelHeight(label) / 2, a: Math.abs(slope) > STEEP_LABEL_RAD ? 0 : slope };
}

/** A box as an amount that is not turned. */
export function untilted(b: Box): Tilted {
  return { x: (b.x1 + b.x2) / 2, y: (b.y1 + b.y2) / 2, hw: (b.x2 - b.x1) / 2, hh: (b.y2 - b.y1) / 2, a: 0 };
}

/** Whether two of them come closer than `apart`: along the sides of either there is no gap. */
export function tiltedMeet(p: Tilted, q: Tilted, apart = 0): boolean {
  const reach = (r: Tilted, ux: number, uy: number) =>
    r.hw * Math.abs(Math.cos(r.a) * ux + Math.sin(r.a) * uy) + r.hh * Math.abs(-Math.sin(r.a) * ux + Math.cos(r.a) * uy);
  for (const a of [p.a, p.a + Math.PI / 2, q.a, q.a + Math.PI / 2]) {
    const [ux, uy] = [Math.cos(a), Math.sin(a)];
    if (Math.abs((q.x - p.x) * ux + (q.y - p.y) * uy) >= reach(p, ux, uy) + reach(q, ux, uy) + apart) return false;
  }
  return true;
}

const overlap = (a: Box, b: Box) => a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2;

/** Room around the graph; more at the bottom, where the legend's button is. A view the app works
 * out never puts a caption closer to the canvas's edge than this. */
export const PAD = { top: 20, bottom: 58, left: 16, right: 16 };
/** Views the app works out never draw a caption smaller than `MIN_CAPTION_PX`. */
/** The zoom a small view's points and lines are drawn for (`overview` in lib/graph.ts): the largest
 * step not above `zoom`, three to a halving, so that a turn of the wheel seldom draws them anew.
 * 1 where captions are drawn: every size is its own then. */
export function overviewStep(zoom: number, captions: boolean): number {
  return captions ? 1 : Math.pow(2, Math.floor(Math.log2(Math.max(zoom, 1e-3)) * 3 + 1e-6) / 3);
}

export const MIN_READABLE_ZOOM = MIN_CAPTION_PX / CAPTION_UNITS;
/** A trace of up to this many drawn points always opens whole. */
export const SMALL_GRAPH_NODES = 25;
/** The graph's canvas in a 1440 × 900 window, the results panel at its default width: the lowest it
 * gets there, with the line above the graph and the Advanced level's tools in two rows. */
export const REFERENCE_CANVAS = { width: 956, height: 590 };
/** The same in a 1280 × 800 window: a graph whose captions fit it at a readable size is laid out for
 * it, so it is read whole there too. */
export const NARROW_CANVAS = { width: 796, height: 488 };

/** The zoom at which a `w` × `h` graph fits a canvas, with the room around it. */
export function fitZoom(b: { w: number; h: number }, canvas: { width: number; height: number }): number {
  const w = Math.max(canvas.width - PAD.left - PAD.right, 100);
  const h = Math.max(canvas.height - PAD.top - PAD.bottom, 100);
  return Math.min(w / Math.max(b.w, 1), h / Math.max(b.h, 1));
}

// ---- spacing ----------------------------------------------------------------------------

export interface FitNode {
  id: string;
  /** The point's own width (its caption apart). */
  size: number;
  /** Width and height with its caption, which hangs under it. */
  w: number;
  h: number;
}

export interface FitEdge {
  id: string;
  source: string;
  target: string;
  weight: number;
  /** The amount written on it. */
  label: string;
  /** How far above its line the amount stands (`EdgeWords.labelDy`). */
  labelDy?: number;
  /** A fan's comb: how far from its unshared end it turns (`buildDisplay`). */
  turn?: number;
}

/** The usual room between two rows, two columns and two lines: between columns there is a place
 * for a fan's trunk, and for an amount between two points when one wears the ring of a label. */
export const USUAL = { nodeSep: 28, rankSep: 130, edgeSep: 18 };
/** A graph of up to this many points is drawn larger, and its points further apart, where the
 * canvas has the room: three points took a third of it. */
export const FEW_NODES = 12;
/** How large captions may be drawn by a view the app works out: a little over the page's text for
 * a graph of a few points, else no larger than it. */
export function maxFitZoom(nodes: number): number {
  return (nodes <= FEW_NODES ? 16 : 14) / CAPTION_UNITS;
}
/** The most a graph of a few points is stretched, across and down, to use the canvas. */
const SPREAD = { x: 1.6, y: 1.5 };
/** The share of the canvas it is stretched to. */
const SPREAD_TO = 0.94;
/** The room between two rows, the usual first, then ever closer. */
const ROWS = [USUAL.nodeSep, 20, 12, 6];
/** Larger graphs keep the usual spacing: no closer one would show them whole. */
const TIGHTEN_MAX_NODES = 40;
/** The least room between the captions of two columns, and beside an amount on its line. */
const COLUMN_GAP = 26;
const AMOUNT_ROOM = 18;
/** The same two, as close as they go: tried last, where text is drawn a little wider than usual
 * (another browser, another font size) and the usual room no longer shows a small graph whole. */
const TIGHT = { gap: 12, room: 8 };
const ROOMY = { gap: COLUMN_GAP, room: AMOUNT_ROOM };
/** A comb's line needs this much beside its turn between its two points. */
const COMB_ROOM = 8;
/** A line between two points no further apart up or down than this runs level. */
const LEVEL = 16;

export type Positions = Map<string, { x: number; y: number }>;

/** Where a point and its caption are drawn: the caption under the point. */
export function pointBox(n: FitNode, at: { x: number; y: number }): Box {
  return { x1: at.x - n.w / 2, x2: at.x + n.w / 2, y1: at.y - n.size / 2, y2: at.y - n.size / 2 + n.h };
}

export function extentOf(nodes: readonly FitNode[], at: Positions): { w: number; h: number } {
  const boxes = nodes.map((n) => pointBox(n, at.get(n.id)!));
  if (boxes.length === 0) return { w: 0, h: 0 };
  return {
    w: Math.max(...boxes.map((b) => b.x2)) - Math.min(...boxes.map((b) => b.x1)),
    h: Math.max(...boxes.map((b) => b.y2)) - Math.min(...boxes.map((b) => b.y1)),
  };
}

/** How long a line has to be from point to point for its amount, or its comb, to have its place. */
export function lineNeeds(e: FitEdge, source: FitNode, target: FitNode, slopes = false, room = AMOUNT_ROOM): number {
  const [s, t] = [source.size / 2, target.size / 2];
  if (e.turn !== undefined) {
    // The comb's trunk clears the shared point; the amount, on the stub, clears its caption too.
    const [end, shared] = e.turn < 0 ? [t, source] : [s, target];
    // Between the two points there is room for the comb's turn, else the line is drawn another way.
    return Math.max(Math.abs(e.turn) + shared.size / 2 + room, Math.abs(e.turn) + s + t + COMB_ROOM, end + labelWidth(e.label) + shared.w / 2 + 2 * room);
  }
  // Level, its amount is above both captions; at a slope it has to sit between them.
  return (slopes ? (source.w + target.w) / 2 : s + t) + labelWidth(e.label) + room;
}

/** The points by column (dagre gives a column one x), from left to right. */
function columnsOf(nodes: readonly FitNode[], at: Positions): FitNode[][] {
  const by = new Map<number, FitNode[]>();
  for (const n of nodes) {
    const x = Math.round(at.get(n.id)!.x);
    (by.get(x) ?? by.set(x, []).get(x)!).push(n);
  }
  return [...by].sort((a, b) => a[0] - b[0]).map(([, c]) => c);
}

/** Dagre's layout with the room `nodeSep` kept between the captions of a column and the points
 * under them (dagre keeps it between boxes centred on the points; a caption hangs below). The
 * column's largest point stays where it is, so the main trail stays a line. */
function place(nodes: readonly FitNode[], edges: readonly FitEdge[], nodeSep: number): Positions {
  const answer = layoutAnswer({
    id: 0,
    options: { rankDir: "LR", ...USUAL, nodeSep },
    nodes: nodes.map((n) => ({ id: n.id, w: n.w, h: n.h })),
    edges: edges.map(({ id, source, target, weight }) => ({ id, source, target, weight })),
  });
  if ("error" in answer) throw new Error(answer.error);
  const at: Positions = new Map(answer.positions.map(([id, x, y]) => [id, { x, y }]));
  for (const column of columnsOf(nodes, at)) {
    column.sort((a, b) => at.get(a.id)!.y - at.get(b.id)!.y);
    const fixed = column.reduce((k, n, i) => (n.size > column[k]!.size ? i : k), 0);
    for (let i = fixed + 1; i < column.length; i++) {
      const p = at.get(column[i]!.id)!;
      const above = pointBox(column[i - 1]!, at.get(column[i - 1]!.id)!);
      p.y = Math.max(p.y, above.y2 + nodeSep + column[i]!.size / 2);
    }
    for (let i = fixed - 1; i >= 0; i--) {
      const n = column[i]!;
      const p = at.get(n.id)!;
      const below = pointBox(column[i + 1]!, at.get(column[i + 1]!.id)!);
      p.y = Math.min(p.y, below.y1 - nodeSep - n.h + n.size / 2);
    }
  }
  return at;
}

/** Room kept between an amount and a caption or another amount beside it. */
const AMOUNT_APART = 2;
/** How much further apart two columns are tried at a time. */
const WIDEN = 4;

/** Whether the amounts of the lines from column to column are all clear, the columns `gap` apart:
 * of the points and captions of both, of each other, and no line runs through a caption. */
function amountsClear(lines: readonly { e: FitEdge; s: FitNode; t: FitNode; right: boolean }[], left: readonly FitNode[], right: readonly FitNode[], at: Positions, gap: number): boolean {
  const pos = (n: FitNode, isRight: boolean) => ({ x: isRight ? gap : 0, y: at.get(n.id)!.y });
  const parts = [...left.map((n) => ({ n, p: pos(n, false) })), ...right.map((n) => ({ n, p: pos(n, true) }))].map(({ n, p }) => {
    const all = pointBox(n, p);
    const under = p.y + n.size / 2;
    return { id: n.id, all, boxes: [{ x1: p.x - n.size / 2, x2: p.x + n.size / 2, y1: all.y1, y2: under }, { ...all, y1: under }].map(untilted) };
  });
  const set: Tilted[] = [];
  for (const { e, s, t, right: forward } of lines) {
    const [a, b] = [pos(s, forward ? false : true), pos(t, forward)];
    if (e.label) {
      const amount = amountOn(e.label, e.labelDy ?? -8, a, b);
      if (parts.some((q) => q.boxes.some((box) => tiltedMeet(amount, box, AMOUNT_APART)))) return false;
      if (set.some((o) => tiltedMeet(amount, o, AMOUNT_APART))) return false;
      set.push(amount);
    }
    for (let k = 1; k < 20; k++) {
      const p = { x: a.x + ((b.x - a.x) * k) / 20, y: a.y + ((b.y - a.y) * k) / 20 };
      if (parts.some((q) => q.id !== s.id && q.id !== t.id && p.x > q.all.x1 && p.x < q.all.x2 && p.y > q.all.y1 && p.y < q.all.y2)) return false;
    }
  }
  return true;
}

/** The columns brought closer until the graph is no wider than `width`, or as close as they go. */
function closeColumns(nodes: readonly FitNode[], edges: readonly FitEdge[], at: Positions, width: number, slopes: boolean, by = ROOMY): Positions {
  const columns = columnsOf(nodes, at);
  const x = columns.map((c) => at.get(c[0]!.id)!.x);
  const halves = columns.map((c) => Math.max(...c.map((n) => n.w)) / 2);
  const of = new Map(columns.flatMap((c, i) => c.map((n) => [n.id, { n, i }] as const)));
  const least = columns.map((_, i) => (i === 0 ? 0 : halves[i - 1]! + halves[i]! + by.gap));
  // With every amount between two points: as far apart as that takes, tried from the closest on.
  const furthest = [...least];
  const lines: { e: FitEdge; s: FitNode; t: FitNode; right: boolean }[][] = columns.map(() => []);
  for (const e of edges) {
    const [s, t] = [of.get(e.source)!, of.get(e.target)!];
    const k = Math.max(s.i, t.i);
    // Between two columns side by side; a longer line has room to spare.
    if (Math.abs(s.i - t.i) !== 1) continue;
    // A comb's stubs are level: its own length holds its turn and its amount.
    const slope = e.turn === undefined && Math.abs(at.get(e.source)!.y - at.get(e.target)!.y) > LEVEL;
    least[k] = Math.max(least[k]!, lineNeeds(e, s.n, t.n, false, by.room) - (slope && slopes ? by.room : 0));
    furthest[k] = Math.max(furthest[k]!, lineNeeds(e, s.n, t.n, slopes && slope, by.room));
    if (e.turn === undefined) lines[k]!.push({ e, s: s.n, t: t.n, right: t.i > s.i });
  }
  if (slopes)
    for (let k = 1; k < columns.length; k++) {
      while (least[k]! < furthest[k]! && !amountsClear(lines[k]!, columns[k - 1]!, columns[k]!, at, least[k]!)) least[k] = Math.min(furthest[k]!, least[k]! + WIDEN);
    }
  // A line too short for its amount at the usual spacing gets the room it needs.
  const usual = x.map((v, i) => (i === 0 ? 0 : Math.max(v - x[i - 1]!, least[i]!)));
  const spare = usual.map((u, i) => u - least[i]!);
  const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
  const most = sum(spare);
  const wide = extentOf(nodes, at).w + sum(usual) - (x[x.length - 1]! - x[0]!);
  const share = most > 0 ? Math.min(1, Math.max(0, wide - width) / most) : 0;
  const out: Positions = new Map();
  let now = x[0] ?? 0;
  columns.forEach((c, i) => {
    now += usual[i]! - share * spare[i]!;
    for (const n of c) out.set(n.id, { x: now, y: at.get(n.id)!.y });
  });
  return out;
}

/** A graph of a few points moved apart to use the canvas at its largest zoom, never past it. */
function spread(nodes: readonly FitNode[], at: Positions, canvas: { width: number; height: number }): Positions {
  if (nodes.length === 0 || nodes.length > FEW_NODES) return at;
  const zoom = maxFitZoom(nodes.length);
  const now = extentOf(nodes, at);
  const xs = [...at.values()].map((p) => p.x);
  const ys = [...at.values()].map((p) => p.y);
  const by = (reach: number, extent: number, room: number, most: number) =>
    reach < 1 ? 1 : Math.min(most, Math.max(1, ((room * SPREAD_TO) / zoom - (extent - reach)) / reach));
  const kx = by(Math.max(...xs) - Math.min(...xs), now.w, canvas.width - PAD.left - PAD.right, SPREAD.x);
  const ky = by(Math.max(...ys) - Math.min(...ys), now.h, canvas.height - PAD.top - PAD.bottom, SPREAD.y);
  return new Map([...at].map(([id, p]) => [id, { x: p.x * kx, y: p.y * ky }]));
}

/** Every route under the straight one, higher than the canvas is: its columns further apart, up to
 * `SPACED` times, where that costs no size, so the names have room beside the points. */
function spaceOut(nodes: readonly FitNode[], at: Positions): Positions {
  const [e, c] = [extentOf(nodes, at), REFERENCE_CANVAS];
  const by = Math.min(SPACED, (e.h * (c.width - PAD.left - PAD.right)) / (c.height - PAD.top - PAD.bottom) / Math.max(1, e.w));
  return by <= 1 ? at : new Map([...at].map(([id, p]) => [id, { x: p.x * by, y: p.y }]));
}
const SPACED = 1.8;

/** How much higher a name may stand to clear a larger point beside its own (px on screen). */
const OVER_NEXT = 14;

/** Whether a graph laid out so is read whole on the canvas. */
export function fitsReadable(nodes: readonly FitNode[], at: Positions, canvas = REFERENCE_CANVAS): boolean {
  const e = extentOf(nodes, at);
  // A few units over: the paper behind a caption reaches that far past its words.
  // Columns set to the exact width come out a rounding error over it.
  return fitZoom({ w: e.w + 4, h: e.h + 4 }, canvas) >= MIN_READABLE_ZOOM - 1e-6;
}

/** The graph laid out: at the usual spacing where it is read whole on the canvas (or is too large
 * to be), else its rows and columns only as close as that takes. `main`: the main route straight
 * across and every other point under it (lib/mainRows.ts), instead of dagre's places. */
export function layoutToFit(nodes: readonly FitNode[], edges: readonly FitEdge[], canvas = REFERENCE_CANVAS, over = true, main?: Rows): Positions {
  const set = (gap: number) => (main ? placeRows(nodes, edges, main, gap) : place(nodes, edges, gap));
  // The straight route's side rows stand closer: nothing is ever written between them.
  const first = main ? ROWS[1]! : USUAL.nodeSep;
  const usual = set(first);
  const fits = (at: Positions) => fitsReadable(nodes, at, canvas);
  if (main && nodes.length > SMALL_GRAPH_NODES)
    return spaceOut(nodes, main.wrapped ? placeWrapped(nodes, edges, main, first, (at) => fitZoom(extentOf(nodes, at), REFERENCE_CANVAS)) : usual);
  if (nodes.length > TIGHTEN_MAX_NODES || fits(usual)) return spread(nodes, usual, REFERENCE_CANVAS);
  let best = usual;
  // The amounts of sloping lines between the captions; where that is too wide, over them (only
  // with `over`). Then the same with the least room.
  for (const by of [ROOMY, TIGHT])
    for (const slopes of over ? [true, false] : [true])
      for (const nodeSep of ROWS) {
        const rows = nodeSep === first ? usual : set(nodeSep);
        // Columns no closer than the rows' height makes worth it: the zoom is the smaller of the two.
        const zoom = Math.min(MIN_READABLE_ZOOM, fitZoom({ w: 1, h: extentOf(nodes, rows).h }, canvas));
        const at = closeColumns(nodes, edges, rows, (canvas.width - PAD.left - PAD.right) / zoom - 4, slopes, by);
        if (fits(at)) return spread(nodes, at, canvas);
        if (fitZoom(extentOf(nodes, at), canvas) > fitZoom(extentOf(nodes, best), canvas) + 0.02) best = at;
      }
  return nodes.length <= SMALL_GRAPH_NODES ? best : usual;
}

// ---- captions where the view is too small for all of them -------------------------------------

/** A caption to draw over the graph, the most important first. */
export interface CaptionItem {
  id: string;
  /** Its point on the canvas, and half the point's height there. */
  x: number;
  y: number;
  r: number;
  /** The caption's size on screen. */
  w: number;
  h: number;
  /** Its size with the same words set another way (a name on one line or on two). */
  other?: { w: number; h: number };
  /** The same caption with less in it (the name without its amount): drawn where all of it has no room. */
  less?: { w: number; h: number };
  /** The start's: it says "Start", so beside another point it is still not that one's name. */
  start?: boolean;
  /** A bare address no label names, off the main route: its name may give way to two amounts. */
  plain?: boolean;
  /** One that is never left out while there is room anywhere: what is chosen, the start, a point a
   * label names, the main route with the answer's own end. */
  key?: boolean;
  /** It holds a large part of the money: named from further off. */
  large?: boolean;
}

/** A thin line from a caption to its point. */
export interface CaptionLine {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

export interface PlacedCaption {
  id: string;
  /** Its top left corner on the canvas. */
  x: number;
  y: number;
  /** Drawn with less in it (`CaptionItem.less`). */
  less?: boolean;
  /** Drawn in its other shape (`CaptionItem.other`). */
  other?: boolean;
  /** Where the caption stands apart from its point: the line that ties the two. */
  line?: CaptionLine;
}

/** Room between a caption and its own point, and around every caption. */
const GAP = 4;
const APART = 3;
/** And over the next point down, which its own caption's paper keeps clear already. */
const POINT_APART = 1;
/** The same to its sides, where two captions would read as one line. */
const APART_BESIDE = 8;
/** A caption stays this far inside the canvas. */
const EDGE = 4;

/** Room over and under a caption that stands away from under its own point: closer to the next
 *  caption than this, the two read as one block of four lines between two points. */
const STACK = 12;

/** How far under a point a caption is read as that point's. */
const UNDER = 18;

/** The place right under a point, where its own caption stands. */
function underOf(box: Box): Box {
  return { x1: box.x1, y1: box.y2, x2: box.x2, y2: box.y2 + UNDER };
}

/** How far a caption that is not centred on its point stays from any other point, in px. */
const OFF_OTHERS = 12;

/** A caption set: its box, whether it stands away from under its own point, and with less in it. */
interface SetCaption {
  c: CaptionItem;
  box: Box;
  away: boolean;
  less: boolean;
  other?: boolean;
  line?: CaptionLine;
}

/** From so many names on the canvas, those of bare addresses give way to the lines. */
const MANY_NAMES = 30;

/** How far a caption tied to its point by a line stands from it, sideways and up or down. */
const LINE_OUT = [OFF_OTHERS + 4, 32, 56, 84, 116, 150, 190];
const LINE_UP = [0, 26, 52, 78, 104, 140, 180];
/** The most such captions beside those that must be named (`CaptionItem.key`). */
const LINES_MOST = 12;
/** And how far off they may stand: a long line across the graph reads worse than a name left out. */
const LINE_REACH = 90;
/** One that must be named may stand a little further off, no more: lines across the whole graph were the noise
 * they were meant to avoid, and its name is under the pointer (ADR-0188). */
const LINE_REACH_KEY = 130;
/** Unless it holds a large part of the money. */
const LINE_REACH_LARGE = 260;
/** The same where the points are too small to be told apart (under `LINE_OFF` px). */
const LINE_REACH_SMALL = 150;
/** The line keeps this far off other points, where points are drawn large enough to be told apart. */
const LINE_OFF = 1.5;

/** Whether a line passes through a box. */
export const lineMeets = (l: CaptionLine, b: Box): boolean => lineInside(l, b) > 0;

/** How much of a line a box covers, in px. */
function lineInside(l: CaptionLine, b: Box): number {
  let [from, to] = [0, 1];
  for (const [p, d, lo, hi] of [
    [l.x1, l.x2 - l.x1, b.x1, b.x2],
    [l.y1, l.y2 - l.y1, b.y1, b.y2],
  ] as const) {
    if (d === 0) {
      if (p <= lo || p >= hi) return 0;
      continue;
    }
    const [a, z] = [(lo - p) / d, (hi - p) / d];
    from = Math.max(from, Math.min(a, z));
    to = Math.min(to, Math.max(a, z));
  }
  return from < to ? (to - from) * Math.hypot(l.x2 - l.x1, l.y2 - l.y1) : 0;
}

/** Whether two lines cross. */
function linesCross(a: CaptionLine, b: CaptionLine): boolean {
  const side = (l: CaptionLine, x: number, y: number) => Math.sign((l.x2 - l.x1) * (y - l.y1) - (l.y2 - l.y1) * (x - l.x1));
  return side(a, b.x1, b.y1) !== side(a, b.x2, b.y2) && side(b, a.x1, a.y1) !== side(b, a.x2, a.y2);
}

/** Where each caption goes: under its point, else over it, else beside it; left out where it would
 * touch another caption, a point, something in `avoid` (the legend) or the canvas's edge. Then a
 * caption left out, or without its amount, is tried again where one other caption can make room for
 * it by going to another place of its own: nothing set is ever lost for it. What still has no place
 * by its point stands further off, tied to it by a line: those that must be named at once, before
 * lesser ones take the room, then a few more. */
export function placeCaptions(
  items: readonly CaptionItem[],
  points: readonly { id: string; box: Box }[],
  canvas: { width: number; height: number },
  avoid: readonly Box[] = [],
  /** The graph's lines: a caption takes the first place that covers the least of them. */
  under: readonly CaptionLine[] = [],
): PlacedCaption[] {
  const covers = (b: Box) => Math.round(under.reduce((n, l) => n + lineInside(l, b), 0));
  // So many points that a name is no longer missed: a bare address's goes unless it has a clear place.
  const many = items.length >= MANY_NAMES;
  const set = new Map<string, SetCaption>();
  /** The places of a caption clear of all but the other captions, the best first. */
  const places = (c: CaptionItem, less: boolean): SetCaption[] => {
    const all = [...placesOf(c, less, less ? c.less! : c), ...(!less && c.other ? placesOf(c, less, c.other).map((p) => ({ ...p, other: true })) : [])];
    if (under.length === 0) return all;
    const ranked = all.map((p) => ({ p, n: covers(p.box) })).sort((a, b) => a.n - b.n);
    return (c.plain && many ? ranked.filter((r) => r.n === 0) : ranked).map((r) => r.p);
  };
  const placesOf = (c: CaptionItem, less: boolean, { w, h }: { w: number; h: number }): SetCaption[] => {
    // Half its point's width: a run of addresses is wider than high.
    const own = points.find((q) => q.id === c.id)?.box;
    const rx = own ? Math.max(c.r, (own.x2 - own.x1) / 2) : c.r;
    // Under or over its point, moved in from the canvas's side where it would be cut, or pushed to
    // one side with an end of it still at the point.
    const mid = Math.max(EDGE, Math.min(canvas.width - EDGE - w, c.x - w / 2));
    const sides = [mid, Math.min(mid, c.x + c.r - w), Math.max(mid, c.x - c.r)];
    const all = [
      ...sides.map((x) => ({ x, y: c.y + c.r + GAP, away: false })),
      ...sides.map((x) => ({ x, y: c.y - c.r - GAP - h, away: true })),
      { x: c.x + rx + GAP, y: c.y - h / 2, away: true },
      { x: c.x - rx - GAP - w, y: c.y - h / 2, away: true },
      // Over a larger neighbour's top as well: the start beside a point on the straight main route.
      { x: mid, y: c.y - c.r - GAP - h - OVER_NEXT, away: true },
    ];
    return all.flatMap((p) => {
      if (p.x < EDGE || p.y < EDGE || p.x + w > canvas.width - EDGE || p.y + h > canvas.height - EDGE) return [];
      const box = { x1: p.x, y1: p.y, x2: p.x + w, y2: p.y + h };
      const b = roomOf(box);
      if (avoid.some((t) => overlap(b, t)) || points.some((q) => q.id !== c.id && overlap({ ...b, y1: box.y1 - POINT_APART, y2: box.y2 + POINT_APART }, q.box))) return [];
      // Away from under its own point, a caption never stands where another point's own would:
      // right under that point it is read as that point's name.
      if (p.away && points.some((q) => q.id !== c.id && overlap(b, underOf(q.box)))) return [];
      // Pushed to one side or beside its point, it keeps off every other one: a name that close to
      // another point is read as that one's.
      if (!c.start && p.x !== mid && points.some((q) => q.id !== c.id && between(box, q.box) < OFF_OTHERS)) return [];
      return [{ c, box, away: p.away, less }];
    });
  };
  /** The captions set that one would be too close to. */
  const inWay = (p: SetCaption) =>
    [...set.values()].filter((t) => {
      if (t.c.id === p.c.id) return false;
      if ((t.line && (lineMeets(t.line, p.box) || (p.line && linesCross(t.line, p.line)))) || (p.line && lineMeets(p.line, t.box))) return true;
      // Two captions one over the other, one of them not under its own point, keep a clear gap.
      return overlap(roomOf(p.box), t.box) || ((p.away || t.away) && overlap({ ...p.box, y1: p.box.y1 - STACK, y2: p.box.y2 + STACK }, t.box));
    });
  const clear = (c: CaptionItem, less: boolean) => places(c, less).find((p) => inWay(p).length === 0);
  /** The nearest clear place further off, with a line to the point; `off`: one over none of the graph's lines. */
  const tied = (c: CaptionItem, less: boolean, off = false): SetCaption | undefined => {
    const { w, h } = less ? c.less! : c;
    const own = points.find((q) => q.id === c.id)?.box;
    const rx = own ? (own.x2 - own.x1) / 2 : c.r;
    const all = LINE_OUT.flatMap((out) => LINE_UP.flatMap((up) => [1, -1].flatMap((side) => (up === 0 ? [0] : [up, -up]).map((dy) => ({ out, dy, side })))));
    all.sort((a, b) => Math.hypot(a.out, a.dy) - Math.hypot(b.out, b.dy));
    const reach = c.key ? Math.max(c.large ? LINE_REACH_LARGE : LINE_REACH_KEY, c.r >= LINE_OFF ? 0 : LINE_REACH_SMALL) : c.r >= LINE_OFF ? LINE_REACH : LINE_REACH_SMALL;
    if (c.plain && many) return undefined;
    for (const { out, dy, side } of all) {
      if (Math.hypot(out, dy) > reach) break;
      const x = side > 0 ? c.x + rx + out : c.x - rx - out - w;
      const y = c.y + dy - h / 2;
      if (x < EDGE || y < EDGE || x + w > canvas.width - EDGE || y + h > canvas.height - EDGE) continue;
      const box = { x1: x, y1: y, x2: x + w, y2: y + h };
      const line = { x1: side > 0 ? box.x1 : box.x2, y1: c.y + dy, x2: c.x + side * rx, y2: c.y };
      if (avoid.some((t) => overlap(roomOf(box), t) || lineMeets(line, t))) continue;
      // A point drawn over this one is met by any line to it.
      const by = c.r >= LINE_OFF ? LINE_OFF : 0;
      if (points.some((q) => q.id !== c.id && (between(box, q.box) < OFF_OTHERS || (by > 0 && !(own && overlap(own, q.box)) && lineMeets(line, { x1: q.box.x1 - by, y1: q.box.y1 - by, x2: q.box.x2 + by, y2: q.box.y2 + by }))))) continue;
      if (off && covers(box) > 0) continue;
      const p = { c, box, away: true, less, line };
      if (inWay(p).length === 0) return p;
    }
    return undefined;
  };
  const inView = items.filter((c) => c.x >= 0 && c.y >= 0 && c.x <= canvas.width && c.y <= canvas.height);
  // Names before amounts: what has no room with its amount keeps its name. One that must be named
  // rather stands further off than without its amount.
  for (const c of inView) {
    const p = clear(c, false) ?? (c.key ? tied(c, false) : undefined) ?? (c.less && (clear(c, true) ?? (c.key ? tied(c, true) : undefined)));
    if (p) set.set(c.id, p);
  }
  /** Sets `c` where one caption in its way finds another place; false where none does. */
  const makeRoom = (c: CaptionItem, less: boolean): boolean => {
    const before = set.get(c.id);
    for (const p of places(c, less)) {
      const [other, more] = inWay(p);
      if (more) continue;
      set.set(c.id, p);
      const to = other && clear(other.c, other.less);
      if (!other || to) {
        if (to) set.set(other!.c.id, to);
        return true;
      }
      if (before) set.set(c.id, before);
      else set.delete(c.id);
    }
    return false;
  };
  // Twice: what moved may have left room for another.
  for (const less of [true, false, true, false])
    for (const c of inView) {
      const now = set.get(c.id);
      if (less ? !now : now?.less ?? true) makeRoom(c, less && c.less !== undefined);
    }
  // A bare address's name is let go, the last first, where that gives two amounts or more a place.
  const count = () => [...set.values()].reduce((n, p) => n + (p.less ? 1 : 2), 0);
  for (const c of [...inView].reverse()) {
    if (!c.plain || !set.has(c.id)) continue;
    const before = new Map(set);
    const had = count();
    set.delete(c.id);
    for (const o of inView) if (set.get(o.id)?.less) makeRoom(o, false);
    if (count() > had) continue;
    set.clear();
    for (const [id, p] of before) set.set(id, p);
  }
  let lines = 0;
  for (const c of inView) {
    if (lines >= LINES_MOST && !c.key) continue;
    const now = set.get(c.id);
    if (now && !now.less) continue;
    set.delete(c.id);
    const p = tied(c, false) ?? now ?? (c.less && tied(c, true));
    if (p) set.set(c.id, p);
    if (p?.line) lines++;
  }
  // What still stands over a line of the graph goes where it covers less of them, if there is such a
  // place: by its point, another caption making room for it, else further off, tied to its point and
  // over none. Twice, as what moved may have left room.
  const clearOfLines = (p: SetCaption) => covers(p.box) === 0;
  for (const c of many ? [] : [...inView, ...inView]) {
    const now = set.get(c.id);
    if (!now || now.line || clearOfLines(now)) continue;
    // The places come with the least covered first.
    for (const p of places(c, now.less)) {
      if (covers(p.box) >= covers(now.box)) break;
      const [other, more] = inWay(p);
      if (more) continue;
      set.set(c.id, p);
      if (!other) break;
      const to = places(other.c, other.less).find((q) => inWay(q).length === 0 && covers(p.box) + covers(q.box) < covers(now.box) + covers(other.box)) ?? (lines < LINES_MOST ? tied(other.c, other.less, true) : undefined);
      if (to) {
        set.set(other.c.id, to);
        if (to.line && !other.line) lines++;
        break;
      }
      set.set(c.id, now);
    }
    if (clearOfLines(set.get(c.id)!) || lines >= LINES_MOST) continue;
    const far = tied(c, now.less, true);
    if (far) {
      set.set(c.id, far);
      lines++;
    }
  }
  return inView.flatMap((c) => {
    const p = set.get(c.id);
    return p ? [{ id: c.id, x: p.box.x1, y: p.box.y1, ...(p.less ? { less: true } : {}), ...(p.other ? { other: true } : {}), ...(p.line ? { line: p.line } : {}) }] : [];
  });
}

/** The gap between two boxes: 0 where they touch. */
const between = (a: Box, b: Box) => Math.hypot(Math.max(b.x1 - a.x2, 0, a.x1 - b.x2), Math.max(b.y1 - a.y2, 0, a.y1 - b.y2));

/** A caption's box with the room kept around it. */
const roomOf = (b: Box): Box => ({ x1: b.x1 - APART_BESIDE, y1: b.y1 - APART, x2: b.x2 + APART_BESIDE, y2: b.y2 + APART });

// ---- an empty place ---------------------------------------------------------------------------

/** How far apart the places tried for a box are. */
const PLACE_STEP = 16;
/** Room kept between that box and what is drawn. */
const PLACE_APART = 8;

/** Whether a box is over none of these. */
export const clearOf = (b: Box, boxes: readonly Box[], lines: readonly CaptionLine[]): boolean => !boxes.some((o) => overlap(b, o)) && !lines.some((l) => lineMeets(l, b));

/** The place for a box of this size over nothing that is drawn (points, captions, amounts, lines), the nearest to
 * the canvas's bottom left corner; null where there is none. */
export function emptyPlace(size: { w: number; h: number }, canvas: { width: number; height: number }, boxes: readonly Box[], lines: readonly CaptionLine[], margin = 12): { x: number; y: number } | null {
  const [right, low] = [canvas.width - margin - size.w, canvas.height - margin - size.h];
  let best: { x: number; y: number } | null = null;
  let least = Infinity;
  for (let y = low; y >= margin; y -= PLACE_STEP)
    for (let x = margin; x <= right; x += PLACE_STEP) {
      const far = Math.hypot(x - margin, low - y);
      if (far >= least) break;
      const b = { x1: x - PLACE_APART, y1: y - PLACE_APART, x2: x + size.w + PLACE_APART, y2: y + size.h + PLACE_APART };
      if (!clearOf(b, boxes, lines)) continue;
      best = { x, y };
      least = far;
      break;
    }
  return best;
}

// ---- the bar on a point ---------------------------------------------------------------------

/** How far the bar moves along a side at a time, looking for a clear place. */
const SLIDE = 12;

export type BarSide = "above" | "below" | "right" | "left";
const area = (a: Box, b: Box) => Math.max(0, Math.min(a.x2, b.x2) - Math.max(a.x1, b.x1)) * Math.max(0, Math.min(a.y2, b.y2) - Math.max(a.y1, b.y1));

/** Where the bar of a point goes: beside the point with its name (`own`), inside the canvas, on the
 * first side where it covers nothing in `avoid` (the other points and their names, the legend),
 * else where it covers least. It never covers the point it is for while a side has the room;
 * `stay`: the side it is on now, kept while that is as clear. */
export function placeBar(size: { w: number; h: number }, own: Box, canvas: { width: number; height: number }, avoid: readonly Box[], stay?: BarSide): { x: number; y: number; side: BarSide } {
  const into = (v: number, most: number) => Math.max(EDGE, Math.min(most - EDGE, v));
  const cx = (own.x1 + own.x2) / 2 - size.w / 2;
  const cy = (own.y1 + own.y2) / 2 - size.h / 2;
  // Beside its point's middle first, then slid along that side, as long as it still touches it.
  const slides = [0];
  for (let k = SLIDE; k <= (size.w + own.x2 - own.x1) / 2; k += SLIDE) slides.push(k, -k);
  const reach = (side: BarSide) => (side === "above" || side === "below" ? (size.w + own.x2 - own.x1) / 2 : (size.h + own.y2 - own.y1) / 2);
  const at = (side: BarSide, k: number): [number, number] =>
    side === "above" ? [cx + k, own.y1 - GAP - size.h] : side === "below" ? [cx + k, own.y2 + GAP] : side === "right" ? [own.x2 + GAP, cy + k] : [own.x1 - GAP - size.w, cy + k];
  const sides: BarSide[] = ["above", "below", "right", "left"];
  let best: { x: number; y: number; side: BarSide } | null = null;
  let least = Infinity;
  for (const k of slides)
    for (const side of stay ? [stay, ...sides.filter((s) => s !== stay)] : sides) {
      if (Math.abs(k) > reach(side)) continue;
      const [ax, ay] = at(side, k);
      const x = into(ax, canvas.width - size.w);
      const y = into(ay, canvas.height - size.h);
      const box = { x1: x, y1: y, x2: x + size.w, y2: y + size.h };
      const covers = avoid.reduce((sum, a) => sum + area(box, a), 0) + 20 * area(box, own);
      if (covers < least) {
        least = covers;
        best = { x, y, side };
      }
      if (covers === 0) return best!;
    }
  return best!;
}
