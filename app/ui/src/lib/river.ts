// The money river (ADR-0041, "The money river"): the trace as bands whose width is the share of
// the traced amount they carry, one column per hop, so where most of the money went is seen at a
// glance. A layout of the graph the board already has (`Trace.graph`): no amount here is worked
// out anew. Widths use each line's seed equivalent (`equiv`), as the graph's line widths do.
//
// Smaller points of a column are drawn together as one "smaller flows" point, and only the
// largest RIVER_MAX_ENDS ends of leads get points of their own, so a busy trace stays readable; the Graph and Route views keep every point. Lines that go back to an earlier
// column (or loop to the same point) are not drawn as bands and are counted in `skipped`.

import { shortId } from "./format";
import { leadSpine } from "./graph";
import { type NodeStyleKey, nodeStyleKey } from "./meaning";
import { type MNode, type Trace, isAtStart, seedAmountAt } from "./model";
import { idInName, lineName, traceNames } from "./names";

/** Points carrying less than this share of the traced amount (basis points) join their
 * column's "smaller flows" point. */
export const RIVER_MIN_BP = 100;
/** At most this many points of their own in one column; the rest join "smaller flows". */
export const RIVER_MAX_PER_COLUMN = 8;
/** At most this many ends of leads drawn as points of their own in the whole river (the
 * largest); the others join their column's group, named as "N other endings" when it holds
 * nothing else. Beyond about ten ends the bands cross too often to follow. */
export const RIVER_MAX_ENDS = 10;
/** "Main routes only" keeps this many of the largest ends, each with its main way back to the
 * start (as the 3D view's, `MAIN_ROUTES` in lib/scene3d.ts). */
export const RIVER_MAIN_ROUTES = 8;
/** A trace with more points than this opens the River and the 3D view on "Main routes only"
 * (before: on a 270-address trace both were a tangle that told less than the table). */
export const MAIN_ROUTES_FROM = 60;

/** Whether a trace is large enough to open the River and the 3D view on its main routes. */
export function opensOnMainRoutes(t: Trace): boolean {
  return t.graph.nodes.length > MAIN_ROUTES_FROM;
}

/** At this many points or fewer, or one step from the start, a picture of shares or of rings has
 * nothing to add to the Story and the Graph. */
export const SMALL_FOR_PICTURES = 3;

/** Why the River and the 3D view have nothing to add for this trace, as the start of a sentence, or null. */
export function smallForPictures(t: Trace): string | null {
  const n = t.graph.nodes.length;
  if (n <= SMALL_FOR_PICTURES) return `This trace has only ${n} ${n === 1 ? "point" : "points"}`;
  if (t.graph.nodes.every((x) => x.hop <= 1)) return "This trace is one step long";
  return null;
}

/** "Main routes only": the points on the main way (each lead's spine, lib/graph.ts) from the
 * start to the `count` largest leads, and the start itself. */
export function mainRouteNodes(t: Trace, count = RIVER_MAIN_ROUTES): Set<string> {
  const keep = new Set<string>(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  const largest = t.leads
    .map((l, i) => ({ l, i }))
    .sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : a.i - b.i))
    .slice(0, count);
  for (const { i } of largest) for (const id of leadSpine(t, i).nodes) keep.add(id);
  return keep;
}

export interface RiverNode {
  /** A graph node id, or `other:<column>` for a column's smaller flows. */
  id: string;
  column: number;
  /** Graph nodes drawn here (one, or every smaller one of the column). */
  members: string[];
  name: string;
  style: NodeStyleKey | "other";
  /** The lead that ends here, if one does (the largest). */
  lead: number | null;
  /** The seed equivalent the point stands for (the larger of what came in and what left). */
  value: bigint;
  x: number;
  y: number;
  h: number;
}

export interface RiverBand {
  id: string;
  source: string;
  target: string;
  /** Graph lines drawn in this band. */
  edges: string[];
  value: bigint;
  /** Top of the band where it leaves the source and where it reaches the target. */
  y0: number;
  y1: number;
  /** Thickness. */
  h: number;
  x0: number;
  x1: number;
}

export interface RiverLayout {
  width: number;
  height: number;
  nodes: RiverNode[];
  bands: RiverBand[];
  columns: number;
  /** Lines not drawn: back to an earlier column or to the same point. */
  skipped: number;
}

export interface RiverSize {
  width: number;
  height: number;
  /** "Main routes only": the points drawn (the start is always); the rest of the trace is left out. */
  only?: ReadonlySet<string> | null;
  nodeWidth?: number;
  gap?: number;
  /** The thinnest band drawn, so a tiny flow can still be seen and chosen. */
  minBand?: number;
  /** false: points stay stacked from the top, largest first, as drawn before ADR-0085 (the tests
   * compare the two). */
  relax?: boolean;
}

const max = (a: bigint, b: bigint) => (a > b ? a : b);

function name(n: MNode, names: Map<string, string>): string {
  const label = n.label.split("\n")[0] ?? "";
  if (n.address && (label === n.address || label === "")) return shortId(n.address, 8, 6);
  if (n.txid && !n.address && (label === n.txid || label === "")) return shortId(n.txid, 8, 6);
  // A court caption's first words; the short address where bands would read the same (ADR-0068).
  return n.address ? (names.get(n.id) ?? label) : label;
}

/** Lay the trace out as a river in a box of the given size. */
export function riverLayout(t: Trace, size: RiverSize): RiverLayout {
  const names = traceNames(t);
  const nodeWidth = size.nodeWidth ?? 12;
  const gap = size.gap ?? 14;
  const minBand = size.minBand ?? 1.5;
  const total = t.shareBase > 0n ? t.shareBase : 1n;
  const backward = t.direction === "backward";
  const only = size.only ?? null;
  const nodes = only ? t.graph.nodes.filter((n) => n.seed || only.has(n.id)) : t.graph.nodes;
  const maxHop = Math.max(0, ...nodes.map((n) => n.hop));
  // Forward: the start on the left, later hops to the right. Backward: the start on the right,
  // so the money still flows left to right, from where it came from to where it was traced.
  const byHop = (n: MNode) => (backward ? maxHop - n.hop : n.hop);
  // A move within one hop (a swap at the same address) takes a column of its own, and everything
  // after it moves on one, so its band runs forward like the others (ADR-0085). Lines back to an
  // earlier hop, and moves within a hop that go round in a circle, are left as they were.
  const columnOf = new Map(nodes.map((n) => [n.id, byHop(n)]));
  {
    const ids = new Set(nodes.map((n) => n.id));
    const hopOf = new Map(nodes.map((n) => [n.id, byHop(n)]));
    const onward = t.graph.edges.filter((e) => ids.has(e.source) && ids.has(e.target) && e.source !== e.target && hopOf.get(e.target)! >= hopOf.get(e.source)!);
    const into = new Map<string, number>();
    const outOf = new Map<string, string[]>();
    for (const e of onward) {
      into.set(e.target, (into.get(e.target) ?? 0) + 1);
      outOf.set(e.source, [...(outOf.get(e.source) ?? []), e.target]);
    }
    const ready = nodes.filter((n) => !into.get(n.id)).map((n) => n.id);
    while (ready.length > 0) {
      const id = ready.pop()!;
      for (const to of outOf.get(id) ?? []) {
        columnOf.set(to, Math.max(columnOf.get(to)!, columnOf.get(id)! + 1));
        const left = into.get(to)! - 1;
        into.set(to, left);
        if (left === 0) ready.push(to);
      }
    }
  }
  const column = (n: MNode) => columnOf.get(n.id)!;

  // What each point stands for.
  const worth = new Map<string, bigint>();
  for (const n of nodes) worth.set(n.id, max(max(n.equivIn, n.equivOut), n.seed ? seedAmountAt(t, n) : 0n));

  // Which points are drawn on their own: the start, every point carrying the minimum share, at
  // most RIVER_MAX_PER_COLUMN per column (largest first).
  const own = new Set<string>();
  const byColumn = new Map<number, MNode[]>();
  for (const n of nodes) byColumn.set(column(n), [...(byColumn.get(column(n)) ?? []), n]);
  for (const list of byColumn.values()) {
    list.sort((a, b) => (worth.get(b.id)! > worth.get(a.id)! ? 1 : worth.get(b.id)! < worth.get(a.id)! ? -1 : a.id < b.id ? -1 : 1));
    let kept = 0;
    for (const n of list) {
      const big = worth.get(n.id)! * 10_000n >= BigInt(RIVER_MIN_BP) * total;
      if (n.seed || (big && kept < RIVER_MAX_PER_COLUMN)) {
        own.add(n.id);
        if (!n.seed) kept++;
      }
    }
  }
  // Only the largest ends of leads keep a point of their own.
  const ends = nodes
    .filter((n) => own.has(n.id) && !n.seed && n.lead)
    .sort((a, b) => (worth.get(b.id)! > worth.get(a.id)! ? 1 : worth.get(b.id)! < worth.get(a.id)! ? -1 : a.id < b.id ? -1 : 1));
  for (const n of ends.slice(RIVER_MAX_ENDS)) own.delete(n.id);
  const at = (n: MNode) => (own.has(n.id) ? n.id : `other:${column(n)}`);
  const byId = new Map(nodes.map((n) => [n.id, n]));

  // Bands: lines between drawn points, combined.
  const bandMap = new Map<string, { source: string; target: string; edges: string[]; value: bigint }>();
  let skipped = 0;
  for (const e of t.graph.edges) {
    const s = byId.get(e.source);
    const d = byId.get(e.target);
    if (!s || !d) continue;
    // A line runs the way the funds moved in both directions of tracing: backward its source
    // is the farther hop, which is the earlier column.
    const [from, to] = [s, d];
    if (column(to) <= column(from)) {
      skipped++;
      continue;
    }
    const key = `${at(from)}>${at(to)}`;
    const b = bandMap.get(key) ?? { source: at(from), target: at(to), edges: [], value: 0n };
    b.edges.push(e.id);
    b.value += e.equiv;
    bandMap.set(key, b);
  }

  // Points, with the value they stand for: at least what their bands carry.
  const rnodes = new Map<string, RiverNode>();
  for (const n of nodes) {
    const id = at(n);
    const r =
      rnodes.get(id) ??
      ({
        id,
        column: column(n),
        members: [],
        name: own.has(n.id) ? name(n, names) : "Smaller flows",
        style: own.has(n.id) ? nodeStyleKey(n) : "other",
        lead: null,
        value: 0n,
        x: 0,
        y: 0,
        h: 0,
      } satisfies RiverNode);
    r.members.push(n.id);
    if (own.has(n.id)) {
      r.value = worth.get(n.id)!;
      r.lead = n.lead?.index ?? null;
    } else r.value += worth.get(n.id)!;
    rnodes.set(id, r);
  }
  // A group of ends only says how many it holds.
  for (const r of rnodes.values()) {
    if (r.style !== "other") continue;
    const leads = r.members.filter((m) => byId.get(m)?.lead).length;
    if (leads === r.members.length) r.name = `${leads} other ending${leads === 1 ? "" : "s"}`;
  }
  const bands = [...bandMap.values()];
  for (const r of rnodes.values()) {
    const into = bands.filter((b) => b.target === r.id).reduce((s, b) => s + b.value, 0n);
    const out = bands.filter((b) => b.source === r.id).reduce((s, b) => s + b.value, 0n);
    r.value = max(r.value, max(into, out));
  }

  // Columns across the width. Each column's points are first stacked largest first, smaller flows
  // last, the stack centred; then each point is moved towards the points it is joined to, a few
  // rounds from right to left and back, as Sankey layouts do, so the bands run as straight as they
  // can and cross as little as they can (ADR-0085). The order down a column follows.
  const columns = Math.max(...[...rnodes.values()].map((r) => r.column), 0) + 1;
  const step = columns > 1 ? (size.width - nodeWidth) / (columns - 1) : 0;
  const stacks = new Map<number, RiverNode[]>();
  for (const r of rnodes.values()) stacks.set(r.column, [...(stacks.get(r.column) ?? []), r]);
  let scale = Infinity;
  for (const list of stacks.values()) {
    const sum = list.reduce((s, r) => s + Number(r.value), 0);
    const room = size.height - gap * (list.length - 1) - minBand * list.length;
    if (sum > 0) scale = Math.min(scale, Math.max(room, 1) / sum);
  }
  if (!Number.isFinite(scale)) scale = 0;
  const thick = (v: bigint) => Math.max(minBand, Number(v) * scale);
  for (const [c, list] of stacks) {
    list.sort((a, b) => (a.style === "other" ? 1 : b.style === "other" ? -1 : b.value > a.value ? 1 : b.value < a.value ? -1 : 0));
    for (const r of list) {
      r.x = c * step;
      r.h = thick(r.value);
    }
    const used = list.reduce((s, r) => s + r.h, 0) + gap * (list.length - 1);
    let y = size.relax === false ? 0 : Math.max(0, (size.height - used) / 2);
    for (const r of list) {
      r.y = y;
      y += r.h + gap;
    }
  }
  if (size.relax !== false) {
    const cols = [...stacks.entries()].sort((a, b) => a[0] - b[0]).map(([, list]) => list);
    relax(cols, bands.map((b) => ({ source: rnodes.get(b.source)!, target: rnodes.get(b.target)!, h: thick(b.value), value: Number(b.value) })), size.height, gap);
    // The picture starts at its highest point.
    const top = Math.min(...[...rnodes.values()].map((r) => r.y));
    if (Number.isFinite(top) && top > 0) for (const r of rnodes.values()) r.y -= top;
  }

  // Bands leave each point in the order of their targets down the next columns, and reach each
  // point in the order of their sources, so they cross as little as they can.
  const pos = (id: string) => rnodes.get(id)!;
  const laid: RiverBand[] = [];
  const outOff = new Map<string, number>();
  const inOff = new Map<string, number>();
  const ordered = [...bands].sort((a, b) => pos(a.source).y - pos(b.source).y || pos(a.target).y - pos(b.target).y);
  for (const b of [...ordered].sort((a, c) => pos(a.source).y - pos(c.source).y || pos(a.target).column - pos(c.target).column || pos(a.target).y - pos(c.target).y)) {
    const h = Math.max(minBand, Number(b.value) * scale);
    const so = outOff.get(b.source) ?? 0;
    outOff.set(b.source, so + h);
    laid.push({
      id: `${b.source}>${b.target}`,
      source: b.source,
      target: b.target,
      edges: b.edges,
      value: b.value,
      h,
      x0: pos(b.source).x + nodeWidth,
      x1: pos(b.target).x,
      y0: pos(b.source).y + so,
      y1: 0,
    });
  }
  for (const b of [...laid].sort((a, c) => pos(a.target).y - pos(c.target).y || pos(a.source).y - pos(c.source).y)) {
    const ti = inOff.get(b.target) ?? 0;
    inOff.set(b.target, ti + b.h);
    b.y1 = pos(b.target).y + ti;
  }
  const height = Math.max(0, ...[...rnodes.values()].map((r) => r.y + r.h));
  return { width: size.width, height, nodes: [...rnodes.values()], bands: laid, columns, skipped };
}

/** Rounds of moving the points towards the points they are joined to. */
export const RIVER_RELAX_ROUNDS = 8;

interface Link {
  source: RiverNode;
  target: RiverNode;
  h: number;
  value: number;
}

/** Move each column's points towards where their bands would run straight, keeping them apart by
 * `gap` and inside 0..`height` (after the Sankey layouts' relaxation). The order down a column is
 * the order of the points' places. */
function relax(cols: RiverNode[][], links: Link[], height: number, gap: number) {
  const outs = new Map<string, Link[]>();
  const ins = new Map<string, Link[]>();
  for (const l of links) {
    outs.set(l.source.id, [...(outs.get(l.source.id) ?? []), l]);
    ins.set(l.target.id, [...(ins.get(l.target.id) ?? []), l]);
  }
  const centre = (r: RiverNode) => r.y + r.h / 2;
  const sortLinks = () => {
    for (const list of outs.values()) list.sort((a, b) => centre(a.target) - centre(b.target));
    for (const list of ins.values()) list.sort((a, b) => centre(a.source) - centre(b.source));
  };
  // Where the target's top would make the band from the source run level, and the other way round.
  const targetTop = (l: Link) => {
    const out = outs.get(l.source.id)!;
    let y = l.source.y - ((out.length - 1) * gap) / 2;
    for (const o of out) {
      if (o === l) break;
      y += o.h + gap;
    }
    for (const i of ins.get(l.target.id)!) {
      if (i === l) break;
      y -= i.h;
    }
    return y;
  };
  const sourceTop = (l: Link) => {
    const into = ins.get(l.target.id)!;
    let y = l.target.y - ((into.length - 1) * gap) / 2;
    for (const i of into) {
      if (i === l) break;
      y += i.h + gap;
    }
    for (const o of outs.get(l.source.id)!) {
      if (o === l) break;
      y -= o.h;
    }
    return y;
  };
  const move = (list: RiverNode[], want: (r: RiverNode) => [number, number], alpha: number, beta: number) => {
    for (const r of list) {
      const [y, w] = want(r);
      if (w > 0) r.y += (y / w - r.y) * alpha;
    }
    sortLinks();
    resolve(list, height, gap, beta);
  };
  sortLinks();
  for (let i = 0; i < RIVER_RELAX_ROUNDS; i++) {
    const alpha = 0.99 ** i;
    const beta = Math.max(1 - alpha, (i + 1) / RIVER_RELAX_ROUNDS);
    for (let c = cols.length - 2; c >= 0; c--)
      move(
        cols[c]!,
        (r) => (outs.get(r.id) ?? []).reduce<[number, number]>(([y, w], l) => [y + sourceTop(l) * l.value, w + l.value], [0, 0]),
        alpha,
        beta,
      );
    for (let c = 1; c < cols.length; c++)
      move(
        cols[c]!,
        (r) => (ins.get(r.id) ?? []).reduce<[number, number]>(([y, w], l) => [y + targetTop(l) * l.value, w + l.value], [0, 0]),
        alpha,
        beta,
      );
  }
  for (const list of cols) resolve(list, height, gap, 1);
}

/** Keep a column's points `gap` apart and inside 0..`height`, moving them by `alpha` of the way. */
function resolve(list: RiverNode[], height: number, gap: number, alpha: number) {
  list.sort((a, b) => a.y - b.y);
  const down = (y: number, from: number) => {
    for (let i = from; i < list.length; i++) {
      const r = list[i]!;
      const dy = (y - r.y) * alpha;
      if (dy > 1e-6) r.y += dy;
      y = r.y + r.h + gap;
    }
  };
  const up = (y: number, from: number) => {
    for (let i = from; i >= 0; i--) {
      const r = list[i]!;
      const dy = (r.y + r.h - y) * alpha;
      if (dy > 1e-6) r.y -= dy;
      y = r.y - gap;
    }
  };
  const mid = list.length >> 1;
  const subject = list[mid];
  if (!subject) return;
  up(subject.y - gap, mid - 1);
  down(subject.y + subject.h + gap, mid + 1);
  up(height, list.length - 1);
  down(0, 0);
}

/** How many pairs of bands between the same two columns cross, each pair weighted by the thinner
 * band's thickness (the tests measure the layout by it). */
export function riverCrossings(r: RiverLayout): number {
  let sum = 0;
  for (let i = 0; i < r.bands.length; i++)
    for (let j = i + 1; j < r.bands.length; j++) {
      const a = r.bands[i]!;
      const b = r.bands[j]!;
      if (a.x0 !== b.x0 || a.x1 !== b.x1 || a.source === b.source || a.target === b.target) continue;
      if (a.y0 < b.y0 !== a.y1 < b.y1) sum += Math.min(a.h, b.h);
    }
  return sum;
}

/** A band's shape: a ribbon from (x0, y0) to (x1, y1), `h` thick, curving between columns. */
export function bandPath(b: RiverBand): string {
  const mid = (b.x0 + b.x1) / 2;
  const f = (n: number) => Math.round(n * 10) / 10;
  return [
    `M${f(b.x0)} ${f(b.y0)}`,
    `C${f(mid)} ${f(b.y0)} ${f(mid)} ${f(b.y1)} ${f(b.x1)} ${f(b.y1)}`,
    `L${f(b.x1)} ${f(b.y1 + b.h)}`,
    `C${f(mid)} ${f(b.y1 + b.h)} ${f(mid)} ${f(b.y0 + b.h)} ${f(b.x0)} ${f(b.y0 + b.h)}`,
    "Z",
  ].join(" ");
}

// ---- The Stream (ADR-0056): the same river on a night panel, with bits riding the bands ----------

/** Narrower than this, the river runs from top to bottom (a phone or a narrow pane). */
export const RIVER_VERTICAL_BELOW = 560;
/** The most bits on one band; a band carrying a larger share has more of them. */
export const RIVER_BITS_MOST = 40;

/** How many bits ride a band carrying `value` of `total`: by the square root of the share, from
 * one to RIVER_BITS_MOST. Decoration: the count says no more than the band's width does. */
export function riverBitCount(value: bigint, total: bigint): number {
  if (total <= 0n || value <= 0n) return 1;
  const share = Number((value * 1_000_000n) / total) / 1_000_000;
  return Math.max(1, Math.min(RIVER_BITS_MOST, Math.round(2 + Math.sqrt(share) * (RIVER_BITS_MOST - 2))));
}

/** The middle line of a band, as points from where it leaves to where it arrives (for the bits). */
export function bandCentre(b: RiverBand, steps = 24): [number, number][] {
  const mid = (b.x0 + b.x1) / 2;
  const y0 = b.y0 + b.h / 2;
  const y1 = b.y1 + b.h / 2;
  const out: [number, number][] = [];
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const u = 1 - t;
    const x = u * u * u * b.x0 + 3 * u * u * t * mid + 3 * u * t * t * mid + t * t * t * b.x1;
    const y = u * u * u * y0 + 3 * u * u * t * y0 + 3 * u * t * t * y1 + t * t * t * y1;
    out.push([x, y]);
  }
  return out;
}

export interface RiverEnd {
  /** The river point the leads end at ("" for leads the graph does not show). */
  node: string;
  name: string;
  style: NodeStyleKey | "other";
  /** Seed equivalent of the leads ending there (from the leads, not from the drawing). */
  equiv: bigint;
  leads: number[];
}

/** Where the traced amount ended, largest first: the leads, gathered by the river point they end
 * at. The shares are the leads' own amounts, so the strip above the river says what the report
 * says. */
export function riverEnds(t: Trace, r: RiverLayout): RiverEnd[] {
  const pointOf = new Map<string, RiverNode>();
  for (const n of r.nodes) for (const m of n.members) pointOf.set(m, n);
  const ends = new Map<string, RiverEnd>();
  t.leads.forEach((l, i) => {
    // Money counted at another start is no end: it is in the ends that start's money reached.
    if (isAtStart(l)) return;
    const g = t.graph.nodes.find((n) => n.lead && (n.lead.index === i || n.lead.others.includes(i)));
    const p = g ? pointOf.get(g.id) : undefined;
    const key = p ? p.id : `lead:${i}`;
    const e = ends.get(key) ?? { node: p?.id ?? "", name: p?.name ?? l.title, style: p?.style ?? "other", equiv: 0n, leads: [] };
    e.equiv += l.equiv;
    e.leads.push(i);
    ends.set(key, e);
  });
  return [...ends.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : a.leads[0]! - b.leads[0]!));
}

// ---- Names beside the points, placed so they never cover each other (ADR-0085) --------------------

/** A box in the picture's own pixels. */
export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Where a name may go, next to its point: beside it (right, left), over or under it starting at
 * its edge, or centred over or under it. */
export type Spot = "right" | "left" | "above" | "below" | "right-above" | "right-below" | "above-centre" | "below-centre";

export interface LabelWant {
  node: string;
  share: string;
  name: string;
  /** The point's bar in the picture. */
  bar: Box;
  /** Places to try, best first. */
  spots: Spot[];
}

export interface PlacedLabel {
  node: string;
  box: Box;
  /** It ends at its point's side (to the left of it), so its end is drawn where the box ends. */
  end: boolean;
  share: string;
  /** The name as drawn, shortened to its room ("" when only the share fits). */
  name: string;
}

export interface LabelRoom {
  /** The picture's size: no name crosses its edge. */
  width: number;
  height: number;
  /** The points' bars: no name covers one. */
  bars: Box[];
  /** The bands, as boxes along them: a name is placed off them where it can be. */
  bands: Box[];
  /** The width of a name drawn as the share then the name ("" for the share alone). */
  measure: (share: string, name: string) => number;
  /** A name's line height. */
  line: number;
}

/** How far the frame round a chosen or focused point reaches past its bar, half its line included
 * (RiverView draws the frame `FRAME_OUT` out, 2 px wide). */
export const FRAME_OUT = 6;
const FRAME_REACH = FRAME_OUT + 1;
/** Room left between a point and its name, clear of the frame and of the rim round the name. */
const LABEL_SPACE = FRAME_REACH + 5;
/** The same above and below the point. */
const LABEL_SPACE_OVER = FRAME_REACH + 2;
/** A name shortened to this width is tried before the share is drawn alone. */
const NAME_SHORT = 150;
/** What a worse place costs, against the share of the name's box over bands (0 to 1). */
const SPOT_COST = 0.15;
const SHORT_NAME_COST = 0.1;
const NO_NAME_COST = 0.35;
const BAND_COST = 1;
const FRAME_COST = 0.3;

/** The box of a name of width `w` at a spot beside `bar`. */
export function spotBox(spot: Spot, bar: Box, w: number, line: number): Box {
  const midY = bar.y + bar.h / 2 - line / 2;
  switch (spot) {
    case "right":
      return { x: bar.x + bar.w + LABEL_SPACE, y: midY, w, h: line };
    case "left":
      return { x: bar.x - LABEL_SPACE - w, y: midY, w, h: line };
    case "above":
      return { x: bar.x, y: bar.y - LABEL_SPACE_OVER - line, w, h: line };
    case "below":
      return { x: bar.x, y: bar.y + bar.h + LABEL_SPACE_OVER, w, h: line };
    case "right-above":
      return { x: bar.x + bar.w + LABEL_SPACE, y: bar.y - line, w, h: line };
    case "right-below":
      return { x: bar.x + bar.w + LABEL_SPACE, y: bar.y + bar.h, w, h: line };
    case "above-centre":
      return { x: bar.x + bar.w / 2 - w / 2, y: bar.y - LABEL_SPACE - line, w, h: line };
    case "below-centre":
      return { x: bar.x + bar.w / 2 - w / 2, y: bar.y + bar.h + LABEL_SPACE, w, h: line };
  }
}

/** The width there is for a name at a spot, up to the picture's edge. */
function spotSpace(spot: Spot, bar: Box, width: number): number {
  if (spot === "left") return bar.x - LABEL_SPACE;
  if (spot === "right" || spot === "right-above" || spot === "right-below") return width - bar.x - bar.w - LABEL_SPACE;
  if (spot === "above" || spot === "below") return width - bar.x;
  return width;
}

const meet = (a: Box, b: Box, pad = 0) => a.x < b.x + b.w + pad && b.x < a.x + a.w + pad && a.y < b.y + b.h + pad && b.y < a.y + a.h + pad;
const overlap = (a: Box, b: Box) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

/** `name` as much of it as fits `room` beside the share, cut as `lineName` cuts it ("" when fewer
 * than four characters would be left, or not even the short address that tells it from others). */
export function fitName(share: string, name: string, room: number, measure: LabelRoom["measure"]): string {
  if (!name || measure(share, name) <= room) return name;
  const least = Math.max(4, (idInName(name)?.length ?? 0) - 1);
  for (let n = name.length - 1; n >= least; n--) {
    const cut = lineName(name, n + 1);
    if (measure(share, cut) <= room) return cut;
  }
  return "";
}

/** Place the names in the order given (the most important first): each takes the best place
 * beside its point that stays inside the picture and covers no other name and no bar, preferring
 * places off the bands and with the whole name; a name that fits nowhere is left out (the point
 * still says it when chosen, and the strip above the river names the largest ends). */
export function placeLabels(wants: LabelWant[], o: LabelRoom): PlacedLabel[] {
  const placed: PlacedLabel[] = [];
  for (const want of wants) {
    let best: { cost: number; label: PlacedLabel } | null = null;
    want.spots.forEach((spot, k) => {
      const space = spotSpace(spot, want.bar, o.width);
      const names = [...new Set([fitName(want.share, want.name, space, o.measure), fitName(want.share, want.name, Math.min(space, NAME_SHORT), o.measure), ""])];
      for (const name of names) {
        const box = spotBox(spot, want.bar, o.measure(want.share, name), o.line);
        if (box.x < 0 || box.y < 0 || box.x + box.w > o.width || box.y + box.h > o.height) continue;
        if (placed.some((p) => meet(p.box, box, 2))) continue;
        if (o.bars.some((b) => meet(b, box))) continue;
        const onBands = Math.min(1, o.bands.reduce((s, b) => s + overlap(b, box), 0) / (box.w * box.h || 1));
        const short = name === want.name ? 0 : name ? SHORT_NAME_COST : NO_NAME_COST;
        // Off the frame another point would get when it is chosen, where there is room.
        const framed = o.bars.some((b) => meet(b, box, FRAME_REACH)) ? FRAME_COST : 0;
        const cost = k * SPOT_COST + short + onBands * BAND_COST + framed;
        if (!best || cost < best.cost) best = { cost, label: { node: want.node, box, end: spot === "left", share: want.share, name } };
      }
    });
    if (best) placed.push((best as { label: PlacedLabel }).label);
  }
  return placed;
}

/** A band as boxes along it, `steps` of them, each holding the part of the ribbon over its width. */
export function bandBoxes(b: RiverBand, steps = 10): Box[] {
  const mid = (b.x0 + b.x1) / 2;
  const at = (t: number, y0: number, y1: number): [number, number] => {
    const u = 1 - t;
    return [u * u * u * b.x0 + 3 * u * u * t * mid + 3 * u * t * t * mid + t * t * t * b.x1, u * u * u * y0 + 3 * u * u * t * y0 + 3 * u * t * t * y1 + t * t * t * y1];
  };
  const out: Box[] = [];
  let prev = at(0, b.y0, b.y1);
  for (let i = 1; i <= steps; i++) {
    const cur = at(i / steps, b.y0, b.y1);
    const top = Math.min(prev[1], cur[1]);
    const bottom = Math.max(prev[1], cur[1]) + b.h;
    out.push({ x: prev[0], y: top, w: cur[0] - prev[0], h: bottom - top });
    prev = cur;
  }
  return out;
}
