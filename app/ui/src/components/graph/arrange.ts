// Where the points stand: the whole layout (here, or in a worker for a large graph), a few new
// points placed beside what is drawn, and the glide from the old places to the new.

import cytoscape, { type Core, type EdgeSingular, type Position } from "cytoscape";
import { leanEdge } from "../../lib/graph";
import { type Rows, UNDER_MAIN } from "../../lib/mainRows";
import { type FitNode, NARROW_CANVAS, REFERENCE_CANVAS, type Positions, SMALL_GRAPH_NODES, USUAL, amountOn, fitsReadable, layoutToFit, lineNeeds, pointBox, tiltedMeet, untilted } from "../../lib/graphFit";
import { type LayoutRequest, type LayoutResult, isLatestLayout, nextLayout } from "../layoutWork";
import { DEBUG, MOVE_MS, atTrueSize, moveTo, reducedMotion, wordEdges } from "./draw";

/** The main route as the layout takes it (lib/mainRows.ts); none where the graph has none. */
function rowsOf(cy: Core): Rows | undefined {
  const main = cy.nodes("[main]");
  if (main.empty()) return undefined;
  return { main: new Set(main.map((n) => n.id())), starts: cy.nodes(".seed").map((n) => n.id()), forward: Number(main.first().data("main")) > 0, ...(cy.scratch("_mainOnly") === true ? {} : { wrapped: new Map<string, number>() }) };
}
/** Whether the drawn graph stands with its main route straight across and the rest under it. */
export const inRows = (cy: Core) => cy.scratch("_rows") === true;

/** Lays the graph out from left to right (lib/graphFit.ts: tighter where that shows it whole). */
export function layOut(cy: Core) {
  return atTrueSize(cy, () => layOutNow(cy));
}
function layOutNow(cy: Core) {
  const nodes = cy.nodes().map((n) => {
    // With its caption, so a tall caption never touches the point below it.
    const d = n.layoutDimensions({ nodeDimensionsIncludeLabels: true });
    // The ring round a labelled point is part of it: no amount is written over it.
    const ring = 2 * (n.numericStyle("outline-width") > 0 ? n.numericStyle("outline-width") + n.numericStyle("outline-offset") : 0);
    return { id: n.id(), size: Math.max(n.outerWidth(), n.outerHeight()) + ring, w: d.w, h: d.h };
  });
  const edges = () =>
    cy.edges().map((e) => {
      const turn: unknown = e.data("turn");
      return {
        id: e.id(),
        source: e.source().id(),
        target: e.target().id(),
        // Heavier flows pull straighter, so the main trail reads as a line.
        weight: Number(e.data("weight") ?? 1),
        label: e.style("label") || e.style("source-label") || e.style("target-label") ? String(e.data("label") ?? "") : "",
        labelDy: Number(e.data("labelDy") ?? -8),
        ...(typeof turn === "number" ? { turn } : {}),
      };
    });
  const rows = rowsOf(cy);
  cy.scratch("_rows", rows !== undefined);
  // Which side points stand in a block of their own: their lines from the start go round the others (lines.ts).
  cy.scratch("_wrapped", rows?.wrapped);
  // The main route straight across, its lines with their days (ADR-0116). A graph small enough to be
  // read whole keeps dagre's places below where it would not be read whole this way.
  if (rows) {
    const crowded = nodes.length > SMALL_GRAPH_NODES;
    for (const [canvas, lean, dated] of [
      [NARROW_CANVAS, 0, true],
      [REFERENCE_CANVAS, 0, true],
      [NARROW_CANVAS, 0, false],
      [REFERENCE_CANVAS, 0, false],
      [REFERENCE_CANVAS, 1, false],
    ] as const) {
      if (canvas === NARROW_CANVAS && crowded) continue;
      wordEdges(cy, lean, undefined, dated);
      const at = layoutToFit(nodes, edges(), canvas, crowded, rows);
      if (!crowded && !fitsReadable(nodes, at, canvas)) continue;
      moveTo(cy, at);
      return;
    }
    // The main route drawn alone is never laid out another way, however much was opened beside it; nor is a graph that
    // grew by a trace followed on (ADR-0186): its route goes on level, where dagre's places made it go up and down.
    if (cy.scratch("_mainOnly") === true || cy.nodes(".followed").nonempty()) {
      moveTo(cy, layoutToFit(nodes, edges(), REFERENCE_CANVAS, true, rows));
      return;
    }
    cy.scratch("_rows", false);
    cy.scratch("_wrapped", undefined);
  }
  // Every word on every line where that is read whole, else fewer of them, never smaller ones.
  // A graph small enough for a narrower window's canvas is laid out for that one.
  for (const [canvas, lean, over] of [
    [NARROW_CANVAS, 0, false],
    [REFERENCE_CANVAS, 0, false],
    [REFERENCE_CANVAS, 1, false],
    [REFERENCE_CANVAS, 2, false],
    [REFERENCE_CANVAS, 2, true],
  ] as const) {
    if (canvas === NARROW_CANVAS && nodes.length > SMALL_GRAPH_NODES) continue;
    wordEdges(cy, lean);
    const at = layoutToFit(nodes, edges(), canvas, over || nodes.length > SMALL_GRAPH_NODES);
    if (!(lean === 2 && over) && nodes.length <= SMALL_GRAPH_NODES && !fitsReadable(nodes, at, canvas)) continue;
    moveTo(cy, at);
    if (lean === 2) wordEdges(cy, lean, roomy(cy, nodes, at));
    return;
  }
}

/** The lines with room for the amount all the same, where the others had to go without: clear of
 * every point, every caption and the other amounts; a comb's lines all together, as they share its turn. */
function roomy(cy: Core, nodes: readonly FitNode[], at: Positions): Set<string> {
  const of = new Map(nodes.map((n) => [n.id, n]));
  const taken = nodes.flatMap((n) => {
    const [p, all] = [at.get(n.id)!, pointBox(n, at.get(n.id)!)];
    const under = p.y + n.size / 2;
    return [{ x1: p.x - n.size / 2, x2: p.x + n.size / 2, y1: all.y1, y2: under }, { ...all, y1: under }].map(untilted);
  });
  const out = new Set<string>();
  const combs = new Map<string, EdgeSingular[]>();
  cy.edges().forEach((e) => {
    if (e.isLoop() || !at.has(e.source().id()) || !at.has(e.target().id())) return;
    if (e.data("turn") === undefined) return;
    const shared = e.hasClass("fan-in") ? `in:${e.target().id()}` : `out:${e.source().id()}`;
    (combs.get(shared) ?? combs.set(shared, []).get(shared)!).push(e);
  });
  const long = (e: EdgeSingular) => {
    const [s, t] = [e.source().id(), e.target().id()];
    const { label, turn } = leanEdge(e.data(), 1);
    return at.get(t)!.x - at.get(s)!.x >= lineNeeds({ id: e.id(), source: s, target: t, weight: 1, label, ...(turn === undefined ? {} : { turn }) }, of.get(s)!, of.get(t)!, false, 0);
  };
  for (const lines of combs.values()) if (lines.every(long)) for (const e of lines) out.add(e.id());
  cy.edges().forEach((e) => {
    const [a, b] = [at.get(e.source().id()), at.get(e.target().id())];
    if (e.isLoop() || e.data("turn") !== undefined || !a || !b) return;
    const { label, labelDy } = leanEdge(e.data(), 1);
    const amount = amountOn(label, labelDy, a, b);
    if (taken.some((o) => tiltedMeet(amount, o, 2))) return;
    taken.push(amount);
    out.add(e.id());
  });
  return out;
}

/** Graphs with more nodes than this are laid out in a worker (dagre takes 1–2 s at 1,500+), by the
 * same code as the smaller ones here (layoutWork.ts). */
const BIG_GRAPH = 300;
/** Whether this graph's layout goes to the worker: a large one without a straight main route (that
 * layout takes under a tenth of a second on 3,000 points). */
export const forWorker = (cy: Core) => cy.nodes().length > BIG_GRAPH && cy.nodes("[main]").empty();
let layoutWorker: Worker | null = null;

/** The same layout as `layOut`, computed off the main thread. Resolves to null when a newer
 * layout was requested, or the graph drawn another way, meanwhile (its result would be stale).
 * If the worker fails, the layout is made on this thread instead. */
export function layoutOffThread(cy: Core): Promise<Map<string, Position> | null> {
  const id = nextLayout();
  const onThread = (): Map<string, Position> | null => {
    if (!isLatestLayout(id) || cy.destroyed()) return null;
    layOut(cy);
    return new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
  };
  let worker: Worker;
  try {
    layoutWorker ??= new Worker(new URL("../layout.worker.ts", import.meta.url), { type: "module" });
    worker = layoutWorker;
  } catch {
    return Promise.resolve(onThread());
  }
  const nodes = atTrueSize(cy, () =>
    cy.nodes().map((n) => {
      const d = n.layoutDimensions({ nodeDimensionsIncludeLabels: true });
      return { id: n.id(), w: d.w, h: d.h };
    }),
  );
  const edges = cy.edges().map((e) => ({
    id: e.id(),
    source: e.source().id(),
    target: e.target().id(),
    weight: Number(e.data("weight") ?? 1),
  }));
  return new Promise((resolve) => {
    const done = () => {
      worker.removeEventListener("message", on);
      worker.removeEventListener("error", broken);
      worker.removeEventListener("messageerror", broken);
    };
    const on = (ev: MessageEvent<LayoutResult>) => {
      if (ev.data.id !== id) return;
      done();
      if ("error" in ev.data) resolve(onThread());
      else resolve(isLatestLayout(id) ? new Map(ev.data.positions.map(([k, x, y]) => [k, { x, y }])) : null);
    };
    // The worker could not load or broke: a new one is made next time.
    const broken = () => {
      done();
      if (layoutWorker === worker) layoutWorker = null;
      resolve(onThread());
    };
    worker.addEventListener("message", on);
    worker.addEventListener("error", broken);
    worker.addEventListener("messageerror", broken);
    worker.postMessage({
      id,
      options: { rankDir: "LR", ...USUAL },
      nodes,
      edges,
    } satisfies LayoutRequest);
  });
}

/** Small changes (e.g. revealing a lead's route, which may also dissolve a small group) are
 * placed into the existing layout; larger ones (slider, grouping, "Show all") re-run it. */
export const MAX_PLACED = 24;
export const MAX_REMOVED = 6;

/**
 * Place new nodes into an existing left-to-right layout: each goes one column after what
 * pays it (or one before what it pays), in the nearest free slot above or below. When a new
 * route needs more columns than there are before the drawn node it reaches, everything from
 * that node rightwards moves right as a block (nothing else moves). Returns false if money
 * would still flow right to left; the caller then lays the whole graph out again.
 */
export function placeNear(cy: Core, added: cytoscape.NodeCollection, pinned: ReadonlySet<string> = new Set()): boolean {
  // A point of the straight main route has its place on it: the whole is laid out again.
  if (inRows(cy) && added.filter("[main]").nonempty()) return false;
  return atTrueSize(cy, () => placeNearNow(cy, added, pinned));
}
function placeNearNow(cy: Core, added: cytoscape.NodeCollection, pinned: ReadonlySet<string>): boolean {
  type Box = { x1: number; y1: number; x2: number; y2: number };
  type N = cytoscape.NodeSingular;
  const box = (n: N, at?: Position): Box => {
    const b = n.boundingBox({ includeLabels: true, includeOverlays: false });
    if (!at) return b;
    const p = n.position();
    return { x1: b.x1 + at.x - p.x, x2: b.x2 + at.x - p.x, y1: b.y1 + at.y - p.y, y2: b.y2 + at.y - p.y };
  };
  const overlaps = (a: Box, b: Box, m = 14) => a.x1 < b.x2 + m && b.x1 < a.x2 + m && a.y1 < b.y2 + m && b.y1 < a.y2 + m;
  const pending = new Set(added.map((n) => n.id()));
  const isNew = (id: string) => pending.has(id);
  const old: N[] = [];
  cy.nodes().forEach((n) => {
    if (!isNew(n.id())) old.push(n);
  });
  const node = (id: string) => cy.getElementById(id) as N;
  const others = (c: cytoscape.CollectionReturnValue, self: string) => {
    const out: N[] = [];
    c.forEach((m) => {
      if (m.isNode() && m.id() !== self) out.push(m);
    });
    return out;
  };
  // Column spacing as the layout made it.
  let xs = [...new Set(old.map((n) => Math.round(n.position().x)))].sort((a, b) => a - b);
  const gaps = xs.slice(1).map((x, i) => x - xs[i]!).filter((g) => g > 40).sort((a, b) => a - b);
  const colGap = gaps.length ? gaps[Math.floor(gaps.length / 2)]! : 260;
  const snap = (x: number) => xs.find((c) => Math.abs(c - x) < colGap / 3) ?? x;

  // Flow order among the new nodes: senders first.
  const indeg = new Map<string, number>([...pending].map((id) => [id, 0]));
  added.forEach((n) => {
    for (const m of others(n.outgoers("node"), n.id())) if (indeg.has(m.id())) indeg.set(m.id(), indeg.get(m.id())! + 1);
  });
  const order: string[] = [];
  const queue = [...pending].filter((id) => indeg.get(id) === 0);
  while (queue.length) {
    const id = queue.shift()!;
    order.push(id);
    for (const m of others(node(id).outgoers("node"), id)) {
      if (!indeg.has(m.id())) continue;
      indeg.set(m.id(), indeg.get(m.id())! - 1);
      if (indeg.get(m.id()) === 0) queue.push(m.id());
    }
  }
  for (const id of pending) if (!order.includes(id)) order.push(id);

  // 1. Columns: one right of the rightmost sender, else one left of the leftmost receiver.
  const colX = new Map<string, number>();
  const columns = () => {
    colX.clear();
    for (const id of order) {
      const n = node(id);
      const from = others(n.incomers("node"), id)
        .map((m) => (isNew(m.id()) ? colX.get(m.id()) : m.position().x))
        .filter((x): x is number => x !== undefined);
      if (from.length) {
        colX.set(id, snap(Math.max(...from) + colGap));
        continue;
      }
      const to = others(n.outgoers("node"), id)
        .filter((m) => !isNew(m.id()))
        .map((m) => m.position().x);
      if (to.length) colX.set(id, snap(Math.min(...to) - colGap));
    }
  };
  // 2. Room: a drawn node paid by a new one must be at least half a column to its right.
  for (let round = 0; round < 8; round++) {
    columns();
    let need: { at: number; dx: number } | null = null;
    for (const id of order) {
      const x = colX.get(id);
      if (x === undefined) continue;
      for (const m of others(node(id).outgoers("node"), id)) {
        if (isNew(m.id())) continue;
        const mx = m.position().x;
        if (mx - x < colGap / 2 && (!need || mx < need.at)) need = { at: mx, dx: x + colGap - mx };
      }
    }
    if (!need) break;
    const { at, dx } = need;
    for (const m of old) {
      if (pinned.has(m.id())) continue;
      const p = m.position();
      if (p.x >= at - 1) m.position({ x: p.x + dx, y: p.y });
    }
    xs = xs.map((c) => (c >= at - 1 ? c + dx : c));
  }
  columns();

  /** Whether a new point is past the main route's end and gets the most of what goes on from its neighbour. */
  const mainXs = cy.nodes("[main]").map((m) => m.position().x);
  const goesOn = (n: N, from: N): boolean => {
    const x = colX.get(n.id())!;
    const after = x > from.position().x;
    if (mainXs.some((m) => (after ? m >= x - 1 : m <= x + 1))) return false;
    const amount = (m: N) => m.edgesWith(from).reduce((k, e) => k + Number(e.data("amount") ?? 0), 0);
    return others(after ? from.outgoers("node") : from.incomers("node"), from.id()).every((m) => m.id() === n.id() || amount(m) <= amount(n));
  };

  // 3. Rows: the nearest free slot by the node it is attached to.
  const boxes: Box[] = old.map((n) => box(n));
  const done = new Set<string>();
  for (const id of order) {
    const x = colX.get(id);
    if (x === undefined) continue;
    const n = node(id);
    const placedNow = (m: N) => !isNew(m.id()) || done.has(m.id());
    const anchor = others(n.incomers("node"), id).find(placedNow) ?? others(n.outgoers("node"), id).find(placedNow);
    // Beside a straight main route a new point goes under it, never over its amounts.
    const under = inRows(cy) && !n.data("main");
    const y0 = under ? Math.max(anchor?.position().y ?? 0, UNDER_MAIN + n.outerHeight() / 2) : (anchor?.position().y ?? 0);
    const step = Math.max(40, box(n).y2 - box(n).y1 + 16);
    let y = y0;
    // Past the end of the main route the largest line goes straight on, level with it.
    if (under && anchor && goesOn(n, anchor) && !boxes.some((b) => overlaps(box(n, { x, y: anchor.position().y }), b))) {
      n.position({ x, y: anchor.position().y });
      boxes.push(box(n));
      done.add(id);
      continue;
    }
    for (let k = 0; k < 60; k++) {
      const cand = y0 + (under ? k : (k % 2 === 0 ? 1 : -1) * Math.ceil(k / 2)) * step;
      if (!boxes.some((b) => overlaps(box(n, { x, y: cand }), b))) {
        y = cand;
        break;
      }
    }
    n.position({ x, y });
    boxes.push(box(n));
    done.add(id);
  }
  // Anything not connected to a drawn node: below everything.
  let bottom = Math.max(...boxes.map((b) => b.y2), 0);
  for (const id of pending) {
    if (done.has(id)) continue;
    bottom += 80;
    node(id).position({ x: xs[0] ?? 0, y: bottom });
  }
  // Money always flows left to right.
  let ok = true;
  added.connectedEdges().forEach((e) => {
    if (e.isEdge() && !e.isLoop() && e.source().position().x >= e.target().position().x - 1) {
      ok = false;
      if (DEBUG) console.debug("placeNear: right to left", e.source().id(), "→", e.target().id());
    }
  });
  return ok;
}

/** Whether every comb's line is long enough to turn between its two points: Cytoscape draws none
 * of a line that is not. */
export function combsFit(cy: Core): boolean {
  return atTrueSize(cy, () => combsFitNow(cy));
}
function combsFitNow(cy: Core): boolean {
  let ok = true;
  cy.edges(".fan-in, .fan-out").forEach((e) => {
    if (!e.isLoop() && !combFits(e)) ok = false;
  });
  return ok;
}
export function combFits(e: EdgeSingular): boolean {
  const [s, t] = [e.source(), e.target()];
  return t.position().x - s.position().x >= Math.abs(Number(e.data("turn") ?? 0)) + (s.outerWidth() + t.outerWidth()) / 2;
}

/** Re-enables Cytoscape's warnings after the last glide (glides can overlap). */
let warningsTimer: ReturnType<typeof setTimeout> | undefined;

/** Move nodes from `from` to where they are now, smoothly (or not at all if reduced motion). */
export function glide(cy: Core, from: Map<string, Position>) {
  if (reducedMotion()) return;
  // While nodes pass each other, Cytoscape warns about edges it cannot draw for a frame.
  cytoscape.warnings(false);
  clearTimeout(warningsTimer);
  warningsTimer = setTimeout(() => cytoscape.warnings(true), MOVE_MS + 150);
  cy.nodes().forEach((n) => {
    const to = { ...n.position() };
    const start = from.get(n.id());
    if (!start || (Math.abs(start.x - to.x) < 0.5 && Math.abs(start.y - to.y) < 0.5)) return;
    n.position(start);
    n.animate({ position: to }, { duration: MOVE_MS, easing: "ease-in-out-cubic" });
  });
}
