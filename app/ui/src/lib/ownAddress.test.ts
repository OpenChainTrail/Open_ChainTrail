import { describe, expect, it } from "vitest";
import type { AccountTraceView, SwapView } from "../api/types";
import own from "../../fixtures/synthetic-swap_own_address.json";
import { carryOns, carryRunning } from "./carryOn";
import { wayOnFirst } from "./goesOn";
import type { Trace } from "./model";
import { swapBlocks } from "./report";
import { swapNotes } from "./swaps";

// The service's own output for a made-up payment (crates/ct-service/src/swaps/own_address/tests.rs).
const demo = (own as unknown as SwapView[])[0]!;
const record = demo.record as Extract<SwapView["record"], { status: "own_address" }>;
const possibly: SwapView = { ...demo, record: { ...record, percent: 84, claim: { ...record.claim, confidence: "low" } as typeof record.claim } };
const trace = (s: SwapView): Trace =>
  ({ direction: "forward", shareBase: 4_000_000_000n, leads: [{ amount: 4_000_000_000n, equiv: 4_000_000_000n, kind: { kind: "endpoint" } }], source: { view: { swaps: [s] } as unknown as AccountTraceView } }) as unknown as Trace;
const note = (s: SwapView) => swapNotes(trace(s))[0]!;

describe("what the payer's own address got on another chain (ADR-0184)", () => {
  it("is said as likely, with its chance, and never as a fact", () => {
    const n = note(demo);
    expect(n.short).toBe("4,000.00 USDC went in here, and the payer's own address got 3,996.00 USDC on Base at about the same time: likely the same money (inferred).");
    expect(n.label).toBe("Likely moved on to Base");
    expect(n.outs[0]).toMatchObject({ inferred: true, next: { label: "Continue on Base", route: { page: "atrace", chain: "base" } } });
    expect(n.outs[0]!.text).toContain("about 99 in 100");
    expect([n.short, n.cell, ...n.means].join("\n")).not.toMatch(/is a fact|undefined|went into the payer/);
    expect(swapBlocks(trace(demo))[0]).toMatchObject({ text: "Likely moved on to Base, to the payer's own address" });
  });

  it("names a payment on a chain no trace goes on to, without a button", () => {
    const bnb: SwapView = { ...demo, record: { ...record, out: { ...record.out, chain: null, chain_name: "BNB Chain" } } };
    const n = note(bnb);
    expect(n.label).toBe("Likely moved on to BNB Chain");
    expect(n.outs[0]).toMatchObject({ inferred: true, next: null });
    expect(n.outs[0]!.text).toContain("BNB Chain shows 3,996.00 USDC paid to");
    expect(carryOns(trace(bnb))).toEqual([]);
    expect(swapBlocks(trace(bnb))[0]).toMatchObject({ text: "Likely moved on to BNB Chain, to the payer's own address" });
  });

  it("carries a likely one on by itself, in words that say it is inferred", () => {
    const [c] = carryOns(trace(demo));
    expect(c).toMatchObject({ chain: "base", by: "own_address" });
    expect(carryRunning(c!)).toBe("Carrying on on Base: the payer's own address likely got the money there…");
    expect(wayOnFirst(trace(demo))).toBe(true);
  });

  it("leaves a possible one to the button", () => {
    const n = note(possibly);
    expect(n.label).toBe("Possibly moved on to Base");
    expect(n.short).toContain("possibly the same money");
    expect(n.outs[0]!.next).not.toBeNull();
    expect(carryOns(trace(possibly))).toEqual([]);
    expect(wayOnFirst(trace(possibly))).toBe(false);
  });

  it("follows the same part where only a part was traced", () => {
    const shown = { ...record.out.shown, traced: "1998000000" } as typeof record.out.shown;
    const n = note({ ...demo, traced: "2000000000", record: { ...record, out: { ...record.out, shown } } });
    expect(n.outs[0]!.next!.route).toMatchObject({ params: { share: "1998000000" } });
    expect(n.means.join("\n")).toContain("follows the same part of what arrived");
  });
});
