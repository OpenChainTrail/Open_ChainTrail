import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import backward from "../../fixtures/btc_trace_backward.json";
import exchange10 from "../../fixtures/earlier/eth_trace_exchange10.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import chain from "../../fixtures/btc_trace_chain.json";
import large from "../../fixtures/btc_trace_large.json";
import weth from "../../fixtures/eth_trace_weth.json";
import ethBack from "../../fixtures/synthetic-eth_trace_backward.json";
import tronBack from "../../fixtures/synthetic-tron_trace_backward.json";
import synthetic from "../../fixtures/synthetic-eth_trace_forward.json";
import { fromAccount, isAllocated, isCertain, toTrace } from "./model";
import { type Block, traceBlocks, traceReport } from "./report";
import { exactAmount } from "./export";
import { PAID_FROM_NOTE } from "./reportEntries";
import { ROUTE_STEPS, TRANSFER_ROWS, answerBlocks, mainRouteTxids, requestBlocks, routeChanges, routeSteps, transferBlocks, transferNumbers } from "./reportParts";
import { mainRouteLead, routeLeads } from "./reportSections";
import { routeTable } from "./routeTable";
import { limitSaid, routeWays, storyAnswer } from "./story";
import { moneyAnswer } from "./storyMoney";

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
      expect(k.indexOf("h:The answer")).toBeLessThan(k.findIndex((x) => x.startsWith("h:Every place")));
      expect(k.at(-2)).toBe("h:Details");
      const a = storyAnswer(t);
      const money = moneyAnswer(t, a, { past: null, own: false });
      expect(blocks).toContainEqual({ kind: "callout", tone: "info", text: money ? [money.headline, a.outcomes[0]!.group === "open" ? limitSaid(t) : null].filter((x) => x !== null).join(" ") : a.headline });
      const bars = blocks.find((b) => b.kind === "bars");
      expect(bars && bars.kind === "bars" && bars.rows.length).toBe(a.outcomes.length + (a.rest > 0n ? 1 : 0));
    }
  });

  it("says that the trace stopped at its own limit, where the answer is said in money", async () => {
    const colonial = toTrace((await import("../../fixtures/btc_trace_colonial.json")).default as unknown as TraceView);
    const said = answerBlocks(colonial).find((b) => b.kind === "callout");
    expect(said?.kind === "callout" && said.text).toContain("The trace reached its limit of 2 steps after the payment, so some of the money may have gone further.");
  });

  it("gives each bar its share in thousandths, never more than the whole", () => {
    const bars = answerBlocks(eth).find((b) => b.kind === "bars");
    if (bars?.kind !== "bars") throw new Error("no bars");
    for (const r of bars.rows) {
      expect(r.permille).toBeGreaterThanOrEqual(0);
      expect(r.permille).toBeLessThanOrEqual(1000);
    }
    // A busy wallet whose owner is unknown has a bar of its own, beside the services (ADR-0138).
    expect(bars.rows.map((r) => [r.label, r.share])).toEqual([
      ["Reached busy wallets, owner unknown", "99.95%"],
      ["Unknown services (an exchange or similar)", "0.05%"],
    ]);
  });

  it("says who to ask right after the answer, before the route", () => {
    const k = kinds(traceReport(eth).blocks);
    expect(k.indexOf("h:The main route")).toBeGreaterThan(k.indexOf("h:The answer"));
    // Every end of this trace is a wallet nobody names: still to identify, and nobody to write to.
    expect(k).not.toContain("h:Who to ask");
    expect(k.indexOf("h:Still to identify")).toBeGreaterThan(k.indexOf("h:The answer"));
    expect(k.indexOf("h:Still to identify")).toBeLessThan(k.indexOf("h:The main route"));
  });
});

describe("the route picture", () => {
  it("joins the transfers between the same two points into one arrow, start to end", () => {
    const [i] = routeLeads(eth);
    const r = routeSteps(eth, i!)!;
    expect(r.steps.map((s) => s.point.name)).toEqual([
      // Both addresses are named, at low confidence, by the forfeiture-notice labels built in since 0.4.0.
      "Start: Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396) (Low)",
      "Defendant property, United States v. 280 Virtual Currency Accounts (D.D.C. 1:20-cv-02396) (Low)",
      "Busy wallet, owner unknown",
    ]);
    expect(r.steps[0]!.link!.amount).toBe("194,491.33 USDT in 3 transfers");
    expect(r.steps[0]!.link!.tx).toMatch(/^transactions 0x[0-9a-f]{64} and 2 more/);
    expect(r.steps.at(-1)!.link).toBeNull();
    expect(r.notes).toEqual([]);
  });

  it("draws an allocated or cross-chain step dashed, an on-chain one solid", () => {
    const solid = routeSteps(eth, routeLeads(eth)[0]!)!;
    expect(solid.steps.every((s) => !s.link || !s.link.inferred)).toBe(true);
    const allocated = routeSteps(btc, routeLeads(btc)[0]!)!;
    expect(allocated.steps.some((s) => s.link?.inferred && s.link.basis === "share")).toBe(true);
    const bridged = routeLeads(cross).flatMap((i) => routeSteps(cross, i)?.steps ?? []);
    expect(bridged.some((s) => s.link?.what === "Cross-chain link" && s.link.inferred)).toBe(true);
  });

  // An outside reader: the short report's "main route" opened with a 0.2% side output, said
  // "(the route goes on from another point)", then pointed at a transfer table it does not
  // carry. The picture is one path, start to end, in order; other paths are one line.
  it.each([
    ["a long peel chain", chain as unknown as TraceView],
    ["a trace through WETH", weth as unknown as AccountTraceView],
    ["a large trace", large as unknown as TraceView],
  ] as const)("draws one path from the start to the lead in order, on %s", (_, view) => {
    const t = toTrace(view);
    for (const i of new Set([...routeLeads(t), mainRouteLead(t)!])) {
      const rows = routeTable(t, i)!.rows;
      const [main = []] = routeWays(rows);
      const legs = new Set(main.filter((r) => r.from.node !== r.to.node).map((r) => `${r.from.node}|${r.to.node}`));
      for (const [max, short] of [[ROUTE_STEPS, false], [6, true], [2, true], [1, true]] as const) {
        const r = routeSteps(t, i, max, short)!;
        // It opens at the start and ends at the lead's end, each drawn once.
        // The order the funds moved: a backward trace's start is where they arrived.
        expect((t.direction === "backward" ? r.steps.at(-1)! : r.steps[0]!).point.name).toMatch(/^Start: /);
        // Every break in it is the same path's steps left out, with their number and where they are.
        const gaps = r.steps.slice(0, -1).filter((s) => s.link === null);
        expect(gaps.length).toBe(legs.size > max ? 1 : 0);
        const left = main.length - r.steps.reduce((n, s) => n + (s.link ? Number(/ in ([\d,]+) transfers$/.exec(s.link.amount)?.[1]?.replace(/,/g, "") ?? 1) : 0), 0);
        for (const g of gaps) expect(g.gap).toBe(`(${left} more transfer${left === 1 ? "" : "s"} of this path between these two points: ${short ? "in the Excel report" : t.flows.length <= TRANSFER_ROWS ? "in the transfer table" : "in the Excel workbook's Transfers sheet and the CSV export"})`);
        expect(r.steps.filter((s) => s.link).length).toBe(Math.min(legs.size, max));
        // What else reached the lead is one line, and a short report never names a table.
        expect(r.notes.length).toBe(rows.length > main.length ? 1 : 0);
        const said = JSON.stringify(r);
        if (short) expect(said).not.toMatch(/transfer table|Transfers sheet/);
        expect(said).not.toContain("goes on from another point");
      }
    }
  });

  it("orders the path as the funds moved, though a later step is dated earlier", () => {
    const t = toTrace(chain as unknown as TraceView);
    const r = routeSteps(t, mainRouteLead(t)!, 100)!;
    // Each arrow leaves the box the one before it reached: boxes = arrows + 1.
    expect(r.steps.length).toBe(r.steps.filter((s) => s.link).length + 1);
  });

  it("tells a way that leaves a point for a swap and comes back to it in the order it happened", () => {
    const t = toTrace(weth as unknown as AccountTraceView);
    const r = routeSteps(t, mainRouteLead(t)!, 6, true)!;
    expect(r.steps.map((s) => s.point.name.replace(/^Start: /, ""))).toEqual(["0x646214…fb30f9", "Swap via 0x_EtherToken-v4 (DEX)", "0x646214…fb30f9", "Sent to a contract that calls itself Seaport"]);
    expect(r.steps.map((s) => s.link?.amount ?? null)).toEqual(["0.05697 WETH", "0.05697 ETH", "0.040213081218156673 ETH", null]);
    expect(r.notes).toEqual(["This is the largest single path to this lead. The traced funds also took 3 other paths (7 more transfers): in the Excel report."]);
  });

  it(`draws at most ${ROUTE_STEPS} arrows and says how many steps are left`, () => {
    for (const t of [btc, back, eth, cross])
      for (const i of routeLeads(t)) {
        const r = routeSteps(t, i);
        if (r) expect(r.steps.filter((s) => s.link).length).toBeLessThanOrEqual(ROUTE_STEPS);
      }
  });

  it.each([
    ["Ethereum", ethBack],
    ["Tron", tronBack],
  ] as const)("joins a backward %s route from its source to the start, with no gap", (_, v) => {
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
    expect(route?.kind === "route" && route.title).toMatch(/^From /);
  });
});

describe("for a records request", () => {
  it("lists each address once, with the largest transfer into it and what all come to, and how the service is known", () => {
    const table = requestBlocks(eth).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    // The service's own rows, then the address that paid it with the transfers into that one.
    const before = table.rows.findIndex((r) => r[0] === PAID_FROM_NOTE);
    expect(before).toBeGreaterThan(0);
    expect(table.rows[before]![1]).not.toBe(table.rows[0]![1]);
    expect(String(table.rows[before]![4])).toMatch(/\((on-chain|allocated)\)$/);
    expect(table.rows[0]![0]).toContain("Inferred, name not known");
    expect(table.rows[0]![1]).toBe("0xf71afe21cd32959113fc47ae2ef886b43a9413d5");
    expect(table.rows[0]![4]).toBe("194,491.33 USDT (on-chain)\nin 2 transfers; this one 104,481.33 USDT (on-chain)");
    expect(table.rows[0]![2]).toMatch(/^0x[0-9a-f]{64}\n\(the largest of 2 transfers\)$/);
    // One line an address, whatever it got (a report once gave pages of them).
    const addresses = table.rows.map((r) => r[1]);
    expect(addresses).not.toContain("");
    expect(new Set(addresses).size).toBe(addresses.length);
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
    // A service that got under a ten-thousandth is left to the list of places, unless there is no other.
    const got = (equiv: bigint) => {
      const t = { ...eth, leads: eth.leads.map((l, i) => (i === 0 || l.kind.kind !== "endpoint" ? l : { ...l, equiv })) };
      const b = requestBlocks(t);
      const rows = b.find((x) => x.kind === "table");
      return { rows: rows?.kind === "table" ? rows.rows.length : 0, said: b.some((x) => x.kind === "text" && /smaller services? (is|are) in the list of places/.test(x.text)) };
    };
    const least = eth.shareBase / 10_000n;
    expect(got(least + 1n).said).toBe(false);
    expect(got(least - 1n).said).toBe(true);
    expect(got(least - 1n).rows).toBeLessThan(got(least + 1n).rows);
    expect(requestBlocks(btc)).toContainEqual({ kind: "text", text: "No company was identified, so there is nobody to ask yet." });
  });
});

describe("the transfer table", () => {
  it("calls no transfer allocated whose whole amount is traced funds whatever the rule", async () => {
    const sdny = toTrace((await import("../../fixtures/tron_trace_sdny.json")).default as unknown as AccountTraceView);
    const table = transferBlocks(sdny).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    expect(sdny.flows.some((f) => isCertain(f) && f.mixed_in)).toBe(true);
    const numbers = transferNumbers(sdny);
    let tx = "";
    for (const r of table.rows) {
      tx = r[0] || tx;
      const [to, amount] = [r[1]!.split("→ ")[1], r[2]!.split(" ")[0]];
      const same = sdny.flows.filter((f) => numbers.get(f.txid) === tx && f.to === to && exactAmount(sdny, f.amount, f.asset).split(" ")[0] === amount);
      if (same.length > 0 && same.every(isCertain)) expect(r[2]).not.toMatch(/\(share\)|^share of/m);
      if (same.length > 0 && same.every((f) => isAllocated(sdny, f))) expect(r[2]).toMatch(/\(share\)|^share of/m);
    }
    expect(table.rows.some((r) => /\(share\)|^share of/m.test(r[2]!))).toBe(true);
  });

  it(`lists the transfers by hop, at most ${TRANSFER_ROWS}`, () => {
    const table = transferBlocks(btc).find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    expect(table.rows.length).toBe(Math.min(btc.flows.length, TRANSFER_ROWS));
    // A payment of the transaction above says no step of its own.
    const hops = table.rows.flatMap((r) => (/ · step (\d+)/.test(r[2]!) ? [Number(/ · step (\d+)/.exec(r[2]!)![1])] : []));
    expect(hops.length).toBeGreaterThan(0);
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

describe("a swap on the way", () => {
  const swapped = fromAccount(synthetic as unknown as AccountTraceView);
  const lead = swapped.leads.findIndex((l) => l.title.startsWith("Likely Example Exchange"));
  it("is said where the picture leaves its step out, and in the one-line route", () => {
    expect(routeChanges(swapped, lead)).toEqual([expect.stringMatching(/^92,592\.59 USDT was swapped for 30\.83 ETH \(Swap via Example DEX/)]);
    const short = routeSteps(swapped, lead, 2)!;
    expect(short.steps.map((s) => s.gap ?? "").join(" ")).toContain("92,592.59 USDT was swapped for 30.83 ETH");
    // Drawn, it is not said a second time.
    expect(routeSteps(swapped, lead, 20)!.steps.map((s) => s.gap ?? "").join("")).toBe("");
  });
});
