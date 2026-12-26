import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import sdny from "../../fixtures/tron_trace_sdny.json";
import several from "../../fixtures/synthetic-eth_trace_several_backward.json";
import { equalSwapWords } from "./meaning";
import { isAllocated, toTrace } from "./model";
import { routeSteps } from "./reportParts";
import { routeTable } from "./routeTable";
import { storyRoute } from "./story";

// A trace taken further back from an end that was itself a share said "5,939,240.67
// USDT moved", "On-chain fact", of a transaction that moved 49,900,000.

type View = AccountTraceView;
const M = "e".repeat(64);

/** The trace as it stands when it goes on from an earlier one that counted an eighth of each start. */
function carried(view: View, mixed: string | null): View {
  const v = structuredClone(view);
  const r = v.report;
  const eighth = (x: string) => (BigInt(x) / 8n).toString();
  r.config.seed_share = eighth(r.seed_amount);
  r.config.mixed_in = mixed;
  r.seed_transfer_amount ??= r.seed_amount;
  if (r.starts && r.starts.length > 1) for (const s of r.starts) s.traced = eighth(s.amount);
  else r.seed_amount = eighth(r.seed_amount);
  return v;
}

describe("a share carried over from an earlier trace is never called a fact", () => {
  for (const [name, view] of [["one start", sdny], ["several starts", several]] as const)
    for (const mixed of [M, null])
      it(`${name}, ${mixed ? "mixing known" : "mixing not recorded"}`, () => {
        const t = toTrace(carried(view as unknown as View, mixed));
        const seeds = t.graph.edges.filter((e) => e.role.role === "seed");
        expect(seeds.length).toBeGreaterThan(0);
        for (const e of seeds) expect(isAllocated(t, e)).toBe(true);
        let seen = 0;
        t.leads.forEach((_, i) => {
          const rows = routeTable(t, i)!.rows.filter((r) => r.role.role === "seed");
          for (const r of rows) {
            seen += 1;
            expect(r.basis).toBe("allocation");
            expect(r.whole).toBeGreaterThan(r.amount);
          }
          if (rows.length === 0) return;
          const step = storyRoute(t, i)!.steps.find((s) => s.rows.some((r) => r.role.role === "seed"));
          if (step) {
            expect(step.basis.kind).not.toBe("fact");
            if (step.rows.length === 1) expect(step.text).toMatch(/ of a [\d,.]+ \w+ transfer moved from /);
          }
          for (const s of routeSteps(t, i, 50)!.steps) if (s.link && rows.some((r) => s.link!.tx.includes(r.txid))) expect(s.link.basis).toContain("allocated");
        });
        expect(seen).toBeGreaterThan(0);
      });

  it("the same payments traced whole stay on-chain facts", () => {
    for (const view of [sdny, several]) {
      const t = toTrace(view as unknown as View);
      for (const e of t.graph.edges.filter((x) => x.role.role === "seed")) expect(isAllocated(t, e)).toBe(false);
    }
  });
});

describe("a swap that paid out assets that cannot be compared (ADR-0152)", () => {
  it("is said as an equal share, and why", () => {
    expect(equalSwapWords(2)).toMatch(/one of 2 equal shares: .* not known/);
  });
});
