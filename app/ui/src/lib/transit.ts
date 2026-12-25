// The transit map on the Route tab (ADR-0056): one line for each of the largest leads, from the
// start of the trace to where the lead ends, drawn like a metro map. Lines that share a stretch
// run side by side; a station is a point of the trace. A layout of the graph the board already
// has: a line follows the lead's own way back to the start (`leadPath`), a step nearer the start
// each time, taking the transfer that carried most where the way splits, so each line is one track; the Graph and the table below
// show every transfer.

import { leadPath } from "./graph";
import { distinctShortIds } from "./format";
import { type DrawnStyle, drawnStyle } from "./meaning";
import { type MNode, type Trace, isAtStart, namedByWeak, weakLabelled } from "./model";
import { drawnName, traceNames } from "./names";

/** At most this many lines; the other leads are counted under the map. */
export const TRANSIT_MAX_LINES = 7;
/** Thinnest and thickest line, in pixels; the width grows with the square root of the share. */
export const TRANSIT_LINE_MIN = 3;
export const TRANSIT_LINE_MAX = 14;
/** Narrower than this, the map runs from top to bottom. */
export const TRANSIT_VERTICAL_BELOW = 560;

export interface TransitStation {
  /** The graph node. */
  id: string;
  name: string;
  style: DrawnStyle;
  seed: boolean;
  column: number;
  lane: number;
}

export interface TransitLine {
  lead: number;
  style: DrawnStyle;
  /** What ended at the line's end point: every lead there together (`leads` of them). */
  equiv: bigint;
  /** How many leads end at that point and are in `equiv` (before: the map said 16.90% for a
   * point where two leads end, the Route heading 10.00% for the chosen one; both are right and
   * now say so). */
  leads: number;
  /** Graph node ids in the order the money moved. */
  stations: string[];
  /** Graph edge ids between them. */
  edges: string[];
  width: number;
}

export interface TransitLayout {
  columns: number;
  stations: Map<string, TransitStation>;
  lines: TransitLine[];
  /** Leads not drawn as lines: how many, and the seed equivalent they carry. */
  more: { count: number; equiv: bigint };
  lanes: { lo: number; hi: number };
}

/** The name drawn for a station: its label, or, unlabelled, the id to draw short (`id`). */
function name(n: MNode, names: Map<string, string>): { label: string; id: string | null } {
  const label = n.label.split("\n")[0] ?? "";
  if (n.address && (label === n.address || label === "")) return { label, id: n.address };
  if (n.txid && !n.address && (label === n.txid || label === "")) return { label, id: n.txid };
  // A court caption's first words; the short address where stations would read the same (ADR-0068).
  return { label: n.address ? (names.get(n.id) ?? label) : label, id: null };
}

/** Steps from the start along the trace's direction (breadth first), for every point reached. */
function depths(t: Trace): Map<string, number> {
  const forward = t.direction === "forward";
  const next = new Map<string, string[]>();
  for (const e of t.graph.edges) {
    if (e.source === e.target) continue;
    const [a, b] = forward ? [e.source, e.target] : [e.target, e.source];
    (next.get(a) ?? next.set(a, []).get(a)!).push(b);
  }
  const d = new Map<string, number>();
  // From every start (a trace from several has several, ADR-0095): one the walk from an
  // earlier start reached keeps the depth it got there.
  for (const seed of t.graph.nodes.filter((n) => n.seed)) {
    if (d.has(seed.id)) continue;
    d.set(seed.id, 0);
    const queue = [seed.id];
    while (queue.length) {
      const id = queue.shift()!;
      for (const b of next.get(id) ?? []) {
        if (!d.has(b)) {
          d.set(b, d.get(id)! + 1);
          queue.push(b);
        }
      }
    }
  }
  return d;
}

export function transitLayout(t: Trace, maxLines = TRANSIT_MAX_LINES): TransitLayout {
  const forward = t.direction === "forward";
  const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
  const depth = depths(t);
  const deepest = Math.max(0, ...depth.values());
  const column = (id: string) => {
    const d = depth.get(id) ?? Math.max(0, (byId.get(id)?.hop ?? 0) + 1);
    return forward ? d : deepest - d;
  };
  const order = t.leads
    .map((l, i) => ({ l, i, node: t.graph.nodes.find((n) => n.lead && (n.lead.index === i || n.lead.others.includes(i))) }))
    .filter((x) => x.node)
    .sort((a, b) => (b.l.equiv > a.l.equiv ? 1 : b.l.equiv < a.l.equiv ? -1 : a.i - b.i));
  // One line per end point (several leads can end at one point: the largest names it).
  const seen = new Set<string>();
  const picked = order.filter((x) => (seen.has(x.node!.id) ? false : (seen.add(x.node!.id), true)));
  const shown = picked.slice(0, maxLines);
  const largest = shown[0]?.l.equiv ?? 1n;
  const lines: TransitLine[] = [];
  for (const { l, i, node } of shown) {
    const way = leadPath(t, i);
    // Walk back from the end to the start along the lead's way, taking the largest transfer.
    const stations = [node!.id];
    const edges: string[] = [];
    let cur = node!.id;
    const visited = new Set([cur]);
    while (!byId.get(cur)?.seed) {
      let best: (typeof t.graph.edges)[number] | null = null;
      for (const e of t.graph.edges) {
        if (!way.edges.has(e.id) || e.source === e.target) continue;
        const [here, back] = forward ? [e.target, e.source] : [e.source, e.target];
        if (here !== cur || visited.has(back)) continue;
        // Only towards the start, so a line never doubles back on the map.
        if ((depth.get(back) ?? Infinity) >= (depth.get(cur) ?? Infinity)) continue;
        if (!best || e.equiv > best.equiv) best = e;
      }
      if (!best) break;
      cur = forward ? best.source : best.target;
      visited.add(cur);
      stations.push(cur);
      edges.push(best.id);
    }
    if (forward) {
      stations.reverse();
      edges.reverse();
    }
    const together = node!.lead!.equiv > l.equiv;
    const equiv = together ? node!.lead!.equiv : l.equiv;
    const leads = together ? 1 + node!.lead!.others.length : 1;
    const share = largest > 0n ? Number((equiv * 10_000n) / largest) / 10_000 : 1;
    const width = Math.max(TRANSIT_LINE_MIN, Math.min(TRANSIT_LINE_MAX, TRANSIT_LINE_MIN + (TRANSIT_LINE_MAX - TRANSIT_LINE_MIN) * Math.sqrt(share)));
    lines.push({ lead: i, style: drawnStyle(t, node!), equiv, leads, stations, edges, width });
  }
  // Lanes: the largest line runs straight; each further line keeps the lane of the stations it
  // shares and takes a new lane, alternately on each side, for its own.
  const stations = new Map<string, TransitStation>();
  let next = 1;
  lines.forEach((line, k) => {
    const lane = k === 0 ? 0 : next % 2 ? Math.ceil(next / 2) : -next / 2;
    if (k > 0) next++;
    for (const id of line.stations) {
      if (stations.has(id)) continue;
      const n = byId.get(id)!;
      stations.set(id, { id, name: "", style: drawnStyle(t, n), seed: n.seed, column: column(id), lane });
    }
  });
  // Unlabelled stations are named by a short id, longer only where two would read the same.
  const names = traceNames(t);
  const named = [...stations.keys()].map((id) => ({ key: id, ...name(byId.get(id)!, names) }));
  const shortIds = distinctShortIds(named.flatMap((x) => (x.id ? [{ key: x.key, id: x.id }] : [])));
  // A name from a label of low confidence says so, as on the Graph and 3D tabs.
  const weak = weakLabelled(t);
  for (const x of named) stations.get(x.key)!.name = x.id ? shortIds.get(x.key)! : namedByWeak(weak, byId.get(x.key)!) ? drawnName(x.label, true) : x.label;
  const lanes = [...stations.values()].map((s) => s.lane);
  const drawnLeads = new Set(shown.map((x) => x.i));
  const restLeads = t.leads.filter((l, i) => !isAtStart(l) && !drawnLeads.has(i) && !shown.some((x) => x.node!.lead!.others.includes(i) || x.node!.lead!.index === i));
  return {
    columns: Math.max(0, ...[...stations.values()].map((s) => s.column)) + 1,
    stations,
    lines,
    more: { count: restLeads.length, equiv: restLeads.reduce((s, l) => s + l.equiv, 0n) },
    lanes: { lo: Math.min(0, ...lanes), hi: Math.max(0, ...lanes) },
  };
}

export interface TransitSize {
  /** Along the money's way, and across it. */
  main: number;
  cross: number;
}

export interface TransitDrawn {
  /** Per line: its points along and across, from the first station to the last. */
  tracks: [number, number][][];
  /** Per station: where it stands along, and how far across the lines through it reach. */
  stations: Map<string, { m: number; lo: number; hi: number }>;
  gap: number;
}

/** Where everything is drawn, along (m) and across (c) the money's way. Lines sharing a stretch run
 * side by side; a change of lane is a 45° bend between stations, as on a metro map. */
export function transitGeometry(l: TransitLayout, size: TransitSize): TransitDrawn {
  const step = l.columns > 1 ? size.main / (l.columns - 1) : 0;
  const lanes = l.lanes.hi - l.lanes.lo;
  const gap = Math.min(72, size.cross / Math.max(1, lanes + 0.6));
  const mid = size.cross / 2 - ((l.lanes.lo + l.lanes.hi) / 2) * gap;
  const at = (id: string) => {
    const s = l.stations.get(id)!;
    return { m: s.column * step, c: mid + s.lane * gap };
  };
  // Side by side on a shared stretch, ordered by lane so they do not cross there.
  const shared = new Map<string, number[]>();
  l.lines.forEach((line, k) => {
    for (let i = 0; i + 1 < line.stations.length; i++) {
      const key = `${line.stations[i]}>${line.stations[i + 1]}`;
      (shared.get(key) ?? shared.set(key, []).get(key)!).push(k);
    }
  });
  const offset = new Map<string, number>();
  for (const [key, ks] of shared) {
    ks.sort((a, b) => (l.stations.get(l.lines[a]!.stations.at(-1)!)?.lane ?? 0) - (l.stations.get(l.lines[b]!.stations.at(-1)!)?.lane ?? 0));
    const total = ks.reduce((s, k) => s + l.lines[k]!.width, 0) + 2 * (ks.length - 1);
    let o = -total / 2;
    for (const k of ks) {
      const w = l.lines[k]!.width;
      offset.set(`${key}#${k}`, o + w / 2);
      o += w + 2;
    }
  }
  const stations = new Map<string, { m: number; lo: number; hi: number }>();
  const reach = (id: string, c: number, w: number) => {
    const p = at(id);
    const s = stations.get(id) ?? { m: p.m, lo: c - w / 2, hi: c + w / 2 };
    s.lo = Math.min(s.lo, c - w / 2);
    s.hi = Math.max(s.hi, c + w / 2);
    stations.set(id, s);
  };
  const tracks = l.lines.map((line, k) => {
    const pts: [number, number][] = [];
    if (line.stations.length === 1) {
      const p = at(line.stations[0]!);
      reach(line.stations[0]!, p.c, line.width);
      return [[p.m, p.c]] as [number, number][];
    }
    for (let i = 0; i + 1 < line.stations.length; i++) {
      const a = line.stations[i]!;
      const b = line.stations[i + 1]!;
      const o = offset.get(`${a}>${b}#${k}`) ?? 0;
      const pa = at(a);
      const pb = at(b);
      const ca = pa.c + o;
      const cb = pb.c + o;
      if (!pts.length) pts.push([pa.m, ca]);
      const dm = pb.m - pa.m;
      const dc = Math.abs(cb - ca);
      if (dc > 0.5 && dm > dc + 4) {
        const run = (dm - dc) / 2;
        pts.push([pa.m + run, ca], [pb.m - run, cb]);
      }
      pts.push([pb.m, cb]);
      reach(a, ca, line.width);
      reach(b, cb, line.width);
    }
    return pts;
  });
  return { tracks, stations, gap };
}
