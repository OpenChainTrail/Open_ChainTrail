import { describe, expect, it } from "vitest";
import type { SwapOutView, SwapView, TraceView } from "../api/types";
import back from "../../fixtures/synthetic-btc_trace_bridgers_back.json";
import orders from "../../fixtures/synthetic-swap_bridgers_order.json";
import into from "../../fixtures/synthetic-btc_trace_bridgers.json";
import { carryLine, carryOns, carryRunning } from "./carryOn";
import { fromBtc } from "./model";
import { swapBlocks } from "./report";
import { href, parseRoute } from "./route";
import { swapNotes } from "./swaps";

// The service's own output for made-up payments (crates/ct-service/src/swaps/bridgers/tests.rs).
const forward = into as unknown as TraceView;
const backward = back as unknown as TraceView;
const outOf = (v: TraceView) => (v.swaps![0]!.record as { outs: SwapOutView[] }).outs[0]!;
const withOut = (v: TraceView, o: Partial<SwapOutView>, more: Partial<SwapView> = {}): TraceView => {
  const s = v.swaps![0]!;
  return { ...v, swaps: [{ ...s, ...more, record: { ...s.record, outs: [{ ...outOf(v), ...o }] } as SwapView["record"] }] };
};
const text = (v: TraceView) => swapBlocks(fromBtc(v)).map((b) => ("text" in b ? b.text : JSON.stringify(b))).join("\n");

describe("a payment into Bridgers (ADR-0147)", () => {
  it("says what the note asks for and that the payment there fits, as inferred", () => {
    const [n] = swapNotes(fromBtc(forward));
    expect(n!.short).toMatch(/^0\.040+ BTC went into Bridgers, a service that swaps coins across chains\. The payment's own note asks for USDT on Tron to TAcN9gFv…nEi5nZ, and Tron shows a payment that fits\.$/);
    expect(n!.basis).toBe("the payment's own note");
    const [o] = n!.outs;
    expect(o!.inferred).toBe(true);
    expect(o!.text).toContain("3,940.00 USDT from the service's wallet TJ4KeiGT…");
    expect(o!.text).toContain("95 seconds after the Bitcoin payment's block. The note does not name the transaction: that it is this one is inferred from the wallet, the address, the coin, the time and what the bitcoin was worth then.");
    const means = n!.means.join("\n");
    expect(means).toContain("which reads “aB3:to:USDT(TRON):TAcN9gFv");
    expect(means).toContain("What it says is the word of whoever wrote it.");
    expect(means).toContain("That it belongs to this one is an inference");
    expect(means).toContain("not the same coins");
    expect(o!.next!.label).toBe("Continue on Tron");
    expect(o!.next!.route).toMatchObject({ page: "atrace", chain: "tron", params: { to: outOf(forward).recipient, direction: "forward", share: undefined } });
  });

  it("carries on by itself, the link said as inferred", () => {
    const t = fromBtc(forward);
    const [c] = carryOns(t);
    expect(c).toMatchObject({ by: "swap", chain: "tron", inferred: true });
    expect(carryRunning(c!)).toBe("Carrying on on Tron: the payment's own note states the payment out, and that chain shows one that fits…");
    expect(carryLine(t, c!, t)).toContain("(which payment there is this one's is inferred)");
  });

  it("still says where the note sends the money when no payment is named", () => {
    const cases: [Partial<SwapOutView>, string][] = [
      [{ tx: null, shown: { seen: "unclear", reason: "Tron shows more than one payment that fits the note" } }, "Which payment there that was is not known: Tron shows more than one payment that fits the note."],
      [{ tx: null, shown: { seen: "not_read", reason: "what bitcoin was worth then could not be read" } }, "The payment on Tron was not looked for: what bitcoin was worth then could not be read."],
      [{ tx: null, chain: null, chain_name: "Solana", shown: { seen: "not_read", reason: "" } }, "This app does not read Solana: look the address up in an explorer of that chain."],
    ];
    for (const [o, says] of cases) {
      const v = withOut(forward, o);
      const [n] = swapNotes(fromBtc(v));
      expect(n!.outs[0]!.text).toContain(says);
      expect(n!.outs[0]!.next).toBeNull();
      expect(n!.short).not.toContain("fits");
      expect(n!.short).toContain("asks for USDT on");
      expect(n!.means.join("\n")).not.toContain("inference");
      expect(carryOns(fromBtc(v))).toEqual([]);
    }
  });

  it("goes back from a payment out to what was paid in for it", () => {
    const [n] = swapNotes(fromBtc(backward));
    expect(n!.short).toMatch(/^0\.030+ BTC came out of Bridgers, a service that swaps coins across chains\. The payment's own note says it was made for 3,050\.25 USDT on Tron, paid in by TAX4GjRB…[\w]+, and Tron shows a payment that fits\.$/);
    expect(n!.outs[0]!.text).toMatch(/3,050\.25 USDT from that address to TARkPnaS….*, 7 minutes before the Bitcoin payment's block\./);
    const next = n!.outs[0]!.next!;
    expect(next.label).toBe("Continue back on Tron");
    const payee = (outOf(backward).shown as { matched: { payee: string } }).matched.payee;
    expect(parseRoute(href(next.route))).toMatchObject({ page: "atrace", chain: "tron", params: { hash: outOf(backward).tx, to: payee, direction: "backward" } });
    // Never started unasked.
    expect(carryOns(fromBtc(backward))).toEqual([]);
  });

  it("follows the same part of the payment on the other chain", () => {
    const [n] = swapNotes(fromBtc(withOut(backward, {}, { traced: "1500000" })));
    expect(n!.means.join("\n")).toContain("This trace followed 0.015 of the 0.03 BTC paid out; “Continue back on Tron” follows the same part of the payment there.");
  });

  it("is said only in its own direction, and in reports in the same words", () => {
    expect(swapNotes(fromBtc({ ...backward, swaps: forward.swaps }))).toEqual([]);
    expect(swapNotes(fromBtc({ ...forward, swaps: backward.swaps }))).toEqual([]);
    expect(text(forward)).toContain("Swapped through Bridgers: where the payment's own note says the payment went");
    const b = text(backward);
    expect(b).toContain("Swapped through Bridgers: where the payment's own note says the money came from");
    expect(b).toContain("Paid in by (Tron)");
    expect(b).toContain("Payment in (Tron)");
  });
});

describe("an order at Bridgers' contract on Tron (ADR-0177)", () => {
  const order = orders[0] as unknown as SwapView;
  // The words hang on the note alone: any forward trace carries it.
  const said = (s: SwapView) => swapNotes(fromBtc({ ...forward, swaps: [s] }))[0]!;

  it("says what the order asks for, and the payment that fits as inferred", () => {
    const n = said(order);
    expect(n.short).toMatch(/^4,000\.00 USDT went into Bridgers, a service that swaps coins across chains\. The payment's own order asks for at least 3,990\.00 USDT on Ethereum to 0x070707…[\w]+, and Ethereum shows a payment that fits\.$/);
    expect(n.basis).toBe("the payment's own order");
    const [o] = n.outs;
    expect(o!.inferred).toBe(true);
    expect(o!.text).toContain("101 seconds after the payment's block. The order does not name the transaction: that it is this one is inferred from the wallet, the address, the coin, the time and the amount asked for.");
    expect(o!.next!.route).toMatchObject({ page: "atrace", chain: "ethereum" });
    const means = n.means.join("\n");
    expect(means).toContain("the event the service's contract wrote in the payment");
    expect(means).not.toContain("Bitcoin");
  });

  it("says so where the order is not there or not read", () => {
    const none = said({ ...order, record: { status: "no_record" } });
    expect(none.short).toContain("The payment's transaction holds no order that says where it went.");
    const unread = said({ ...order, record: { status: "not_read", reason: "Tron did not answer in time" } });
    expect(unread.short).toContain("could not be read: Tron did not answer in time.");
    expect([...none.outs, ...unread.outs]).toEqual([]);
  });
});
