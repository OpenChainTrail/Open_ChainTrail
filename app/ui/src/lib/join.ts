// One board that grows (ADR-0074): the first trace and the traces the person followed on from
// its points, as one graph for the Graph and 3D views. Display only. Each trace keeps its own
// leads, amounts and accounting: a followed trace's points and transfers are its own (their ids
// carry its number), except its start, which is drawn as the point it was followed from, and the
// transfer into that start, which the first trace already draws. Its leads come after the first
// trace's, so those keep their numbers. Its shares are worked out in the first trace's terms: what
// it traced stands for the share of the first trace's amount that was followed there.

import type { MEdge, MLead, MNode, Trace } from "./model";

/** At most this many traces followed on one board. */
export const MAX_FOLLOWS = 8;

/** A trace followed on from a point of the board. */
export interface Followed {
  /** Its number on the board: 2 for the first one followed, then 3, … */
  n: number;
  /** The drawn point it starts from (an id of the joined graph). */
  at: string;
  /** What it traced, as a share of the first trace's amount (its seed equivalent there). */
  equiv: bigint;
  trace: Trace;
}

const PREFIX = /^t(\d+)~/;

/** A followed trace's number as drawn beside its points' names: ②, ③, … (⑨ at most). */
export function traceMark(n: number): string {
  return n >= 1 && n <= 20 ? String.fromCodePoint(0x2460 + n - 1) : `(${n})`;
}

/** The id of a followed trace's point or transfer on the board. */
export const joinedId = (n: number, id: string): string => `t${n}~${id}`;

/** Which trace a point or transfer of the board belongs to, and its own id there (1: the first). */
export function originOf(id: string): { n: number; id: string } {
  const m = PREFIX.exec(id);
  return m ? { n: Number(m[1]), id: id.slice(m[0].length) } : { n: 1, id };
}

/** The points of a trace reached from its start along its own direction, without the transfer
 * into the start that an account trace draws (the traced payment itself). */
function onward(t: Trace): { nodes: Set<string>; edges: Set<string> } {
  const forward = t.direction === "forward";
  const next = new Map<string, MEdge[]>();
  for (const e of t.graph.edges) {
    if (e.role.role === "seed") continue;
    const from = forward ? e.source : e.target;
    (next.get(from) ?? next.set(from, []).get(from)!).push(e);
  }
  const nodes = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  const edges = new Set<string>();
  const queue = [...nodes];
  while (queue.length) {
    const id = queue.pop()!;
    for (const e of next.get(id) ?? []) {
      edges.add(e.id);
      const to = forward ? e.target : e.source;
      if (!nodes.has(to)) {
        nodes.add(to);
        queue.push(to);
      }
    }
  }
  return { nodes, edges };
}

/** The board: one trace for the Graph and 3D views, and where each followed trace's leads start
 * among its leads (by the trace's number). */
export interface Board {
  trace: Trace;
  offsets: ReadonlyMap<number, number>;
  /** The traces followed, as they were given. */
  follows: readonly Followed[];
}

/** The board's graph: the first trace with every followed trace drawn on from its point. A
 * followed trace whose point is not on the board (its point was in a trace taken off) is left out. */
export function joinTraces(first: Trace, follows: readonly Followed[]): Board {
  const offsets = new Map<number, number>();
  if (follows.length === 0) return { trace: first, offsets, follows };
  const nodes: MNode[] = [...first.graph.nodes];
  const edges: MEdge[] = [...first.graph.edges];
  const leads: MLead[] = [...first.leads];
  const hopOf = new Map(nodes.map((n) => [n.id, n.hop]));
  for (const f of [...follows].sort((a, b) => a.n - b.n)) {
    const t = f.trace;
    if (!hopOf.has(f.at)) continue;
    const keep = onward(t);
    const seeds = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
    const id = (x: string) => (seeds.has(x) ? f.at : joinedId(f.n, x));
    const offset = leads.length;
    offsets.set(f.n, offset);
    const base = hopOf.get(f.at)!;
    // Its amounts in the first trace's terms: what it traced stands for `f.equiv` there.
    const scale = (x: bigint) => (t.seedAmount > 0n ? (x * f.equiv) / t.seedAmount : x);
    for (const n of t.graph.nodes) {
      if (seeds.has(n.id) || !keep.nodes.has(n.id)) continue;
      const nid = id(n.id);
      hopOf.set(nid, base + n.hop);
      nodes.push({
        ...n,
        id: nid,
        seed: false,
        hop: base + n.hop,
        equivIn: scale(n.equivIn),
        equivOut: scale(n.equivOut),
        lead: n.lead
          ? { ...n.lead, index: n.lead.index + offset, others: n.lead.others.map((i) => i + offset), equiv: scale(n.lead.equiv) }
          : null,
        ...(n.cross ? { cross: { ...n.cross, links: n.cross.links.map((l) => ({ ...l, lead: l.lead + offset })) } } : {}),
        followed: f.n,
      });
    }
    for (const e of t.graph.edges) {
      if (!keep.edges.has(e.id)) continue;
      edges.push({
        ...e,
        id: joinedId(f.n, e.id),
        source: id(e.source),
        target: id(e.target),
        hop: base + e.hop,
        equiv: scale(e.equiv),
        ...(e.cross ? { cross: { ...e.cross, lead: e.cross.lead + offset } } : {}),
        followed: f.n,
      });
    }
    for (const l of t.leads) leads.push({ ...l, equiv: scale(l.equiv), followed: f.n });
  }
  return { trace: { ...first, leads, graph: { nodes, edges } }, offsets, follows };
}

/** A lead of the board: which trace it is in and its number there (1: the first trace). */
export function leadOrigin(board: Pick<Board, "offsets">, index: number): { n: number; index: number } {
  let best = { n: 1, index };
  for (const [n, at] of board.offsets) if (index >= at && at >= (board.offsets.get(best.n) ?? 0)) best = { n, index: index - at };
  return best;
}
