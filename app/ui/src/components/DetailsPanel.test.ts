import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import synthetic from "../../fixtures/synthetic-eth_trace_forward.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import exchange10 from "../../fixtures/earlier/eth_trace_exchange10.json";
import { nodeForLead } from "../lib/graph";
import { MAX_STARTS, isAtStart, toTrace } from "../lib/model";
import { href, parseRoute } from "../lib/route";
import several from "../../fixtures/synthetic-eth_trace_several.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import type { TraceView } from "../api/types";
import { BEHIND_SERVICE_TEXT, pastServiceNote } from "../lib/nextSteps";
import { pastServiceBlocks } from "../lib/report";
import colonial from "../../fixtures/btc_trace_colonial.json";
import { busyForm, hereWords, nextTrace, tooBusyToFollow } from "./DetailsPanel";

describe("what the money did at a point", () => {
  it("only reached an address the trace did not follow further", () => {
    const t = toTrace(colonial as unknown as TraceView);
    const words = t.leads.map((l) => [l.kind.kind, hereWords("forward", [l])]);
    expect(words).toContainEqual(["unexplored", "reached this address"]);
    for (const [kind, said] of words) expect(said).toBe(kind === "unexplored" ? "reached this address" : "ended here");
    expect(hereWords("backward", t.leads)).toBe("came from here");
  });
});

describe("continuing a trace from a node", () => {
  it("always carries the share this trace followed there, and offers nothing for none", () => {
    const t = toTrace(synthetic as unknown as AccountTraceView);
    const nodes = t.graph.nodes.filter((n) => n.address && n.kind !== "swap");
    const offered = nodes.map((n) => nextTrace(t, n, undefined)).filter((x) => x !== null);
    expect(offered.length).toBeGreaterThan(0);
    for (const n of offered) expect(n.route.page === "atrace" && BigInt(n.route.params?.share ?? "0") > 0n).toBe(true);
    // With nothing traced into any address, no continuation would follow the whole transfer.
    const empty = {
      ...t,
      flows: t.flows.map((f) => ({ ...f, amount: 0n })),
      graph: { ...t.graph, edges: t.graph.edges.map((e) => ({ ...e, amount: 0n })) },
    };
    for (const n of nodes) expect(nextTrace(empty, n, undefined)).toBeNull();
  });
});

describe("a trace on from a lead of several transfers (ADR-0095, ADR-0088 part C)", () => {
  const sdny = () => toTrace(tronSdny as unknown as AccountTraceView);
  it("follows all of them as one trace, each with its own share, and offers every one on its own", () => {
    const t = sdny();
    const lead = t.leads[0]!;
    const next = nextTrace(t, nodeForLead(t, 0)!, lead)!;
    expect(next.label).toBe("Trace further back (all 7 transfers)");
    expect(next.caution).toMatch(/^Follows all 7 transfers together: 8,963,326\.\d\d USDT\.$/);
    expect(next.all).toBe(7);
    const r = next.route;
    if (r.page !== "atrace" || !r.params) throw new Error("no params");
    // The largest transfer is the first start, the six others follow, each with its share.
    expect(r.params.hash.startsWith("bdf55993")).toBe(true);
    expect(r.params.direction).toBe("backward");
    expect(r.params.more).toHaveLength(6);
    const starts = [{ hash: r.params.hash, to: r.params.to, share: r.params.share }, ...r.params.more!];
    for (const x of starts) expect(x.to).toBe(lead.via);
    expect(new Set(starts.map((x) => x.hash)).size).toBe(7);
    // The parts' shares add up to the lead's amount: nothing more is traced, nothing less.
    expect(starts.reduce((sum, x) => sum + BigInt(x.share ?? "0"), 0n)).toBe(lead.amount);
    // Largest first, so the order (and the link) is the same every time.
    const shares = starts.map((x) => BigInt(x.share ?? "0"));
    expect([...shares].sort((a, b) => (b > a ? 1 : b < a ? -1 : 0))).toEqual(shares);
    // The link carries them and reads back the same.
    const back = parseRoute(href(r));
    expect(back.page === "atrace" && back.params?.more).toEqual(r.params.more);

    // Every single transfer stays on offer, the largest too, each a trace of one start.
    const single = (next.others ?? []).map((o) => o.route);
    expect(single).toHaveLength(7);
    let sum = 0n;
    for (const x of single) {
      if (x.page !== "atrace" || !x.params) throw new Error("no params");
      expect(x.params.more).toBeUndefined();
      sum += BigInt(x.params.share ?? "0");
    }
    expect(sum).toBe(lead.amount);
    expect(next.others!.some((o) => /^Transaction 2ecf6cb0.*: 20,587\.\d\d USDT \(0\.2\d%\)$/.test(o.label))).toBe(true);
  });

  it("keeps 1 of N where the transfers are more than a trace takes starts", () => {
    const t = sdny();
    const lead = t.leads[0]!;
    const one = t.flows.find((f) => f.from === lead.address && f.to === lead.via)!;
    // 201 transfers of one unit each to the same recipient, in 201 transactions.
    const many = Array.from({ length: MAX_STARTS + 1 }, (_, i) => ({ ...one, txid: i.toString(16).padStart(64, "0"), amount: 1n, equiv: 1n }));
    const big = { ...t, flows: [...t.flows.filter((f) => !(f.from === lead.address && f.to === lead.via)), ...many] };
    const next = nextTrace(big, nodeForLead(t, 0)!, lead)!;
    expect(next.label).toBe(`Trace further back (1 of ${MAX_STARTS + 1} transfers)`);
    expect(next.caution).toContain(`The other ${MAX_STARTS} are not in that trace`);
    expect(next.all).toBeUndefined();
    expect(next.route.page === "atrace" && next.route.params?.more).toBeUndefined();
    expect(next.others).toHaveLength(MAX_STARTS);
  });

  it("offers nothing on from money counted at another start", () => {
    const t = toTrace(several as unknown as AccountTraceView);
    const i = t.leads.findIndex(isAtStart);
    expect(i).toBeGreaterThanOrEqual(0);
    const node = nodeForLead(t, i)!;
    // Shown at the start it reached, which the trace follows from there.
    expect(node.seed).toBe(true);
    expect(nextTrace(t, node, t.leads[i])).toBeNull();
    expect(busyForm(t, node, t.leads[i])).toBeNull();
  });

  it("follows both transfers into an end of a trace from several starts", () => {
    const t = toTrace(several as unknown as AccountTraceView);
    const i = t.leads.findIndex((l) => l.kind.kind === "at_rest" && l.hops === 1);
    const next = nextTrace(t, nodeForLead(t, i)!, undefined)!;
    expect(next.label).toBe("Trace onward from here (all 2 transfers)");
    expect(next.caution).toBe("Follows all 2 transfers together: 34,000.00 USDT.");
    expect(next.route.page === "atrace" && next.route.params?.more).toHaveLength(1);
  });

  it("keeps the plain label where the lead is one transfer", () => {
    const forward = toTrace(synthetic as unknown as AccountTraceView);
    const j = forward.leads.findIndex((l) => l.kind.kind === "unexplored");
    const next = nextTrace(forward, nodeForLead(forward, j)!, forward.leads[j])!;
    expect(next.label).toBe("Trace onward from here");
    expect(next.others).toBeUndefined();
    expect(next.caution).toBeUndefined();
  });

  it("carries the trace's own history limit when it is not the default", () => {
    const view = structuredClone(tronSdny) as unknown as AccountTraceView;
    view.report.config.max_history = 5000;
    const t = toTrace(view);
    const r = nextTrace(t, nodeForLead(t, 0)!, t.leads[0])!.route;
    expect(r.page === "atrace" && r.params?.maxHistory).toBe(5000);
    const plain = sdny();
    const p = nextTrace(plain, nodeForLead(plain, 0)!, plain.leads[0])!.route;
    expect(p.page === "atrace" && p.params?.maxHistory).toBeUndefined();
  });
});

describe("no trace on where the history limit stops it at once (ADR-0088 part C)", () => {
  it("offers none at an address the trace stopped at for its history limit, and calls it too busy", () => {
    const view = structuredClone(synthetic) as unknown as AccountTraceView;
    const j = view.report.leads.findIndex((l) => l.kind.kind === "unexplored");
    const detail = "the address has more than 2000 movements of USDC; raise the history limit";
    view.report.leads[j]!.kind = { kind: "unexplored", stop: { reason: "error", detail } };
    view.report.leads[j]!.title = `Not followed: data error (${detail})`;
    const t = toTrace(view);
    const lead = t.leads[j]!;
    expect(lead.title).toBe("Not followed: too busy to follow (more than 2,000 movements of USDC)");
    expect(nextTrace(t, nodeForLead(t, j)!, lead)).toBeNull();
    expect(tooBusyToFollow(t, lead)).toMatch(/^Too busy to follow: this address has more than 2,000 movements of USDC, more than this trace reads \(its history limit, 2,000 movements per address\)\. A trace on from here would stop at once, so none is offered\./);
    // The form is still there, filled in and not run, to raise the limit first.
    const form = busyForm(t, nodeForLead(t, j)!, lead)!;
    expect(form.page === "atrace" && form.params?.run).toBeUndefined();
    expect(form.page === "atrace" && form.params?.hash).toBe(lead.txid);
  });

  it("offers none at a busy wallet the trace found by its history limit", () => {
    const view = structuredClone(tronSdny) as unknown as AccountTraceView;
    view.report.direction = "forward";
    view.report.config.direction = "forward";
    const l = view.report.leads[1]!;
    l.claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["the address has more than 2000 movements of USDT (busy wallet)"] };
    const t = toTrace(view);
    expect(tooBusyToFollow(t, t.leads[1])).toMatch(/^Too busy to follow/);
    expect(nextTrace(t, nodeForLead(t, 1)!, t.leads[1])).toBeNull();
    // A higher limit than the one it was found busy at: a trace on can work.
    view.report.config.max_history = 5000;
    const higher = toTrace(view);
    expect(tooBusyToFollow(higher, higher.leads[1])).toBeNull();
  });

  it("offers none at a busy wallet whose counts are past the limit, saying most likely", () => {
    const t = toTrace(exchange10 as unknown as AccountTraceView);
    const lead = t.leads[0]!;
    expect(lead.title).toBe("Busy wallet, owner unknown");
    expect(nextTrace(t, nodeForLead(t, 0)!, lead)).toBeNull();
    expect(tooBusyToFollow(t, lead)).toMatch(/^Most likely too busy to follow: the source counts at least 10,000 token transfers at this address/);
    // A deposit address there is no busy wallet: the trace on through it stays.
    expect(tooBusyToFollow(t, t.leads[1])).toBeNull();
  });

  it("keeps the trace on at a busy wallet whose counts are within the limit", () => {
    const t = toTrace(tronSdny as unknown as AccountTraceView);
    // The counts (1,874 transactions, 851 token transfers) are within the limit of 2,000.
    expect(tooBusyToFollow(t, t.leads[1])).toBeNull();
  });
});

describe("further back from a backward trace that stopped at a service (ADR-0077)", () => {
  it("offers “Trace further back anyway” at a likely service, with the pooled-funds warning, marked", () => {
    const t = toTrace(tronSdny as unknown as AccountTraceView);
    const ends = t.leads.map((l, i) => ({ l, i })).filter((x) => x.l.kind.kind === "endpoint" && /^Busy wallet/.test(x.l.title));
    expect(ends.length).toBe(5);
    // One of the five has more token transfers than the trace's history limit reads: there the
    // page says so and offers the form with the limit to raise, marked the same way.
    const busy = ends.filter((x) => tooBusyToFollow(t, x.l) !== null);
    expect(busy.length).toBe(1);
    expect(nextTrace(t, nodeForLead(t, busy[0]!.i)!, busy[0]!.l)).toBeNull();
    expect(href(busyForm(t, nodeForLead(t, busy[0]!.i)!, busy[0]!.l)!)).toContain("via=service");
    for (const { l, i } of ends.filter((x) => !busy.includes(x))) {
      const next = nextTrace(t, nodeForLead(t, i)!, l)!;
      expect(next).not.toBeNull();
      expect(next.label).toMatch(/^Trace further back anyway/);
      expect(next.caution).toMatch(/^Nobody knows who runs this wallet\. If a service does, it mixes many customers' money, and the app can only estimate which payments in were this money/);
      expect(next.caution).toContain("the wallet's own sources");
      const r = next.route;
      if (r.page !== "atrace" || !r.params) throw new Error("no params");
      expect(r.params.direction).toBe("backward");
      expect(r.params.through).toBe(true);
      expect(BigInt(r.params.share ?? "0")).toBeGreaterThan(0n);
      expect(href(r)).toContain("via=service");
      // The trace it starts is the transfer the service's wallet made on the way.
      expect(t.flows.some((f) => f.txid === r.params!.hash && f.from === l.address && f.to === r.params!.to)).toBe(true);
    }
  });

  it("Bitcoin too: the coin the service's wallet spent on the way, marked", () => {
    const t = toTrace(btcBackward as unknown as TraceView);
    const i = t.leads.findIndex((l) => l.kind.kind === "endpoint" && l.category !== "mixer");
    expect(i).toBeGreaterThan(-1);
    const next = nextTrace(t, nodeForLead(t, i)!, t.leads[i]!);
    expect(next?.label).toBe("Trace further back anyway");
    expect(next?.caution).toContain("A service mixes many customers' money");
    expect(next && href(next.route)).toMatch(/dir=backward.*via=service|via=service.*dir=backward/);
  });

  it("its result says first that what lies behind is the wallet's own sources", () => {
    const t = toTrace(tronSdny as unknown as AccountTraceView);
    expect(pastServiceNote(t, "service")).toEqual({ title: "Traced further back past a service.", text: BEHIND_SERVICE_TEXT });
    expect(BEHIND_SERVICE_TEXT).toContain("not where the traced money came from as separate coins");
    expect(pastServiceNote(t, "sweep")).toBeNull();
    expect(JSON.stringify(pastServiceBlocks(t, "service"))).toContain("Traced further back past a service.");
  });
});

