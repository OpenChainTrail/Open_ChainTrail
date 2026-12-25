import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import swapJson from "../../fixtures/synthetic-btc_trace_swap.json";
import cctp from "../../fixtures/eth_trace_cctp.json";
import colonialJson from "../../fixtures/btc_trace_colonial.json";
import { nextTrace } from "../components/DetailsPanel";
import { goesOn } from "./goesOn";
import { nodeForLead } from "./graph";
import { type MLead, type Trace, toTrace } from "./model";
import { nextSteps } from "./nextSteps";

describe("an end whose money is shown to go on on another chain", () => {
  it("offers that one step, and no trace through the pool that swapped it", () => {
    const t = toTrace(swapJson as unknown as TraceView);
    const lead = t.leads[0]!;
    expect(goesOn(t, lead).map((w) => w.label)).toEqual(["Continue on Ethereum"]);
    expect(nextTrace(t, nodeForLead(t, 0)!, lead)).toBeNull();
    const said = nextSteps(t, lead).steps.join(" ");
    expect(said).toContain("Press “Continue on Ethereum” to follow it.");
    expect(said).not.toContain("Where they arrived is not read here");
  });

  it("does the same for a bridge whose arrival was read, and nothing where neither is known", () => {
    const t = toTrace(cctp as never);
    const i = t.leads.findIndex((l) => goesOn(t, l).length > 0);
    expect(i).toBeGreaterThanOrEqual(0);
    expect(goesOn(t, t.leads[i]!)[0]!.label).toMatch(/^Continue on /);
    const colonial = toTrace(colonialJson as unknown as TraceView);
    expect(colonial.leads.flatMap((l) => goesOn(colonial, l))).toEqual([]);
    expect(goesOn({ ...t, direction: "backward" }, t.leads[i]!)).toEqual([]);
    expect(goesOn(t, undefined)).toEqual([]);
  });
});

describe("a trace on from an address a label links to crime", () => {
  const t = toTrace(colonialJson as unknown as TraceView);
  const end = (category: MLead["category"]): [Trace, MLead] => {
    const lead = { ...t.leads[0]!, kind: { kind: "endpoint" }, category, title: "Example (x)", claim: { kind: "attribution", source: "pack", confidence: "medium" } } as unknown as MLead;
    return [{ ...t, leads: [lead, ...t.leads.slice(1)] }, lead];
  };
  it("is from that address, never through a service", () => {
    for (const c of ["ransomware", "hack", "scam"] as const) {
      const [trace, lead] = end(c);
      const next = nextTrace(trace, nodeForLead(t, 0)!, lead);
      expect(next?.label, c).toBe("Trace onward from this address");
      expect(next?.caution, c).toContain("A label links this address to crime");
      expect(next?.caution, c).not.toContain("service");
      expect(next?.route.page === "trace" && next.route.params?.through, c).toBeFalsy();
    }
    const [trace, lead] = end("exchange");
    const next = nextTrace(trace, nodeForLead(t, 0)!, lead);
    expect(next?.label).toBe("Trace onward through this service");
    expect(next?.route.page === "trace" && next.route.params?.through).toBe(true);
  });
});
