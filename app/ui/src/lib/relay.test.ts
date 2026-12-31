import { describe, expect, it } from "vitest";
import type { AccountTraceView, SwapOutView, SwapView } from "../api/types";
import relayed from "../../fixtures/synthetic-swap_relay.json";
import orders from "../../fixtures/synthetic-swap_bridgers_order.json";
import type { Trace } from "./model";
import { swapNotes } from "./swaps";

// The service's own output for a made-up payment (crates/ct-service/src/swaps/relay/tests.rs).
const demo = (relayed as unknown as SwapView[])[0]!;
const trace = (s: SwapView): Trace => ({ direction: "forward", leads: [{}], source: { view: { swaps: [s] } as unknown as AccountTraceView } }) as unknown as Trace;
const note = (s: SwapView) => swapNotes(trace(s))[0]!;
const withOut = (o: Partial<SwapOutView>): SwapView => {
  const outs = (demo.record as { outs: SwapOutView[] }).outs;
  return { ...demo, record: { ...demo.record, outs: [{ ...outs[0]!, ...o }] } as SwapView["record"] };
};

describe("a payment into Relay (ADR-0180)", () => {
  it("says where it was paid out, as a fact of both ledgers", () => {
    const n = note(demo);
    expect(n.short).toMatch(/^4,000\.00 USDC went into Relay, a service that moves and swaps coins across chains\. It paid out 3,998\.00 USDC on Base to 0x090909…090909; both payments carry the same number\.$/);
    expect(n.label).toBe("Moved on through Relay");
    const [o] = n.outs;
    expect(o).toMatchObject({ state: "shown", inferred: false });
    expect(o!.next).toMatchObject({ label: "Continue on Base", route: { page: "atrace", chain: "base", params: { direction: "forward", share: undefined } } });
    const means = n.means.join("\n");
    expect(means).toContain("is a fact and not a guess");
    expect(means).toContain("not the same coins");
    expect(means).not.toContain("inferen");
  });

  it("follows the same part where only a part was traced", () => {
    const outs = (demo.record as { outs: SwapOutView[] }).outs;
    const shown = { ...outs[0]!.shown, traced: "1999000000" } as SwapOutView["shown"];
    const n = note({ ...withOut({ shown }), traced: "2000000000" });
    expect(n.outs[0]!.next!.route).toMatchObject({ params: { share: "1999000000" } });
    expect(n.means.join("\n")).toContain("follows the same part of the payment out");
  });

  it("names nobody where the payment out is not known", () => {
    const none = { chain: null, chain_name: "", recipient: "", tx: null };
    const cases: [Partial<SwapOutView>, string][] = [
      [{ ...none, shown: { seen: "unclear", reason: "no transaction on Base carries its number yet" } }, "Where it was paid out is not known: no transaction on Base carries its number yet."],
      [{ ...none, shown: { seen: "not_read", reason: "the chains did not answer in time" } }, "The payment out was not read: the chains did not answer in time."],
      [{ recipient: "", shown: { seen: "unclear", reason: "it does not show one address it paid" } }, "on Base): it does not show one address it paid."],
    ];
    for (const [o, says] of cases) {
      const n = note(withOut(o));
      expect(n.short).toContain(says);
      expect(n.outs[0]!.next).toBeNull();
      expect(n.cell).toBe("Relay: payment out not known");
    }
    expect(note({ ...demo, record: { status: "no_record" } }).short).toContain("holds no single record of this payment");
    expect(note({ ...demo, record: { status: "not_read", reason: "no answer" } }).short).toContain("could not be read: no answer");
  });

  it("leaves the other services' notes as they are", () => {
    expect(note((orders as unknown as SwapView[])[0]!).label).toBeUndefined();
  });
});
