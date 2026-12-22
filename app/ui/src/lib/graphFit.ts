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

import { CAPTION_UNITS, MIN_CAPTION_PX, labelWidth } from "./graph";
import { layoutAnswer } from "../components/layoutWork";

export interface Box {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

const overlap = (a: Box, b: Box) => a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2;

/** Room around the graph; more at the bottom, where the legend's button is. A view the app works
 * out never puts a caption closer to the canvas's edge than this. */
export const PAD = { top: 20, bottom: 58, left: 24, right: 24 };
/** Views the app works out never draw a caption smaller than `MIN_CAPTION_PX`. */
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

/** The columns brought closer until the graph is no wider than `width`, or as close as they go. */
function closeColumns(nodes: readonly FitNode[], edges: readonly FitEdge[], at: Positions, width: number, slopes: boolean, by = ROOMY): Positions {
  const columns = columnsOf(nodes, at);
  const x = columns.map((c) => at.get(c[0]!.id)!.x);
  const halves = columns.map((c) => Math.max(...c.map((n) => n.w)) / 2);
  const of = new Map(columns.flatMap((c, i) => c.map((n) => [n.id, { n, i }] as const)));
  const least = columns.map((_, i) => (i === 0 ? 0 : halves[i - 1]! + halves[i]! + by.gap));
  for (const e of edges) {
    const [s, t] = [of.get(e.source)!, of.get(e.target)!];
    const k = Math.max(s.i, t.i);
    // Between two columns side by side; a longer line has room to spare.
    if (Math.abs(s.i - t.i) === 1) least[k] = Math.max(least[k]!, lineNeeds(e, s.n, t.n, slopes && Math.abs(at.get(e.source)!.y - at.get(e.target)!.y) > LEVEL, by.room));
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

/** Whether a graph laid out so is read whole on the canvas. */
export function fitsReadable(nodes: readonly FitNode[], at: Positions, canvas = REFERENCE_CANVAS): boolean {
  const e = extentOf(nodes, at);
  // A few units over: the paper behind a caption reaches that far past its words.
  return fitZoom({ w: e.w + 4, h: e.h + 4 }, canvas) >= MIN_READABLE_ZOOM;
}

/** The graph laid out: at the usual spacing where it is read whole on the canvas (or is too large
 * to be), else its rows and columns only as close as that takes. */
export function layoutToFit(nodes: readonly FitNode[], edges: readonly FitEdge[], canvas = REFERENCE_CANVAS, over = true): Positions {
  const usual = place(nodes, edges, USUAL.nodeSep);
  const fits = (at: Positions) => fitsReadable(nodes, at, canvas);
  if (nodes.length > TIGHTEN_MAX_NODES || fits(usual)) return spread(nodes, usual, REFERENCE_CANVAS);
  let best = usual;
  // The amounts of sloping lines between the captions; where that is too wide, over them (only
  // with `over`). Then the same with the least room.
  for (const by of [ROOMY, TIGHT])
    for (const slopes of over ? [true, false] : [true])
      for (const nodeSep of ROWS) {
        const rows = nodeSep === USUAL.nodeSep ? usual : place(nodes, edges, nodeSep);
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
  /** The same caption with less in it (the name without its amount): drawn where all of it has no room. */
  less?: { w: number; h: number };
}

export interface PlacedCaption {
  id: string;
  /** Its top left corner on the canvas. */
  x: number;
  y: number;
  /** Drawn with less in it (`CaptionItem.less`). */
  less?: boolean;
}

/** Room between a caption and its own point, and around every caption. */
const GAP = 4;
const APART = 3;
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

/** Where each caption goes: under its point, else over it, else beside it; left out where it would
 * touch another caption, a point, something in `avoid` (the legend) or the canvas's edge. */
export function placeCaptions(
  items: readonly CaptionItem[],
  points: readonly { id: string; box: Box }[],
  canvas: { width: number; height: number },
  avoid: readonly Box[] = [],
): PlacedCaption[] {
  const taken: Box[] = [...avoid];
  // Captions set so far, and whether each stands away from under its own point.
  const set: { box: Box; away: boolean }[] = [];
  const out: PlacedCaption[] = [];
  /** Sets a caption of that size where it is clear; false where it is nowhere. */
  const setOne = (c: CaptionItem, less: boolean): boolean => {
    const { w, h } = less ? c.less! : c;
    // Under or over its point, moved in from the canvas's side where it would be cut.
    const mid = Math.max(EDGE, Math.min(canvas.width - EDGE - w, c.x - w / 2));
    const places = [
      { x: mid, y: c.y + c.r + GAP },
      { x: mid, y: c.y - c.r - GAP - h },
      { x: c.x + c.r + GAP, y: c.y - h / 2 },
      { x: c.x - c.r - GAP - w, y: c.y - h / 2 },
    ];
    for (const [k, p] of places.entries()) {
      const b = { x1: p.x - APART, y1: p.y - APART, x2: p.x + w + APART, y2: p.y + h + APART };
      if (p.x < EDGE || p.y < EDGE || p.x + w > canvas.width - EDGE || p.y + h > canvas.height - EDGE) continue;
      if (taken.some((t) => overlap(b, t)) || points.some((q) => q.id !== c.id && overlap(b, q.box))) continue;
      // Away from under its own point, a caption never stands where another point's own would:
      // right under that point it is read as that point's name.
      if (k > 0 && points.some((q) => q.id !== c.id && overlap(b, underOf(q.box)))) continue;
      // Two captions one over the other, one of them not under its own point, keep a clear gap.
      const tall = { x1: b.x1, y1: p.y - STACK, x2: b.x2, y2: p.y + h + STACK };
      if (set.some((t) => (k > 0 || t.away) && overlap(tall, t.box))) continue;
      set.push({ box: { x1: p.x, y1: p.y, x2: p.x + w, y2: p.y + h }, away: k > 0 });
      taken.push({ x1: p.x, y1: p.y, x2: p.x + w, y2: p.y + h });
      out.push({ id: c.id, x: p.x, y: p.y, ...(less ? { less } : {}) });
      return true;
    }
    return false;
  };
  const inView = items.filter((c) => c.x >= 0 && c.y >= 0 && c.x <= canvas.width && c.y <= canvas.height);
  // Names before amounts: what has no room with its amount keeps its name.
  for (const c of inView) if (!setOne(c, false) && c.less) setOne(c, true);
  return out;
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
