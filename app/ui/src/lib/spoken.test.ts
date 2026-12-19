import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import { buildDisplay } from "./graph";
import { CONFIDENCE_NAMES, categoryName, leadKindName } from "./meaning";
import { type Trace, allocationTag, isAllocated, toTrace } from "./model";
import { basisWord, endSpoken, leadSpoken, nodeSpoken } from "./spoken";

const fixtures = import.meta.glob("../../fixtures/*trace*.json", { import: "default", eager: true }) as Record<string, TraceView | AccountTraceView>;
const traces: [string, Trace][] = Object.entries(fixtures).map(([f, v]) => [f, toTrace(v)]);

describe("what a screen reader says for a lead (audit A11Y-1)", () => {
  it.each(traces)("%s: every lead's name carries its marks in the visible words", (_, t) => {
    for (const lead of t.leads) {
      const s = leadSpoken(t, lead);
      expect(s.startsWith(`${lead.title}`)).toBe(true);
      expect(s).toContain(leadKindName(lead.kind, t.chain));
      expect(s).toContain(`${CONFIDENCE_NAMES[lead.confidence]} confidence`);
      expect(s).toContain(basisWord(lead.claim));
      if (lead.category) expect(s).toContain(categoryName(lead.category));
      if (isAllocated(t, lead)) expect(s).toContain(allocationTag(t));
      expect(s).toMatch(/%/);
    }
  });

  it("a labelled, allocated lead is read as a label with its share tag, never as a fact", () => {
    const t = toTrace(btcBackward as unknown as TraceView);
    const lead = t.leads.find((l) => l.claim.kind === "attribution" && isAllocated(t, l))!;
    const s = leadSpoken(t, lead);
    expect(s).toContain("Label");
    expect(s).toContain("proportional share");
    expect(s).not.toContain("On-chain fact");
  });

  it("a fact lead says so, and a group row says how many it stands for", () => {
    const t = toTrace(ethBridge as unknown as AccountTraceView);
    const lead = t.leads.find((l) => l.claim.kind === "fact")!;
    expect(leadSpoken(t, lead)).toContain("On-chain fact");
    expect(leadSpoken(t, lead, 3)).toContain(`${lead.title}, 3 leads, total:`);
  });
});

describe("what a screen reader says for a point of a picture (audit A11Y-3)", () => {
  it("the basis word follows the claim's kind", () => {
    expect(basisWord({ kind: "fact" })).toBe("On-chain fact");
    expect(basisWord({ kind: "inference", heuristic: "coinjoin", confidence: "high", evidence: [] })).toBe("Inferred");
    expect(basisWord({ kind: "attribution", source: "x", confidence: "high", as_of: null } as never)).toBe("Label");
  });

  it("a graph point where a labelled lead ends is spoken with Label; a plain address with no mark", () => {
    const t = toTrace(btcBackward as unknown as TraceView);
    const els = buildDisplay(t, { minShareBp: 0, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() }).elements;
    const said = els.filter((e) => e.group === "nodes").map((e) => String(e.data.said ?? ""));
    expect(said.some((s) => /; .*Label/.test(s))).toBe(true);
    const lead = t.leads.findIndex((l) => l.claim.kind === "attribution");
    const node = t.graph.nodes.find((n) => n.lead?.index === lead)!;
    expect(nodeSpoken(t, node, "Name\n1 BTC")).toMatch(/^Name, 1 BTC; .*Label/);
    expect(nodeSpoken(t, { entity: null, lead: null }, "bc1…\n1 BTC")).toBe("bc1…, 1 BTC");
    expect(nodeSpoken(t, { entity: "Some service", lead: null }, "Some service\n1 BTC")).toBe("Some service, 1 BTC; Label");
  });

  it("an end of a route carries its lead's marks before the share", () => {
    const t = toTrace(btcBackward as unknown as TraceView);
    const i = t.leads.findIndex((l) => l.claim.kind === "attribution");
    const s = endSpoken(t, "X", i, false, "50% of the traced amount (1 BTC)");
    expect(s).toMatch(/^X \(.*Label.*proportional share.*\): 50% of the traced amount \(1 BTC\)$/);
    expect(endSpoken(t, "Y", null, false, "rest")).toBe("Y: rest");
  });
});
