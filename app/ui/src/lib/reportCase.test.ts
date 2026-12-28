import { describe, expect, it } from "vitest";
import type { AccountTraceView, CaseTraceView, TraceView } from "../api/types";
import chain from "../../fixtures/btc_trace_payout_chain.json";
import payout from "../../fixtures/synthetic-eth_trace_payout_match.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { toTrace } from "./model";
import type { Block } from "./report";
import { type CasePayment, caseGlance, casePaymentBlocks, caseTotal } from "./reportCase";
import { restoreWorth } from "./worth";

const pay = (id: string, view: unknown, micros: string | null): CasePayment => {
  const v = structuredClone(view) as TraceView | AccountTraceView;
  const entry = { id, title: `Payment ${id}` } as CaseTraceView["entry"];
  if (micros) restoreWorth({ entry, view: v, view_state: { worth: { usd_micros: Number(micros), how: { kind: "assumed" }, source: "" } } });
  return { entry, t: toTrace(v), ctx: {} };
};
const said = (blocks: Block[]) => JSON.stringify(blocks);
const table = (blocks: Block[]) => blocks.flatMap((b) => (b.kind === "table" ? b.rows : []));

describe("the first page of a case with several payments (ADR-0167)", () => {
  const three = [pay("t1", hamas, "1000000"), pay("t2", payout, "1500000000"), pay("t3", chain, "2700000000")];
  it("says how many, what they come to, and each one's answer with its transaction", () => {
    const blocks = caseGlance(three);
    const answer = blocks.find((b) => b.kind === "answer");
    // 43,700.50 + 0.9625 ether at 1,500 + 8.7276 bitcoin at 2,700, to three figures.
    expect(answer).toMatchObject({ text: "Three payments, about $68,700 in all.", figure: null });
    const places = blocks.flatMap((b) => (b.kind === "place" ? [b] : []));
    expect(places.map((p) => p.address)).toEqual(three.map((p) => p.t.starts[0]!.txid));
    expect(places[1]!.lines.map((l) => l.label)).toEqual(["Answer", "Then"]);
    expect(places[1]!.lines[1]!.text).toContain("possibly paid out");
  });
  it("adds each company's amounts up and says which payment they are of", () => {
    const rows = table(caseGlance([...three, pay("t4", hamas, null)]));
    expect(rows.map((r) => r[0])).toEqual(["Binance", "SideShift", "Changelly"]);
    expect(rows[0]![1]).toBe("Who holds the accounts behind 4 addresses, payments 1, 4");
    expect(rows[0]![2]).toMatch(/^87,[\d,.]+ USDT$/);
  });
  it("adds no dollars up where a price is missing, a trace goes back, or two of them may hold the same money", () => {
    expect(caseTotal([three[0]!, pay("t2", payout, null)])).toBeNull();
    expect(caseTotal([three[0]!, pay("t2", sdny, "1000000")])).toBeNull();
    expect(caseTotal([three[0]!, three[0]!])).toBeNull();
    expect(said(caseGlance([three[0]!, three[0]!]))).toContain("Two payments, each traced on its own.");
  });
  it("keeps every caution's line with its payment, the facts check too, and a trace that could not be read", () => {
    const blocks = caseGlance(three, 1);
    const points = blocks.flatMap((b) => (b.kind === "points" ? b.items.map((x) => x.line) : []));
    expect(points).toContain("Payment 3: 20.05% may be other people's money (inferred, low confidence).");
    expect(points).toContain("The dollar amounts are estimates, at the price when each payment was made.");
    expect(points).toContain("The facts of payment 1, 2, 3 were not all checked: their pages say what was.");
    expect(said(blocks)).toContain("1 saved trace of this case could not be read and is not counted here.");
  });
  it("is left out for one payment, whose own page says it all", () => {
    expect(caseGlance([three[2]!])).toEqual([]);
    const own = casePaymentBlocks(three[2]!, true);
    expect(own.some((b) => b.kind === "place")).toBe(true);
    expect(casePaymentBlocks(three[2]!, false).some((b) => b.kind === "place")).toBe(false);
  });
});
