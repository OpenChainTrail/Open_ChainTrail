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
import type { MNode, Trace } from "./model";
import { traceNames } from "./names";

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
 * (review 5, m2: on a 270-address trace both were a tangle that told less than the table). */
export const MAIN_ROUTES_FROM = 60;

/** Whether a trace is large enough to open the River and the 3D view on its main routes. */
export function opensOnMainRoutes(t: Trace): boolean {
  return t.graph.nodes.length > MAIN_ROUTES_FROM;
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
  const total = t.seedAmount > 0n ? t.seedAmount : 1n;
  const backward = t.direction === "backward";
  const only = size.only ?? null;
  const nodes = only ? t.graph.nodes.filter((n) => n.seed || only.has(n.id)) : t.graph.nodes;
  const maxHop = Math.max(0, ...nodes.map((n) => n.hop));
  // Forward: the start on the left, later hops to the right. Backward: the start on the right,
  // so the money still flows left to right, from where it came from to where it was traced.
  const column = (n: MNode) => (backward ? maxHop - n.hop : n.hop);

  // What each point stands for.
  const worth = new Map<string, bigint>();
  for (const n of nodes) worth.set(n.id, max(max(n.equivIn, n.equivOut), n.seed ? t.seedAmount : 0n));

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

  // Columns across the width; points stacked down each column, largest first, smaller flows last.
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
  for (const [c, list] of stacks) {
    list.sort((a, b) => (a.style === "other" ? 1 : b.style === "other" ? -1 : b.value > a.value ? 1 : b.value < a.value ? -1 : 0));
    let y = 0;
    for (const r of list) {
      r.x = c * step;
      r.y = y;
      r.h = Math.max(minBand, Number(r.value) * scale);
      y += r.h + gap;
    }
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
