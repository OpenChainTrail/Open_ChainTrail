import { describe, expect, it } from "vitest";
import alloutputs from "../../fixtures/btc_trace_alloutputs.json";
import chain from "../../fixtures/btc_trace_chain.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import large from "../../fixtures/btc_trace_large.json";
import payout from "../../fixtures/btc_trace_payout_chain.json";
import { isBundleId } from "./bundles";
import { READABLE_NODES, buildDisplay, defaultMinShareBp, graphStyle, isGroupId, leadSpine, needsBundles } from "./graph";
import { overviewStep } from "./graphFit";
import { toTrace } from "./model";

const LARGE = { large, chain, fanin, alloutputs, payout };
const draw = (v: unknown, expanded: Iterable<string> = [], bundle = true) =>
  buildDisplay(v as never, { minShareBp: 0, simplify: true, bundle, expanded: new Set(expanded), keep: new Set(), keepEdges: new Set() });
const points = (d: ReturnType<typeof draw>) => d.elements.filter((e) => e.group === "nodes");

describe.each(Object.entries(LARGE))("a large trace drawn whole: %s", (_, v) => {
  const t = toTrace(v as never);
  const d = draw(v);

  it("draws few points, and every point of the trace is drawn or counted in one", () => {
    expect(needsBundles(v as never, 0)).toBe(true);
    expect(points(d).length).toBeLessThanOrEqual(READABLE_NODES);
    expect(points(draw(v, [], false)).length).toBeGreaterThan(READABLE_NODES);
    const counted = [...d.groups.values()].flatMap((g) => g.members);
    expect(new Set(counted).size).toBe(counted.length);
    expect(d.shown + counted.length + d.unlinked).toBe(t.graph.nodes.length);
    for (const g of d.groups.values())
      if (g.kind === "bundle") expect(String(points(d).find((n) => n.data.id === g.id)!.data.label)).toContain(`+${g.members.length} `);
  });

  it("draws the starts and the whole way to the largest end one by one, on lines of full weight", () => {
    const largest = t.leads.map((l, i) => ({ i, e: l.equiv })).sort((a, b) => (b.e > a.e ? 1 : b.e < a.e ? -1 : a.i - b.i))[0]!.i;
    const way = leadSpine(t, largest);
    for (const n of t.graph.nodes) if (n.seed) expect(d.nodeOf.get(n.id)).toBe(n.id);
    for (const id of way.nodes) expect(isBundleId(d.nodeOf.get(id)!)).toBe(false);
    const quiet = new Set(d.elements.filter((e) => e.group === "edges" && String(e.classes).split(" ").includes("quiet")).map((e) => e.data.id));
    for (const id of way.edges) expect(quiet.has(d.edgeOf.get(id)!)).toBe(false);
  });

  it("opens a bundle a step at a time until every point is drawn, losing none", () => {
    const open = new Set<string>();
    let now = d;
    for (let k = 0; k < 400; k++) {
      const next = [...now.groups.keys()].filter((id) => !open.has(id));
      if (next.length === 0) break;
      // A few at a time: every step of a large trace on its own takes seconds.
      const members = next.slice(0, 5).flatMap((id) => [...now.groups.get(id)!.members]);
      for (const id of next.slice(0, 5)) open.add(id);
      now = draw(v, open);
      for (const m of members) expect(now.nodeOf.has(m)).toBe(true);
    }
    expect([...now.groups.keys()]).toEqual([]);
    expect(now.shown + now.unlinked).toBe(t.graph.nodes.length);
  });
});

describe("what stays as it was", () => {
  it("draws no bundle where a trace opens, nor in a small one", () => {
    for (const v of Object.values(LARGE)) expect(needsBundles(v as never, defaultMinShareBp(v as never))).toBe(false);
    expect(needsBundles(colonial as never, 0)).toBe(false);
    expect(isGroupId("bundle:x")).toBe(true);
  });
});

describe("points and lines in a view too small for captions", () => {
  const p = { ink: "#000000", muted: "#555555", surface: "#ffffff", trail: "#336699", route: "#4433cc", select: "#111111", labelled: "#aa4477", nodes: {} } as never;
  const at = (zoom: number, selector: string, key: string, data: Record<string, number>, classes: string[]) => {
    const rules = graphStyle(p, false, false, zoom).filter((b) => b.selector === selector);
    const f = (rules.at(-1) as unknown as { style: Record<string, unknown> }).style[key] as (e: unknown) => number;
    return f({ data: (k: string) => data[k], hasClass: (c: string) => classes.includes(c) }) * zoom;
  };
  it("keeps the start and the main routes at a size to see, in order of their share, the rest quiet", () => {
    for (const zoom of [0.02, 0.1, 0.4]) {
      expect(at(zoom, "node", "width", { size: 30 }, ["seed"])).toBeGreaterThanOrEqual(24);
      expect(at(zoom, "node", "width", { size: 30 }, [])).toBeGreaterThanOrEqual(12);
      const line = (width: number, classes: string[] = []) => at(zoom, "edge", "width", { width }, classes);
      expect(line(1.25)).toBeGreaterThanOrEqual(2);
      expect(line(10)).toBeGreaterThan(line(5) + 1);
      expect(line(1.25, ["quiet"])).toBeLessThan(line(1.25));
    }
  });
  it("changes size in steps, seldom while the view zooms, and not at all where captions are drawn", () => {
    expect(overviewStep(0.5, true)).toBe(1);
    const steps = new Set(Array.from({ length: 200 }, (_, i) => overviewStep(0.1 + i * 0.003, false)));
    expect(steps.size).toBeLessThanOrEqual(10);
    for (const z of [0.03, 0.2, 0.7]) expect(overviewStep(z, false)).toBeLessThanOrEqual(z + 1e-9);
  });
});
