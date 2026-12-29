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

describe("groupLeads", () => {
  it("groups leads with the same title and address and keeps their members", () => {
    const groups = groupLeads([
      { lead: { title: "Held", address: "bc1qone", amount: 10 }, index: 3 },
      { lead: { title: "Held", address: { value: "bc1qone" }, amount: 20 }, index: 7 },
    ]);
    expect(groups).toHaveLength(1);
    expect(groups[0]).toMatchObject({ amount: 30 });
    expect(groups[0]!.members.map((x) => x.index)).toEqual([3, 7]);
  });

  it("keeps address/title/asset differences apart", () => {
    const groups = groupLeads([
      { lead: { title: "Held", address: "bc1qone", amount: 1 }, index: 0 },
      { lead: { title: "Another", address: "bc1qone", amount: 2 }, index: 1 },
      { lead: { title: "Held", address: "bc1qtwo", amount: 3 }, index: 2 },
      { lead: { title: "Held", address: "bc1qone", amount: 4, asset: { contract: "USDT" } }, index: 3 },
    ]);
    expect(groups).toHaveLength(4);
  });

  it("never groups leads without an address", () => {
    const groups = groupLeads([
      { lead: { title: "Held", address: null, amount: 1 }, index: 0 },
      { lead: { title: "Held", address: null, amount: 2 }, index: 1 },
    ]);
    expect(groups).toHaveLength(2);
  });

  it("preserves first-lead order and exact bigint totals", () => {
    const huge = 340282366920938463463374607431768211455n;
    const groups = groupLeads([
      { lead: { title: "First", address: "bc1qfirst", amount: 5n }, index: 4 },
      { lead: { title: "Second", address: "bc1qsecond", amount: huge }, index: 9 },
      { lead: { title: "First", address: { value: "bc1qfirst" }, amount: 7n }, index: 12 },
    ]);
    expect(groups.map((g) => g.key)).toEqual([
      "First|bc1qfirst|",
      "Second|bc1qsecond|",
    ]);
    expect(groups[0]!.amount).toBe(12n);
    expect(groups[1]!.amount).toBe(huge);
  });

  it("adds number amounts and returns an empty list unchanged", () => {
    expect(groupLeads([
      { lead: { title: "Held", address: "bc1qone", amount: 1.5 }, index: 0 },
      { lead: { title: "Held", address: "bc1qone", amount: 2.25 }, index: 1 },
    ])[0]!.amount).toBe(3.75);
    expect(groupLeads([])).toEqual([]);
  });
});
