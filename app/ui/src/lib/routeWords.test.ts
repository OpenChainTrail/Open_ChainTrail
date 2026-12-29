import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcFixture from "../../fixtures/btc_trace_forward.json";
import ethFixture from "../../fixtures/synthetic-eth_trace_forward.json";
import { type Trace, fromAccount, fromBtc } from "./model";
import { basisWords, routeTable, rowWhat, type RouteRow } from "./routeTable";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const row = (role: RouteRow["role"], toKind: "address" | "swap" = "address", peel = false): RouteRow =>
  ({ role, to: { kind: toKind }, peel }) as unknown as RouteRow;

describe("route row words", () => {
  it("states the exact basis of a fact or an allocation", () => {
    const b = btc(btcFixture);
    expect(basisWords(b, "fact")).toBe("On-chain fact");
    expect(basisWords(b, "fact_any_rule")).toBe("On-chain fact whatever the rule");
    expect(basisWords(b, "allocation")).toBe("Proportional share");

    const fifo = { ...b, chain: "ethereum", rule: "fifo" } as Trace;
    expect(basisWords(fifo, "allocation")).toBe("FIFO allocation");
    expect(basisWords(fifo, "allocation")).not.toContain("fact");

    const poison = { ...b, chain: "ethereum", rule: "poison" } as Trace;
    expect(basisWords(poison, "allocation")).toBe("Upper bound (Poison)");
    expect(basisWords(poison, "allocation")).not.toContain("fact");
  });

  it("names swap given and received sides", () => {
    expect(rowWhat(row({ role: "swap" }, "swap"))).toBe("Given in a swap");
    expect(rowWhat(row({ role: "swap" }, "address"))).toBe("Received from a swap");
  });

  it("adds the equal-share wording to a swap", () => {
    expect(rowWhat(row({ role: "swap", equal: 3 }, "address"))).toContain(
      "counted as one of 3 equal shares",
    );
  });

  it("names likely change and split change distinctly", () => {
    expect(rowWhat(row({ role: "change", confidence: "high" }))).toBe(
      "Likely change back to the sender (inferred, high confidence)",
    );
    expect(rowWhat(row({ role: "change", confidence: "medium", split: [8, 10] }))).toContain(
      "Change back to the sender, or one share",
    );
    expect(rowWhat(row({ role: "change", confidence: "medium", split: [8, 10] }))).toContain(
      "an 8/10 split",
    );
    expect(rowWhat(row({ role: "change", confidence: "medium", split: [2, 10] }))).toContain(
      "a 2/10 split",
    );
  });

  it("uses the recorded fixture rows for other route words", () => {
    const t = account(ethFixture);
    const words = t.leads.flatMap((_, i) =>
      (routeTable(t, i)?.rows ?? []).map((r) => rowWhat(r)),
    );
    expect(words).toContain("Given in a swap");
    expect(words).toContain("Received from a swap");
  });
});
