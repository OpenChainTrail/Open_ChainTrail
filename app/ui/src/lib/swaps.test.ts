import { describe, expect, it } from "vitest";
import type { SwapOutView, SwapView, TraceView } from "../api/types";
import swap from "../../fixtures/synthetic-btc_trace_swap.json";
import { fromBtc } from "./model";
import { swapBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { href, parseRoute } from "./route";
import { swapAt, swapNotes, swapRoute } from "./swaps";

// The service's own output for a real payment of bitcoin into THORChain's vault that the network
// paid out as ether (crates/ct-service/src/swaps/tests.rs writes the file).
const view = swap as unknown as TraceView;
const found = view.swaps![0]!;
const out = (found.record as { outs: SwapOutView[] }).outs[0]!;
const withRecord = (record: SwapView["record"], more: Partial<SwapView> = {}): TraceView => ({ ...view, swaps: [{ ...found, ...more, record }] });
const withOut = (o: Partial<SwapOutView>): TraceView => withRecord({ status: "recorded", memo: "=:e:0x445e", pending: false, outs: [{ ...out, ...o }] });
const text = (blocks: ReturnType<typeof swapBlocks>) => blocks.map((b) => ("text" in b ? b.text : "")).join("\n");

describe("a payment into a network that swaps across chains (ADR-0104)", () => {
  it("says nothing without the note or backward", () => {
    expect(swapNotes(fromBtc({ ...view, swaps: undefined }))).toEqual([]);
    expect(swapNotes(fromBtc({ ...view, report: { ...view.report, direction: "backward" } }))).toEqual([]);
  });

  it("says the record as the network's and the payment out as the other chain's fact", () => {
    const t = fromBtc(view);
    const [n] = swapNotes(t);
    expect(n!.short).toBe(
      "1.92 BTC went into THORChain, a network that swaps coins across chains. Its record says it paid out 58.94 ETH on Ethereum to 0x445eED…069e65, and Ethereum shows that payment.",
    );
    expect(n!.outs[0]!.state).toBe("shown");
    expect(n!.outs[0]!.text).toContain("THORChain's record says it paid out 58.94 ETH on Ethereum to 0x445eED…069e65. Ethereum shows that payment: 58.94 ETH to that address on 2026-12-22.");
    const means = n!.means.join("\n");
    expect(means).toContain("the network's statement, not a fact of the ledger this trace reads");
    expect(means).toContain("not the same coins");
    expect(means).toContain("the ledgers do not say who holds it");
    expect(means).toContain('not among the facts "Verify facts" checks');
    expect(swapAt([n!], 0)).toBe(n);
    expect(swapAt([n!], 1)).toBeNull();
  });

  it("carries on at the paying transaction, with the traced part as its share", () => {
    const [n] = swapNotes(fromBtc(view));
    const next = n!.outs[0]!.next!;
    expect(next.label).toBe("Continue on Ethereum");
    // The trace followed a part of the payment in: the same part of what was paid out.
    expect(BigInt(found.traced)).toBeLessThan(BigInt(found.amount));
    expect(next.route).toEqual({
      page: "atrace",
      chain: "ethereum",
      params: { chain: "ethereum", hash: out.tx, to: out.recipient, token: undefined, direction: "forward", share: (out.shown as { traced: string }).traced, run: true },
    });
    const back = parseRoute(href(next.route));
    expect(back).toMatchObject({ page: "atrace", chain: "ethereum", params: { hash: out.tx, to: out.recipient, share: (out.shown as { traced: string }).traced } });
    // The whole payment traced: no share, the whole payment out.
    const whole = swapRoute({ ...found, traced: found.amount }, out);
    expect(whole).toMatchObject({ page: "atrace", params: { share: undefined } });
  });

  it("carries on on Bitcoin with a share in sats, and on a token with its contract", () => {
    const btc: SwapOutView = {
      ...out,
      chain: "bitcoin",
      chain_name: "Bitcoin",
      recipient: "bc1qdxdmm5cv8pjs2rt8qh9v7arwu9etef466fss8p",
      tx: "3a2047bf1fc1acc46f080407d0006334ba893b84ee09c8f03dfd01c925822402",
      symbol: "BTC",
      recorded: "9990793",
      shown: { seen: "paid", asset: { symbol: "BTC", decimals: 8, contract: null }, amount: "9990793", traced: "2497698", time: 1_797_945_000, confirmed: false, names_deposit: true },
    };
    const [n] = swapNotes(fromBtc(withOut(btc)));
    expect(n!.outs[0]!.text).toContain("(not yet in a block when read). The paying transaction itself names this payment as the one it answers.");
    expect(n!.outs[0]!.next!.route).toEqual({ page: "trace", params: { txid: btc.tx, to: btc.recipient, direction: "forward", share: 2_497_698, run: true } });
    const usdt = { symbol: "USDT", decimals: 6, contract: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" };
    const tron = swapRoute(found, { ...btc, chain: "tron", shown: { ...btc.shown, asset: usdt } as SwapOutView["shown"] });
    expect(tron).toMatchObject({ page: "atrace", chain: "tron", params: { token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" } });
  });

  it("offers no trace where the chain does not show the payment, and says why", () => {
    const cases: [Partial<SwapOutView>, string, string][] = [
      [{ shown: { seen: "not_read", reason: "an Alchemy key is needed." } }, "open", "Ethereum was not read to confirm it: an Alchemy key is needed."],
      [{ shown: { seen: "differs", reason: "the transaction pays that address another amount." } }, "differs", "but Ethereum does not show that payment as recorded"],
      [{ chain: null, chain_name: "Zcash", shown: { seen: "not_read", reason: "" } }, "open", "This app does not read Zcash"],
      [{ tx: null, chain: null, chain_name: "THORChain" }, "open", "on its own ledger, which this app does not read"],
    ];
    for (const [o, state, says] of cases) {
      const [n] = swapNotes(fromBtc(withOut(o)));
      expect(n!.outs[0]!.state).toBe(state);
      expect(n!.outs[0]!.text).toContain(says);
      expect(n!.outs[0]!.next).toBeNull();
      expect(n!.short).not.toContain("shows that payment");
    }
    const [back] = swapNotes(fromBtc(withOut({ refund: true })));
    expect(back!.short).toContain("Its record says it gave it back on Ethereum");
  });

  it("says a missing or unread record plainly", () => {
    const [none] = swapNotes(fromBtc(withRecord({ status: "no_record" })));
    expect(none!.short).toContain("(labelled address). THORChain has no record of this payment, so where it went on is not known.");
    const [unread] = swapNotes(fromBtc(withRecord({ status: "not_read", reason: "the node did not answer." })));
    expect(unread!.short).toContain("Its record of this payment could not be read: the node did not answer.");
    const [open] = swapNotes(fromBtc(withRecord({ status: "recorded", memo: "", pending: true, outs: [] })));
    expect(open!.short).toContain("THORChain's record says the swap is not finished.");
  });

  it("is in the reports in the same words, and changes no end or amount", () => {
    const t = fromBtc(view);
    const [n] = swapNotes(t);
    const full = text(swapBlocks(t));
    expect(full).toContain("Swapped through THORChain: where its record says the payment went");
    expect(full).toContain(n!.short);
    expect(full).toContain(n!.outs[0]!.text);
    expect(text(traceBlocks(view) as ReturnType<typeof swapBlocks>)).toContain(n!.short);
    const short = JSON.stringify(shortReport(view));
    expect(short).toContain("Its record says it paid out 58.94 ETH on Ethereum");
    const bare = fromBtc({ ...view, swaps: undefined });
    expect(t.leads.map((l) => [l.title, l.amount])).toEqual(bare.leads.map((l) => [l.title, l.amount]));
    expect(text(swapBlocks(bare))).toBe("");
  });
});
