import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { leadSpine, nodeForLead } from "./graph";
import { joinTraces, joinedId } from "./join";
import { mainWay } from "./mainWay";
import { toTrace } from "./model";
import { answerLead } from "./story";

const first = toTrace(colonial as unknown as TraceView);
const lead = answerLead(first)!;
const end = nodeForLead(first, lead)!.id;

describe("the straight route through the traces followed on (ADR-0186)", () => {
  it("is the answer's own where nothing was followed", () => {
    const way = mainWay(first, joinTraces(first, []))!;
    expect([...way.nodes].every((id) => leadSpine(first, lead).nodes.has(id))).toBe(true);
    expect(way.nodes.has(end)).toBe(true);
    // One line from the start to the end: a point more than there are transfers.
    expect(way.nodes.size).toBe(way.edges.size + 1);
  });
  it("goes on through a trace followed from its end", () => {
    const way = mainWay(first, joinTraces(first, [{ n: 2, at: end, trace: first, equiv: 1n }]))!;
    const alone = mainWay(first, joinTraces(first, []))!;
    expect(way.edges.size).toBe(2 * alone.edges.size);
    expect(way.nodes.has(joinedId(2, end))).toBe(true);
  });
  it("is not turned by one followed from a point beside it", () => {
    const beside = first.graph.nodes.find((n) => !mainWay(first, joinTraces(first, []))!.nodes.has(n.id))!;
    const way = mainWay(first, joinTraces(first, [{ n: 2, at: beside.id, trace: first, equiv: 1n }]))!;
    expect([...way.edges].some((id) => id.startsWith("t2~"))).toBe(false);
    expect(way.edges.size).toBe(mainWay(first, joinTraces(first, []))!.edges.size);
  });
});
