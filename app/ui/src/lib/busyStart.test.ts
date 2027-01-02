import { describe, expect, it } from "vitest";
import type { AccountTraceView, BusyStartView } from "../api/types";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import { busyClause, busyCounts, busyStartNote, busyStartReportLines } from "./busyStart";
import { fromAccount } from "./model";
import { busyStartBlocks, traceBlocks } from "./report";
import { paperReport } from "./reportPaper";
import { shortReport } from "./reportShort";

const view = ethExchange as unknown as AccountTraceView;
const found: BusyStartView = {
  address: view.report.seed_to.value,
  tx_count: 2002,
  token_transfer_count: 1800,
  claim: {
    kind: "inference",
    heuristic: "service.busy_wallet",
    confidence: "medium",
    evidence: ["address has 2002 transactions and 1800 token transfers (busy wallet)"],
  },
};
const busyView = { ...view, busy_start: found } as AccountTraceView;

describe("a busy wallet at the start of a trace (ADR-0066)", () => {
  it("a count the source cut off is never printed as the whole one", () => {
    const cut = { ...found, tx_count: 1000, token_transfer_count: 1000, tx_count_at_least: true, token_transfer_count_at_least: true };
    expect(busyCounts(cut)).toBe("at least 1,000 transactions and at least 1,000 token transfers");
    const t = { ...view, busy_start: cut } as AccountTraceView;
    for (const doc of [traceBlocks(t), paperReport(t).blocks, shortReport(t).blocks]) {
      const printed = JSON.stringify(doc);
      expect(printed).toContain("at least 1,000 token transfers");
      expect(printed).not.toMatch(/(?<!at least )1,000 (?:transactions|token transfers)/);
    }
  });

  it("nothing is said without the note, or on a backward trace", () => {
    expect(busyStartNote(fromAccount(view))).toBeNull();
    expect(busyStartNote(fromAccount({ ...(ethBackward as unknown as AccountTraceView), busy_start: found }))).toBeNull();
  });

  it("says it first, as an inference, with the counts and what to report", () => {
    const n = busyStartNote(fromAccount(busyView))!;
    expect(busyCounts(found)).toBe("2,002 transactions and 1,800 token transfers");
    // Two thousand transactions are also what a collecting wallet of whoever was paid has: both readings.
    expect(n.short).toContain("is a busy wallet");
    expect(n.short).toContain("such as an exchange's, and also a collecting wallet of whoever was paid (inferred)");
    expect(n.large).toBe(false);
    // On a large service's scale (the rule's high band) the service reading stands alone.
    const high = { ...found, tx_count: 250_000, claim: { ...found.claim, confidence: "high" } } as typeof found;
    const big = busyStartNote(fromAccount({ ...view, busy_start: high } as AccountTraceView))!;
    expect(big.short).toContain("behaves like a service's busy wallet (inferred)");
    expect(big.short).not.toContain("collecting wallet");
    expect(n.short).toContain("2,002 transactions");
    expect(n.stopped).toBe(false);
    expect(n.means).toContain("proportional shares");
    expect(n.means).toContain("this address and this payment");
    // Never a fact about the owner.
    expect(`${n.short} ${n.means}`).not.toMatch(/\bis an exchange\b|belongs to|is owned by/);
  });

  it("in a sentence of the answer it is still an inference, and never \"you\" for someone else's payment", () => {
    const n = busyStartNote(fromAccount(busyView))!;
    expect(busyClause(n, true)).toBe("These amounts are shares, because the address you paid behaves like a busy wallet (inferred).");
    expect(busyClause(n, false)).toBe("These amounts are shares, because the address paid behaves like a busy wallet (inferred).");
    expect(busyClause({ ...n, stopped: true }, false)).toBe(
      "The trace could not go past the address paid: it behaves like a busy wallet (inferred) with more movements than this trace reads.",
    );
  });

  it("a trace that stopped there says the funds were not followed, and that a retry gives the same", () => {
    const stop = { reason: "error", detail: "the address has more than 2000 movements of USDT; raise the history limit" };
    const stopped = {
      ...busyView,
      report: { ...view.report, leads: [{ ...view.report.leads[0]!, address: view.report.seed_to, kind: { kind: "unexplored", stop } }] },
    } as unknown as AccountTraceView;
    const n = busyStartNote(fromAccount(stopped))!;
    expect(n.stopped).toBe(true);
    expect(n.means).toContain("could not be followed past it");
    expect(n.means).toContain("gives the same result");
  });

  it("the reports print it before the answer, the reading marked inferred", () => {
    const t = fromAccount(busyView);
    const blocks = busyStartBlocks(t);
    // Its box says so itself, and the address is the payment's, printed in full right above.
    expect(blocks[0]).toMatchObject({ kind: "text", style: "warn", text: expect.stringContaining("The address this payment went to is a busy wallet") });
    expect(blocks.some((b) => b.kind === "fields")).toBe(false);
    const l = busyStartReportLines(busyStartNote(t)!);
    expect(l.basis).toContain("Inferred from the address's activity (confidence medium)");
    const full = traceBlocks(busyView);
    const box = full.findIndex((b) => b.kind === "text" && b.style === "warn" && b.text.includes("is a busy wallet"));
    expect(box).toBeGreaterThan(-1);
    expect(box).toBeLessThan(full.findIndex((b) => b.kind === "heading" && b.text === "The answer"));
    const short = shortReport(busyView).blocks;
    expect(short.some((b) => b.kind === "text" && b.text.includes("is a busy wallet: it has"))).toBe(true);
    expect(traceBlocks(view).some((b) => b.kind === "text" && b.text.includes("is a busy wallet"))).toBe(false);
  });
});

describe("the answer where the address paid is a busy wallet", () => {
  it("says where the money went, the reading marked inferred, and leaves what to do to the steps", async () => {
    const { busyAfter, busyHeadline, busySteps } = await import("./busyStart");
    expect(busyHeadline({ large: true }, true)).toBe(
      "Your money went to a busy wallet, likely an exchange's or another service's (inferred). Its name is not known.",
    );
    expect(busyHeadline({ large: true }, false)).toMatch(/^The money went to a busy wallet, likely /);
    // Below that scale: never that it "looks like an exchange's" alone.
    expect(busyHeadline({ large: false }, true)).toBe(
      "Your money went to a busy wallet. Its owner is not known.",
    );
    expect(busyHeadline({ large: false }, false)).toBe("The money went to a busy wallet. Its owner is not known.");
    // Never to ask the owner, whom nobody knows: first what the person can do.
    expect(busySteps(true, true)).toEqual([
      "If the money was stolen, report it in your country now, with this report. Give the address you paid: an official request can find out who runs it.",
      "If you sent it from an exchange or an app, tell them too.",
    ]);
    expect(busySteps(false, false)).toHaveLength(1);
    expect(busyAfter({ stopped: false })).toBe("Past that address, as estimated shares:");
    expect(busyAfter({ stopped: true })).toBe("Past that address the trace could not go:");
  });
});
