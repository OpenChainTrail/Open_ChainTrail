import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import large from "../../fixtures/btc_trace_large.json";
import backward from "../../fixtures/btc_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import { toTrace } from "./model";
import { type Followed, joinTraces, joinedId, leadOrigin, originOf } from "./join";
import { buildDisplay, defaultMinShareBp, leadPath, nodeForLead } from "./graph";

const first = toTrace(forward as unknown as TraceView);
const second = toTrace(large as unknown as TraceView);
const eth = toTrace(ethForward as unknown as AccountTraceView);

/** The first trace's first unexplored lead and the point it ends at. */
function openEnd(t = first) {
  const i = t.leads.findIndex((l) => l.kind.kind === "unexplored");
  return { i, node: nodeForLead(t, i)!, lead: t.leads[i]! };
}

describe("one board that grows (ADR-0074)", () => {
  it("draws a followed trace on from its point, leaving the first trace as it is", () => {
    const end = openEnd();
    const f: Followed = { n: 2, at: end.node.id, equiv: end.lead.equiv, trace: second };
    const { trace: b, offsets } = joinTraces(first, [f]);
    // The first trace: every point, transfer and lead unchanged, in its own numbers.
    for (const n of first.graph.nodes) expect(b.graph.nodes.find((x) => x.id === n.id)).toEqual(n);
    for (const e of first.graph.edges) expect(b.graph.edges.find((x) => x.id === e.id)).toEqual(e);
    expect(b.leads.slice(0, first.leads.length)).toEqual(first.leads);
    expect(b.seedAmount).toBe(first.seedAmount);
    // The followed one: its start is the point; every other point of it once, its own.
    const seeds = second.graph.nodes.filter((n) => n.seed).map((n) => n.id);
    for (const n of second.graph.nodes) {
      const there = b.graph.nodes.filter((x) => x.id === joinedId(2, n.id));
      expect(there.length).toBe(seeds.includes(n.id) ? 0 : 1);
      if (!seeds.includes(n.id)) expect(there[0]!.followed).toBe(2);
    }
    const ids = new Set(b.graph.nodes.map((n) => n.id));
    expect(ids.size).toBe(b.graph.nodes.length);
    for (const e of b.graph.edges) {
      expect(ids.has(e.source)).toBe(true);
      expect(ids.has(e.target)).toBe(true);
    }
    // Its transfers out of its start leave the point it was followed from.
    const out = b.graph.edges.filter((e) => e.followed === 2 && e.source === end.node.id);
    expect(out.length).toBeGreaterThan(0);
    // Its leads after the first trace's, each found again by its number on the board.
    expect(offsets.get(2)).toBe(first.leads.length);
    expect(b.leads.length).toBe(first.leads.length + second.leads.length);
    for (let i = 0; i < second.leads.length; i++) {
      expect(leadOrigin({ trace: b, offsets }, first.leads.length + i)).toEqual({ n: 2, index: i });
      expect(b.leads[first.leads.length + i]!.followed).toBe(2);
      expect(b.leads[first.leads.length + i]!.amount).toBe(second.leads[i]!.amount);
    }
    expect(leadOrigin({ trace: b, offsets }, 0)).toEqual({ n: 1, index: 0 });
  });

  it("states its shares in the first trace's terms, its own amounts unchanged", () => {
    const end = openEnd();
    const f: Followed = { n: 2, at: end.node.id, equiv: end.lead.equiv, trace: second };
    const { trace: b } = joinTraces(first, [f]);
    for (const e of second.graph.edges) {
      const j = b.graph.edges.find((x) => x.id === joinedId(2, e.id));
      if (!j) continue;
      expect(j.amount).toBe(e.amount);
      expect(j.equiv).toBe((e.equiv * end.lead.equiv) / second.seedAmount);
    }
    // All it traced stands for no more than the share followed there.
    const leadsEquiv = b.leads.filter((l) => l.followed === 2).reduce((s, l) => s + l.equiv, 0n);
    expect(leadsEquiv <= end.lead.equiv).toBe(true);
  });

  it("draws a followed lead's route back through both traces to the first start", () => {
    const end = openEnd();
    const { trace: b } = joinTraces(first, [{ n: 2, at: end.node.id, equiv: end.lead.equiv, trace: second }]);
    const i = b.leads.findIndex((l) => l.followed === 2 && nodeForLead(b, b.leads.indexOf(l))?.followed === 2);
    const path = leadPath(b, i);
    const start = first.graph.nodes.find((n) => n.seed)!;
    expect(path.nodes.has(start.id)).toBe(true);
    expect(path.nodes.has(end.node.id)).toBe(true);
    // And the board draws: the followed points are in the display.
    const d = buildDisplay(b, { minShareBp: defaultMinShareBp(b), simplify: true, expanded: new Set(), keep: path.nodes, keepEdges: path.edges });
    expect([...d.nodeOf.keys()].some((id) => originOf(id).n === 2)).toBe(true);
  });

  it("leaves out the payment into an account trace's start (the first trace draws it)", () => {
    const end = openEnd();
    const { trace: b } = joinTraces(first, [{ n: 2, at: end.node.id, equiv: end.lead.equiv, trace: eth }]);
    const seedEdge = eth.graph.edges.find((e) => e.role.role === "seed");
    if (seedEdge) {
      expect(b.graph.edges.some((e) => e.id === joinedId(2, seedEdge.id))).toBe(false);
      const sender = seedEdge.source;
      if (!eth.graph.edges.some((e) => e.role.role !== "seed" && (e.source === sender || e.target === sender)))
        expect(b.graph.nodes.some((n) => n.id === joinedId(2, sender))).toBe(false);
    }
  });

  it("joins a trace followed from a followed one, and leaves out one whose point is gone", () => {
    const end = openEnd();
    const two: Followed = { n: 2, at: end.node.id, equiv: end.lead.equiv, trace: second };
    const { trace: b2 } = joinTraces(first, [two]);
    const at = b2.graph.nodes.find((n) => n.followed === 2 && n.lead)!;
    const three: Followed = { n: 3, at: at.id, equiv: at.lead!.equiv, trace: toTrace(backward as unknown as TraceView) };
    const { trace: b3, offsets } = joinTraces(first, [three, two]);
    expect(b3.graph.nodes.some((n) => n.followed === 3)).toBe(true);
    expect(offsets.get(3)).toBe(first.leads.length + second.leads.length);
    // Its hops count on from where it starts.
    const hop3 = Math.min(...b3.graph.nodes.filter((n) => n.followed === 3).map((n) => n.hop));
    expect(hop3).toBeGreaterThanOrEqual(at.hop);
    // Without trace 2, trace 3's point is not on the board: it is left out.
    const { trace: only3, offsets: o3 } = joinTraces(first, [three]);
    expect(only3.graph.nodes.some((n) => n.followed === 3)).toBe(false);
    expect(o3.has(3)).toBe(false);
  });

  it("is the first trace itself when nothing is followed", () => {
    expect(joinTraces(first, []).trace).toBe(first);
    expect(originOf("bc1qexample")).toEqual({ n: 1, id: "bc1qexample" });
    expect(originOf(joinedId(4, "seed|0xab|0x1|0x2"))).toEqual({ n: 4, id: "seed|0xab|0x1|0x2" });
  });
});
