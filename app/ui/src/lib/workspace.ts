// The graph workspace (ADR-0073): what the investigator does to the picture of a trace, in the
// Graph and the 3D view alike. Display only: hiding, focusing, highlighting and marking change
// what is drawn, never the report, its amounts or what a label or a rule says.

import type { MEdge, Trace } from "./model";

/** The investigator's own marks: a colour and its word (a colour is never shown without it). */
export const MARK_COLOURS = ["red", "amber", "green", "blue"] as const;
export type MarkColour = (typeof MARK_COLOURS)[number];
export const MARK_WORDS: Record<MarkColour, string> = { red: "Red", amber: "Amber", green: "Green", blue: "Blue" };
export const isMarkColour = (x: unknown): x is MarkColour => typeof x === "string" && (MARK_COLOURS as readonly string[]).includes(x);

/** What the investigator changed on the picture of one trace, by the report's point ids. */
export interface Workspace {
  /** Points whose onward branch is hidden ("Hide what follows it"). */
  cut: readonly string[];
  /** The point whose routes alone are drawn ("Show only its routes"), or null. */
  only: string | null;
  /** Several points whose routes alone are drawn ("Show only these routes", ADR-0146); empty for none. */
  these: readonly string[];
  /** Points hidden themselves, with what was reached only through them ("Hide", ADR-0146). */
  gone: readonly string[];
  /** Points drawn as one ("Gather into one", ADR-0146), each a list of at least two. */
  gather: readonly (readonly string[])[];
  /** The point whose routes from the start are highlighted, or null. */
  lit: string | null;
  /** The investigator's marks. */
  marks: Readonly<Record<string, MarkColour>>;
}

export const EMPTY_WORKSPACE: Workspace = { cut: [], only: null, these: [], gone: [], gather: [], lit: null, marks: {} };

/** Most points a saved workspace keeps marked or cut (a saved screen state has a size limit). */
export const WORKSPACE_MAX_IDS = 500;

/** Whether anything is hidden, gathered or lit: what "Show everything" takes back. */
export const isChanged = (w: Workspace) =>
  w.cut.length > 0 || w.only !== null || w.these.length > 0 || w.gone.length > 0 || w.gather.length > 0 || w.lit !== null;

export const isEmptyWorkspace = (w: Workspace) => !isChanged(w) && Object.keys(w.marks).length === 0;

/** A workspace read back from a saved screen state, or null where it has not that shape. Ids of
 * points the trace does not have are dropped. */
export function parseWorkspace(v: unknown, has: (id: string) => boolean = () => true): Workspace | null {
  if (!v || typeof v !== "object") return null;
  const s = v as Record<string, unknown>;
  const id = (x: unknown): x is string => typeof x === "string" && x.length > 0 && x.length < 300 && has(x);
  const ids = (x: unknown): string[] => (Array.isArray(x) ? [...new Set(x.filter(id))].slice(0, WORKSPACE_MAX_IDS) : []);
  const gather: string[][] = [];
  // Each point is in one gathering at most.
  const taken = new Set<string>();
  for (const g of Array.isArray(s.gather) ? s.gather : []) {
    const own = ids(g).filter((x) => !taken.has(x));
    if (own.length < 2 || taken.size + own.length > WORKSPACE_MAX_IDS) continue;
    own.forEach((x) => taken.add(x));
    gather.push(own);
  }
  const marks: Record<string, MarkColour> = {};
  if (s.marks && typeof s.marks === "object" && !Array.isArray(s.marks))
    for (const [k, c] of Object.entries(s.marks as Record<string, unknown>).slice(0, WORKSPACE_MAX_IDS)) if (id(k) && isMarkColour(c)) marks[k] = c;
  return { cut: ids(s.cut), only: id(s.only) ? s.only : null, these: ids(s.these), gone: ids(s.gone), gather, lit: id(s.lit) ? s.lit : null, marks };
}

/** Where the person put points on the graph (dragged, or "Pin it here"), by drawn point. */
export type Pins = Readonly<Record<string, { x: number; y: number }>>;

/** Pins read from a kept view state: at most `WORKSPACE_MAX_IDS`, finite places only (a
 * history entry or a case file holds whatever was written into it). */
export function parsePins(v: unknown): Pins | null {
  if (!v || typeof v !== "object" || Array.isArray(v)) return null;
  const out: Record<string, { x: number; y: number }> = {};
  for (const [k, p] of Object.entries(v as Record<string, unknown>).slice(0, WORKSPACE_MAX_IDS)) {
    if (k.length === 0 || k.length >= 300 || !p || typeof p !== "object") continue;
    const { x, y } = p as Record<string, unknown>;
    if (typeof x === "number" && typeof y === "number" && Number.isFinite(x) && Number.isFinite(y) && Math.abs(x) < 1e7 && Math.abs(y) < 1e7)
      out[k] = { x, y };
  }
  return Object.keys(out).length > 0 ? out : null;
}

/** Edges by the point they leave towards the start's far side ("away") and by the point
 * nearer the start ("toward"), whatever the trace's direction (a backward trace's start is
 * where its funds arrive). Self-transfers are left out. */
function sides(t: Trace) {
  const fwd = t.direction === "forward";
  const away = (e: MEdge) => (fwd ? e.target : e.source);
  const toward = (e: MEdge) => (fwd ? e.source : e.target);
  const onward = new Map<string, MEdge[]>();
  const back = new Map<string, MEdge[]>();
  for (const e of t.graph.edges) {
    if (e.source === e.target) continue;
    (onward.get(toward(e)) ?? onward.set(toward(e), []).get(toward(e))!).push(e);
    (back.get(away(e)) ?? back.set(away(e), []).get(away(e))!).push(e);
  }
  return { away, toward, onward, back };
}

function walk(from: string, next: Map<string, MEdge[]>, end: (e: MEdge) => string, edges?: Set<string>): Set<string> {
  const seen = new Set<string>();
  const queue = [from];
  while (queue.length) {
    const id = queue.pop()!;
    for (const e of next.get(id) ?? []) {
      edges?.add(e.id);
      const n = end(e);
      if (n !== from && !seen.has(n)) {
        seen.add(n);
        queue.push(n);
      }
    }
  }
  return seen;
}

/** Every point the funds reached after this one (away from the start), not itself. */
export function onwardOf(t: Trace, id: string): Set<string> {
  const s = sides(t);
  return walk(id, s.onward, s.away);
}

/** Every route from the start to this point: the point, every point before it on a route, and
 * the transfers between them. */
export function routesTo(t: Trace, id: string): { nodes: Set<string>; edges: Set<string> } {
  const s = sides(t);
  const edges = new Set<string>();
  const nodes = walk(id, s.back, s.toward, edges);
  nodes.add(id);
  return { nodes, edges };
}

/** The routes through a point: every route from the start to it and every way on from it. */
export function routesThrough(t: Trace, id: string): { nodes: Set<string>; edges: Set<string> } {
  const s = sides(t);
  const edges = new Set<string>();
  const before = walk(id, s.back, s.toward, edges);
  const after = walk(id, s.onward, s.away, edges);
  return { nodes: new Set([id, ...before, ...after]), edges };
}

/** The routes through any of these points, together. */
function routesThroughAny(t: Trace, ids: readonly string[]): Set<string> {
  const s = sides(t);
  const nodes = new Set<string>();
  for (const [next, end] of [[s.back, s.toward], [s.onward, s.away]] as const) {
    const seen = new Set(ids);
    const queue = [...ids];
    while (queue.length)
      for (const e of next.get(queue.pop()!) ?? [])
        if (!seen.has(end(e))) {
          seen.add(end(e));
          queue.push(end(e));
        }
    seen.forEach((id) => nodes.add(id));
  }
  return nodes;
}

/** The points the workspace leaves out of the picture: those hidden themselves, those reached only
 * through one or through a point whose onward branch is hidden, and, with "Show only its routes" or
 * "Show only these routes", those off the routes. The start is
 * never left out, nor are the points in `keep` (the chosen lead's route). */
export function leftOut(t: Trace, w: Workspace, keep: ReadonlySet<string> = new Set()): Set<string> {
  const out = new Set<string>();
  if (w.cut.length === 0 && w.gone.length === 0 && w.only === null && w.these.length === 0) return out;
  const s = sides(t);
  const starts = t.graph.nodes.filter((n) => n.seed).map((n) => n.id);
  let reach: Set<string> | null = null;
  if (w.cut.length > 0 || w.gone.length > 0) {
    // What is still reached from the start without going on from a hidden branch's point, or
    // through a hidden one.
    const gone = new Set(w.gone);
    const cut = new Set(w.cut);
    reach = new Set(starts);
    const queue = [...starts];
    while (queue.length) {
      const id = queue.pop()!;
      if (cut.has(id)) continue;
      for (const e of s.onward.get(id) ?? []) {
        const n = s.away(e);
        if (!reach.has(n) && !gone.has(n)) {
          reach.add(n);
          queue.push(n);
        }
      }
    }
  }
  const through = w.only !== null ? routesThrough(t, w.only).nodes : w.these.length > 0 ? routesThroughAny(t, w.these) : null;
  for (const n of t.graph.nodes) {
    if (n.seed || keep.has(n.id)) continue;
    if ((reach && !reach.has(n.id)) || (through && !through.has(n.id))) out.add(n.id);
  }
  return out;
}

/** How many points a hidden branch leaves out (for its menu line and the note). */
export function cutCount(t: Trace, w: Workspace, keep: ReadonlySet<string> = new Set()): number {
  return w.cut.length === 0 ? 0 : leftOut(t, { ...w, only: null, these: [], gone: [] }, keep).size;
}

// ---- changes, each one step of the undo list ----

export type WorkspaceChange =
  | { kind: "cut"; id: string; on: boolean }
  | { kind: "only"; id: string | null }
  | { kind: "these"; ids: readonly string[] }
  | { kind: "gone"; ids: readonly string[] }
  | { kind: "gather"; ids: readonly string[] }
  /** The points gathered with this one, each on its own again. */
  | { kind: "ungather"; id: string }
  | { kind: "marks"; ids: readonly string[]; colour: MarkColour | null }
  | { kind: "lit"; id: string | null }
  | { kind: "mark"; id: string; colour: MarkColour | null }
  | { kind: "clear" };

const once = (ids: readonly string[]) => [...new Set(ids)];
/** No more than a saved workspace keeps: a change over it is not made, rather than made in part. */
const fits = (ids: readonly string[]) => once(ids).length <= WORKSPACE_MAX_IDS;

export function changed(w: Workspace, c: WorkspaceChange): Workspace {
  switch (c.kind) {
    case "cut": {
      const has = w.cut.includes(c.id);
      if (has === c.on) return w;
      return { ...w, cut: c.on ? [...w.cut, c.id].slice(-WORKSPACE_MAX_IDS) : w.cut.filter((x) => x !== c.id) };
    }
    case "only":
      return w.only === c.id && w.these.length === 0 ? w : { ...w, only: c.id, these: [] };
    case "these":
      return fits(c.ids) ? { ...w, only: null, these: once(c.ids) } : w;
    case "gone":
      return fits([...w.gone, ...c.ids]) ? { ...w, gone: once([...w.gone, ...c.ids]) } : w;
    case "gather": {
      // A point gathered before goes into the new one.
      const ids = once(c.ids);
      if (ids.length < 2 || !fits([...w.gather.flat(), ...ids])) return w;
      const now = new Set(ids);
      const others = w.gather.map((g) => g.filter((x) => !now.has(x))).filter((g) => g.length > 1);
      return { ...w, gather: [...others, ids] };
    }
    case "ungather":
      return w.gather.some((g) => g.includes(c.id)) ? { ...w, gather: w.gather.filter((g) => !g.includes(c.id)) } : w;
    case "marks": {
      const marks = { ...w.marks };
      for (const id of c.ids) {
        if (c.colour) marks[id] = c.colour;
        else delete marks[id];
      }
      return Object.keys(marks).length > WORKSPACE_MAX_IDS ? w : { ...w, marks };
    }
    case "lit":
      return w.lit === c.id ? w : { ...w, lit: c.id };
    case "mark": {
      if ((w.marks[c.id] ?? null) === c.colour) return w;
      const marks = { ...w.marks };
      if (c.colour) marks[c.id] = c.colour;
      else delete marks[c.id];
      if (Object.keys(marks).length > WORKSPACE_MAX_IDS) return w;
      return { ...w, marks };
    }
    case "clear":
      // "Show everything": the picture is whole again; marks are the investigator's notes and stay.
      return isChanged(w) ? { ...EMPTY_WORKSPACE, marks: w.marks } : w;
  }
}

/** A step of the undo list: the workspace with the groups and runs opened. */
export interface Snapshot {
  ws: Workspace;
  expanded: readonly string[];
  /** The traces followed on the board (ADR-0074), by their numbers. The traces themselves are the
   * board's: undoing a step says which to take off or put back (`followedChange`). */
  followed: readonly number[];
}

export interface Steps {
  past: Snapshot[];
  now: Snapshot;
  future: Snapshot[];
}

/** Steps kept to undo. */
export const UNDO_STEPS = 100;

const same = (a: Snapshot, b: Snapshot) => JSON.stringify(a) === JSON.stringify(b);

export const startSteps = (now: Snapshot): Steps => ({ past: [], now, future: [] });

/** A new step; nothing is kept when nothing changed. Anything undone before is dropped. */
export function stepTo(s: Steps, next: Snapshot): Steps {
  if (same(s.now, next)) return s;
  return { past: [...s.past, s.now].slice(-UNDO_STEPS), now: next, future: [] };
}

export function undo(s: Steps): Steps {
  const prev = s.past[s.past.length - 1];
  return prev ? { past: s.past.slice(0, -1), now: prev, future: [s.now, ...s.future] } : s;
}

export function redo(s: Steps): Steps {
  const next = s.future[0];
  return next ? { past: [...s.past, s.now], now: next, future: s.future.slice(1) } : s;
}

/** The same number of a followed trace put in every step kept: one the app followed by itself is no
 * step of the person's, and undoing an earlier step leaves it on the graph. */
export function everyStep(s: Steps, n: number): Steps {
  const put = (x: Snapshot): Snapshot => (x.followed.includes(n) ? x : { ...x, followed: [...x.followed, n] });
  return { past: s.past.map(put), now: put(s.now), future: s.future.map(put) };
}

/** Which followed traces to take off and to put back when the board goes from one step to another. */
export function followedChange(from: Snapshot, to: Snapshot): { off: number[]; back: number[] } {
  return { off: from.followed.filter((n) => !to.followed.includes(n)), back: to.followed.filter((n) => !from.followed.includes(n)) };
}

/** The last step in words, for the Undo button's name ("Undo: hide what follows"). */
export function stepWords(before: Snapshot, after: Snapshot): string {
  const a = before.ws;
  const b = after.ws;
  if (a.cut.length !== b.cut.length) return b.cut.length > a.cut.length ? "hide what follows a point" : "show what follows a point";
  if (a.gone.length !== b.gone.length) return b.gone.length > a.gone.length ? "hide the points you chose" : "show the points you hid";
  if (JSON.stringify(a.gather) !== JSON.stringify(b.gather)) {
    const old = a.gather.map((g) => [...g].sort().join("\u0000"));
    const newGroup = b.gather.some((g) => !old.includes([...g].sort().join("\u0000")));
    return newGroup ? "gather points into one" : "draw gathered points apart";
  }
  if (JSON.stringify(a.these) !== JSON.stringify(b.these)) return b.these.length > 0 ? "show only the routes you chose" : "show everything";
  if (a.only !== b.only) return b.only ? "show only a point's routes" : "show everything";
  if (a.lit !== b.lit) return b.lit ? "highlight a route" : "stop highlighting a route";
  if (JSON.stringify(a.marks) !== JSON.stringify(b.marks)) return Math.abs(Object.keys(a.marks).length - Object.keys(b.marks).length) > 1 ? "your marks" : "a mark";
  if (before.expanded.length !== after.expanded.length) return after.expanded.length > before.expanded.length ? "open a group" : "close a group";
  if (before.followed.length !== after.followed.length) return after.followed.length > before.followed.length ? "follow a trace from a point" : "close a followed trace";
  return "the last change";
}
