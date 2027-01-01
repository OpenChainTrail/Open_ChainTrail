import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcAllOutputs from "../../fixtures/btc_trace_alloutputs.json";
import btcFanin from "../../fixtures/btc_trace_fanin.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import btcForward from "../../fixtures/btc_trace_forward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import { type Trace, fromAccount, fromBtc } from "./model";
import { duration, leadPayment, paidFrom, routeTable, serviceTransfers, skippedList } from "./routeTable";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const routeTraces = [btc(btcAllOutputs), btc(btcFanin), btc(btcLarge), account(ethForward), account(tronForward)];

describe("route table edge cases", () => {
  it("changes duration units at their limits and keeps amounts above one unit", () => {
    expect([duration(59), duration(60)]).toEqual(["under a minute", "1 minute"]);
    expect([duration(3599), duration(3600)]).toEqual(["1 hour", "1 hour"]);
    expect([duration(86_399), duration(86_400)]).toEqual(["1 day", "1 day"]);
    expect(duration(7_200)).toBe("2 hours");
  });

  it("lists one, two, and three skipped steps, leaves gaps separate, and names both units", () => {
    expect(skippedList([1])).toBe("Step 1 is");
    expect(skippedList([2, 3])).toBe("Steps 2 and 3 are");
    expect(skippedList([4, 5, 6])).toBe("Steps 4 to 6 are");
    expect(skippedList([8, 10])).toBe("Steps 8 and 10 are");
    expect(skippedList([11], "Hop")).toBe("Hop 11 is");
    expect(skippedList([12, 13, 14], "Hop")).toBe("Hops 12 to 14 are");
  });

  it("returns no service transfers for a missing lead or an empty route", () => {
    const t = btc(btcForward);
    const emptyLead = t.leads.length;
    expect(serviceTransfers(t, emptyLead)).toEqual([]);

    const full = btc(btcAllOutputs);
    const withoutEdges: Trace = { ...full, graph: { ...full.graph, edges: [] } };
    const leadIndex = withoutEdges.leads.findIndex((lead) => lead.kind.kind === "endpoint");
    expect(leadIndex).toBeGreaterThanOrEqual(0);
    expect(routeTable(withoutEdges, leadIndex)?.rows).toEqual([]);
    expect(serviceTransfers(withoutEdges, leadIndex)).toEqual([]);
  });

  it("uses the lead's own payment when its route has nothing to show", () => {
    const t = btc(btcAllOutputs);
    const withoutEdges: Trace = { ...t, graph: { ...t.graph, edges: [] } };
    const leadIndex = withoutEdges.leads.findIndex((lead) => lead.kind.kind === "endpoint");
    expect(leadIndex).toBeGreaterThanOrEqual(0);
    const lead = withoutEdges.leads[leadIndex]!;
    expect(leadPayment(withoutEdges, leadIndex)).toEqual({
      txid: lead.txid ?? null,
      time: lead.first_time,
      identifiedBy: null,
    });
  });

  it("returns no paid-from address when the end was paid by more than one address", () => {
    let found = false;
    for (const t of routeTraces) {
      const leadIndex = t.leads.findIndex((lead, i) => {
        if (!lead.address) return false;
        const senders = new Set(
          routeTable(t, i)?.rows
            .filter((row) => row.to.address === lead.address && row.from.address !== lead.address)
            .map((row) => row.from.address),
        );
        return senders.size > 1;
      });
      if (leadIndex < 0) continue;
      expect(paidFrom(t, leadIndex)).toBeNull();
      found = true;
      break;
    }
    expect(found).toBe(true);
  });

  it("lists multiple transfers into the paid-from address oldest first", () => {
    let found = false;
    for (const t of routeTraces) {
      const leadIndex = t.leads.findIndex((_, i) => {
        const paid = paidFrom(t, i);
        return !!paid && paid.into.length > 1 && paid.into.every((row) => row.time !== null) &&
          new Set(paid.into.map((row) => row.time)).size > 1;
      });
      if (leadIndex < 0) continue;
      const paid = paidFrom(t, leadIndex)!;
      const times = paid.into.map((row) => row.time!);
      expect(times).toEqual([...times].sort((a, b) => a - b));
      expect(paid.into.every((row) => row.to.address === paid.address)).toBe(true);
      found = true;
      break;
    }
    expect(found).toBe(true);
  });

  it("rejects a lead that does not exist when selecting its payment", () => {
    const t = btc(btcForward);
    expect(() => leadPayment(t, t.leads.length)).toThrow(TypeError);
  });
});
