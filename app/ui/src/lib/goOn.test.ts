import { describe, expect, it } from "vitest";
import allOutputs from "../../fixtures/btc_trace_alloutputs.json";
import colonial from "../../fixtures/earlier/btc_trace_colonial.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { stoppedAtSeed } from "../api/mock";
import { busyStoppedText } from "./busyStart";
import { goOn, historyToRead, limitLeads, readOn, readsOnFirst, tronReadOnWait } from "./goOn";
import { fromAccount, fromBtc } from "./model";
import { type Route, type TraceParams, href, parseRoute, usualTxs } from "./route";

const here = (maxHops?: number): Route => ({ page: "trace", params: { txid: "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264", vout: 0, direction: "forward", ...(maxHops ? { maxHops } : {}), run: true } });

describe("follow it further", () => {
  it("is offered where a real part stopped at the trace's own limit, with the limit it had and the one it gets", () => {
    const g = goOn(fromBtc(colonial as unknown as TraceView), here(3))!;
    expect(g.line).toBe("15.00% of the money was not followed further: the trace stopped after 3 steps.");
    expect(g.label).toBe("Follow it further (up to 12 steps)");
    // The same trace, asked again deeper, in a link that keeps it.
    const r = parseRoute(href(g.route));
    expect(r.page === "trace" && r.params).toMatchObject({ vout: 0, direction: "forward", maxHops: 12, run: true });
  });

  it("is not offered where the link already asked for that many steps: the demo's recorded trace answers with fewer", () => {
    const c = fromBtc(colonial as unknown as TraceView);
    expect(goOn(c, here(12))).toBeNull();
    expect(goOn(c, here())).toBeNull();
    expect(goOn(c, here(5))?.label).toBe("Follow it further (up to 12 steps)");
  });

  it("doubles the usual limit where the trace already ran at it", () => {
    const c = fromBtc(colonial as unknown as TraceView);
    const usual = goOn({ ...c, config: { ...c.config, maxHops: 12 } }, here(12))!;
    expect(usual.label).toBe("Follow it further (up to 24 steps)");
    expect(usual.route.page === "trace" && usual.route.params).toMatchObject({ maxHops: 24, maxTxs: 300 });
  });

  it("goes back at the limits of that direction, which are lower (ADR-0178)", () => {
    const c = fromBtc(colonial as unknown as TraceView);
    const params = { ...(here(3) as { params: TraceParams }).params, direction: "backward" as const };
    const back = goOn({ ...c, direction: "backward" }, { page: "trace", params })!;
    expect(back.label).toBe("Trace it further back (up to 8 steps)");
    expect(back.line).toMatch(/^15\.00% of the money was not traced further back: the trace stopped after /);
  });

  it("starts from what a trace of that many payments may read, not from one payment's (ADR-0178)", () => {
    const c = fromBtc(colonial as unknown as TraceView);
    const more = [1, 2, 3].map((n) => ({ txid: String(n).padStart(64, "0"), vout: 0 }));
    const link = here(12);
    const from4 = goOn({ ...c, config: { ...c.config, maxHops: 12 } }, { ...link, params: { ...(link as { params: TraceParams }).params, more } } as Route)!;
    expect(from4.route.page === "trace" && from4.route.params).toMatchObject({ maxHops: 24, maxTxs: 2 * usualTxs(4, "forward") });
  });

  it("is not offered for a small part, for a stop at a labelled address, nor on a page that is not a trace", () => {
    const t = fromBtc(allOutputs as unknown as TraceView);
    expect(limitLeads(t).length).toBeGreaterThan(0);
    expect(goOn(t, here(3))).toBeNull();
    const c = fromBtc(colonial as unknown as TraceView);
    for (const i of limitLeads(c)) expect(c.leads[i]!.stopLabel ?? null).toBeNull();
    expect(goOn(c, { page: "home" })).toBeNull();
    // At the most a trace takes there is nothing higher to offer.
    const most: Route = { page: "trace", params: { txid: "x", direction: "forward", maxHops: 100, maxTxs: 5_000 } };
    expect(goOn({ ...c, config: { ...c.config, maxHops: 100 } }, most)).toBeNull();
  });

  it("is offered at exactly a tenth of the traced amount, and not one unit under it", () => {
    const c = fromBtc(colonial as unknown as TraceView);
    const stopped = limitLeads(c).reduce((sum, i) => sum + c.leads[i]!.equiv, 0n);
    expect(goOn({ ...c, shareBase: stopped * 10n }, here(3))?.line).toContain("10.00% of the money was not followed further");
    expect(goOn({ ...c, shareBase: stopped * 10n + 1n }, here(3))).toBeNull();
  });
});

describe("the address paid is just past what a trace reads", () => {
  const view = ethForward as unknown as AccountTraceView;
  const at = (tokens: number, evidence = `address has 2002 transactions and ${tokens} token transfers (busy wallet)`): AccountTraceView =>
    ({
      ...view,
      report: stoppedAtSeed(view.report as unknown as Record<string, unknown>, view.report.leads[0] as unknown as Record<string, unknown>),
      busy_start: {
        address: view.report.seed_to!.value,
        tx_count: 2002,
        token_transfer_count: tokens,
        claim: { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: [evidence] },
      },
    }) as unknown as AccountTraceView;
  const page: Route = { page: "atrace", chain: "ethereum", params: { chain: "ethereum", hash: view.report.seed_tx, to: view.report.seed_to!.value, direction: "forward", run: true } };

  it("one press reads all of it, saying the wait and that the amounts are shares", () => {
    const t = fromAccount(at(2310));
    const r = readOn(t, page)!;
    expect(historyToRead(t)).toBe(3_000);
    expect(r.line).toContain("up to 3,000 movements instead of 2,000 can go past it, and takes longer");
    expect(r.line).toContain("not this payment followed coin by coin");
    expect(r.route.page === "atrace" && r.route.params?.maxHistory).toBe(3_000);
    expect(busyStoppedText(t, true)).toBe(
      "Where your 250,000 USDT went from there is not known: the address has more than the 2,000 movements this trace reads of one address.",
    );
  });

  it("is the page's main button only where the address is a little past the limit", () => {
    expect(readsOnFirst(fromAccount(at(2310)))).toBe(true);
    expect(readsOnFirst(fromAccount(at(3_600)))).toBe(true);
    expect(readsOnFirst(fromAccount(at(3_700)))).toBe(false);
    expect(readsOnFirst(fromAccount(at(250_000)))).toBe(false);
    expect(readsOnFirst(fromAccount({ ...at(2310), report: view.report }))).toBe(false);
  });

  it("says the wait on Tron, with and without its free keys, longer for a longer history", () => {
    expect(tronReadOnWait(2211)).toBe(
      "On Tron that takes 5 to 15 minutes, or 2 to 4 minutes with a free TronGrid key (Settings).",
    );
    expect(tronReadOnWait(10_000)).toContain("On Tron that takes 10 to 20 minutes, or 7 to 9 minutes with");
    // With both saved, the one time that applies.
    expect(tronReadOnWait(2211, true)).toBe("On Tron that takes 2 to 4 minutes.");
    const v = at(2310);
    const tron = fromAccount({ ...v, report: { ...v.report, chain: "tron" } } as unknown as AccountTraceView);
    expect(readOn(tron, page)!.line).toMatch(/can go past it\. On Tron that takes \d+ to \d+ minutes, or .* Past this address the amounts are shares/);
  });

  it("is not offered where it would not finish: far too many, or only an \"at least\"", () => {
    expect(readOn(fromAccount(at(250_000)), page)).toBeNull();
    expect(readOn(fromAccount(at(2310, "address has at least 2002 transactions and at least 2310 token transfers (busy wallet)")), page)).toBeNull();
    // Nor on a trace that went past the address paid.
    expect(readOn(fromAccount({ ...at(2310), report: view.report }), page)).toBeNull();
  });
});
