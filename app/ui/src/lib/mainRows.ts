// Where the points of a trace stand when its main route runs straight across (ADR-0116): one
// column a step, the main route on one level line, and every side route below it, so that nothing
// crosses the amounts and dates written over the main route. Pure; `layoutToFit` in lib/graphFit.ts
// then sets how far apart the columns are.

import type { FitEdge, FitNode, Positions } from "./graphFit";

/** What the arrangement needs to know beside the points and lines. */
export interface Rows {
  /** The points of the main route. */
  main: ReadonlySet<string>;
  starts: readonly string[];
  /** The trace follows the money: its start is at the left, else at the right. */
  forward: boolean;
  /** Room to keep over a point's middle, or over a line that passes a column, for the words written there (by id). */
  over?: ReadonlyMap<string, number>;
  /** A side route's points on one height where their columns have room for it: for lines drawn with corners. */
  level?: boolean;
  /** Filled in by `placeWrapped`: the side points that stand in a block of their own, by the number of the block (from 1). */
  wrapped?: Map<string, number>;
}

/** Half the height a line keeps free where it passes a column without stopping. */
const LANE = 12;
/** A point of a side route stands at least this far under the level of the main route, past its end too: nothing reads as a part of it. */
export const UNDER_MAIN = 70;
/** Room between two columns to begin with (`closeColumns` sets it by the words between them). */
const COLUMN = 110;
/** Between a block of side routes and the block beside it: the way down to it, and the amounts on its lines. */
const BLOCK = 190;
/** The room a line to a block of its own has under the names of the main route, and between two such lines. */
export const CORRIDOR = 16;
/** The most blocks side by side, and how many of the start's own side routes make them worth it. */
const BLOCKS = 4;
const ROUTES = 8;
/** One more block has to make the whole drawing this much larger. */
const WORTH = 1.12;
/** How often the order within the columns, and then the heights, are worked out again. */
const SWEEPS = 40;
const SETTLE = 30;
const LEVEL = 7;
/** Side points lean towards the main route by this much each time. */
const PULL = 16;

/** A point, or the place a longer line holds in a column it passes. */
interface Spot {
  id: string;
  column: number;
  /** Its room above and below its middle. */
  up: number;
  down: number;
  main: boolean;
  lane: boolean;
  /** The line that passes, of a lane. */
  line: string;
  /** For the first order: the larger first. */
  weight: number;
  order: number;
  y: number;
  near: Spot[];
}

/** The column of each point: its longest way from the start, lines that go back left out. */
function columnsFrom(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows): Map<string, number> {
  const onward = new Map<string, FitEdge[]>(nodes.map((n) => [n.id, []]));
  const [from, to] = rows.forward ? (["source", "target"] as const) : (["target", "source"] as const);
  for (const e of edges) if (e.source !== e.target) onward.get(e[from])?.push(e);
  for (const list of onward.values()) list.sort((a, b) => b.weight - a.weight);
  const state = new Map<string, "open" | "done">();
  const goesBack = new Set<FitEdge>();
  const order: string[] = [];
  for (const root of [...rows.starts, ...nodes.map((n) => n.id)]) {
    if (state.has(root) || !onward.has(root)) continue;
    // Depth first without recursion: a trace can be hundreds of steps deep.
    const way: { id: string; next: number }[] = [{ id: root, next: 0 }];
    state.set(root, "open");
    while (way.length) {
      const at = way[way.length - 1]!;
      const e = onward.get(at.id)![at.next++];
      if (!e) {
        state.set(at.id, "done");
        order.push(at.id);
        way.pop();
      } else if (state.get(e[to]) === "open") goesBack.add(e);
      else if (!state.has(e[to])) {
        state.set(e[to], "open");
        way.push({ id: e[to], next: 0 });
      }
    }
  }
  const column = new Map(nodes.map((n) => [n.id, 0]));
  for (const id of order.reverse())
    for (const e of onward.get(id)!) if (!goesBack.has(e)) column.set(e[to], Math.max(column.get(e[to])!, column.get(id)! + 1));
  return column;
}

/** The points and the places of longer lines, tied to their neighbours. */
function spotsOf(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows, column: ReadonlyMap<string, number>): Spot[][] {
  const columns: Spot[][] = Array.from({ length: Math.max(0, ...column.values()) + 1 }, () => []);
  const add = (s: Omit<Spot, "order" | "y" | "near">): Spot => {
    const spot = { ...s, order: 0, y: 0, near: [] };
    columns[s.column]!.push(spot);
    return spot;
  };
  const tie = (a: Spot, b: Spot) => {
    a.near.push(b);
    b.near.push(a);
  };
  const of = new Map(nodes.map((n) => [n.id, add({ id: n.id, column: column.get(n.id)!, up: Math.max(n.size / 2, rows.over?.get(n.id) ?? 0), down: n.h - n.size / 2, main: rows.main.has(n.id), lane: false, line: "", weight: n.size })]));
  for (const e of edges) {
    if (e.source === e.target) continue;
    let [a, b] = [of.get(e.source)!, of.get(e.target)!];
    if (a.column > b.column) [a, b] = [b, a];
    let last = a;
    for (let c = a.column + 1; c < b.column; c++) {
      const lane = add({ id: `${e.id} ${c}`, column: c, up: Math.max(LANE, rows.over?.get(e.id) ?? 0), down: LANE, main: a.main && b.main, lane: true, line: e.id, weight: 0 });
      tie(last, lane);
      last = lane;
    }
    if (a.column !== b.column) tie(last, b);
  }
  // One of the main route in a column, a point before a line that passes.
  for (const c of columns) {
    const kept = c.find((s) => s.main && !s.lane) ?? c.find((s) => s.main);
    for (const s of c) s.main = s === kept;
  }
  return columns;
}

/** How many lines cross between neighbouring columns. */
function crossings(columns: readonly Spot[][]): number {
  let n = 0;
  for (const c of columns) {
    const lines = c.flatMap((s) => s.near.filter((o) => o.column === s.column + 1).map((o) => [s.order, o.order] as const));
    lines.forEach(([a, b], i) => {
      for (let j = i + 1; j < lines.length; j++) if ((a - lines[j]![0]) * (b - lines[j]![1]) < 0) n++;
    });
  }
  return n;
}

const mean = (xs: readonly number[]) => xs.reduce((a, b) => a + b, 0) / xs.length;

/** Orders each column so that few lines cross, the main route always first. */
function putInOrder(columns: Spot[][]) {
  const number = (c: Spot[]) => c.forEach((s, i) => (s.order = i));
  for (const c of columns) {
    c.sort((a, b) => Number(b.main) - Number(a.main) || b.weight - a.weight);
    number(c);
  }
  let least = crossings(columns);
  let best = columns.map((c) => [...c]);
  for (let k = 0; k < SWEEPS && least > 0; k++) {
    const side = k % 2 === 0 ? -1 : 1;
    for (const c of side < 0 ? columns : [...columns].reverse()) {
      const by = new Map(
        c.map((s) => {
          const near = s.near.filter((o) => o.column === s.column + side).map((o) => o.order);
          return [s, s.main ? -1 : near.length ? mean(near) : s.order];
        }),
      );
      c.sort((a, b) => by.get(a)! - by.get(b)! || a.order - b.order);
      number(c);
    }
    const now = crossings(columns);
    if (now < least) {
      least = now;
      best = columns.map((c) => [...c]);
    }
  }
  best.forEach((c, i) => {
    columns[i] = c;
    number(c);
  });
}

/** The heights: the main route on one line, the rest under it as near to their neighbours as there is room. */
function setHeights(columns: readonly Spot[][], gap: number, level: boolean, top = UNDER_MAIN) {
  // Each as near to where it would like to be as its column's order and room allow: what stands too
  // close is moved apart as one block, about its own middle, and nothing above the least height.
  const pack = (c: readonly Spot[]) => {
    let floor = top;
    const blocks: { spots: Spot[]; at: number[]; off: number }[] = [];
    for (const s of c) {
      if (s.main) {
        s.y = 0;
        floor = Math.max(floor, s.down + gap);
        continue;
      }
      const least = floor + s.up;
      floor = least + s.down + gap;
      let block = { spots: [s], at: [least], off: s.y - least };
      for (let last = blocks[blocks.length - 1]; last && last.off >= block.off; last = blocks[blocks.length - 1]) {
        blocks.pop();
        const [m, n] = [last.spots.length, block.spots.length];
        block = { spots: [...last.spots, ...block.spots], at: [...last.at, ...block.at], off: (last.off * m + block.off * n) / (m + n) };
      }
      blocks.push(block);
    }
    for (const b of blocks) b.spots.forEach((s, k) => (s.y = b.at[k]! + Math.max(0, b.off)));
  };
  for (const c of columns) {
    for (const s of c) s.y = 0;
    pack(c);
  }
  for (let k = 0; k < SETTLE; k++) {
    const order = columns.map((_, i) => (k % 2 === 0 ? i : columns.length - 1 - i));
    for (const i of order) {
      for (const s of columns[i]!) if (s.near.length) s.y = mean(s.near.map((o) => o.y)) - PULL;
      pack(columns[i]!);
    }
  }
  if (!level) return;
  // Then each level with the neighbour nearest to its own height, outward from the start and back.
  for (let k = 0; k < LEVEL; k++) {
    const side = k % 2 === 0 ? -1 : 1;
    for (const c of side < 0 ? columns : [...columns].reverse()) {
      for (const s of c) {
        const near = s.near.filter((o) => o.column === s.column + side && !o.main).map((o) => o.y);
        if (near.length) s.y = near.reduce((a, b) => (Math.abs(b - s.y) < Math.abs(a - s.y) ? b : a));
      }
      pack(c);
    }
  }
}

/** The arrangement by column, the start's first: each point's height, and the height a longer line
 * keeps in every column it passes (by the line's id, in the order of the columns). For a picture
 * that sets its own columns (lib/reportGraph.ts). */
export function rowsByColumn(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows, gap: number): { column: Map<string, number>; y: Map<string, number>; lanes: Map<string, number[]> } {
  const columns = arranged(nodes, edges, rows, gap);
  const spots = columns.flat();
  const lanes = new Map<string, number[]>();
  for (const s of spots) if (s.lane) (lanes.get(s.line) ?? lanes.set(s.line, []).get(s.line)!).push(s.y);
  const points = spots.filter((s) => !s.lane);
  return { column: new Map(points.map((s) => [s.id, s.column])), y: new Map(points.map((s) => [s.id, s.y])), lanes };
}

function arranged(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows, gap: number, top?: number): Spot[][] {
  const columns = spotsOf(nodes, edges, rows, columnsFrom(nodes, edges, rows));
  putInOrder(columns);
  setHeights(columns, gap, rows.level ?? false, top);
  return columns;
}

/** The points placed: `gap` is the least room between a caption and the point under it. */
export function placeRows(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows, gap: number, top?: number): Positions {
  const columns = arranged(nodes, edges, rows, gap, top);
  const width = new Map(nodes.map((n) => [n.id, n.w]));
  const half = columns.map((c) => Math.max(0, ...c.map((s) => width.get(s.id) ?? 0)) / 2);
  const at: Positions = new Map();
  let x = 0;
  columns.forEach((c, i) => {
    if (i > 0) x += half[i - 1]! + half[i]! + COLUMN;
    for (const s of c) if (!s.lane) at.set(s.id, { x: rows.forward ? x : -x, y: s.y });
  });
  return at;
}

/** The start's own side routes: what hangs together without the main route, and touches it at the start only. */
function startsOwn(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows): string[][] {
  const near = new Map<string, string[]>(nodes.map((n) => [n.id, []]));
  for (const e of edges) {
    near.get(e.source)?.push(e.target);
    near.get(e.target)?.push(e.source);
  }
  const start = rows.starts.length === 1 && rows.main.has(rows.starts[0]!) ? rows.starts[0]! : null;
  const seen = new Set<string>();
  const out: string[][] = [];
  for (const n of nodes) {
    if (start === null || seen.has(n.id) || rows.main.has(n.id)) continue;
    const route = [n.id];
    const at = new Set<string>();
    seen.add(n.id);
    for (let i = 0; i < route.length; i++)
      for (const m of near.get(route[i]!) ?? []) {
        if (rows.main.has(m)) at.add(m);
        else if (!seen.has(m)) {
          seen.add(m);
          route.push(m);
        }
      }
    if (at.size === 1 && at.has(start)) out.push(route);
  }
  return out;
}

/** The points placed as by `placeRows`, or, where that is one tall column with the canvas empty beside it, with the
 * start's own side routes in two to four blocks side by side: as many as show the whole drawing larger.
 * `size` is how large a drawing with these places is shown. */
export function placeWrapped(nodes: readonly FitNode[], edges: readonly FitEdge[], rows: Rows, gap: number, size: (at: Positions) => number): Positions {
  const plain = placeRows(nodes, edges, rows, gap);
  rows.wrapped?.clear();
  const routes = startsOwn(nodes, edges, rows);
  if (!rows.wrapped || routes.length < ROUTES) return plain;
  const [of, start] = [new Map(nodes.map((n) => [n.id, n])), rows.starts[0]!];
  const top = (route: readonly string[]) => Math.min(...route.map((id) => plain.get(id)!.y));
  routes.sort((a, b) => top(a) - top(b));
  // How much of a column each takes: its fullest one.
  const tall = (route: readonly string[]) => {
    const by = new Map<number, number>();
    for (const id of route) by.set(plain.get(id)!.x, (by.get(plain.get(id)!.x) ?? 0) + of.get(id)!.h + gap);
    return Math.max(...by.values());
  };
  const heights = routes.map(tall);
  const all = heights.reduce((a, b) => a + b, 0);
  const names = Math.max(...nodes.filter((n) => rows.main.has(n.id)).map((n) => n.h - n.size / 2));
  let best = { at: plain, size: size(plain), block: new Map<string, number>() };
  for (let blocks = 2; blocks <= BLOCKS; blocks++) {
    const block = new Map<string, number>();
    let sum = 0;
    routes.forEach((route, i) => {
      const k = Math.min(blocks - 1, Math.floor(((sum + heights[i]! / 2) / all) * blocks));
      sum += heights[i]!;
      if (k > 0) for (const id of route) block.set(id, k);
    });
    const floor = Math.max(UNDER_MAIN, names + CORRIDOR * (blocks + 1));
    const at: Positions = new Map();
    for (let k = 0; k < blocks; k++) {
      const here = new Set(nodes.filter((n) => (block.get(n.id) ?? 0) === k || n.id === start).map((n) => n.id));
      const placed = placeRows(nodes.filter((n) => here.has(n.id)), edges.filter((e) => here.has(e.source) && here.has(e.target)), k === 0 ? rows : { ...rows, main: new Set([start]) }, gap, floor);
      if (k > 0) placed.delete(start);
      // Beside every side route before it; the main route runs on over it.
      const way = rows.forward ? 1 : -1;
      const edge = (id: string, p: { x: number }, side: 1 | -1) => way * p.x + (side * of.get(id)!.w) / 2;
      const end = Math.max(...[...at].filter(([id]) => !rows.main.has(id) || id === start).map(([id, p]) => edge(id, p, 1)));
      const from = Math.min(...[...placed].map(([id, p]) => edge(id, p, -1)));
      for (const [id, p] of placed) at.set(id, k === 0 ? p : { x: p.x + way * (end + BLOCK - from), y: p.y });
    }
    const now = size(at);
    if (now > best.size * WORTH) best = { at, size: now, block };
  }
  for (const [id, k] of best.block) rows.wrapped.set(id, k);
  return best.at;
}
