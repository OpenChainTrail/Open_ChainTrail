import { describe, expect, it } from "vitest";
import type { AccountTraceView, BusyStartView } from "../api/types";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import { busyClause, busyCounts, busyStartNote, busyStartReportLines } from "./busyStart";
import { fromAccount } from "./model";
import { busyStartBlocks, traceBlocks } from "./report";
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
  it("nothing is said without the note, or on a backward trace", () => {
    expect(busyStartNote(fromAccount(view))).toBeNull();
    expect(busyStartNote(fromAccount({ ...(ethBackward as unknown as AccountTraceView), busy_start: found }))).toBeNull();
  });

  it("says it first, as an inference, with the counts and what to report", () => {
    const n = busyStartNote(fromAccount(busyView))!;
    expect(busyCounts(found)).toBe("2,002 transactions and 1,800 token transfers");
    expect(n.short).toContain("behaves like a service's busy wallet (inferred)");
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
    expect(blocks[0]).toEqual({ kind: "heading", level: 2, text: "The address paid is a busy wallet" });
    const l = busyStartReportLines(busyStartNote(t)!);
    expect(l.basis).toContain("Inferred from the address's activity (confidence medium)");
    const full = traceBlocks(busyView);
    const at = (text: string) => full.findIndex((b) => b.kind === "heading" && b.text === text);
    expect(at("The address paid is a busy wallet")).toBeGreaterThan(-1);
    expect(at("The address paid is a busy wallet")).toBeLessThan(at("What was traced"));
    const short = shortReport(busyView).blocks;
    expect(short.some((b) => b.kind === "text" && b.text.includes("behaves like a service's busy wallet (inferred)"))).toBe(true);
    expect(traceBlocks(view).some((b) => b.kind === "heading" && b.text === "The address paid is a busy wallet")).toBe(false);
  });
});

describe("the answer led by what to report (the freeze route above it)", () => {
  it("says the address and the payment first, the reading marked inferred", async () => {
    const { busyAfter, busyHeadline } = await import("./busyStart");
    expect(busyHeadline(true)).toBe(
      "Report this first: the address you paid, and your payment to it. It behaves like a service's busy wallet (inferred), and only that service's records say whose account was credited.",
    );
    expect(busyHeadline(false)).toContain("the address paid, and the payment to it");
    expect(busyAfter({ stopped: false })).toBe("Past that address, as estimated shares:");
    expect(busyAfter({ stopped: true })).toBe("Past that address the trace could not go:");
  });
});
