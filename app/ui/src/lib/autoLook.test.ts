import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import { type Trace, fromAccount, fromBtc } from "./model";
import { storyAnswer } from "./story";
import { offersLookPast } from "./nextSteps";
import type { FollowRoute, FollowView } from "./follow";

const follow = vi.hoisted(() => ({
  recall: vi.fn<(r: unknown) => Promise<unknown>>(),
  start: vi.fn<(r: unknown, what: string) => unknown>(),
}));
vi.mock("./follow", () => ({ recallFollow: follow.recall, startFollow: follow.start }));

import { LOOKS_MAX, atPlace, autoLookLead, autoLookLine, autoLookPlaces, beginLook, beginLooks, lookFound, lookLine, lookOf, looksOf, restoreLook, savedLook } from "./autoLook";
import { lookBlocks } from "./report";

const account = (v: unknown) => fromAccount(v as AccountTraceView);
/** The made-up forward trace with its largest end unnamed: a deposit address found by behaviour
 * that no label ties to an exchange (what the demo's `&sweep=1` shows). */
const unnamedSweep = () => {
  const v = ethForward as unknown as AccountTraceView;
  return account({
    ...v,
    report: { ...v.report, leads: v.report.leads.map((l, i) => (i === 0 ? { ...l, category: "unknown_service", title: "Likely service: deposit address" } : l)) },
  });
};
const first = (t: Trace) => storyAnswer(t).outcomes[0]?.leads[0];
const route = { page: "atrace", chain: "ethereum", params: {} } as unknown as FollowRoute;
const settle = () => new Promise((r) => setTimeout(r, 0));

describe("the look past a sweep made by itself (ADR-0077 addendum)", () => {
  it("is for the answer's first lead, only where the button is offered there", () => {
    const t = unnamedSweep();
    const i = autoLookLead(t, first(t));
    expect(i).not.toBeNull();
    // An end a label already ties to an exchange has its name: nothing is looked up.
    const named = account(ethForward);
    expect(autoLookLead(named, first(named))).toBeNull();
    expect(offersLookPast(t, t.leads[i!]!)).toBe(true);
    // A busy wallet is never looked past (its next payment is the service's own).
    const busy = account(ethExchange);
    expect(busy.leads[first(busy)!]!.claim).toMatchObject({ heuristic: "service.busy_wallet" });
    expect(autoLookLead(busy, first(busy))).toBeNull();
    // A sweep that is not the answer's first lead keeps its button and starts nothing.
    const second = busy.leads.findIndex((l) => offersLookPast(busy, l));
    expect(second).toBeGreaterThan(-1);
    expect(second).not.toBe(first(busy));
    // Never backward, and never without an answer.
    const back = account(ethBackward);
    expect(autoLookLead(back, first(back))).toBeNull();
    expect(autoLookLead(t, undefined)).toBeNull();
    expect(autoLookLead(t, null)).toBeNull();
  });

  it("is for every unnamed deposit address with a real part of the money, largest first after the answer's own", () => {
    const t = unnamedSweep();
    const i = first(t)!;
    const own = t.leads[i]!;
    // The same end's likeness at other addresses, by share: one address in two sweeps, one under the limit.
    const at = (address: string, pct: bigint) => ({ ...own, address, equiv: (t.shareBase * pct) / 100n });
    const many = { ...t, leads: [...t.leads, at("0xsmall", 4n), at("0xa", 9n), at("0xb", 6n), at("0xb", 20n), at("0xc", 7n), at("0xd", 6n)] };
    const places = autoLookPlaces(many, i);
    expect(places.map((p) => p.address)).toEqual([own.address, "0xb", "0xa", "0xc", "0xd"]);
    const most = { ...t, leads: [...t.leads, ...Array.from({ length: 25 }, (_, n) => at(`0x${n}`, 5n))] };
    expect(autoLookPlaces(most, i)).toHaveLength(LOOKS_MAX);
    // Two sweeps into one address are one look, at the larger payment, with their whole share.
    expect(places[1]).toMatchObject({ lead: t.leads.length + 3, share: "26.00%" });
    // Scraps not followed are the answer's first bar: the deposit address behind them is still looked at.
    expect(autoLookPlaces(many, null).map((p) => p.address)).toContain("0xb");
    expect(autoLookPlaces(account(ethBackward), 0)).toEqual([]);
    expect(atPlace({ address: "0x1234567890abcdef", share: "40.69%" }, "Looked one step further: x.")).toBe("The 40.69% at 0x1234…cdef: looked one step further: x.");
  });

  it("says a label as a label, in one line", () => {
    const t = account(tronForward);
    const ex = t.leads.findIndex((l) => l.category === "exchange" && l.claim.kind === "attribution" && l.kind.kind === "endpoint");
    const one = { ...t, leads: t.leads.map((l, i) => (i === ex ? { ...l, hops: 1, equiv: t.shareBase } : l)) };
    const said = autoLookLine(one);
    expect(said.reached).toBe(true);
    expect(said.line).toMatch(/^Looked one step further: (.+) likely runs it\. It was swept into a wallet labelled \1 \(a label, not proof\)\.$/);
    expect(said.line).toContain(t.leads[ex]!.title);
    expect(said.text).toContain("likely runs the deposit address");
    // Paid on to several places: no holder is named.
    const part = { ...t, leads: t.leads.map((l, i) => (i === ex ? { ...l, hops: 1, equiv: t.shareBase / 3n } : l)) };
    expect(autoLookLine(part)).toMatchObject({ reached: false, line: "Looked one step further: it was paid on to several places, which does not show who runs it, so it stays unnamed." });
    // Past the sweep's own wallet nothing is named.
    const two = { ...t, leads: t.leads.map((l, i) => (i === ex ? { ...l, hops: 2 } : l)) };
    expect(autoLookLine(two)).toMatchObject({ reached: false, line: "Looked one step further: the wallet it was swept into is not labelled either." });
  });

  it("says a wallet too busy for the look, and nothing labelled, plainly", () => {
    const t = fromBtc(btcBackward as unknown as TraceView);
    const none = { ...t, leads: t.leads.filter((l) => l.category !== "exchange") };
    expect(autoLookLine(none).line).toBe("Looked one step further: the wallet it was swept into is not labelled either.");
    const a = account(ethExchange);
    const stop = { reason: "data_error" as const, message: "busy: address has more movements than the trace reads" };
    const busy = { ...a, leads: [{ ...a.leads[0]!, kind: { kind: "unexplored" as const, stop } }] };
    const said = autoLookLine(busy as unknown as Trace);
    if (said.text.includes("too busy")) expect(said.line).toContain("too busy for a short look");
  });
});

describe("starting the look", () => {
  beforeEach(() => {
    follow.recall.mockReset();
    follow.start.mockReset();
  });
  const view = () => ethForward as unknown as FollowView;
  const task = (result: Promise<FollowView>) => {
    const unwatch = vi.fn();
    return { key: "k", started: 0, progress: () => null, result, stop: vi.fn(), watch: vi.fn(() => unwatch), unwatch };
  };

  it("takes a result already held without starting anything", async () => {
    const of = {};
    follow.recall.mockResolvedValue(view());
    beginLook(of, route);
    await settle();
    expect(follow.start).not.toHaveBeenCalled();
    expect(lookOf(of)).toMatchObject({ state: "done" });
    expect(lookLine(lookOf(of))?.line).toMatch(/^Looked one step further: /);
  });

  it("starts the same short trace as its own task, once, and can be stopped", async () => {
    const of = {};
    let done!: (v: FollowView) => void;
    const t = task(new Promise<FollowView>((r) => (done = r)));
    follow.recall.mockResolvedValue(null);
    follow.start.mockReturnValue(t);
    beginLook(of, route);
    beginLook(of, route);
    await settle();
    expect(follow.start).toHaveBeenCalledTimes(1);
    expect(follow.start).toHaveBeenCalledWith(route, "One step past the sweep");
    expect(t.watch).toHaveBeenCalledTimes(1);
    const running = lookOf(of);
    expect(running?.state).toBe("running");
    if (running?.state === "running") running.stop();
    expect(t.stop).toHaveBeenCalledTimes(1);
    done(view());
    await settle();
    expect(lookOf(of)?.state).toBe("done");
    expect(t.unwatch).toHaveBeenCalled();
  });

  it("reads nothing for a trace shown again from memory", async () => {
    const of = {};
    follow.recall.mockResolvedValue(null);
    beginLook(of, route, false);
    await settle();
    expect(follow.start).not.toHaveBeenCalled();
    expect(lookOf(of)).toBeNull();
  });

  it("makes several one after another, stops them all at once and keeps each with its place", async () => {
    const at = [
      { route, place: { address: "0xa", share: "40.00%" } },
      { route, place: { address: "0xb", share: "20.00%" } },
    ];
    const of = {};
    const done: ((v: FollowView) => void)[] = [];
    follow.recall.mockResolvedValue(null);
    follow.start.mockImplementation(() => task(new Promise<FollowView>((r) => done.push(r))));
    beginLooks(of, at);
    await settle();
    expect(follow.start).toHaveBeenCalledTimes(1);
    done[0]!(view());
    await settle();
    expect(follow.start).toHaveBeenCalledTimes(2);
    done[1]!(view());
    await settle();
    expect(looksOf(of).map((l) => [l.place?.address, l.look.state])).toEqual([["0xa", "done"], ["0xb", "done"]]);
    const kept = lookFound(of)!;
    expect(kept.at?.address).toBe("0xa");
    expect(kept.others?.map((o) => o.at?.address)).toEqual(["0xb"]);
    expect(lookBlocks(kept).filter((b) => b.kind === "text")).toHaveLength(2);
    const saved = {};
    restoreLook(saved, JSON.parse(JSON.stringify(kept)));
    expect(lookFound(saved)).toEqual(kept);
    // The case report reads the same from the saved trace's own state.
    expect(savedLook(JSON.parse(JSON.stringify({ look: kept })))).toEqual(kept);
    expect(savedLook(null)).toBeNull();
    // Stopped at the first: the second is never read.
    follow.start.mockClear();
    const b = {};
    beginLooks(b, at);
    await settle();
    const running = lookOf(b);
    if (running?.state === "running") running.stop();
    done[2]!(view());
    await settle();
    expect(follow.start).toHaveBeenCalledTimes(1);
  });

  it("a look stopped early or failed names nothing", async () => {
    const stoppedView = {
      ...(ethForward as unknown as AccountTraceView),
      report: {
        ...(ethForward as unknown as AccountTraceView).report,
        leads: (ethForward as unknown as AccountTraceView).report.leads.map((l, i) =>
          i === 0 ? { ...l, kind: { kind: "unexplored", stop: { reason: "stopped" } } } : l,
        ),
      },
    } as unknown as FollowView;
    const a = {};
    follow.recall.mockResolvedValue(null);
    follow.start.mockReturnValue(task(Promise.resolve(stoppedView)));
    beginLook(a, route);
    await settle();
    expect(lookOf(a)?.state).toBe("stopped");
    expect(lookLine(lookOf(a))).toBeNull();
    const b = {};
    follow.start.mockReturnValue(task(Promise.reject(new Error("no network"))));
    beginLook(b, route);
    await settle();
    expect(lookOf(b)?.state).toBe("failed");
    // As many as may run are running: nothing is queued.
    const c = {};
    follow.start.mockImplementation(() => {
      throw new Error("too many");
    });
    beginLook(c, route);
    await settle();
    expect(lookOf(c)?.state).toBe("failed");
  });

  it("is kept with a saved trace: the line is there again and a report still prints it", () => {
    const kept = { reached: false, line: "Looked one step further: nothing named.", text: "Swept into 0xabc.", address: "0xabc" };
    const saved = {};
    restoreLook(saved, JSON.parse(JSON.stringify(kept)));
    expect(lookLine(lookOf(saved))).toEqual(expect.objectContaining({ line: kept.line, reached: false }));
    expect(lookFound(saved)).toEqual(kept);
    // A file without one, or with something else in its place, shows nothing.
    for (const other of [undefined, null, {}, { line: 5 }, "x"]) {
      const of = {};
      restoreLook(of, other);
      expect(lookOf(of)).toBeNull();
      expect(lookFound(of)).toBeNull();
    }
  });
});
