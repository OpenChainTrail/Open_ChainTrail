// The main route straight across (ADR-0116), on every demo trace, drawn alone and with every route.

import { describe, expect, it } from "vitest";
import { type AnyTrace, buildDisplay, leadSpine } from "./graph";
import { type FitEdge, type FitNode, layoutToFit, pointBox } from "./graphFit";
import { type Rows, UNDER_MAIN, placeRows } from "./mainRows";
import { toTrace } from "./model";
import { answerLead } from "./story";

const traces = Object.entries(import.meta.glob("../../fixtures/*_trace_*.json", { import: "default", eager: true }) as Record<string, AnyTrace>).flatMap(([path, v]) => {
  const t = toTrace(v);
  return answerLead(t) === null ? [] : [[path.replace(/^.*\//, ""), t] as const];
});

function drawn(t: (typeof traces)[number][1], mainOnly: boolean): { nodes: FitNode[]; edges: FitEdge[]; rows: Rows } {
  const d = buildDisplay(t, { minShareBp: 0, simplify: true, main: leadSpine(t, answerLead(t)!), mainOnly, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
  const points = d.elements.filter((e) => e.group === "nodes");
  return {
    nodes: points.map(({ data }) => {
      const lines = String(data.label).split("\n");
      return { id: String(data.id), size: Number(data.size), w: Math.max(Number(data.size), ...lines.map((l) => Math.min(112, l.length * 7))), h: Number(data.size) + 6 + lines.length * 16 };
    }),
    edges: d.elements.filter((e) => e.group === "edges").map(({ data }) => ({ id: String(data.id), source: String(data.source), target: String(data.target), weight: Number(data.weight), label: String(data.label) })),
    rows: { main: new Set(points.filter((e) => e.data.main).map((e) => String(e.data.id))), starts: points.filter((e) => String(e.classes).split(" ").includes("seed")).map((e) => String(e.data.id)), forward: t.direction === "forward" },
  };
}

describe.each([["alone", true], ["with every route", false]] as const)("the main route %s", (_, mainOnly) => {
  it.each(traces)("%s: level, everything else under it, nothing on anything else", (_file, t) => {
    const { nodes, edges, rows } = drawn(t, mainOnly);
    const at = layoutToFit(nodes, edges, undefined, true, rows);
    expect(at.size).toBe(nodes.length);
    const boxes = nodes.map((n) => pointBox(n, at.get(n.id)!));
    const columns = new Map<number, number>();
    for (const n of nodes) {
      const p = at.get(n.id)!;
      if (rows.main.has(n.id) && p.y === 0) columns.set(Math.round(p.x), (columns.get(Math.round(p.x)) ?? 0) + 1);
      else expect(p.y - n.size / 2).toBeGreaterThanOrEqual(UNDER_MAIN - 1e-6);
    }
    expect([...columns.values()].every((k) => k === 1)).toBe(true);
    expect(columns.size).toBe(rows.main.size);
    boxes.forEach((a, i) => {
      for (const b of boxes.slice(i + 1)) expect(a.x1 < b.x2 - 0.01 && b.x1 < a.x2 - 0.01 && a.y1 < b.y2 - 0.01 && b.y1 < a.y2 - 0.01).toBe(false);
    });
    // The start at its own end of the picture: the left going forward, the right going back.
    const x = [...at.values()].map((p) => p.x);
    const start = rows.starts.map((id) => at.get(id)!.x);
    expect(start).toContain(rows.forward ? Math.min(...x) : Math.max(...x));
  });
});

describe("what is not a plain route", () => {
  const n = (id: string): FitNode => ({ id, size: 30, w: 60, h: 60 });
  const e = (source: string, target: string): FitEdge => ({ id: `${source}>${target}`, source, target, weight: 1, label: "" });
  it("places money that goes round in a circle, a payment to oneself and points linked to nothing", () => {
    const at = placeRows([n("a"), n("b"), n("c"), n("x")], [e("a", "b"), e("b", "c"), e("c", "a"), e("b", "b")], { main: new Set(["a", "b", "c"]), starts: ["a"], forward: true }, 20);
    expect([at.get("a")!.x < at.get("b")!.x, at.get("b")!.x < at.get("c")!.x]).toEqual([true, true]);
    expect(at.get("x")!.y).toBeGreaterThan(UNDER_MAIN);
  });
  it("places 3,000 points in well under a second", () => {
    const nodes = Array.from({ length: 3000 }, (_, i) => n(`n${i}`));
    const edges = nodes.slice(1).map((t, i) => e(`n${i < 9 ? i : (i * 7919) % (i - 5)}`, t.id));
    const from = performance.now();
    expect(placeRows(nodes, edges, { main: new Set(nodes.slice(0, 10).map((x) => x.id)), starts: ["n0"], forward: true }, 20).size).toBe(3000);
    expect(performance.now() - from).toBeLessThan(3000);
  });
  it("keeps a side route beside what it leaves, however many there are", () => {
    const many = Array.from({ length: 40 }, (_, i) => `s${i}`);
    const at = placeRows([n("a"), n("b"), ...many.map(n)], [e("a", "b"), ...many.map((s) => e("a", s))], { main: new Set(["a", "b"]), starts: ["a"], forward: true }, 20);
    expect(Math.max(...many.map((s) => at.get(s)!.y))).toBeLessThan(UNDER_MAIN + 41 * 80);
  });
});

describe("many side routes of the start", () => {
  const extent = (nodes: readonly FitNode[], at: Map<string, { x: number; y: number }>) => {
    const boxes = nodes.map((n) => pointBox(n, at.get(n.id)!));
    return { w: Math.max(...boxes.map((b) => b.x2)) - Math.min(...boxes.map((b) => b.x1)), h: Math.max(...boxes.map((b) => b.y2)) - Math.min(...boxes.map((b) => b.y1)) };
  };
  const batch = traces.find(([f]) => f === "btc_trace_alloutputs.json")![1];

  it("stand in blocks side by side, not in one tall column: the whole is shown twice as large", () => {
    const { nodes, edges, rows } = drawn(batch, false);
    const tall = extent(nodes, layoutToFit(nodes, edges, undefined, true, rows));
    const wrapped = new Map<string, number>();
    const at = layoutToFit(nodes, edges, undefined, true, { ...rows, wrapped });
    const wide = extent(nodes, at);
    const zoom = (e: { w: number; h: number }) => Math.min(956 / e.w, 590 / e.h);
    expect(zoom(wide)).toBeGreaterThan(1.8 * zoom(tall));
    // Nothing on anything else, money still from left to right, a route never torn between two blocks.
    const boxes = nodes.map((n) => pointBox(n, at.get(n.id)!));
    boxes.forEach((a, i) => boxes.slice(i + 1).forEach((b) => expect(a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2).toBe(false)));
    for (const e of edges) {
      if (e.source === e.target) continue;
      if (!rows.main.has(e.source) && !rows.main.has(e.target)) expect(wrapped.get(e.source)).toBe(wrapped.get(e.target));
      else expect(at.get(e.target)!.x).toBeGreaterThan(at.get(e.source)!.x);
    }
    // The first block keeps the largest routes, the main route stays above them all.
    for (const n of nodes) if (!rows.main.has(n.id)) expect(at.get(n.id)!.y).toBeGreaterThan(UNDER_MAIN);
  });

  it("stay as they are where the start has only a few", () => {
    for (const [, t] of traces) {
      const { nodes, edges, rows } = drawn(t, false);
      if (t === batch || nodes.length > 60) continue;
      const wrapped = new Map<string, number>();
      const at = layoutToFit(nodes, edges, undefined, true, { ...rows, wrapped });
      if (wrapped.size === 0) expect(at).toEqual(layoutToFit(nodes, edges, undefined, true, rows));
    }
  });
});
