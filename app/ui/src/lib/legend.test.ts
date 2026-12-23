import { describe, expect, it } from "vitest";
import colonial from "../../fixtures/btc_trace_colonial.json";
import large from "../../fixtures/btc_trace_large.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import { buildDisplay, leadSpine } from "./graph";
import { legendMarks } from "./legend";
import { toTrace } from "./model";

const marks = (v: unknown, o: { bp?: number; mainOnly?: boolean } = {}) =>
  legendMarks(buildDisplay(v as never, { minShareBp: o.bp ?? 0, simplify: true, main: leadSpine(toTrace(v as never), 0), mainOnly: o.mainOnly ?? false, expanded: new Set(), keep: new Set(), keepEdges: new Set() }));

describe("the legend", () => {
  it("explains only marks the graph shows", () => {
    const c = marks(colonial);
    expect(c.kinds).toEqual(["seed", "crime", "unexplored", "address"]);
    expect(c).toMatchObject({ labelledStop: true, labelled: true, groups: false, runs: false, bundles: false, swap: false, hidden: false });
    const h = marks(hamas);
    expect(h.kinds).toContain("exchange");
    expect(h.kinds).not.toContain("address");
    expect(h).toMatchObject({ labelledStop: false, inferred: true, groups: false, change: false });
  });
  it("explains runs and amounts hidden by the slider, and bundles, only where they are drawn", () => {
    expect(marks(large, { bp: 500 })).toMatchObject({ runs: true, hidden: true, bundles: false });
    expect(marks(large, { mainOnly: true })).toMatchObject({ bundles: true });
  });
});
