// The 3D view of a trace (ADR-0054, after ADR-0043): Deep Orbit. The start is the core, each step
// from it a wider ring, and every point keeps its place on its ring while the rings turn together
// and sway a little. A layout of the graph the board already has (`Trace.graph`): no amount here
// is worked out anew, and neither a position nor the motion states anything the 2D views do not
// state. Pure functions; `components/Scene3D.tsx` draws them.
//
// A step is the report's hop count. Where a report puts points other than the start at hop 0
// (a Bitcoin trace from a transaction: its outputs), every other point is one step further, so
// the start alone stands at step 0.

import { shareBasisPoints } from "./format";
import { nodeEquiv, startAmount } from "./graph";
import { type DrawnStyle, drawnStyle } from "./meaning";
import { type MEdge, type MNode, type Trace, type WeakNames, weakLabelled } from "./model";
import { traceNames } from "./names";

/** A scene draws at most this many points: the ones that carried the most, with every point on
 * their way back to the start. The rest are counted in `SceneGraph.left`. */
export const SCENE_MAX_POINTS = 600;
/** The rings turn together by this much a second (radians): the picture stays one picture. */
export const ORBIT_TURN = 0.035;
/** Each ring sways about its place by at most this (radians), so points move, never change order. */
export const ORBIT_SWAY = 0.09;
/** A point rises and falls by at most this. */
export const ORBIT_BOB = 0.7;
/** "Main routes only" keeps this many of the largest ends, each with its way back to the start. */
export const MAIN_ROUTES = 8;
/** Bits on a line: one for any transfer, up to this many for the whole traced amount. */
export const BITS_MOST = 4;

/** The 3D shape of each kind of point: with its colour, never colour alone. */
export type SceneShape = "gem" | "ball" | "diamond" | "cube" | "pyramid" | "ring" | "hollow";
export const SCENE_SHAPES: Record<DrawnStyle, SceneShape> = {
  seed: "gem",
  sanctioned: "pyramid",
  crime: "diamond",
  mixer: "diamond",
  exchange: "diamond",
  mining: "cube",
  defi: "diamond",
  contract: "diamond",
  service: "diamond",
  unidentified: "diamond",
  busy: "diamond",
  at_rest: "cube",
  unexplored: "hollow",
  labelled: "hollow",
  transaction: "ball",
  swap: "ring",
  origin: "cube",
  remote: "hollow",
  address: "ball",
};

export interface ScenePoint {
  /** The graph node's id. */
  id: string;
  node: MNode;
  /** Steps from the start. */
  step: number;
  /** Index of the point one step nearer the start that sent (or received) the most; -1 for a start. */
  parent: number;
  /** The line to the parent (index into `lines`); -1 for a start. */
  parentLine: number;
  /** Share of the traced amount that passed through or ended here, 0 to 1. */
  share: number;
  /** The amount its name says, in its own asset (`startAmount`: the start says the traced amount). */
  amount: bigint;
  style: DrawnStyle;
  shape: SceneShape;
  radius: number;
  /** The earliest transfer here (Unix seconds); null when none carries a time. */
  time: number | null;
}

export interface SceneLine {
  /** The graph edge's id. */
  id: string;
  edge: MEdge;
  source: number;
  target: number;
  share: number;
  time: number | null;
  /** Drawn dashed: not a transfer read from the chain as it stands (change is our inference; a
   * cross-chain link is a bridge's record, not a transfer of this chain), or one of a trace the
   * person followed on from a point (ADR-0074). */
  dashed: boolean;
}

export interface SceneGraph {
  points: ScenePoint[];
  lines: SceneLine[];
  /** Every point's name, from the shared trace naming used by the Graph and text views. */
  names: Map<string, string>;
  /** The names that are a low-confidence label's (`namedByWeak`): drawn with "(Low)". */
  weak: WeakNames;
  /** Index of each graph node id drawn. */
  index: Map<string, number>;
  starts: number[];
  steps: number;
  /** Points of each step, in the order of the tree (a branch's points stay together). */
  rows: number[][];
  /** Children of each point in the tree, largest branch first. */
  kids: number[][];
  /** Ends of the tree under each point (at least 1). */
  leaves: number[];
  /** The first and last transfer time; null when no line carries a time. */
  from: number | null;
  to: number | null;
  /** Points of the graph not drawn (over `SCENE_MAX_POINTS`). */
  left: number;
}

const share = (part: bigint, total: bigint): number => (total > 0n ? Math.min(1, Number(shareBasisPoints(part, total)) / 10_000) : 0);

export function pointRadius(n: MNode, s: number): number {
  return n.seed ? 4.2 : (n.lead ? 1.15 : 0.8) + 2.7 * Math.sqrt(s);
}

/** How many bits travel a line: more for a larger share of the traced amount, by its square root. */
export function bitCount(s: number): number {
  return 1 + Math.min(BITS_MOST - 1, Math.round((BITS_MOST - 0.6) * Math.sqrt(Math.max(0, s))));
}

/** The points and lines a scene draws, with the tree that places them. */
export function sceneGraph(t: Trace, maxPoints = SCENE_MAX_POINTS): SceneGraph {
  const all = t.graph.nodes;
  const at = new Map(all.map((n, i) => [n.id, i]));
  const seeds = all.map((n, i) => (n.seed ? i : -1)).filter((i) => i >= 0);
  const starts = seeds.length > 0 ? seeds : all.map((n, i) => (n.hop === 0 ? i : -1)).filter((i) => i >= 0).slice(0, 1);
  if (starts.length === 0 && all.length > 0) starts.push(0);
  const isStart = new Set(starts);
  const bump = all.some((n, i) => !isStart.has(i) && n.hop === 0) ? 1 : 0;
  const step = all.map((n, i) => (isStart.has(i) ? 0 : Math.max(1, n.hop + bump)));
  const equiv = all.map(nodeEquiv);

  // The parent of a point: the neighbour nearer the start on the line that carried the most.
  const parent = new Array<number>(all.length).fill(-1);
  const parentEdge = new Array<number>(all.length).fill(-1);
  const best = new Array<bigint>(all.length).fill(-1n);
  t.graph.edges.forEach((e, ei) => {
    const a = at.get(e.source);
    const b = at.get(e.target);
    if (a === undefined || b === undefined || a === b) return;
    for (const [child, other] of [
      [a, b],
      [b, a],
    ] as const) {
      if (isStart.has(child) || step[other]! >= step[child]!) continue;
      if (e.equiv > best[child]!) {
        best[child] = e.equiv;
        parent[child] = other;
        parentEdge[child] = ei;
      }
    }
  });
  // A point with no line towards the start hangs from the first start, so it is still placed.
  all.forEach((_, i) => {
    if (!isStart.has(i) && parent[i] === -1) parent[i] = starts[0]!;
  });

  // Which points are drawn: the largest, each with its way back to the start.
  const keep = new Set<number>(starts);
  if (all.length > maxPoints) {
    const bySize = all.map((_, i) => i).sort((a, b) => (equiv[b]! > equiv[a]! ? 1 : equiv[b]! < equiv[a]! ? -1 : a - b));
    for (const i of bySize) {
      if (keep.size >= maxPoints) break;
      for (let j = i; j >= 0 && !keep.has(j); j = parent[j]!) keep.add(j);
    }
  } else all.forEach((_, i) => keep.add(i));

  const order = [...keep].sort((a, b) => a - b);
  const index = new Map<string, number>();
  const renumber = new Map<number, number>();
  order.forEach((i, k) => {
    index.set(all[i]!.id, k);
    renumber.set(i, k);
  });

  const lines: SceneLine[] = [];
  const lineOf = new Map<number, number>();
  t.graph.edges.forEach((e, ei) => {
    const a = index.get(e.source);
    const b = index.get(e.target);
    if (a === undefined || b === undefined || a === b) return;
    lineOf.set(ei, lines.length);
    lines.push({
      id: e.id,
      edge: e,
      source: a,
      target: b,
      share: share(e.equiv, t.shareBase),
      time: e.time,
      dashed: e.role.role === "change" || e.role.role === "bridge" || e.followed !== undefined,
    });
  });

  const points: ScenePoint[] = order.map((i) => {
    const n = all[i]!;
    const s = share(equiv[i]!, t.shareBase);
    const style = drawnStyle(t, n);
    return {
      id: n.id,
      node: n,
      amount: startAmount(t, n),
      step: step[i]!,
      parent: parent[i]! >= 0 ? renumber.get(parent[i]!)! : -1,
      parentLine: parentEdge[i]! >= 0 ? (lineOf.get(parentEdge[i]!) ?? -1) : -1,
      share: s,
      style,
      shape: SCENE_SHAPES[style],
      radius: pointRadius(n, s),
      time: null,
    };
  });
  for (const l of lines) {
    if (l.time === null) continue;
    for (const k of [l.source, l.target]) {
      const p = points[k]!;
      if (p.time === null || l.time < p.time) p.time = l.time;
    }
  }

  const kids: number[][] = points.map(() => []);
  points.forEach((p, k) => {
    if (p.parent >= 0) kids[p.parent]!.push(k);
  });
  const leaves = new Array<number>(points.length).fill(1);
  const sceneStarts = starts.map((i) => renumber.get(i)!);
  // Leaves under each point, children before parents (points are not in tree order).
  const depthFirst: number[] = [];
  const stack = [...sceneStarts].reverse();
  while (stack.length) {
    const k = stack.pop()!;
    depthFirst.push(k);
    for (const c of kids[k]!) stack.push(c);
  }
  for (let i = depthFirst.length - 1; i >= 0; i--) {
    const k = depthFirst[i]!;
    if (kids[k]!.length > 0) leaves[k] = kids[k]!.reduce((s, c) => s + leaves[c]!, 0);
  }
  for (const ks of kids) ks.sort((a, b) => leaves[b]! - leaves[a]! || points[b]!.share - points[a]!.share || a - b);

  const steps = points.reduce((m, p) => Math.max(m, p.step), 0);
  const rows: number[][] = Array.from({ length: steps + 1 }, () => []);
  const walk = [...sceneStarts].reverse();
  while (walk.length) {
    const k = walk.pop()!;
    rows[points[k]!.step]!.push(k);
    for (let c = kids[k]!.length - 1; c >= 0; c--) walk.push(kids[k]![c]!);
  }

  const times = lines.map((l) => l.time).filter((x): x is number => x !== null);
  return {
    points,
    lines,
    names: traceNames(t),
    weak: weakLabelled(t),
    index,
    starts: sceneStarts,
    steps,
    rows,
    kids,
    leaves,
    from: times.length ? Math.min(...times) : null,
    to: times.length ? Math.max(...times) : null,
    left: all.length - points.length,
  };
}

export interface OrbitLayout {
  /** Where each point stands on its ring at rest: angle, distance from the middle, height. */
  angle: Float32Array;
  radius: Float32Array;
  height: Float32Array;
  /** Radius of each step's ring, and how far each ring sits below the one before. */
  ring: number[];
  drop: number;
  /** Each ring is turned this much further than the one before: branches run out as spiral arms. */
  twist: number;
  /** Room between two rings. */
  gap: number;
}

/** Deep Orbit: each start's branches share the circle by how many ends they have, so a branch
 * keeps its own slice on every ring. A crowded ring seats its points in three lanes. */
export function orbitLayout(g: SceneGraph): OrbitLayout {
  const n = g.points.length;
  const angle = new Float32Array(n);
  const radius = new Float32Array(n);
  const height = new Float32Array(n);
  const steps = Math.max(1, g.steps);
  const gap = Math.min(18, Math.max(4.5, 130 / steps));
  const ring = [0];
  for (let h = 1; h <= g.steps; h++) ring[h] = Math.max(h === 1 ? 16 : ring[h - 1]! + gap, Math.min(110, ((g.rows[h]?.length ?? 0) * 3.4) / (2 * Math.PI)));
  const drop = gap * 0.1;
  const twist = Math.min(0.3, 1.6 / steps);
  const total = g.starts.reduce((s, k) => s + g.leaves[k]!, 0) || 1;
  const todo: [number, number, number][] = [];
  let a = 0;
  g.starts.forEach((k, j) => {
    const span = (Math.PI * 2 * g.leaves[k]!) / total;
    todo.push([k, a, a + span]);
    a += span;
    // Several starts stand around the middle, not on top of each other.
    if (g.starts.length > 1) {
      angle[k] = (j / g.starts.length) * Math.PI * 2;
      radius[k] = 6;
    }
  });
  while (todo.length) {
    const [k, a0, a1] = todo.pop()!;
    const p = g.points[k]!;
    if (p.step > 0) {
      angle[k] = (a0 + a1) / 2 + p.step * twist;
      radius[k] = ring[p.step]!;
      height[k] = -p.step * drop;
    }
    const under = g.kids[k]!.reduce((s, c) => s + g.leaves[c]!, 0) || 1;
    let from = a0;
    for (const c of g.kids[k]!) {
      const span = ((a1 - a0) * g.leaves[c]!) / under;
      todo.push([c, from, from + span]);
      from += span;
    }
  }
  g.rows.forEach((row, h) => {
    if (h === 0 || row.length * 3.4 <= 2 * Math.PI * ring[h]!) return;
    [...row]
      .sort((x, y) => angle[x]! - angle[y]! || x - y)
      .forEach((k, j) => {
        const lane = (j % 3) - 1;
        radius[k] = ring[h]! + lane * gap * 0.26;
        height[k] = -h * drop + lane * 1.6;
      });
  });
  return { angle, radius, height, ring, drop, twist, gap };
}

/** Where point `k` is `seconds` into the motion. The rings turn together and each sways a little
 * about its place, so a point never leaves its ring or passes its neighbour: the motion is for
 * the eye and states nothing. */
export function orbitAt(o: OrbitLayout, g: SceneGraph, k: number, seconds: number, out: { x: number; y: number; z: number }): void {
  const step = g.points[k]!.step;
  const a = o.angle[k]! + seconds * ORBIT_TURN + ORBIT_SWAY * Math.sin(seconds * 0.21 + step * 1.3);
  out.x = Math.cos(a) * o.radius[k]!;
  out.y = o.height[k]! + ORBIT_BOB * Math.sin(seconds * 0.7 + k * 1.7);
  out.z = Math.sin(a) * o.radius[k]!;
}

/** "Main routes only": the largest ends of the trace (its leads; without any, the largest ends of
 * the tree), each with its way back to the start. */
export function mainRoutes(g: SceneGraph, count = MAIN_ROUTES): Set<number> {
  const all = g.points.map((_, k) => k);
  const bySize = (x: number, y: number) => g.points[y]!.share - g.points[x]!.share || x - y;
  const leads = all.filter((k) => g.points[k]!.node.lead).sort(bySize);
  const ends = leads.length > 0 ? leads : all.filter((k) => g.kids[k]!.length === 0).sort(bySize);
  const keep = new Set<number>(g.starts);
  for (const k of ends.slice(0, count)) for (const j of wayToStart(g, k).points) keep.add(j);
  return keep;
}

/** The way from a point back to its start along the tree: the points and the lines between. */
export function wayToStart(g: SceneGraph, k: number): { points: number[]; lines: number[] } {
  const points: number[] = [];
  const lines: number[] = [];
  const seen = new Set<number>();
  for (let j = k; j >= 0 && !seen.has(j); j = g.points[j]!.parent) {
    seen.add(j);
    points.push(j);
    if (g.points[j]!.parentLine >= 0) lines.push(g.points[j]!.parentLine);
  }
  return { points, lines };
}

/** The moment `fraction` (0 to 1) of the way through the trace's transfers; null without times. */
export function timeAt(g: SceneGraph, fraction: number): number | null {
  if (g.from === null || g.to === null) return null;
  return g.from + (g.to - g.from) * Math.min(1, Math.max(0, fraction));
}

/**
 * "Play over time": where the slider stands (0 to 1000) after `elapsed` of a play of `length`, started with the
 * slider at `from`. Play goes on from where it was paused; from the start only when the slider is at the end.
 */
export function playMoment(from: number, elapsed: number, length: number): number {
  const start = from >= 1000 ? 0 : Math.max(0, from);
  return Math.min(1000, Math.round(start + (elapsed / length) * 1000));
}

/** Whether "Follow the money" ends: it tells the story of the lead it started for, and ends
 * when no lead, or another one, is chosen (ADR-0043 point 5). */
export function tourEnds(startedFor: number | null, lead: number | null): boolean {
  return lead === null || lead !== startedFor;
}
