import { describe, expect, it } from "vitest";
import type { AccountTraceView, Claim, TraceView } from "../api/types";
import btcForward from "../../fixtures/btc_trace_forward.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import btcAll from "../../fixtures/btc_trace_alloutputs.json";
import btcChain from "../../fixtures/btc_trace_chain.json";
import btcLarge from "../../fixtures/btc_trace_large.json";
import ethBridge from "../../fixtures/eth_trace_bridge.json";
import ethExchange from "../../fixtures/earlier/eth_trace_exchange10.json";
import ethBackward from "../../fixtures/synthetic-eth_trace_backward.json";
import ethForward from "../../fixtures/synthetic-eth_trace_forward.json";
import tronForward from "../../fixtures/synthetic-tron_trace_forward.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import tronSdny from "../../fixtures/tron_trace_sdny.json";
import { type MLead, type Trace, fromAccount, fromBtc } from "./model";
import { formatUtc } from "./format";
import { paidFrom, serviceTransfers } from "./routeTable";
import { limitNotes, partialNotes } from "./export";
import { historyLimit, stopReasonText } from "./meaning";
import {
  THROUGH_SERVICE_TEXT,
  backwardSummary,
  busyWalletNote,
  endingKind,
  SWEEP_HOLDER_PERCENT,
  lookPastResult,
  lookups,
  nameOffer,
  nextSteps,
  offersLookPast,
  pastServiceNote,
  pastServiceOf,
  startAddress,
  stoppedAtSweep,
  suggestName,
  sweepGap,
} from "./nextSteps";
import { duration } from "./routeTable";
import { pastServiceBlocks, traceBlocks } from "./report";
import { shortReport } from "./reportShort";
import { summaryBlocks } from "./workbook";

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
      if (l.claim.kind === "inference" && n.kind === "service_likely") expect(all).toMatch(/looks like|no label|nothing shows whose it is/);
      // Never "proves", "is the thief", "confirmed".
      expect(all).not.toMatch(/\bproves?\b|confirmed|is the thief/i);
      if (n.kind !== "origin" && n.kind !== "limit") expect(n.give.some((d) => d.label === "Amount")).toBe(true);
    }
  });

  it("Bitcoin backward: the service is given its payout, never the coin's own transaction", () => {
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

  it("an exchange named by a label: contact it, report the theft, the label is a lead", () => {
    const t = account(tronForward);
    const l = t.leads.find((x) => x.category === "exchange" && x.claim.kind === "attribution" && x.kind.kind === "endpoint");
    expect(l).toBeDefined();
    const n = nextSteps(t, l!);
    expect(n.kind).toBe("exchange_named");
    expect(n.steps[0]).toContain("compliance");
    expect(n.steps.join(" ")).toContain("report the theft");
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
    expect(busyWalletNote(busy)).toContain("is a busy wallet");
    // Ethereum and Tron: a busy wallet's history is past what a short trace reads, so the look
    // past is not offered there (ADR-0066); a Bitcoin coin is followed by its own spend.
    expect(offersLookPast(t, busy)).toBe(false);
    expect(nextSteps(t, busy).steps.join(" ")).not.toContain("one step past the sweep");
    // Nor on Bitcoin (ADR-0077): a hot wallet's next payment is the service's own, never a sweep
    // of this deposit (it was once reported as reaching Bittrex).
    const b = btc(btcForward);
    const btcBusy: Claim = { kind: "inference", heuristic: "service.busy_address", confidence: "high", evidence: [] };
    expect(offersLookPast(b, lead(b.leads[0]!, { kind: { kind: "endpoint" }, category: null, claim: btcBusy }))).toBe(false);
    const btcDeposit: Claim = { kind: "inference", heuristic: "service.deposit_address", confidence: "medium", evidence: [] };
    expect(offersLookPast(b, lead(b.leads[0]!, { kind: { kind: "endpoint" }, category: null, claim: btcDeposit }))).toBe(true);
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

  it("a wallet with more movements than the trace reads is a limit, never a data error to retry", () => {
    const t = account(ethExchange);
    const stop = { reason: "error" as const, detail: "the address has more than 2000 movements of USDT; raise the history limit" };
    const l = lead(t.leads[0]!, { kind: { kind: "unexplored", stop } });
    expect(historyLimit(stop)).toEqual({ limit: 2000, symbol: "USDT" });
    expect(historyLimit({ reason: "error", detail: "could not read the history: timeout" })).toBeNull();
    expect(stopReasonText(stop)).toContain("too busy to follow");
    expect(stopReasonText(stop)).not.toContain("data error");
    const n = nextSteps(t, l);
    expect(n.kind).toBe("stopped");
    expect(n.steps.join(" ")).not.toMatch(/again|retry/);
    expect(n.steps.join(" ")).toContain("as busy as a service's wallet");
    expect(n.steps.join(" ")).toContain("If it is a service's");
    // The short look past that took no step says why, and never "no labelled exchange was reached".
    const r = lookPastResult({ ...t, leads: [l] });
    expect(r.reached).toBe(false);
    expect(r.text).toContain("too busy");
    expect(r.text).not.toContain("retry");
    const busyView = { ...t.source.view, report: { ...(t.source.view as AccountTraceView).report, leads: (t.source.view as AccountTraceView).report.leads.map((x, i) => (i === 0 ? { ...x, kind: { kind: "unexplored", stop } } : x)) } } as AccountTraceView;
    // Not a partial result, so it is kept and reopened as any other: tracing again would give the same.
    expect(partialNotes(busyView)).toEqual([]);
    expect(limitNotes(busyView).join(" ")).toContain("more movements than this trace reads");
    expect(limitNotes(busyView).join(" ")).not.toMatch(/INCOMPLETE|PARTIAL|data error/);
  });

  it("an end no label names offers an explorer's page and a label from your own withdrawal (ADR-0086)", () => {
    const t = account(ethExchange);
    const base = t.leads[0]!;
    const inf: Claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: [] };
    const busy = lead(base, { kind: { kind: "endpoint" }, category: null, claim: inf });
    const n = nextSteps(t, busy);
    expect(n.lookups.map((k) => k.kind)).toEqual(["explorer", "withdrawal"]);
    const ex = n.lookups[0]!;
    expect(ex.kind === "explorer" && ex.link.url).toBe(`https://etherscan.io/address/${busy.address}`);
    expect(ex.text).toContain("a lead and not proof");
    expect(ex.text).toMatch(/[Oo]pening the link tells Etherscan this address/);
    const w = n.lookups[1]!;
    expect(w.kind === "withdrawal" && w.chain).toBe("ethereum");
    expect(w.text).toContain("as your statement");
    // A wallet with more movements than the trace reads is the same kind of unnamed end.
    const stop = { reason: "error" as const, detail: "the address has more than 2000 movements of USDT; raise the history limit" };
    expect(nextSteps(t, lead(base, { kind: { kind: "unexplored", stop } })).lookups).toHaveLength(2);
    // Backward: the explorer only; a withdrawal label names where funds went, not where they came from.
    expect(lookups({ ...t, direction: "backward" }, busy, "service_likely").map((k) => k.kind)).toEqual(["explorer"]);
    // A likely exchange keeps its inferred name in the question.
    const likely = lookups(t, lead(busy, { title: "Likely Binance (deposit address)" }), "exchange_likely");
    expect(likely.find((k) => k.kind === "withdrawal")?.text).toMatch(/^Have an account at Binance\?/);
  });

  it("the answer's own unnamed end gets the withdrawal offer in one line, and no other end does (ADR-0086)", () => {
    const t = account(ethExchange);
    const inf: Claim = { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: [] };
    const busy = lead(t.leads[0]!, { kind: { kind: "endpoint" }, category: null, claim: inf });
    const offer = nameOffer(t, busy)!;
    expect(offer.chain).toBe("ethereum");
    // The short line says what is missing and whose word a name would be; the rest opens on click.
    expect(offer.line).toMatch(/^No label names this end\./);
    expect(offer.line.length).toBeLessThan(120);
    // Where to look the name up, and what to do with one, right there.
    expect(offer.explorer?.link).toMatchObject({ name: "Etherscan" });
    expect(offer.explorer?.link.url).toContain(busy.address);
    expect(offer.explorer?.then).toMatch(/contact that company .*put both in your report.*a lead, not proof/);
    expect(offer.more).toContain("as your statement");
    // An exchange found by behaviour: who it is inferred to be, never beside "no label names this end" alone.
    const f = account(ethForward);
    const likely = f.leads.find((x) => x.category === "exchange" && x.claim.kind === "inference")!;
    const said = nameOffer(f, likely)!;
    expect(said.who).toBe("Example Exchange");
    expect(said.line).toBe("No label is on this address itself: a label names another address Example Exchange, and how the money moved ties this one to it (inferred).");
    // Another label on the same address is said with it, as a label.
    const seen = { address: busy.address!, entity: "Defendant property, a case", category: "hack" as const, claim: { kind: "attribution" as const, source: "x", confidence: "low" as const } };
    const both = nameOffer({ ...t, labelsSeen: [seen as never] }, busy)!;
    expect(both.line).toMatch(/^No label says which service this is\. The address carries another label: .*Defendant property.*not proof\)\.$/);
    // Never backward, never past a service, never without an end.
    expect(nameOffer({ ...t, direction: "backward" }, busy)).toBeNull();
    expect(nameOffer(t, busy, "service")).toBeNull();
    expect(nameOffer(t, busy, "sweep")).toBeNull();
    expect(nameOffer(t, undefined)).toBeNull();
    // Never where a label names the end.
    for (const [, x] of traces) for (const l of x.leads) if (l.claim.kind === "attribution") expect(nameOffer(x, l)).toBeNull();
  });

  it("an end a label names, and every end past a service, offers no lookups (ADR-0086)", () => {
    for (const [, t] of traces)
      for (const l of t.leads) {
        const n = nextSteps(t, l);
        if (l.claim.kind === "attribution" || n.kind === "limit" || n.kind === "origin" || n.kind === "mixer") expect(n.lookups).toEqual([]);
        expect(nextSteps(t, l, "service").lookups).toEqual([]);
      }
  });

  it("an exchange found by behaviour is named as likely, with its confidence", () => {
    const t = account(ethForward);
    const l = t.leads.find((x) => x.category === "exchange" && x.claim.kind === "inference")!;
    const n = nextSteps(t, l);
    expect(n.kind).toBe("exchange_likely");
    expect(n.steps[0]).toContain("likely Example Exchange's deposit address");
    expect(n.steps[0]).toContain("inferred");
    expect(n.lookPast).toBe(false);
    // A consolidation is a sweep of deposits; a batch payout pays the service's customers.
    const shaped = btc(btcAll).leads.filter((x) => x.claim.kind === "inference" && x.claim.heuristic === "service.tx_shape");
    const sweep = shaped.find((x) => x.claim.kind === "inference" && x.claim.evidence[0]!.startsWith("consolidation of"))!;
    const payout = shaped.find((x) => x.claim.kind === "inference" && x.claim.evidence[0]!.startsWith("batch payout"))!;
    expect(stoppedAtSweep(sweep)).toBe(true);
    expect(nextSteps(btc(btcAll), sweep).lookPast).toBe(true);
    expect(stoppedAtSweep(payout)).toBe(false);
    expect(nextSteps(btc(btcAll), payout).lookPast).toBe(false);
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

describe("suggest a name (ADR-0129)", () => {
  const all = btc(btcAll);
  const eth = account(ethForward);
  /** The recorded trace's own busy wallet, and the address paid, as ends to change one thing about. */
  const wallet = eth.leads.find((l) => l.claim.kind === "inference" && l.claim.heuristic === "service.busy_wallet")!;
  const says = (heuristic: string, confidence: "low" | "medium" | "high" = "medium"): Claim => ({ kind: "inference", heuristic, confidence, evidence: [] });
  const withView = (t: Trace, view: Partial<AccountTraceView>): Trace => ({ ...t, source: { kind: "account", view: { ...(t.source.view as AccountTraceView), ...view } } });
  const tooBusy = { reason: "error" as const, detail: "the address has more than 2000 movements of USDT; raise the history limit" };

  it("asks at an unnamed end where a service is likely, forward and backward", () => {
    expect(suggestName(all, all.leads[0]!)).toBe(
      "https://github.com/OpenChainTrail/Open_ChainTrail/issues/new?template=suggest-a-name.yml&address=bc1qcef69n436uwnfh2t8xnxznryrracnrqdqfmyyg&chain=Bitcoin",
    );
    // Every rule that finds a service by how the address behaves.
    for (const h of ["service.busy_address", "service.busy_wallet", "service.deposit_address", "account.deposit_address", "service.tx_shape"])
      for (const c of ["medium", "high"] as const) expect(suggestName(eth, lead(wallet, { claim: says(h, c) })), h).toContain(`address=${wallet.address}&chain=Ethereum`);
    const back = btc(btcChain);
    expect(back.direction).toBe("backward");
    expect(back.leads.filter((l) => suggestName(back, l)).map((l) => l.claim.kind === "inference" && l.claim.heuristic)).toEqual(["service.busy_address", "service.busy_address", "service.busy_address"]);
  });

  it("is said under the answer where the answer's own end has no name, and with that end's steps", () => {
    const link = suggestName(all, all.leads[0]!);
    expect(link).not.toBeNull();
    expect(nameOffer(all, all.leads[0]!)!.suggest).toBe(link);
    expect(nextSteps(all, all.leads[0]!).suggest).toBe(link);
    // An exchange inferred for the answer's end: the offer stands, with no name to suggest.
    const likely = eth.leads.find((l) => l.category === "exchange" && l.claim.kind === "inference")!;
    expect(nameOffer(eth, likely)!.suggest).toBeNull();
  });

  // A private person must never be named, so a wallet that may be a private person's is never asked about.
  it("never asks about a wallet that may be a private person's", () => {
    // Any end of any recorded trace that the trace itself does not call a likely service: money at rest,
    // a limit, a contract, a bridge, a mixer, coins newly made, a credit nobody explains.
    let others = 0;
    for (const [, t] of [...traces, ["all outputs", all] as const, ["chain", btc(btcChain)] as const])
      for (const l of t.leads)
        if (endingKind(l) !== "service_likely") {
          others++;
          expect(suggestName(t, l), `${l.kind.kind} ${l.title}`).toBeNull();
        }
    expect(others).toBeGreaterThan(50);
    expect(suggestName(eth, wallet)).not.toBeNull();
    // The same address with the money still on it, or where the trace only reached its limit.
    expect(suggestName(eth, lead(wallet, { kind: { kind: "at_rest" }, claim: { kind: "fact" } }))).toBeNull();
    expect(suggestName(eth, lead(wallet, { kind: { kind: "unexplored", stop: { reason: "hop_limit" } }, claim: { kind: "fact" } }))).toBeNull();
    // Found by another rule, or only a hint of a service.
    for (const h of ["account.unexplained_credit", "account.contract", "service.mining_payout", "service.payout_chain", "a.rule.of.tomorrow"]) expect(suggestName(eth, lead(wallet, { claim: says(h) })), h).toBeNull();
    expect(suggestName(eth, lead(wallet, { claim: says("service.busy_wallet", "low") }))).toBeNull();
    // Only "busy" because the person set the history limit low.
    const report = (eth.source.view as AccountTraceView).report;
    const low = withView(eth, { report: { ...report, config: { ...report.config, max_history: 100 } } });
    expect(suggestName(low, wallet)).toBeNull();
    expect(suggestName(low, lead(wallet, { claim: says("account.deposit_address") }))).not.toBeNull();
  });

  it("asks about the address paid only where its activity is a large service's (ADR-0066)", () => {
    const paid = lead(wallet, { kind: { kind: "unexplored", stop: tooBusy }, claim: { kind: "fact" }, category: null });
    const start = (confidence: "medium" | "high", address = paid.address!) => withView(eth, { busy_start: { address, tx_count: 20_000, token_transfer_count: 0, claim: says("service.busy_wallet", confidence) } });
    expect(suggestName(start("high"), paid)).toContain(`address=${paid.address}&`);
    // Fairly busy: it may as well be where whoever was paid collects.
    expect(suggestName(start("medium"), paid)).toBeNull();
    expect(suggestName(start("high", "0x0000000000000000000000000000000000000001"), paid)).toBeNull();
    // Nor where the trace stopped there for another reason: its limit is no end.
    expect(suggestName(start("high"), lead(paid, { kind: { kind: "unexplored", stop: { reason: "budget" } } }))).toBeNull();
    expect(suggestName(withView(eth, { busy_start: null }), paid)).toBeNull();
    // The other offers stand there as before.
    expect(nextSteps(start("medium"), paid).lookups).toHaveLength(2);
  });

  it("never asks where a name of any confidence is known", () => {
    const label = { address: wallet.address!, entity: "Example Service", category: "payment_processor" as const, claim: { kind: "attribution" as const, source: "a pack", confidence: "low" as const, as_of: null } };
    expect(suggestName({ ...eth, labelsSeen: [...eth.labelsSeen, label] }, wallet)).toBeNull();
    expect(suggestName({ ...eth, startLabels: [label] }, wallet)).toBeNull();
    // Inferred: the deposit address of a named exchange, or of another named service.
    for (const category of ["exchange", "payment_processor", "gambling"] as const) expect(suggestName(eth, lead(wallet, { category, title: "Likely Example (deposit address)" })), category).toBeNull();
    // A swap network's own record says the payment went into it.
    const at = eth.leads.indexOf(wallet);
    expect(at).toBeGreaterThanOrEqual(0);
    expect(suggestName(withView(eth, { swaps: [{ leads: [at] } as never] }), wallet)).toBeNull();
    expect(suggestName(withView(eth, { swaps: [{ leads: [at + 1] } as never] }), wallet)).not.toBeNull();
    // Every end a label names, in every recorded trace.
    for (const [, t] of traces) for (const l of t.leads) if (l.claim.kind === "attribution" || l.stopLabel || l.possibly) expect(suggestName(t, l)).toBeNull();
  });

  it("never asks in a documented case, nor past a service", () => {
    for (const v of [ethExchange, tronSdny, tronHamas]) {
      const t = account(v);
      for (const l of t.leads) expect(suggestName(t, l)).toBeNull();
    }
    // The end itself would be asked about in any other trace.
    const t = account(ethExchange);
    expect(suggestName({ ...t, seed: eth.seed }, t.leads[0]!)).not.toBeNull();
    for (const past of ["service", "sweep"] as const) {
      expect(suggestName(eth, wallet, past)).toBeNull();
      expect(nextSteps(eth, wallet, past).suggest).toBeNull();
    }
  });
});

describe("look one step past the sweep", () => {
  // The labelled exchange one step on, taking `percent` of what the short trace followed.
  const swept = (percent: bigint) => {
    const t = account(tronForward);
    const ex = t.leads.findIndex((l) => l.category === "exchange" && l.claim.kind === "attribution" && l.kind.kind === "endpoint");
    return { ex, t: { ...t, leads: t.leads.map((l, i) => (i === ex ? { ...l, hops: 1, equiv: (t.shareBase * percent) / 100n } : l)) } };
  };
  it("names the labelled exchange that took nearly all of it, as a lead", () => {
    const r = lookPastResult(swept(100n).t);
    expect(r.reached).toBe(true);
    expect(r.text).toContain("labelled");
    expect(r.text).toContain("not proof");
    expect(lookPastResult(swept(SWEEP_HOLDER_PERCENT).t).reached).toBe(true);
  });
  it("names no holder where the money was paid on to several places", () => {
    // A payout to several recipients, two of them exchanges: who was paid, never who runs it.
    const { t, ex } = swept(31n);
    const other = { ...t.leads[ex]!, title: "Another Exchange", equiv: (t.shareBase * 11n) / 100n };
    const r = lookPastResult({ ...t, leads: [...t.leads, other] });
    expect(r.reached).toBe(false);
    expect(r.split).toBe(true);
    expect(r.text).toContain(`${t.leads[ex]!.title} (31.00%)`);
    expect(r.text).toContain("Another Exchange (11.00%)");
    expect(r.text).toContain("who was paid, not who runs the deposit address");
    expect(r.text).not.toContain("likely runs");
    expect(r.text).not.toContain("was swept");
    // One exchange just under the share: still no holder.
    const under = lookPastResult(swept(SWEEP_HOLDER_PERCENT - 1n).t);
    expect(under.reached).toBe(false);
    expect(under.text).not.toContain("likely runs");
  });
  it("says so when none was reached", () => {
    const t = btc(btcBackward);
    const r = lookPastResult({ ...t, leads: t.leads.filter((l) => l.category !== "exchange") });
    expect(r.reached).toBe(false);
    expect(r.text).toContain("No labelled exchange took the sweep");
  });
  it("names only the wallet the sweep went into, with the time between (ADR-0077)", () => {
    const { t, ex } = swept(100n);
    const one = t;
    const r = lookPastResult(one);
    expect(r.reached).toBe(true);
    expect(r.text).toMatch(/was swept .*after it arrived into an address labelled/);
    expect(r.text).toContain("likely runs the deposit address");
    expect(r.text).not.toMatch(/\bhold\b/);
    const gap = sweepGap(one);
    expect(gap).not.toBeNull();
    expect(r.text).toContain(duration(gap!));
    // Past the wallet the sweep went into, a payment is the service's own: never named as where
    // these funds went (a look made before ADR-0077 went two steps).
    const two = { ...t, leads: t.leads.map((l, i) => (i === ex ? { ...l, hops: 2 } : l)) };
    const r2 = lookPastResult(two);
    expect(r2.reached).toBe(false);
    expect(r2.leads).toEqual([]);
    expect(r2.text).toContain("the service's own payments reached");
    expect(r2.text).toContain("do not show where these funds went");
  });
});

describe("past a service (ADR-0077)", () => {
  it("the route's flags: a look past a sweep wins", () => {
    expect(pastServiceOf({ look: true, through: true })).toBe("sweep");
    expect(pastServiceOf({ through: true })).toBe("service");
    expect(pastServiceOf({})).toBeNull();
    expect(pastServiceOf(null)).toBeNull();
  });
  it.each(traces.filter(([, t]) => t.direction === "forward"))("%s: every end past a service is the service's own payment, and no one is asked to hold funds", (_, t) => {
    for (const l of t.leads) {
      const n = nextSteps(t, l, "service");
      const all = n.steps.join(" ");
      expect(all).not.toMatch(/\bhold\b|For a freeze request/);
      expect(n.lookPast).toBe(false);
      if (n.kind === "limit" || n.kind === "stopped" || n.kind === "origin") continue;
      expect(n.steps[0]).toContain("the service's own");
      expect(all).toContain("Ask the service first");
      if (l.claim.kind === "attribution") expect(all).toContain("a lead, not proof");
    }
  });
  it("one step past a sweep: the exchange the sweep went into likely runs the deposit address", () => {
    const t = account(tronForward);
    const l = t.leads.find((x) => x.category === "exchange" && x.claim.kind === "attribution" && x.kind.kind === "endpoint")!;
    const at = (percent: bigint) => {
      const one = { ...l, hops: 1, equiv: (t.shareBase * percent) / 100n };
      return nextSteps({ ...t, leads: t.leads.map((x) => (x === l ? one : x)) }, one, "sweep");
    };
    const n = at(100n);
    expect(n.steps[0]).toContain("likely runs that deposit address");
    // One of several places paid is asked about nothing but the service's own payment.
    expect(at(31n).steps.join(" ")).not.toContain("likely runs");
    expect(at(31n).steps[0]).toContain("the service's own");
    expect(n.steps[0]).toContain(startAddress(t)!);
    expect(n.steps.join(" ")).not.toMatch(/\bhold\b/);
    expect(n.steps.join(" ")).toContain("a lead, not proof");
    // Two steps on it is the service's own payment.
    expect(nextSteps(t, { ...l, hops: 2 }, "sweep").steps[0]).toContain("the service's own");
  });
  it("a trace past a service says so first in its reports, and sends no records request", () => {
    const t = account(tronForward);
    expect(pastServiceBlocks(t, null)).toEqual([]);
    const [b] = pastServiceBlocks(t, "service");
    expect(b).toMatchObject({ kind: "callout", tone: "caution" });
    expect(b!.kind === "callout" && b!.text).toContain(THROUGH_SERVICE_TEXT);
    expect(pastServiceNote(t, "sweep")!.text).toBe(lookPastResult(t).text);
    const text = (bs: { kind: string }[]) => JSON.stringify(bs);
    const view = t.source.view;
    expect(text(traceBlocks(view, { past: "service" }))).toContain("Traced on past a service.");
    expect(text(traceBlocks(view))).toContain("For a records request");
    expect(text(traceBlocks(view, { past: "service" }))).not.toContain("For a records request");
    expect(text(shortReport(view, { past: "service" }).blocks)).toContain("Traced on past a service.");
    expect(text(shortReport(view).blocks)).toContain("Who to ask for records");
    expect(text(shortReport(view, { past: "service" }).blocks)).not.toContain("Who to ask for records");
    // The Excel report sheet keeps it with the answer.
    expect(text(summaryBlocks(traceBlocks(view, { past: "service" })))).toContain("Traced on past a service.");
    // One step past a sweep keeps the records request: it names the deposit address swept.
    expect(text(traceBlocks(view, { past: "sweep" }))).toContain("For a records request");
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

describe("the amounts into the address one step before a service", () => {
  it("are summed per coin or token, never across two", () => {
    let mixed = 0;
    for (const v of [ethForward, tronForward, tronHamas, ethExchange]) {
      const t = fromAccount(v as unknown as AccountTraceView);
      t.leads.forEach((l, i) => {
        const before = paidFrom(t, i);
        const said = nextSteps(t, l).give.filter((d) => d.label === "Amount into that address").map((d) => d.value);
        if (!before || said.length === 0) return;
        const symbols = [...new Set(before.into.map((r) => r.asset.symbol))];
        if (symbols.length > 1) mixed++;
        expect(said).toHaveLength(symbols.length);
        for (const s of symbols) expect(said.filter((x) => x.includes(` ${s} (`))).toHaveLength(1);
        // Before: ether and dollars added up, printed as 30 trillion USDT.
        for (const x of said) expect(Number(x.split(" ")[0]!.replace(/,/g, ""))).toBeLessThan(1e9);
      });
    }
    expect(mixed).toBeGreaterThan(0);
  });
});
