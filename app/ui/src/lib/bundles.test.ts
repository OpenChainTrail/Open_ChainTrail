import { describe, expect, it } from "vitest";
import alloutputs from "../../fixtures/btc_trace_alloutputs.json";
import chain from "../../fixtures/btc_trace_chain.json";
import colonial from "../../fixtures/btc_trace_colonial.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import large from "../../fixtures/btc_trace_large.json";
import payout from "../../fixtures/earlier/btc_trace_payout_chain.json";
import { isBundleId } from "./bundles";
import { MIN_ROUTE_ZOOM, type Lean, buildDisplay, everyRouteBp, graphStyle, leanEdge, isGroupId, leadSpine, opensOnMainRoute } from "./graph";
import { SMALL_GRAPH_NODES, overviewStep } from "./graphFit";
import { nodeStyleKey } from "./meaning";
import { toTrace } from "./model";
import { answerLead } from "./story";

const LARGE = { large, chain, fanin, alloutputs, payout };
const draw = (v: unknown, expanded: Iterable<string> = [], keep: ReadonlySet<string> = new Set()) => {
  const t = toTrace(v as never);
  return buildDisplay(t, { minShareBp: 0, simplify: true, main: leadSpine(t, answerLead(t)!), mainOnly: true, expanded: new Set(expanded), keep, keepEdges: new Set() });
};
const points = (d: ReturnType<typeof draw>) => d.elements.filter((e) => e.group === "nodes");
const labelOf = (d: ReturnType<typeof draw>, id: string) => String(points(d).find((n) => n.data.id === id)!.data.label);

describe.each(Object.entries(LARGE))("the main route of a large trace: %s", (_, v) => {
  const t = toTrace(v as never);
  const d = draw(v);
  const route = leadSpine(t, answerLead(t)!);

  it("opens on it, and draws, counts or says every point of the trace", () => {
    expect(opensOnMainRoute(t, SMALL_GRAPH_NODES)).toBe(true);
    const counted = [...d.groups.values()].flatMap((g) => g.members);
    expect(new Set(counted).size).toBe(counted.length);
    const said = [...d.noted.values()].reduce((k, n) => k + n.points, 0);
    expect(d.shown + counted.length + said + d.unlinked).toBe(t.graph.nodes.length);
    expect(d.hidden).toBe(0);
    for (const g of d.groups.values()) if (g.kind === "bundle") expect(labelOf(d, g.id)).toContain(`+${g.members.length} `);
    for (const [id, n] of d.noted) expect(labelOf(d, d.nodeOf.get(id)!)).toMatch(d.nodeOf.get(id) === id ? new RegExp(`\\+${n.points} smaller$`) : /\+\d+ smaller$/);
  });

  it("draws the whole route with the day of every transfer on it, and nothing beside it as a comb", () => {
    for (const id of route.nodes) expect(isBundleId(d.nodeOf.get(id)!)).toBe(false);
    const lines = d.elements.filter((e) => e.group === "edges");
    for (const id of route.edges) {
      const line = lines.find((e) => e.data.id === d.edgeOf.get(id));
      if (line && t.graph.edges.find((e) => e.id === id)!.time !== null) expect(String(line.data.label)).toMatch(/\d{4}-\d\d-\d\d/);
    }
    for (const e of lines) expect(String(e.classes)).not.toMatch(/fan-(in|out)/);
  });

  it("stacks no point a warning is about, and never two names in one stack", () => {
    const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
    for (const g of d.groups.values()) {
      if (g.kind === "chain") continue;
      for (const m of g.members) expect(["mixer", "sanctioned", "crime"]).not.toContain(nodeStyleKey(byId.get(m)!));
      const names = new Set(g.members.map((m) => byId.get(m)!).map((n) => (n.category === "unknown_service" ? null : n.entity)));
      if (g.kind === "group") expect(names.size).toBe(1);
    }
  });

  it("opens a group one route at a time, to its largest end first, until every point is drawn", () => {
    const first = [...d.groups.values()].filter((g) => g.kind === "bundle").sort((a, b) => b.members.length - a.members.length)[0];
    if (first) {
      const lead = (id: string) => t.graph.nodes.find((n) => n.id === id)!.lead?.equiv ?? 0n;
      const largest = first.members.reduce((a, b) => (lead(b) > lead(a) ? b : a));
      const next = draw(v, [first.id]);
      expect(isBundleId(next.nodeOf.get(largest) ?? "")).toBe(false);
      expect(next.shown).toBeGreaterThan(d.shown);
    }
    const open = new Set<string>();
    let now = d;
    for (let k = 0; k < 500; k++) {
      const more = [...now.groups.keys(), ...[...now.noted.values()].map((n) => n.id)].filter((id) => !open.has(id));
      if (more.length === 0) break;
      for (const id of more) open.add(id);
      now = draw(v, open);
    }
    expect([...now.groups.keys(), ...now.noted.keys()]).toEqual([]);
    expect(now.shown + now.unlinked).toBe(t.graph.nodes.length);
  }, 30_000);

  it("draws every route with few enough points to follow, and says how many flows are hidden", () => {
    const [t, bp] = [toTrace(v as never), everyRouteBp(toTrace(v as never))];
    const d = buildDisplay(t, { minShareBp: bp, simplify: true, main: leadSpine(t, answerLead(t)!), expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    expect(d.mainOnly).toBe(false);
    expect(points(d).length).toBeLessThanOrEqual(300);
    expect(d.hidden > 0).toBe(bp > 0);
    // The main route's lines have their days in the words made for a straight route.
    for (const e of d.elements.filter((x) => x.group === "edges" && x.data.main))
      for (const lean of [0, 1, 2] as Lean[]) expect(leanEdge(e.data, lean, true).label).toMatch(/\d{4}-\d\d-\d\d/);
  });

  it("draws the route to a chosen lead whole, whatever it was gathered in", () => {
    const last = leadSpine(t, t.leads.length - 1).nodes;
    const kept = draw(v, [], last);
    for (const id of last) expect(kept.nodeOf.get(id) ?? "bundle:").not.toMatch(/^(bundle|group):/);
  });
});

describe("what stays as it was", () => {
  it("opens a small trace on every route, with nothing gathered", () => {
    expect(opensOnMainRoute(toTrace(colonial as never), SMALL_GRAPH_NODES)).toBe(false);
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
  it("draws no point larger than the room between two rows while a long route is shown whole", () => {
    for (const zoom of [overviewStep(MIN_ROUTE_ZOOM, false), 0.2, 0.3, 0.5]) {
      const border = (selector: string) => (graphStyle(p, false, false, zoom).filter((b) => b.selector === selector).at(-1) as unknown as { style: Record<string, number> }).style["border-width"]!;
      const across = (group: boolean) => at(zoom, "node", "width", { size: 30 }, group ? ["group"] : []) / zoom + border(group ? "node.group" : "node.lead, node.seed");
      expect((across(false) + across(true)) / 2).toBeLessThan(95);
    }
  });
  it("changes size in steps, seldom while the view zooms, and not at all where captions are drawn", () => {
    expect(overviewStep(0.5, true)).toBe(1);
    const steps = new Set(Array.from({ length: 200 }, (_, i) => overviewStep(0.1 + i * 0.003, false)));
    expect(steps.size).toBeLessThanOrEqual(10);
    for (const z of [0.03, 0.2, 0.7]) expect(overviewStep(z, false)).toBeLessThanOrEqual(z + 1e-9);
  });
});
