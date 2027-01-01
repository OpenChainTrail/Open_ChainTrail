import { describe, expect, it } from "vitest";
import colonial from "../../fixtures/earlier/btc_trace_colonial.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { goOn, limitLeads } from "./goOn";
import { fromAccount, fromBtc, type Trace } from "./model";
import type { Route } from "./route";

const hopLimits = (trace: Trace, hops: number): Trace => ({
  ...trace,
  config: { ...trace.config, maxHops: hops },
  leads: trace.leads.map((lead) =>
    lead.kind.kind === "unexplored"
      ? { ...lead, kind: { kind: "unexplored", stop: { reason: "hop_limit" } } }
      : lead,
  ),
});

const btcRoute = (maxHops: number, maxTxs = 100): Route => ({
  page: "trace",
  params: {
    txid: "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
    vout: 0,
    direction: "forward",
    maxHops,
    maxTxs,
  },
});

const accountRoute = (maxHops: number, maxAddresses = 60): Route => ({
  page: "atrace",
  chain: "ethereum",
  params: {
    chain: "ethereum",
    hash: `0x${"ab".repeat(32)}`,
    to: "0x57efff6c3ef1891662c04adfd0fb92aeda736456",
    direction: "forward",
    maxHops,
    maxAddresses,
  },
});

describe("Follow further at the hop limit", () => {
  it("offers nothing at 100 steps when every real stop is hop_limit", () => {
    const trace = hopLimits(fromBtc(colonial as unknown as TraceView), 100);
    expect(goOn(trace, btcRoute(100, 100))).toBeNull();
  });

  it("still offers a budget-based read at 100 steps", () => {
    const trace = hopLimits(fromBtc(colonial as unknown as TraceView), 100);
    const budgetIndex = limitLeads(trace)[0]!;
    const budget: Trace = {
      ...trace,
      leads: trace.leads.map((lead, i) =>
        i === budgetIndex
          ? { ...lead, kind: { kind: "unexplored", stop: { reason: "budget" } } }
          : lead,
      ),
    };
    expect(goOn(budget, btcRoute(100, 150))?.label).toBe("Follow it further (up to 300 transactions)");
  });

  it("offers 100 steps from 99 steps stopped only at hop_limit", () => {
    const trace = hopLimits(fromBtc(colonial as unknown as TraceView), 99);
    expect(goOn(trace, btcRoute(99, 100))?.label).toBe("Follow it further (up to 100 steps)");
  });

  it("offers nothing at 100 steps on an Ethereum trace", () => {
    const trace = hopLimits(fromAccount(ethForward as unknown as AccountTraceView), 100);
    expect(goOn(trace, accountRoute(100, 60))).toBeNull();
  });
});
