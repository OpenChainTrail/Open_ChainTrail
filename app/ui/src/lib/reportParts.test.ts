import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import backward from "../../fixtures/btc_trace_backward.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import ethBack from "../../fixtures/synthetic-eth_trace_backward.json";
import tronBack from "../../fixtures/synthetic-tron_trace_backward.json";
import { isAllocated, isCertain, toTrace } from "./model";
import { type Block, traceBlocks, traceReport } from "./report";
import { ROUTE_STEPS, TRANSFER_ROWS, answerBlocks, mainRouteTxids, requestBlocks, routeLeads, routeSteps, transferBlocks } from "./reportParts";
import { routeTable } from "./routeTable";
import { storyAnswer } from "./story";

const btc = toTrace(forward as unknown as TraceView);
const back = toTrace(backward as unknown as TraceView);
const eth = toTrace(exchange10 as unknown as AccountTraceView);
const cross = toTrace(bridge as unknown as AccountTraceView);

const kinds = (blocks: Block[]) => blocks.map((b) => (b.kind === "heading" ? `h:${b.text}` : b.kind));

describe("a report opens with the answer (ADR-0047)", () => {
  it("prints the Story's own sentence and a bar per outcome, before anything else of the trace", () => {
    for (const t of [btc, back, eth, cross]) {
      const blocks = traceBlocks(t);
      const k = kinds(blocks);
      expect(k.indexOf("h:The answer")).toBeLessThan(k.indexOf("h:What was traced"));
      expect(k.indexOf("h:The answer")).toBeLessThan(k.indexOf("h:Accounting"));
      const a = storyAnswer(t);
      expect(blocks).toContainEqual({ kind: "callout", tone: "info", text: a.headline });
      const bars = blocks.find((b) => b.kind === "bars");
      expect(bars && bars.kind === "bars" && bars.rows.length).toBe(a.outcomes.length + (a.rest > 0n ? 1 : 0));
    }
  });

  it("gives each bar its share in thousandths, never more than the whole", () => {
    const bars = answerBlocks(eth).find((b) => b.kind === "bars");
    if (bars?.kind !== "bars") throw new Error("no bars");
    for (const r of bars.rows) {
      expect(r.permille).toBeGreaterThanOrEqual(0);
      expect(r.permille).toBeLessThanOrEqual(1000);
    }
    expect(bars.rows[0]!.share).toBe("100.00%");
  });

  it("puts the reading guide of a one-trace report after the answer and the route", () => {
    const k = kinds(traceReport(eth).blocks);
    expect(k.indexOf("h:The main route")).toBeGreaterThan(k.indexOf("h:The answer"));
    expect(k.indexOf("h:For a records request")).toBeGreaterThan(k.indexOf("h:The main route"));
  });
});

describe("the route picture", () => {
  it("joins the transfers between the same two points into one arrow, start to end", () => {
    const [i] = routeLeads(eth);
    const r = routeSteps(eth, i!)!;
    expect(r.steps.map((s) => s.point.name)).toEqual([
      // Both addresses are named by the forfeiture-notice labels built in since 0.4.0.
      "Start: Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)",
      "Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396)",
      "Likely service (busy wallet)",
    ]);
    expect(r.steps[0]!.link!.amount).toBe("194,491.33 USDT in 3 transfers");
    expect(r.steps[0]!.link!.tx).toMatch(/^transactions 0x[0-9a-f]{64} and 2 more/);
    expect(r.steps.at(-1)!.link).toBeNull();
    expect(r.more).toBe(0);
  });

  it("draws an allocated or cross-chain step dashed, an on-chain one solid", () => {
    const solid = routeSteps(eth, routeLeads(eth)[0]!)!;
    expect(solid.steps.every((s) => !s.link || !s.link.inferred)).toBe(true);
    const allocated = routeSteps(btc, routeLeads(btc)[0]!)!;
    expect(allocated.steps.some((s) => s.link?.inferred && s.link.basis === "amount allocated")).toBe(true);
    const bridged = routeLeads(cross).flatMap((i) => routeSteps(cross, i)?.steps ?? []);
    expect(bridged.some((s) => s.link?.what === "Cross-chain link" && s.link.inferred)).toBe(true);
  });

  it(`draws at most ${ROUTE_STEPS} arrows and says how many transfers are left`, () => {
    for (const t of [btc, back, eth, cross])
      for (const i of routeLeads(t)) {
        const r = routeSteps(t, i);
        if (r) expect(r.steps.filter((s) => s.link).length).toBeLessThanOrEqual(ROUTE_STEPS);
      }
  });

  it.each([
    ["Ethereum", ethBack],
    ["Tron", tronBack],
  ] as const)("joins a backward %s route from its source to the start, with no gap (audit LU-8)", (_, v) => {
    const t = toTrace(v as unknown as AccountTraceView);
    const leads = routeLeads(t);
    expect(leads.length).toBeGreaterThan(0);
    for (const i of leads) {
      const r = routeSteps(t, i)!;
      expect(r.steps.filter((s) => s.link === null).length).toBe(1);
      expect(r.steps.at(-1)!.point.name).toMatch(/^Start: /);
    }
  });

  it("says a backward route comes from its end", () => {
    const route = traceBlocks(back).find((b) => b.kind === "route");
    expect(route?.kind === "route" && route.title).toMatch(/^Route from the lead “/);
  });
});

describe("for a records request", () => {
  it("lists each service with every transfer into it, and how the service is known", () => {
    const table = requestBlocks(eth).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    expect(table.rows).toHaveLength(3);
    expect(table.rows[0]![0]).toContain("Inferred; owner not named: identify it first");
    expect(table.rows[0]![1]).toBe("0xf71afe21cd32959113fc47ae2ef886b43a9413d5");
    expect(table.rows[0]![4]).toBe("90,010.00 USDT (on-chain)");
    // Oldest first, as a request lists them.
    expect(String(table.rows[0]![3]) < String(table.rows[1]![3])).toBe(true);
  });

  it("a backward trace gives the service's payout toward the seed, not the coin that funded its wallet", () => {
    const back = toTrace(backward as unknown as TraceView);
    const table = requestBlocks(back).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    const lead = back.leads[0]!;
    const txs = table.rows.map((r) => String(r[2]));
    expect(txs.length).toBeGreaterThan(0);
    expect(txs).not.toContain(lead.txid);
    expect(txs[0]).toMatch(/^91af018f/);
  });

  it("says so when the trace reached no service", () => {
    expect(requestBlocks(btc)).toContainEqual({ kind: "text", text: "The trace reached no exchange or other service that could be asked for records." });
  });
});

describe("the transfer table", () => {
  it("calls no transfer allocated whose whole amount is traced funds whatever the rule (audit LU-9)", async () => {
    const sdny = toTrace((await import("../../fixtures/tron_trace_sdny.json")).default as unknown as AccountTraceView);
    const table = transferBlocks(sdny).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    const shown = [...sdny.flows].sort((a, b) => a.hop - b.hop).slice(0, TRANSFER_ROWS);
    expect(shown.some((f) => isCertain(f) && f.mixed_in)).toBe(true);
    shown.forEach((f, k) => {
      if (isCertain(f)) expect(table.rows[k]![4]).not.toContain("(allocated)");
      else if (isAllocated(sdny, f)) expect(table.rows[k]![4]).toContain("(allocated)");
    });
  });

  it(`lists the transfers by hop, at most ${TRANSFER_ROWS}`, () => {
    const table = transferBlocks(btc).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    expect(table.rows.length).toBe(Math.min(btc.flows.length, TRANSFER_ROWS));
    const hops = table.rows.map((r) => Number(r[0]));
    expect([...hops].sort((a, b) => a - b)).toEqual(hops);
  });
});

describe("the main route's transactions (ADR-0072)", () => {
  it("are the start's and every transfer of the pictured routes, as answers name them", () => {
    for (const t of [btc, back, eth, cross]) {
      const txs = mainRouteTxids(t);
      expect(txs.length).toBeGreaterThan(0);
      for (const id of txs) expect(id).toMatch(/^[0-9a-f]{64}$/);
      expect(new Set(txs).size).toBe(txs.length);
      const seed = /(?:0x)?([0-9a-fA-F]{64})/.exec(t.seed)?.[1]?.toLowerCase();
      expect(txs[0]).toBe(seed);
      for (const i of routeLeads(t))
        for (const r of routeTable(t, i)?.rows ?? []) expect(txs).toContain(r.txid.replace(/^0x/, "").toLowerCase());
    }
  });
});
