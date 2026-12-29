import { describe, expect, it } from "vitest";
import fanin from "../../fixtures/btc_trace_fanin.json";
import type { TraceView } from "../api/types";
import { groupLeads, groupedLead } from "./leadGroups";
import { type MLead, certainPart, isAllocated, isCertain, toTrace } from "./model";

const t = toTrace(fanin as unknown as TraceView);
const lead = (amount: bigint, mixed_in: string | null, certain: bigint | null): MLead => ({ ...t.leads[0]!, address: "bc1qexample", amount, equiv: amount, mixed_in, certain });
const row = (...leads: MLead[]) => {
  const groups = groupLeads<bigint, MLead>(leads.map((l, index) => ({ lead: l, index })));
  expect(groups).toHaveLength(1);
  return groupedLead(t, groups[0]!);
};

describe("a row that stands for several ends", () => {
  it("is a share where a part of it is, and says how much of it is certain", () => {
    const r = row(lead(100n, null, 100n), lead(50n, "tx", 0n));
    expect([r.amount, r.equiv, isAllocated(t, r), certainPart(r)]).toEqual([150n, 150n, true, 100n]);
  });
  it("is a fact where every part of it is", () => {
    const r = row(lead(100n, "a", 100n), lead(50n, "b", 50n));
    expect([isAllocated(t, r), isCertain(r)]).toEqual([false, true]);
    expect(isAllocated(t, row(lead(100n, null, null), lead(50n, null, null)))).toBe(false);
  });
});
