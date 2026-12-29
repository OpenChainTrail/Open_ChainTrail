import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import bridge from "../../fixtures/eth_trace_bridge.json";
import swap from "../../fixtures/synthetic-btc_trace_swap.json";
import { MAX_CARRY, carryLine, carryOns, carryRunning, markFresh, takeFresh } from "./carryOn";
import { continueRoute } from "./cross";
import { fromAccount, fromBtc } from "./model";
import { swapNotes } from "./swaps";

const bridged = fromAccount(bridge as unknown as AccountTraceView);
const swapView = swap as unknown as TraceView;
const swapped = fromBtc(swapView);

describe("a trace that carries on by itself on the other chain (ADR-0104 addendum)", () => {
  it("carries on where a bridge delivered the money, by the button's own link", () => {
    const arrived = bridged.leads.findIndex((l) => (l.bridgeExits ?? []).some((e) => e.arrival?.status === "arrived"));
    const l = bridged.leads[arrived]!;
    const c = carryOns(bridged);
    const here = c.find((x) => x.lead === arrived);
    expect(here).toMatchObject({ chain: "optimism", by: "bridge", label: "Carried on on OP Mainnet" });
    expect(here!.route).toEqual(continueRoute(l.bridgeExits!.find((e) => e.arrival?.status === "arrived")!, l.mixed_in));
  });

  it("never carries on a deposit a bridge only recorded, a backward trace, or a trace past a service", () => {
    const c = carryOns(bridged);
    for (const x of c) expect(bridged.leads[x.lead]!.bridgeExits!.some((e) => e.arrival?.status === "arrived")).toBe(true);
    expect(carryOns({ ...bridged, direction: "backward" })).toEqual([]);
    expect(carryOns(swapped, true)).toEqual([]);
  });

  it("carries on a swap at the payment out the other chain shows, never a refund or an unread chain", () => {
    const [n] = swapNotes(swapped);
    expect(carryOns(swapped)).toEqual([{ lead: 0, chain: "ethereum", by: "swap", route: n!.outs[0]!.next!.route, equiv: swapped.leads[0]!.equiv, label: "Carried on on Ethereum" }]);
    const found = swapView.swaps![0]!;
    const rec = found.record as Extract<typeof found.record, { status: "recorded" }>;
    const withOut = (o: object) => fromBtc({ ...swapView, swaps: [{ ...found, record: { ...rec, outs: [{ ...rec.outs[0]!, ...o }] } }] });
    expect(carryOns(withOut({ refund: true }))).toEqual([]);
    expect(carryOns(withOut({ shown: { seen: "not_read", reason: "no key" } }))).toEqual([]);
    expect(carryOns(withOut({ shown: { seen: "differs", reason: "another amount" } }))).toEqual([]);
  });

  it("starts the largest first and no more than its limit", () => {
    const found = swapView.swaps![0]!;
    const rec = found.record as Extract<typeof found.record, { status: "recorded" }>;
    const outs = [1, 2, 3].map((k) => ({ ...rec.outs[0]!, tx: `0x${String(k).repeat(64)}` }));
    const many = fromBtc({ ...swapView, swaps: [{ ...found, record: { ...rec, outs } }] });
    const c = carryOns(many);
    expect(c.length).toBe(MAX_CARRY);
    expect(new Set(c.map((x) => JSON.stringify(x.route))).size).toBe(MAX_CARRY);
  });

  it("gives each of an end's payments into a swap its own share", () => {
    const found = swapView.swaps![0]!;
    const rec = found.record as Extract<typeof found.record, { status: "recorded" }>;
    const whole = swapped.leads[0]!.amount;
    const part = (tenths: bigint, k: number) => ({ ...found, traced: String((whole * tenths) / 10n), record: { ...rec, outs: [{ ...rec.outs[0]!, tx: `0x${String(k).repeat(64)}` }] } });
    const c = carryOns(fromBtc({ ...swapView, swaps: [part(4n, 1), part(6n, 2)] }));
    const all = swapped.leads[0]!.equiv;
    expect(c.map((x) => (x.equiv * 100n + all / 2n) / all)).toEqual([60n, 40n]);
  });

  it("says how the link is known, and the other trace's answer as that trace's", () => {
    const [c] = carryOns(swapped);
    expect(carryRunning(c!)).toBe("Carrying on on Ethereum: the swap network's record names the payment out, and that chain shows it…");
    expect(carryRunning({ chain: "optimism", by: "bridge" })).toBe("Carrying on on OP Mainnet: the bridge delivered it there…");
    const line = carryLine(swapped, c!, bridged);
    expect(line).toContain("of this went on to Ethereum through a swap (the network's own record, not a ledger fact). Traced on there, as a trace of its own: ");
  });

  it("is started once, only for a result that has just finished here", () => {
    const result = {};
    expect(takeFresh(result)).toBe(false);
    markFresh(result);
    expect(takeFresh(result)).toBe(true);
    expect(takeFresh(result)).toBe(false);
  });
});
