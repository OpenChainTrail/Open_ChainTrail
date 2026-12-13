// The 3D view of a trace (ADR-0043): where each point of the graph stands in the two scenes,
// Skyline and Orbits, and on the flat board both fold down to. A layout of the graph the board
// already has (`Trace.graph`): no amount here is worked out anew, and a position states nothing
// the 2D views do not state. Pure functions; `components/Scene3D.tsx` draws them.
//
// - Skyline: the board on the ground, one strip per step from the start, each point a tower as
//   tall as the share of the traced amount that passed through it (`nodeEquiv`).
// - Orbits: the start in the middle, each step a wider ring set a little lower.
// - Board: the Skyline's ground without the towers ("Flatten to 2D").
//
// A step is the report's hop count. Where a report puts points other than the start at hop 0
// (a Bitcoin trace from a transaction: its outputs), every other point is one step further, so
// the start alone stands at step 0.

import { shareBasisPoints } from "./format";
import { nodeEquiv } from "./graph";
import { type NodeStyleKey, nodeStyleKey } from "./meaning";
import type { MEdge, MNode, Trace } from "./model";

export type SceneKind = "skyline" | "orbits";

/** A scene draws at most this many points: the ones that carried the most, with every point on
 * their way back to the start. The rest are counted in `SceneGraph.left`. */
export const SCENE_MAX_POINTS = 600;
/** A strip of the board holds this many points in a column before it starts another. */
export const BOARD_COLUMN = 20;
/** Tower height: this for a point that carried nothing, and this much more for the whole amount. */
export const TOWER_BASE = 3;
export const TOWER_FULL = 34;

/** The 3D shape of each kind of point: with its colour, never colour alone. */
export type SceneShape = "gem" | "ball" | "diamond" | "cube" | "pyramid" | "ring" | "hollow";
export const SCENE_SHAPES: Record<NodeStyleKey, SceneShape> = {
  seed: "gem",
  sanctioned: "pyramid",
  crime: "pyramid",
  mixer: "diamond",
  exchange: "diamond",
  mining: "cube",
  defi: "diamond",
  service: "diamond",
  unidentified: "diamond",
  at_rest: "cube",
  unexplored: "hollow",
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
  style: NodeStyleKey;
  shape: SceneShape;
  radius: number;
  tower: number;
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
   * cross-chain link is a bridge's record, not a transfer of this chain). */
  dashed: boolean;
}

export interface SceneGraph {
  points: ScenePoint[];
  lines: SceneLine[];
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

export function towerHeight(s: number): number {
  return TOWER_BASE + TOWER_FULL * Math.sqrt(s);
}

export function pointRadius(n: MNode, s: number): number {
  return n.seed ? 3 : 0.7 + (n.lead ? 2.8 : 2) * Math.sqrt(s);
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
      share: share(e.equiv, t.seedAmount),
      time: e.time,
      dashed: e.role.role === "change" || e.role.role === "bridge",
    });
  });

  const points: ScenePoint[] = order.map((i) => {
    const n = all[i]!;
    const s = share(equiv[i]!, t.seedAmount);
    const style = nodeStyleKey(n);
    return {
      id: n.id,
      node: n,
      step: step[i]!,
      parent: parent[i]! >= 0 ? renumber.get(parent[i]!)! : -1,
      parentLine: parentEdge[i]! >= 0 ? (lineOf.get(parentEdge[i]!) ?? -1) : -1,
      share: s,
      style,
      shape: SCENE_SHAPES[style],
      radius: pointRadius(n, s),
      tower: towerHeight(s),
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

export interface BoardLayout {
  /** x, y, z of each point; y is up. */
  at: Float32Array;
  /** The x of each step's strip, its width, and how deep (along z) the board is. */
  stripX: number[];
  stripWidth: number;
  depth: number;
}

/** The flat board: steps from left to right, a branch's points together down each strip. Long
 * strips take several columns. */
export function boardLayout(g: SceneGraph): BoardLayout {
  const at = new Float32Array(g.points.length * 3);
  const dx = Math.min(30, Math.max(7, 190 / Math.max(1, g.steps)));
  const dz = 7.5;
  let longest = 1;
  const stripX = g.rows.map((_, h) => (h - g.steps / 2) * dx);
  g.rows.forEach((row, h) => {
    if (row.length === 0) return;
    const cols = Math.max(1, Math.ceil(row.length / BOARD_COLUMN));
    const per = Math.ceil(row.length / cols);
    longest = Math.max(longest, per);
    row.forEach((k, j) => {
      const c = j % cols;
      const r = Math.floor(j / cols);
      at[k * 3] = stripX[h]! + ((c - (cols - 1) / 2) * dx * 0.7) / cols;
      at[k * 3 + 1] = 0;
      at[k * 3 + 2] = (r - (per - 1) / 2) * dz + (c % 2) * dz * 0.5;
    });
  });
  return { at, stripX, stripWidth: dx, depth: longest * dz + 34 };
}

export interface OrbitsLayout {
  at: Float32Array;
  /** Radius of each step's ring, and how far each ring sits below the one before. */
  ring: number[];
  drop: number;
}

/** Orbits: each start's branches share the circle by how many ends they have, so a branch
 * keeps its own slice on every ring. */
export function orbitsLayout(g: SceneGraph): OrbitsLayout {
  const at = new Float32Array(g.points.length * 3);
  const dr = Math.min(26, Math.max(4.2, 92 / Math.max(1, g.steps)));
  const ring = [0];
  for (let h = 1; h <= g.steps; h++) ring[h] = Math.max(ring[h - 1]! + dr, ((g.rows[h]?.length ?? 0) * 4.6) / (2 * Math.PI));
  const scale = Math.min(1, 105 / Math.max(1, ring[g.steps]!));
  for (let h = 0; h <= g.steps; h++) ring[h] = ring[h]! * scale;
  const drop = Math.min(7, 30 / Math.max(1, g.steps));
  const total = g.starts.reduce((s, k) => s + g.leaves[k]!, 0) || 1;
  // Slices of the circle, a point's children inside its own.
  const todo: [number, number, number][] = [];
  let a = 0;
  g.starts.forEach((k, j) => {
    const span = (Math.PI * 2 * g.leaves[k]!) / total;
    todo.push([k, a, a + span]);
    a += span;
    // Several starts stand around the middle, not on top of each other.
    if (g.starts.length > 1) {
      const angle = (j / g.starts.length) * Math.PI * 2;
      at[k * 3] = Math.cos(angle) * 6;
      at[k * 3 + 2] = Math.sin(angle) * 6;
    }
  });
  while (todo.length) {
    const [k, a0, a1] = todo.pop()!;
    const p = g.points[k]!;
    if (p.step > 0) {
      const mid = (a0 + a1) / 2;
      at[k * 3] = Math.cos(mid) * ring[p.step]!;
      at[k * 3 + 1] = -p.step * drop;
      at[k * 3 + 2] = Math.sin(mid) * ring[p.step]!;
    }
    const under = g.kids[k]!.reduce((s, c) => s + g.leaves[c]!, 0) || 1;
    let from = a0;
    for (const c of g.kids[k]!) {
      const span = ((a1 - a0) * g.leaves[c]!) / under;
      todo.push([c, from, from + span]);
      from += span;
    }
  }
  return { at, ring, drop };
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

const KIND_KEY = "chaintrail-scene";

export function parseSceneKind(v: unknown): SceneKind {
  return v === "orbits" ? "orbits" : "skyline";
}

export function loadSceneKind(): SceneKind {
  try {
    return parseSceneKind(localStorage.getItem(KIND_KEY));
  } catch {
    return "skyline";
  }
}

export function storeSceneKind(k: SceneKind): void {
  try {
    localStorage.setItem(KIND_KEY, k);
  } catch {
    /* storage unavailable: the choice lasts until the page is closed */
  }
}
