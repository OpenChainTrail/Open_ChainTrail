// One number for one step of a backward trace, wherever it is said (ADR-0161), and how far the trace
// went beside its limit, which is a distance and not a step's number.

import { describe, expect, it } from "vitest";
import fanin from "../../fixtures/btc_trace_fanin.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { stepOf, toTrace, traceHops, type Trace } from "./model";
import { statBlocks } from "./reportParts";
import { routeTable } from "./routeTable";
import { mainRouteHops, rowsLengthText, stepNumbers, storyRoute } from "./story";
import swapped from "../../fixtures/synthetic-eth_trace_forward.json";
import { smallBranchesTable } from "./workbook";

const cases: [string, Trace][] = [
  ["Bitcoin fan-in", toTrace(fanin as never)],
  ["Silk Road", toTrace(silkroad as never)],
  ["S.D.N.Y. on Tron", toTrace(sdny as never)],
];

describe.each(cases)("a backward trace's steps: %s", (name, t) => {
  it("counts back from the payment asked about, which is step 1", () => {
    expect(t.direction).toBe("backward");
    expect(stepOf(t, 0)).toBe(1);
    expect(stepOf({ direction: "forward" }, 1)).toBe(1);
  });

  it("the length said beside a route is one distance, and the payment's own row is said apart", () => {
    let told = 0;
    for (const [i] of t.leads.entries()) {
      const table = routeTable(t, i);
      if (!table) continue;
      const own = table.rows.filter((r) => !r.cross);
      if (own.length === 0) continue;
      const reach = mainRouteHops(table.rows);
      const last = own.find((r) => r.hop === reach)!;
      const said = rowsLengthText(t, t.leads[i]!, table);
      // A route as long as the lead's own count has one length, never "shortest 3, main 4".
      if (t.leads[i]!.hops === reach) {
        expect(said.text).toBe(`${reach} step${reach === 1 ? "" : "s"}`);
        expect(said.shown).toBe(last.step - 1);
        expect(said.apart).toContain("the payment traced, row 1, is not counted");
        told += 1;
      }
      // It follows "came from it after": two counts are words that fit there.
      expect(said.text).toMatch(/^\d+ steps?( by the shortest route, \d+ by the main one)?$/);
    }
    // The Silk Road trace stopped one step past every row it has.
    expect(told > 0).toBe(name !== "Silk Road");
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

it("the Story says why its steps leave numbers out, as the Route tab does", () => {
  const t = cases[1]![1];
  let said = 0;
  for (const [i] of t.leads.entries()) {
    const s = storyRoute(t, i)!;
    const told = new Set(s.steps.flatMap((x) => x.rows.map((r) => r.step)));
    const left = routeTable(t, i)!.skipped.filter((n) => !told.has(n));
    if (left.length === 0) expect(s.gaps).toBeNull();
    else {
      expect(s.gaps).toMatch(/^Steps? \d[\d, and to]* (is|are) not listed: moves such as an address paying itself\.$/);
      expect(s.gaps).toContain(String(left[0]));
      said += 1;
    }
  }
  expect(said).toBeGreaterThan(0);
});

it("the Story numbers a step as the Route tab does: both halves of a swap are one", () => {
  const t = toTrace(swapped as never);
  expect(storyRoute(t, 0)!.steps.map(stepNumbers)).toEqual(["1", "2", "2", "3"]);
  expect(routeTable(t, 0)!.rows.map((r) => r.step)).toEqual([1, 2, 2, 3]);
  expect(stepNumbers({ rows: [{ step: 1 }, { step: 2 }] as never })).toBe("1–2");
});
