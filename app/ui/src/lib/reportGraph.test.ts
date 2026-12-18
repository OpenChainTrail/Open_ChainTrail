import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { buildDisplay, defaultMinShareBp } from "./graph";
import { NODE_STYLES } from "./meaning";
import { toTrace } from "./model";
import { graphCaption, graphPicture, shapePath } from "./reportGraph";

const traces: [string, TraceView | AccountTraceView][] = [
  ["Colonial (Bitcoin, forward)", colonial as unknown as TraceView],
  ["a fan-in of hundreds of addresses (Bitcoin)", fanin as unknown as TraceView],
  ["a bridge (Ethereum)", bridge as unknown as AccountTraceView],
  ["SDNY (Tron, backward)", sdny as unknown as AccountTraceView],
];

describe("the graph as a report picture (ADR-0058)", () => {
  it.each(traces)("draws what the Graph tab draws, no more and no less: %s", (_, view) => {
    const t = toTrace(view);
    const p = graphPicture(t)!;
    const d = buildDisplay(t, { minShareBp: defaultMinShareBp(t), simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
    const nodes = d.elements.filter((e) => e.group === "nodes");
    const edges = d.elements.filter((e) => e.group === "edges" && e.data.source !== e.data.target);
    expect(p.points).toHaveLength(nodes.length);
    expect(p.lines).toHaveLength(edges.length);
    // Every word of a point's label is on the picture, in order.
    const said = (lines: string[]) => lines.join(" ").replace(/\s+/g, "");
    expect(p.points.map((x) => said(x.lines)).sort()).toEqual(nodes.map((n) => String(n.data.label).replace(/\s+/g, "")).sort());
    // An amount is on a line or left off (a small flow of a busy graph), never changed.
    const labels = new Set(edges.map((e) => String(e.data.label)));
    for (const l of p.lines) expect(l.label === "" || labels.has(l.label)).toBe(true);
    expect(p.shown).toBe(d.shown);
    expect(p.hidden).toBe(d.hidden + d.unlinked);
  });

  it.each(traces)("keeps every point inside the picture and apart from the others: %s", (_, view) => {
    const p = graphPicture(view)!;
    expect(p.width).toBeGreaterThan(0);
    expect(p.height).toBeGreaterThan(0);
    for (const a of p.points) {
      expect(a.x - a.size / 2).toBeGreaterThanOrEqual(0);
      expect(a.x + a.size / 2).toBeLessThanOrEqual(p.width);
      expect(a.y - a.size / 2).toBeGreaterThanOrEqual(0);
      expect(a.y + a.size / 2 + 5 + a.lines.length * 14.5).toBeLessThanOrEqual(p.height + 1);
      for (const b of p.points) if (a !== b) expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan((a.size + b.size) / 2);
    }
    for (const l of p.lines) expect(l.path).toMatch(/^M [-\d. ]+( [LQ] [-\d. ]+)+$/);
  });

  it("marks what is not a plain fact as the graph does, and says so under the picture", () => {
    const t = toTrace(sdny as unknown as AccountTraceView);
    const p = graphPicture(t)!;
    // A service found by behaviour is an inference: a dashed outline, named in the caption.
    expect(p.points.some((x) => x.outline === "dashed")).toBe(true);
    const caption = graphCaption(p, false).join(" ");
    expect(caption).toContain("Dashed outline: identified by inference, not a fact.");
    expect(caption).toContain("from the sources on the left");
    expect(caption).toContain(`${p.shown} of its ${p.total} points`);
    const c = graphPicture(colonial as unknown as TraceView)!;
    expect(c.points.some((x) => x.ring)).toBe(true);
    expect(graphCaption(c, true).join(" ")).toContain("named by a third-party label, a lead and not proof of ownership");
    // A large trace says how much of it is not drawn.
    const big = graphPicture(fanin as unknown as TraceView)!;
    expect(big.hidden).toBeGreaterThan(0);
    expect(graphCaption(big, true)[0]).toMatch(/\d+ not drawn \(flows under [\d.]+% of the traced amount\)/);
  });

  it("has a shape for every kind of point, and nothing to draw without a transfer", () => {
    for (const k of Object.keys(NODE_STYLES) as (keyof typeof NODE_STYLES)[]) expect(shapePath(k, 30)).toMatch(/^M .* Z$/);
    const t = toTrace(colonial as unknown as TraceView);
    expect(graphPicture({ ...t, graph: { nodes: t.graph.nodes.slice(0, 1), edges: [] } })).toBeNull();
  });
});
