import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CaseFile, CaseTraceView, TraceView, WorthView } from "../api/types";

const asked = vi.hoisted(() => ({ requests: [] as unknown[], answer: (() => null) as () => unknown }));
vi.mock("../api/client", async (original) => ({
  ...(await original<object>()),
  call: async (name: string, req: unknown) => {
    asked.requests.push([name, req]);
    return asked.answer();
  },
}));

import colonial from "../../fixtures/btc_trace_colonial.json";
import several from "../../fixtures/synthetic-eth_trace_several.json";
import bitcoin from "../../fixtures/btc_trace_alloutputs.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import { toTrace } from "./model";
import { caseReport } from "./report";
import { paymentBlocks, paymentLines } from "./reportPayment";
import { WORTH_IS, aboutDollars, dollars, endWorth, readWorth, restoreWorth, worthLine, worthOf, worthSource } from "./worth";

const FILES = { colonial, several, bitcoin, hamas };
const read = (f: keyof typeof FILES) => structuredClone(FILES[f]) as unknown as Parameters<typeof toTrace>[0];
const HOUR: WorthView = { usd_micros: 58_913_480_000, how: { kind: "hour", time: 1_620_493_200 }, source: "mempool.space" };
const WEEKS: WorthView = { usd_micros: 54_364_327_968, how: { kind: "between", from: 1_620_259_200, to: 1_620_864_000 }, source: "mempool.space" };
const ONE: WorthView = { usd_micros: 1_000_000, how: { kind: "assumed" }, source: "" };

const MADE_HERE = { id: "t1" };

/** The trace with the price as a saved trace keeps it. */
function priced(f: keyof typeof FILES, worth: unknown) {
  const v = read(f);
  restoreWorth({ entry: MADE_HERE, view: v, view_state: { worth } } as unknown as CaseTraceView);
  return toTrace(v);
}

beforeEach(() => {
  asked.requests = [];
  asked.answer = () => null;
});

describe("dollars", () => {
  it("keeps only the digits that mean something", () => {
    expect(dollars(407_732_460_00n, 3)).toBe("$408 million");
    expect(dollars(4_077_324_60n, 2)).toBe("$4.1 million");
    expect(dollars(5_891_348n, 3)).toBe("$58,900");
    expect(dollars(1_240n, 3)).toBe("$12.40");
    expect(dollars(99_999n, 3)).toBe("$1,000");
    expect(dollars(37n, 3)).toBe("$0.37");
    expect(dollars(0n, 3)).toBe("less than a cent");
    expect(dollars(1_234_567_890_123_00n, 3)).toBe("$1,230 billion");
  });
});

describe("what a payment was worth", () => {
  it("is an estimate, with its source and the price's own time", () => {
    const t = priced("bitcoin", HOUR);
    expect(worthLine(t)).toMatch(/^The payment was worth about \$[\d,.]+( million)? when it was made, an estimate\.$/);
    expect(worthSource(t)).toContain("the price mempool.space keeps for 2021-05-08 17:00");
    const row = paymentLines(t).find((l) => l.startsWith("Worth when paid"))!;
    expect(row).toMatch(/^Worth when paid: about \$.* \(estimate by mempool\.space's price of 2021-05-08 17:00/);
    const full = JSON.stringify(paymentBlocks(t));
    expect(full).toContain(WORTH_IS);
    expect(full).toContain("Worth in dollars: ");
  });

  it("between two weekly prices is rougher, and says between which", () => {
    const t = priced("colonial", WEEKS);
    expect(worthLine(t)).toMatch(/^The payment was worth roughly \$/);
    expect(worthSource(t)).toContain("for 2021-05-06 and 2021-05-13");
    expect(worthSource(t)).toContain("the worst was about 10% off");
    expect(JSON.stringify(paymentLines(t))).toContain("(estimate by mempool.space's weekly prices of 2021-05-06 and 2021-05-13; can be about 10% off)");
    expect(worthLine(t)).toMatch(/an estimate that can be about 10% off\.$/);
  });

  it("between two daily prices is said as that", () => {
    const t = priced("colonial", { ...WEEKS, how: { kind: "between", from: 1_660_521_600, to: 1_660_608_000 } });
    expect(worthLine(t)).toMatch(/^The payment was worth roughly \$.*that can be a few percent off\.$/);
    expect(worthSource(t)).toContain("one a day");
    expect(JSON.stringify(paymentLines(t))).toContain("mempool.space's daily prices of 2022-08-15 and 2022-08-16; can be a few percent off");
  });

  it("at an end never reads as the worth on the day the money arrived", () => {
    const t = priced("colonial", WEEKS);
    expect(endWorth(t, 100_000_000n, t.seedAsset)).toBe("roughly $54,000 at the price when the traced payment was made (can be about 10% off)");
    // Another coin than the traced one has no worth here.
    expect(endWorth(t, 100n, { ...t.seedAsset, contract: "0xdac17f958d2ee523a2206206994597c13d831ec7", symbol: "USDT" })).toBeNull();
  });

  it("of a dollar coin is said as the assumption it is, in reports too", () => {
    const t = priced("hamas", ONE);
    expect(worthLine(t)).toBeNull();
    expect(endWorth(t, 1n, t.seedAsset)).toBeNull();
    expect(worthSource(t)).toContain("That is an assumption");
    // Its amount says its worth already: no row of its own.
    expect(JSON.stringify(paymentLines(t))).not.toContain("Worth");
    expect(JSON.stringify(paymentBlocks(t))).toContain("That is an assumption");
  });

  it("without a price says nothing in a report", () => {
    const t = toTrace(read("bitcoin"));
    expect(aboutDollars(t, 1n)).toBeNull();
    expect(JSON.stringify([paymentLines(t), paymentBlocks(t)])).not.toContain("Worth");
  });
});

describe("reading the price", () => {
  it("asks once, with the hosts the trace was read from", async () => {
    const v = structuredClone(colonial) as unknown as TraceView;
    v.data = { ...v.data, requests: { requests: [{ at_ms: 1, host: "blockstream.info", method: "GET", status: 200, bytes: 1, sha256: null }] } } as typeof v.data;
    const t = toTrace(v);
    asked.answer = () => HOUR;
    readWorth(t);
    readWorth(t);
    await vi.waitFor(() => expect(worthOf(t)).toEqual(HOUR));
    expect(asked.requests).toEqual([["coin_worth", { chain: "bitcoin", contract: null, time: t.starts[0]!.time, hosts: ["blockstream.info"] }]]);
  });

  it("that fails leaves the trace as it was", async () => {
    const t = toTrace(read("colonial"));
    asked.answer = () => {
      throw new Error("refused");
    };
    readWorth(t);
    await new Promise((r) => setTimeout(r, 5));
    expect(worthOf(t)).toBeNull();
    expect(worthLine(t)).toBeNull();
  });

  it("is not done for several payments made at several times", () => {
    const t = toTrace(read("several"));
    expect(t.starts.length).toBeGreaterThan(1);
    readWorth(t);
    expect(asked.requests).toEqual([]);
  });

  it("is not done again for a saved trace, whose price is the one kept", () => {
    const t = priced("colonial", WEEKS);
    asked.answer = () => HOUR;
    readWorth(t);
    expect(asked.requests).toEqual([]);
    expect(worthOf(t)).toEqual(WEEKS);
  });

  it("never comes from a case file somebody else made, its facts checked here or not", () => {
    for (const mark of [{ imported: true }, { imported_checked: true }]) {
      const v = read("colonial");
      const entry = { id: "t1", title: "A trace", chain: "bitcoin", direction: "forward", seed: "", seed_amount: "1", symbol: "BTC", decimals: 8, leads: 1, generated_at: 1, tip_height: null, ...mark };
      const saved = { entry, view: v, view_state: { worth: HOUR } } as unknown as CaseTraceView;
      restoreWorth(saved);
      expect(worthOf(toTrace(v))).toBeNull();
      // Nor in a case's report, which opens the saved traces itself.
      const file = { id: "c1", title: "A case", reference: "", notes: "", created_at: 1, updated_at: 1, annotations: [], findings: [], bookmarks: [], traces: [entry] } as unknown as CaseFile;
      const said = () => JSON.stringify(caseReport(file, [saved]).blocks);
      expect(said()).not.toContain("Worth when paid");
      Object.assign(entry, { imported: undefined, imported_checked: undefined });
      expect(said()).toContain("Worth when paid");
    }
  });

  it("takes nothing odd from a case file", () => {
    const odd = [
      null,
      7,
      { ...HOUR, usd_micros: -1 },
      { ...HOUR, usd_micros: 1.5 },
      { ...HOUR, usd_micros: "5" },
      { ...HOUR, source: "a stranger" },
      { ...HOUR, how: { kind: "hour" } },
      { ...HOUR, how: { kind: "proved", time: 5 } },
      { ...HOUR, how: { kind: "between", from: 5, to: 1e300 } },
    ];
    for (const worth of odd) expect(worthOf(priced("colonial", worth)), JSON.stringify(worth)).toBeNull();
  });
});
