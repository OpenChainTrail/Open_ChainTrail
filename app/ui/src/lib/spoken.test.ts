import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import { buildDisplay } from "./graph";
import { toTrace } from "./model";
import { basisWord, endSpoken, nodeSpoken } from "./spoken";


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

  it("an end of a route starts with what is drawn (share, name), then its lead's marks (review 5, m5)", () => {
    const t = toTrace(btcBackward as unknown as TraceView);
    const i = t.leads.findIndex((l) => l.claim.kind === "attribution");
    const s = endSpoken(t, "50%", "X", i, false, "1 BTC");
    expect(s).toMatch(/^50% X \(.*Label.*proportional share.*\): 50% of the traced amount, 1 BTC$/);
    expect(endSpoken(t, "2%", "Y", null, false, "3 BTC")).toBe("2% Y: 2% of the traced amount, 3 BTC");
  });
});
