import { describe, expect, it } from "vitest";
import type { AccountTraceView, CaseTraceView, TraceView } from "../api/types";
import chain from "../../fixtures/btc_trace_payout_chain.json";
import forward from "../../fixtures/synthetic-eth_trace_forward.json";
import payout from "../../fixtures/synthetic-eth_trace_payout_match.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { toTrace } from "./model";
import type { Block } from "./report";
import { type CasePayment, caseGlance, casePaymentBlocks, caseTotal } from "./reportCase";
import { factsWarning } from "./reportShort";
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
  it("names each company as it is known, and adds nothing two payments may both hold", () => {
    const rows = table(caseGlance([...three, pay("t4", hamas, null)]));
    expect(rows.map((r) => r[0])).toEqual([
      "Binance (exchange)\nLabel, medium confidence",
      "Likely Binance (exchange)\nInferred, medium confidence",
      "SideShift (swap service)\nLabel, medium confidence",
      "Likely Changelly (swap service)\nInferred, medium confidence",
    ]);
    // The same start twice: the same money, said once for each payment and never added.
    expect(rows[0]![1]).toBe("1 address, payments 1, 4");
    expect(rows[0]![2]).toBe("Payment 1: 23,605.965105 USDT (share)\nPayment 4: 23,605.965105 USDT (share)");
    expect(rows[3]![2]).toMatch(/^6\.88\d+ BTC \(share\)$/);
  });
  it("adds no dollars up where a price is missing, a trace goes back, or two of them may hold the same money", () => {
    expect(caseTotal(three)).toHaveProperty("total");
    const why = (ps: CasePayment[]) => said(caseGlance(ps));
    expect(why([three[0]!, pay("t2", payout, null)])).toContain("not added up: the price of at least one is not known.");
    expect(why([three[0]!, pay("t2", sdny, "1000000")])).toContain("not added up: payment 2 was traced back to where it came from, not forward.");
    expect(why([three[0]!, three[0]!])).toContain("not added up: two of them may hold the same money.");
    expect(said(caseGlance([three[0]!, three[0]!]))).toContain("Two payments, each traced on its own.");
  });
  it("keeps every caution's line with its payment, the facts check too, and a trace that could not be read", () => {
    const blocks = caseGlance(three, 1);
    const points = blocks.flatMap((b) => (b.kind === "points" ? b.items.map((x) => x.line) : []));
    expect(points).toContain("Payment 3: 20.05% may be other people's money (inferred, low confidence).");
    expect(points).toContain("The dollar amounts are estimates, at the price when each payment was made.");
    // Nobody checked any: never said as "not all checked".
    expect(points).toContain("The facts of these payments were not checked.");
    const lines = (ps: CasePayment[]) => caseGlance(ps).flatMap((b) => (b.kind === "points" ? b.items.map((x) => x.line) : []));
    const with_ = (p: CasePayment, outcome: string) => ({ ...p, ctx: { recorded: { outcome, at: 1 } } }) as unknown as CasePayment;
    expect(lines([with_(three[0]!, "passed"), three[1]!, with_(three[2]!, "incomplete")])).toEqual(expect.arrayContaining(["The facts of payment 2 were not checked.", "The facts of payment 3 were not all checked: its page says what was."]));
    const unread = { ...three[0]!, ctx: { recorded: "unknown" } } as unknown as CasePayment;
    expect(lines([unread, with_(three[1]!, "passed")])).toContain("Whether the facts of payment 1 were checked is not known.");
    expect(lines(three.map((p) => with_(p, "passed")))).toContain("The facts of every payment were checked.");
    expect(said(blocks)).toContain("1 saved trace of this case could not be read and is not counted here.");
  });
  it.each([["wrong", "Wrong facts"], ["differs", "Result differs"]])("says in red, first, that a check came out %s, on both pages", (outcome, value) => {
    const bad = { ...three[1]!, ctx: { recorded: { outcome, at: 1 } } } as unknown as CasePayment;
    const checked = [three[0]!, three[2]!].map((p) => ({ ...p, ctx: { recorded: { outcome: "passed", at: 1 } } }) as unknown as CasePayment);
    const blocks = caseGlance([checked[0]!, bad, checked[1]!]);
    expect(blocks[1]).toMatchObject({ kind: "callout", tone: "bad", text: expect.stringMatching(/^A check found the facts of payment 2 wrong, or its result different/) });
    expect(said(blocks)).not.toContain("The facts of every payment were checked.");
    expect(factsWarning(bad.t, bad.ctx)).toEqual([{ kind: "callout", tone: "bad", text: expect.stringContaining(`Were the facts checked? ${value}.`) }]);
    expect(said(caseGlance(checked))).toContain("The facts of every payment were checked.");
  });
  it("counts an unnamed address two payments reached once", () => {
    const at = (ps: CasePayment[]) => /"(\d+) address(?:es)? more, likely of services/.exec(said(caseGlance(ps)))?.[1];
    expect(at([pay("t1", forward, null), pay("t2", forward, null)])).toBe("2");
  });
  it("is left out for one payment, whose own page says it all", () => {
    expect(caseGlance([three[2]!])).toEqual([]);
    const own = casePaymentBlocks(three[2]!, true);
    expect(own.some((b) => b.kind === "place")).toBe(true);
    expect(casePaymentBlocks(three[2]!, false).some((b) => b.kind === "place")).toBe(false);
  });
});
