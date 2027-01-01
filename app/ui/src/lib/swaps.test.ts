import { describe, expect, it } from "vitest";
import type { AccountTraceView, SwapOutView, SwapView, TraceView } from "../api/types";
import resting from "../../fixtures/synthetic-btc_trace_near_intents.json";
import swap from "../../fixtures/synthetic-btc_trace_swap.json";
import near from "../../fixtures/synthetic-eth_trace_near_intents.json";
import { carryLine, carryOns, carryRunning } from "./carryOn";
import { wayOnFirst } from "./goesOn";
import { fromBtc, saysConfidence, toTrace } from "./model";
import { swapBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { href, parseRoute } from "./route";
import { nextSteps } from "./nextSteps";
import { leadCanBeAsked, storyAnswer, storyRoute } from "./story";
import { moneyAnswer } from "./storyMoney";
import { heldAfterSwap, swapAt, swapNotes, swapRoute } from "./swaps";

// The service's own output for a real payment of bitcoin into THORChain's vault that the network
// paid out as ether (crates/ct-service/src/swaps/tests.rs writes the file).
const view = swap as unknown as TraceView;
const found = view.swaps![0]!;
const out = (found.record as { outs: SwapOutView[] }).outs[0]!;
const withRecord = (record: SwapView["record"], more: Partial<SwapView> = {}): TraceView => ({ ...view, swaps: [{ ...found, ...more, record }] });
const withOut = (o: Partial<SwapOutView>): TraceView => withRecord({ status: "recorded", memo: "=:e:0x445e", pending: false, outs: [{ ...out, ...o }] });
const everything = (blocks: unknown) => JSON.stringify(blocks);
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
    expect(means).toContain('not among the facts "Check secondary source" checks');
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
    expect(full).toContain("Swapped through THORChain: where its own record says the payment went");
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

// The service's own output for two real payments into NEAR Intents (ADR-0125), written by
// crates/ct-service/src/swaps/intents/tests.rs.
describe("a payment into NEAR Intents (ADR-0125)", () => {
  const usdt = near as unknown as AccountTraceView;
  const paid = usdt.swaps![0]!;
  const paidOut = (paid.record as { outs: SwapOutView[] }).outs[0]!;
  const note = (record: Partial<Extract<SwapView["record"], { status: "recorded" }>>, o: Partial<SwapOutView> = {}) =>
    swapNotes(toTrace({ ...usdt, swaps: [{ ...paid, record: { ...(paid.record as Extract<SwapView["record"], { status: "recorded" }>), outs: [{ ...paidOut, ...o }], ...record } }] }))[0]!;
  const said = (record: SwapView["record"], more: Partial<SwapView> = {}) => swapNotes(toTrace({ ...usdt, swaps: [{ ...paid, ...more, record }] }))[0]!;

  it("says the ledger's statement, the payment the other chain shows, and that it is inferred", () => {
    const [n] = swapNotes(toTrace(usdt));
    expect(n!.short).toBe(
      "720.18 USDT went into NEAR Intents, a service that swaps coins across chains. NEAR's public ledger says it paid out 719.35 USDT on Tron to TPngVF5X…uEywt3, and Tron shows a payment that fits.",
    );
    expect(n!.basis).toBe("NEAR's public ledger");
    const [o] = n!.outs;
    expect(o!.text).toBe(
      "NEAR's public ledger says NEAR Intents paid out 719.35 USDT on Tron to TPngVF5X…uEywt3. Tron shows a payment that fits: 718.87 USDT from the service's wallet TX5XiRXd…kncpke to that address on 2026-12-16, 18 seconds later, 0.482371 USDT less than the record states. The record does not name the transaction: that it is this one is inferred from the wallet, the address, the coin, the amount and the time.",
    );
    expect(o!.inferred).toBe(true);
    expect(o!.next!.route).toMatchObject({ page: "atrace", chain: "tron", params: { to: "TPngVF5XQuUYRgKe2pSwK4mkvWAbuEywt3", token: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" } });
    const means = n!.means.join("\n");
    expect(means).toContain("HrcHv8Exhc6AkDpM67hFNJJFrjt37WmwYKTyiSUne5jz credited the payment");
    expect(means).toContain("is an inference");
    expect(means).not.toMatch(/network's|THORChain/);
  });

  it("never lets an unspent coin stand as money that stayed", () => {
    const [n] = swapNotes(fromBtc(resting as unknown as TraceView));
    expect(n!.short).toContain("NEAR's public ledger says it paid out 682.78 USDT on Tron to TTDhEs5E…YvRoxL, and Tron shows a payment that fits. The BTC paid in still lies at that address: the service has not used it yet.");
    expect(n!.means.join("\n")).toContain("where this coin goes later says nothing about this payment");
  });

  it("says in the answer, the advice and the end's meaning that the service holds the coin, not that the money is still there", () => {
    const rest = resting as unknown as TraceView;
    const t = fromBtc(rest);
    expect(storyAnswer(t).short).toBe("100.00% went into NEAR Intents, a swap service that paid out on Tron by its own record.");
    expect(moneyAnswer(t, storyAnswer(t), { past: null, own: false })!.headline).toBe("All of the 0.01399 BTC paid went into NEAR Intents, a swap service that paid out on Tron by its own record.");
    const steps = nextSteps(t, t.leads[0]!).steps.join("\n");
    expect(steps).toContain("freezing the coin here would not stop it. Follow the payment out with “Continue on Tron”.");
    expect(steps).toContain("Contact the support or compliance team of NEAR Intents and ask them to look at this payment");
    expect(steps).not.toContain("a freeze may still be possible");
    expect(storyRoute(t, 0)!.end.meaning).toContain("says nothing about where the money went");
    // One name for this end everywhere: bar, list, heading and report, and no "On-chain fact" beside the swap.
    const [bar] = storyAnswer(t).outcomes;
    expect(bar).toMatchObject({ group: "swapped", label: "Swapped through NEAR Intents, paid out on Tron" });
    expect(t.leads[0]).toMatchObject({ title: bar!.label, plain: bar!.label });
    expect(saysConfidence(t.leads[0]!)).toBe(false);
    expect(leadCanBeAsked(t, 0)).toBe(true);
    expect(wayOnFirst(t)).toBe(true);
    const printed = everything(traceBlocks(rest)) + everything(shortReport(rest));
    expect(printed).toContain(bar!.label);
    expect(printed).not.toMatch(/still held where it arrived|Funds at rest/i);
    // Where the ledger does not say the coin was credited, it is money at rest like any other.
    for (const record of [{ status: "no_record" }, { status: "not_read", reason: "it did not answer" }] as SwapView["record"][]) {
      const other = fromBtc({ ...rest, swaps: [{ ...rest.swaps![0]!, record }] });
      expect(heldAfterSwap(other, [0])).toBeNull();
      expect(storyAnswer(other).headline).toContain("is still held where it arrived");
      expect(nextSteps(other, other.leads[0]!).steps.join("\n")).toContain("a freeze may still be possible");
    }
  });

  it("says a payment the ledger names as shown, not as inferred", () => {
    const n = note({}, { chain: "bitcoin", chain_name: "Bitcoin", symbol: "BTC", recorded: "203367", decimals: 8, shown: { seen: "paid", asset: { symbol: "BTC", decimals: 8, contract: null }, amount: "202473", traced: "202473", time: null, confirmed: true, names_deposit: null } });
    expect(n.outs[0]!.text).toContain("Bitcoin shows that payment: 0.0020 BTC to that address, 0.00000894 BTC less than the record states.");
    expect(n.outs[0]!.inferred).toBe(false);
  });

  it("says what is not known where the ledger or the chain does not settle it", () => {
    const open = note({}, { tx: null, shown: { seen: "unclear", reason: "Tron shows more than one payment" } });
    expect(open.outs[0]).toMatchObject({ state: "open", next: null });
    expect(open.outs[0]!.text).toContain("Which payment there that was is not known: Tron shows more than one payment.");
    expect(open.short).not.toContain("shows a payment");
    expect(note({ outs: [], inside: ["d0b3a1f97d986501b08dcd254907e851266b84d594eaaedf520ce5f99327d3b3"] }).short).toContain("moved to another account inside the service (d0b3a1f9…27d3b3), and from there it is not followed");
    expect(note({ outs: [], pending: true }).short).toContain("NEAR's public ledger says the swap is not finished.");
    expect(note({}, { recipient: "", chain: null, chain_name: "Zcash", tx: null }).outs[0]!.text).toContain("to an address it writes in a form this app does not know. This app does not read Zcash.");
    expect(note({}, { decimals: null }).short).toContain("paid out 719348028 smallest units of USDT");
    expect(said({ status: "mixed", account: "a.near", tx: "t" }).short).toContain("an account that held other money too, so which payment out was for this one is not known");
    expect(said({ status: "no_record" }).short).toContain("does not show this payment credited");
    // The bridge serves others too: a coin it holds that the service was never credited with.
    expect(said({ status: "no_record" }, { unspent: true }).short).toMatch(/lies at an address of the Bitcoin bridge NEAR Intents uses.*does not show it credited to NEAR Intents, so where it went on is not known\.$/);
  });

  it("carries on by itself and says the link as inferred", () => {
    const t = toTrace(usdt);
    const [c] = carryOns(t);
    expect(c).toMatchObject({ by: "swap", chain: "tron", inferred: true, equiv: t.shareBase });
    expect(carryRunning(c!)).toBe("Carrying on on Tron: NEAR's public ledger states the payment out, and that chain shows one that fits…");
    expect(carryLine(t, c!, t)).toContain("100.00% of this went on to Tron through a swap (which payment there is this one's is inferred)");
  });

  it("prints the same words in a report", () => {
    const all = text(swapBlocks(toTrace(usdt)));
    expect(all).toContain("Swapped through NEAR Intents: where NEAR's public ledger says the payment went");
    expect(all).toContain("NEAR's public ledger says NEAR Intents paid out 719.35 USDT on Tron");
  });
});
