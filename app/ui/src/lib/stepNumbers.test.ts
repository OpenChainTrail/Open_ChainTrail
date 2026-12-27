// One number for one step of a backward trace, wherever it is said (ADR-0161), and how far the trace
// went beside its limit, which is a distance and not a step's number.

import { describe, expect, it } from "vitest";
import fanin from "../../fixtures/btc_trace_fanin.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { stepOf, toTrace, traceHops, type Trace } from "./model";
import { statBlocks } from "./reportParts";
import { routeTable } from "./routeTable";
import { mainRouteHops, rowsLengthText } from "./story";
import { smallBranchesTable } from "./workbook";

const cases: [string, Trace][] = [
  ["Bitcoin fan-in", toTrace(fanin as never)],
  ["Silk Road", toTrace(silkroad as never)],
  ["S.D.N.Y. on Tron", toTrace(sdny as never)],
];

describe.each(cases)("a backward trace's steps: %s", (_name, t) => {
  it("counts back from the payment asked about, which is step 1", () => {
    expect(t.direction).toBe("backward");
    expect(stepOf(t, 0)).toBe(1);
    expect(stepOf({ direction: "forward" }, 1)).toBe(1);
  });

  it("the length said beside a route is the number of its last row, where the lead's own count is less", () => {
    let told = 0;
    for (const [i] of t.leads.entries()) {
      const table = routeTable(t, i);
      if (!table) continue;
      const own = table.rows.filter((r) => !r.cross);
      if (own.length === 0) continue;
      // As a lead reached by a shorter way than the one told: the route's own numbers are what is said.
      const said = rowsLengthText(t, { ...t.leads[i]!, hops: 0 }, table);
      const last = own.find((r) => r.hop === mainRouteHops(table.rows))!;
      expect(said.shown).toBe(last.step);
      told += 1;
    }
    expect(told).toBeGreaterThan(0);
  });

  it("the workbook gives a small branch the number its transaction has", () => {
    const rows = smallBranchesTable(t).rows;
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.map((r) => r[6]).sort()).toEqual(t.smallBranches.map((s) => s.hop + 1).sort());
  });

  it("how far it went is counted as its limit is, on the cover too", () => {
    const far = Math.max(...t.flows.map((f) => f.hop), ...t.leads.map((l) => l.hops));
    expect(traceHops(t)).toBe(far);
    expect(JSON.stringify(statBlocks(t, { value: "", detail: "", accent: "" }))).toContain(`up to ${far} step${far === 1 ? "" : "s"} from the start`);
  });
});

it("a backward trace whose furthest transfer is no further than its limit says that limit's distance, not one more", () => {
  const t = cases[1]![1];
  const flat = { ...t, leads: t.leads.map((l) => ({ ...l, hops: Math.min(l.hops, 3) })) };
  expect(traceHops(flat)).toBe(3);
});
