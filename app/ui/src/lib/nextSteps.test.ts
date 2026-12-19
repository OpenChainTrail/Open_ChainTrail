import { describe, expect, it } from "vitest";
import type { AccountTraceView, Claim, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcAll from "../../fixtures/btc_trace_alloutputs.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { type MLead, type Trace, fromAccount, fromBtc } from "./model";
import { formatUtc } from "./format";
import { serviceTransfers } from "./routeTable";
import { partialNotes } from "./export";
import { historyLimit, stopReasonText } from "./meaning";
import { backwardSummary, busyWalletNote, endingKind, lookPastResult, nextSteps, offersLookPast } from "./nextSteps";

const btc = (v: unknown) => fromBtc(v as TraceView);
const account = (v: unknown) => fromAccount(v as AccountTraceView);
const traces: [string, Trace][] = [
  ["Bitcoin forward", btc(btcForward)],
  ["Bitcoin backward", btc(btcBackward)],
  ["Bitcoin large", btc(btcLarge)],
  ["Ethereum bridges", account(ethBridge)],
  ["Ethereum exchange", account(ethExchange)],
  ["Ethereum backward (synthetic)", account(ethBackward)],
  ["Ethereum forward (synthetic)", account(ethForward)],
  ["Tron forward (synthetic)", account(tronForward)],
  ["Tron Hamas", account(tronHamas)],
  ["Tron SDNY", account(tronSdny)],
];

const lead = (base: MLead, over: Partial<MLead>): MLead => ({ ...base, ...over });

describe("what you can do now", () => {
  it.each(traces)("%s: every lead gets steps, and a label is never called proof-free", (_, t) => {
    for (const l of t.leads) {
      const n = nextSteps(t, l);
      expect(n.steps.length).toBeGreaterThan(0);
      for (const s of n.steps) expect(s).toMatch(/[.:]$|”\.$|\)$/);
      const all = n.steps.join(" ");
      // A name that comes from a label or a list is said to be one.
      if (l.claim.kind === "attribution" && l.kind.kind === "endpoint") expect(all).toMatch(/label|list|lead/);
      // A behaviour-found service is never named as a fact.
      if (l.claim.kind === "inference" && n.kind === "service_likely") expect(all).toMatch(/looks like|no label/);
      // Never "proves", "is the thief", "confirmed".
      expect(all).not.toMatch(/\bproves?\b|confirmed|is the thief/i);
      if (n.kind !== "origin" && n.kind !== "limit") expect(n.give.some((d) => d.label === "Amount")).toBe(true);
    }
  });

  it("Bitcoin backward: the service is given its payout, never the coin's own transaction (review rerun M1)", () => {
    const t = btc(btcBackward);
    const l = t.leads[0]!;
    const n = nextSteps(t, l);
    const tx = n.give.find((d) => d.label.startsWith("Transaction"));
    expect(tx?.label).toBe("Transaction out of this address");
    // The withdrawal from the exchange address toward the seed, as the route shows it.
    const out = serviceTransfers(t, 0);
    expect(out.length).toBeGreaterThan(0);
    for (const r of out) expect(r.from.address).toBe(l.address);
    expect(tx?.value).toBe(out.map((r) => r.txid).join(", "));
    // The lead's own id names the coin: the transfer that funded the exchange wallet.
    expect(tx?.value).not.toContain(l.txid!);
    expect(n.give.find((d) => d.label === "Time")?.value).toBe(formatUtc(out[0]!.time!));
  });

  it("forward: the service is given each transfer into its address, never one leaving it", () => {
    for (const t of [btc(btcForward), btc(btcLarge), account(ethExchange), account(tronHamas)]) {
      t.leads.forEach((l, i) => {
        const tx = nextSteps(t, l).give.find((d) => d.label.startsWith("Transaction"));
        if (!tx || !l.address) return;
        const rows = serviceTransfers(t, i);
        if (rows.length === 0) return;
        expect(tx.label).toMatch(/into this address/);
        for (const r of rows) expect(r.to.address === l.address || !rows.some((x) => x.to.address === l.address)).toBe(true);
      });
    }
  });

  it("an exchange named by a label: contact it, report to the police, the label is a lead", () => {
    const t = account(tronForward);
    const l = t.leads.find((x) => x.category === "exchange" && x.claim.kind === "attribution" && x.kind.kind === "endpoint");
    expect(l).toBeDefined();
    const n = nextSteps(t, l!);
    expect(n.kind).toBe("exchange_named");
    expect(n.steps[0]).toContain("compliance");
    expect(n.steps.join(" ")).toContain("police");
    expect(n.steps.join(" ")).toContain("not proof");
    expect(n.give.map((d) => d.label)).toEqual(expect.arrayContaining(["Address", "Amount"]));
    expect(n.lookPast).toBe(false);
  });

  it("each kind of end has its words", () => {
    const t = account(ethExchange);
    const base = t.leads[0]!;
    const inf: Claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: [] };
    const busy = lead(base, { kind: { kind: "endpoint" }, category: null, claim: inf });
    expect(endingKind(busy)).toBe("service_likely");
    expect(busyWalletNote(busy)).toContain("busy collection wallet");
    // Ethereum and Tron: a busy wallet's history is past what a short trace reads, so the look
    // past is not offered there (ADR-0066); a Bitcoin coin is followed by its own spend.
    expect(offersLookPast(t, busy)).toBe(false);
    expect(nextSteps(t, busy).steps.join(" ")).not.toContain("one step past the sweep");
    const b = btc(btcForward);
    expect(offersLookPast(b, lead(b.leads[0]!, { kind: { kind: "endpoint" }, category: null, claim: inf }))).toBe(true);
    const deposit = lead(busy, { claim: { kind: "inference", heuristic: "account.deposit_address", confidence: "medium", evidence: [] } });
    expect(busyWalletNote(deposit)).toBeNull();
    expect(nextSteps(t, deposit).steps.join(" ")).toContain("one step past the sweep");
    expect(endingKind(lead(base, { kind: { kind: "endpoint" }, category: "mixer" }))).toBe("mixer");
    expect(endingKind(lead(base, { kind: { kind: "endpoint" }, category: "bridge" }))).toBe("bridge");
    expect(endingKind(lead(base, { kind: { kind: "endpoint" }, category: "sanctioned" }))).toBe("flagged");
    const rest = nextSteps(t, lead(base, { kind: { kind: "at_rest" } }));
    expect(rest.kind).toBe("at_rest");
    expect(rest.steps.join(" ")).toContain("For a freeze request");
    const limit = nextSteps(t, lead(base, { kind: { kind: "unexplored", stop: { reason: "hop_limit" } } }));
    expect(limit.kind).toBe("limit");
    expect(limit.steps[0]).toContain("limit");
    expect(limit.give).toEqual([]);
    expect(endingKind(lead(base, { kind: { kind: "unexplored", stop: { reason: "stopped" } } }))).toBe("stopped");
    expect(endingKind(lead(base, { kind: { kind: "burned" } }))).toBe("origin");
    // A mixer never offers the look past, nor does a backward trace.
    expect(offersLookPast(t, deposit)).toBe(true);
    expect(offersLookPast(t, lead(deposit, { category: "mixer" }))).toBe(false);
    expect(offersLookPast({ ...t, direction: "backward" }, deposit)).toBe(false);
  });

  it("a wallet with more movements than the trace reads is a limit, never a data error to retry (review 5)", () => {
    const t = account(ethExchange);
    const stop = { reason: "error" as const, detail: "the address has more than 2000 movements of USDT; raise the history limit" };
    const l = lead(t.leads[0]!, { kind: { kind: "unexplored", stop } });
    expect(historyLimit(stop)).toEqual({ limit: 2000, symbol: "USDT" });
    expect(historyLimit({ reason: "error", detail: "could not read the history: timeout" })).toBeNull();
    expect(stopReasonText(stop)).toContain("too busy to follow");
    expect(stopReasonText(stop)).not.toContain("data error");
    const n = nextSteps(t, l);
    expect(n.kind).toBe("stopped");
    expect(n.steps.join(" ")).toContain("gives the same result");
    expect(n.steps.join(" ")).toContain("behaves like a service");
    // The short look past that took no step says why, and never "no labelled exchange was reached".
    const r = lookPastResult({ ...t, leads: [l] });
    expect(r.reached).toBe(false);
    expect(r.text).toContain("too busy");
    expect(r.text).not.toContain("retry");
    const notes = partialNotes({ ...t.source.view, report: { ...(t.source.view as AccountTraceView).report, leads: (t.source.view as AccountTraceView).report.leads.map((x, i) => (i === 0 ? { ...x, kind: { kind: "unexplored", stop } } : x)) } } as AccountTraceView);
    expect(notes.join(" ")).toContain("more movements than this trace reads");
    expect(notes.join(" ")).not.toContain("data errors");
  });

  it("an exchange found by behaviour is named as likely, with its confidence", () => {
    const t = account(ethForward);
    const l = t.leads.find((x) => x.category === "exchange" && x.claim.kind === "inference")!;
    const n = nextSteps(t, l);
    expect(n.kind).toBe("exchange_likely");
    expect(n.steps[0]).toContain("likely Example Exchange's deposit address");
    expect(n.steps[0]).toContain("inferred");
    expect(n.lookPast).toBe(false);
    const sweep = btc(btcAll).leads.find((x) => x.claim.kind === "inference" && x.claim.heuristic === "service.tx_shape")!;
    expect(nextSteps(btc(btcAll), sweep).lookPast).toBe(true);
    const contract = t.leads.find((x) => x.title.startsWith("Sent to a contract"))!;
    expect(nextSteps(t, contract).kind).toBe("contract");
    expect(nextSteps(t, contract).lookPast).toBe(false);
  });

  it("allocated amounts say so in what to give", () => {
    const t = account(tronHamas);
    for (const l of t.leads) {
      const amount = nextSteps(t, l).give.find((d) => d.label === "Amount");
      if (amount && l.mixed_in) expect(amount.value).toContain("allocation");
    }
  });
});

describe("look one step past the sweep", () => {
  it("names labelled exchanges reached, as a lead", () => {
    const t = account(tronForward);
    const r = lookPastResult(t);
    expect(r.reached).toBe(true);
    expect(r.text).toContain("labelled");
    expect(r.text).toContain("not proof");
  });
  it("says so when none was reached", () => {
    const t = btc(btcBackward);
    const r = lookPastResult({ ...t, leads: t.leads.filter((l) => l.category !== "exchange") });
    expect(r.reached).toBe(false);
    expect(r.text).toContain("no labelled exchange");
  });
});

describe("backward summary", () => {
  it("SDNY: names the pass-through and the main funder behind it", () => {
    const t = account(tronSdny);
    const s = backwardSummary(t)!;
    expect(s).not.toBeNull();
    const through = s.through.map((c) => c.address);
    expect(through).toContain("TWzSiPtNaievW4n7ibFNkVK2ZSPkKBqchq");
    // The pass-through that paid the seed: everything came through it.
    expect(s.through[0]!.address).toBe("TGkNWvrCCU8TY1eDQNaLPSxkiHz4pLaUui");
    const tw = s.through.find((c) => c.address === "TWzSiPtNaievW4n7ibFNkVK2ZSPkKBqchq")!;
    // 9M of the 12.5M came through it.
    expect(tw.equiv * 100n).toBeGreaterThanOrEqual(t.seedAmount * 70n);
    expect(s.text).toContain("passed through");
    expect(s.sources.length).toBeGreaterThan(0);
    for (const c of [...s.sources, ...s.through]) expect(c.equiv).toBeLessThanOrEqual(t.seedAmount);
  });
  it.each(traces)("%s: only for backward traces, largest first", (_, t) => {
    const s = backwardSummary(t);
    if (t.direction === "forward") expect(s).toBeNull();
    if (!s) return;
    for (const xs of [s.sources, s.through]) for (let k = 1; k < xs.length; k++) expect(xs[k - 1]!.equiv >= xs[k]!.equiv).toBe(true);
  });
});
