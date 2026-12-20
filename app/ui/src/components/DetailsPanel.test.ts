import { describe, expect, it } from "vitest";
import type { AccountTraceView } from "../api/types";
import synthetic from "../../fixtures/synthetic-eth_trace_forward.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import { nodeForLead } from "../lib/graph";
import { toTrace } from "../lib/model";
import { busyForm, nextTrace, tooBusyToFollow } from "./DetailsPanel";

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

describe("a trace on from a lead of several transfers (ADR-0088 part C)", () => {
  const sdny = () => toTrace(tronSdny as unknown as AccountTraceView);
  it("follows the largest, says 1 of N plainly, and offers every other one", () => {
    const t = sdny();
    const lead = t.leads[0]!;
    const next = nextTrace(t, nodeForLead(t, 0)!, lead)!;
    expect(next.label).toBe("Trace further back (1 of 7 transfers)");
    expect(next.caution).toMatch(/^Follows 1 of 7 transfers: 5,939,240\.\d\d USDT of the 8,963,326\.\d\d USDT here \(66\.\d+%\), the largest, in transaction bdf55993/);
    expect(next.caution).toContain("The other 6 are not in that trace");
    const routes = [next.route, ...(next.others ?? []).map((o) => o.route)];
    expect(routes).toHaveLength(7);
    let sum = 0n;
    const hashes = new Set<string>();
    for (const r of routes) {
      expect(r.page).toBe("atrace");
      if (r.page !== "atrace" || !r.params) throw new Error("no params");
      expect(r.params.to).toBe(lead.via);
      expect(r.params.direction).toBe("backward");
      hashes.add(r.params.hash);
      sum += BigInt(r.params.share ?? "0");
    }
    // Together they are the whole lead, each transaction once.
    expect(hashes.size).toBe(7);
    expect(sum).toBe(lead.amount);
    // The transfer the old button took alone is one of the others, said with its share.
    expect(next.others!.some((o) => /^Transaction 2ecf6cb0.*: 20,587\.\d\d USDT \(0\.2\d%\)$/.test(o.label))).toBe(true);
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
    expect(lead.title).toBe("Not followed: too busy to follow (more than 2000 movements of USDC)");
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
    expect(lead.title).toBe("Likely service (busy wallet)");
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
