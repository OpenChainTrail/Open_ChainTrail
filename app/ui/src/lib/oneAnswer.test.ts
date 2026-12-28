// One rule decides each answer: the name a trace is saved under, its headline, what to report and the
// times beside its ends say the same thing wherever they are read.
import { describe, expect, it } from "vitest";
import { formatUtc } from "./format";
import type { AnyTrace } from "./graph";
import { pngLeadLine } from "./export";
import { type FreezeReading, freezeLines } from "./freezeRoute";
import { type MLead, type Trace, toTrace } from "./model";
import { recordsFrom, requestLetter } from "./nextSteps";
import { leadPayment } from "./routeTable";
import { savedTitle } from "./savedTitle";
import { answerName, storyAnswer } from "./story";
import { moneyAnswer } from "./storyMoney";

const files = import.meta.glob<{ default: unknown }>(["../../fixtures/*_trace_*.json", "../../fixtures/earlier/*_trace_*.json"], { eager: true });
const traces: [string, Trace][] = Object.entries(files).map(([f, m]) => [f.replace("../../", ""), toTrace(m.default as AnyTrace)]);
const trace = (name: string) => traces.find(([f]) => f === `fixtures/${name}.json`)![1];
/** A trace whose only ends are these: a name and its share, null for a service no label names. */
type End = [name: string | null, equiv: bigint, what?: "exchange" | "swap_service" | "held"];
function ending(ends: End[]): Trace {
  const base = trace("btc_trace_large");
  const words = { exchange: "exchange", swap_service: "swap service", held: "" };
  const leads = ends.map(([name, equiv, what = "swap_service"], i): MLead => {
    const l = { ...base.leads[i]!, address: `address ${i}`, plain: undefined as never, stopLabel: null, confidence: "medium" as const, equiv, amount: equiv };
    if (what === "held") return { ...l, title: "Still held", category: null, kind: { kind: "at_rest" } as never };
    const kind = { kind: "endpoint" } as never;
    if (name === null) return { ...l, title: "Likely a service", category: "unknown_service", kind, claim: { kind: "inference", heuristic: "service.tx_shape", confidence: "medium", evidence: [] } as never };
    return { ...l, title: `${name} (${words[what]})`, category: what, kind, claim: { kind: "attribution", source: "test", confidence: "medium" } as never };
  });
  const total = ends.reduce((n, [, e]) => n + e, 0n);
  return { ...base, labelsSeen: [], leads, shareBase: total, seedAmount: total };
}
/** The name a title ends with, if it gives one. */
const inTitle = (title: string) => /(?:reached|came from) (?:likely |an address labelled )(.+?)(?: \(Low\))?$/.exec(title)?.[1] ?? null;

describe("a trace's title and its headline", () => {
  it.each(traces)("name the same end: %s", (_, t) => {
    const name = inTitle(savedTitle(t));
    // A long label is cut in a title and whole in the headline: its first two words are in both.
    const short = name?.startsWith("“") ? name.slice(1).split(" ").slice(0, 2).join(" ") : name;
    if (short) expect(storyAnswer(t).headline).toContain(short);
  });

  it("both name the one service that holds most, and neither where none does", () => {
    const base = trace("btc_trace_large");
    const claim = { kind: "attribution", source: "test", confidence: "medium" } as never;
    const at = (names: [string, bigint][]): Trace => {
      const total = names.reduce((s, [, n]) => s + n, 0n);
      const leads = names.map(([name, equiv], i) => ({ ...base.leads[i]!, title: `${name} (swap service)`, plain: undefined as never, stopLabel: null, category: "swap_service" as const, kind: { kind: "endpoint" } as never, claim, confidence: "medium" as const, equiv, amount: equiv }));
      return { ...base, labelsSeen: [], leads, shareBase: total, seedAmount: total };
    };
    const most = at([["Alpha Swap", 60n], ["Beta Swap", 25n], ["Gamma Swap", 15n]]);
    expect(savedTitle(most)).toMatch(/60\.00% reached an address labelled Alpha Swap$/);
    expect(storyAnswer(most).headline).toContain("Alpha Swap");
    const none = at([["Alpha Swap", 40n], ["Beta Swap", 35n], ["Gamma Swap", 25n]]);
    expect(savedTitle(none)).not.toMatch(/Swap/);
    expect(storyAnswer(none).headline).not.toMatch(/Alpha Swap/);
  });
});

describe("the answer in the person's own money", () => {
  const money = (t: Trace) => moneyAnswer(t, storyAnswer(t), { past: null, own: true })!.headline;

  it.each(["exchange", "swap_service"] as const)("names the one that holds most, as the title does: %s", (what) => {
    const t = ending([["Alpha", 60n, what], ["Beta", 25n, what], ["Gamma", 15n, what]]);
    expect(savedTitle(t)).toContain("Alpha");
    expect(money(t)).toMatch(/^About .* reached .*Alpha/);
    expect(money(t)).not.toContain("payment at");
  });

  it.each(["exchange", "swap_service"] as const)("says its share inside the whole where another end is larger than it: %s", (what) => {
    const t = ending([["Alpha", 35n, what], ["Beta", 25n, what], [null, 40n, "held"]]);
    expect(savedTitle(t)).toContain("Alpha");
    expect(money(t)).toMatch(/, 35\.00% of the payment at .*Alpha/);
  });

  it("and the title name nobody where services without a name hold more than the named one", () => {
    const named = ending([["Alpha", 60n], [null, 40n]]);
    expect(answerName(named, storyAnswer(named).outcomes[0]!)?.leads).toEqual([0]);
    const t = ending([["Alpha", 40n], [null, 60n]]);
    expect(answerName(t, storyAnswer(t).outcomes[0]!)).toBeNull();
    expect(savedTitle(t)).not.toContain("Alpha");
  });
});

describe("what to report", () => {
  it("has every address at the company, with their total and each one's own", () => {
    const t = trace("tron_trace_hamas");
    const l = t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!;
    const text = requestLetter(t, l, recordsFrom(l)!, [], "", freezeLines(t, null));
    const at = storyAnswer(t).outcomes[0]!.leads.map((i) => t.leads[i]!.address!);
    expect(new Set(at).size).toBe(2);
    for (const a of at) expect(text).toContain(a);
    expect(text).toContain("In all at Binance: 43,611.42954 USDT (99.80% of the amount traced), at 2 addresses.");
    expect(text).toMatch(/1 of 2 [\s\S]*2 of 2 /);
    expect(text).toContain("Tether, which issues USDT, can freeze it at an address on an official request.");
    expect(text).toContain("were not read for this text");
  });
  it("asks for the accounts, where there are several addresses, the largest first", () => {
    const t = ending([["Alpha", 10n], ["Alpha", 60n], ["Alpha", 30n]]);
    const text = requestLetter(t, t.leads[0]!, "service");
    expect(text).toContain("the records of the accounts it was credited to");
    expect(text).toContain("addresses labelled Alpha");
    const at = [1, 2, 0].map((i) => text.indexOf(`Address: address ${i}`));
    expect(at.every((n) => n > 0)).toBe(true);
    expect(at).toEqual([...at].sort((a, b) => a - b));
  });
  it("says which of several addresses a label names and which are inferred", () => {
    const t = ending([["Alpha", 60n], ["Alpha", 40n]]);
    t.leads[1]!.claim = { kind: "inference", heuristic: "account.deposit_address", confidence: "medium", evidence: [] } as never;
    const text = requestLetter(t, t.leads[0]!, "service");
    expect(text).toContain("addresses labelled or detected as Alpha");
    expect(text).toContain("1 of 2 (by a label)");
    expect(text).toContain("2 of 2 (inferred, no label names it)");
  });
  it("names every transaction, however many: a letter has no route to look the rest up in", () => {
    const many = { one: 0, several: 0 };
    for (const [, t] of traces)
      for (const l of t.leads.filter((x) => recordsFrom(x) !== null).slice(0, 20)) {
        // Alone, and beside a second address at the same company.
        for (const x of [t, { ...t, leads: [...t.leads, { ...l, address: "another address" }] }]) {
          const text = requestLetter(x, l, recordsFrom(l)!);
          expect(text).not.toContain("more (in the route)");
          if (/^Transactions[^:]*: (\S+, ){3}/m.test(text)) many[text.includes("1 of 2") ? "several" : "one"]++;
        }
      }
    expect(many.one).toBeGreaterThan(0);
    expect(many.several).toBeGreaterThan(0);
  });
  it("says a read that brought nothing as no read", () => {
    const t = trace("tron_trace_hamas");
    const blank: FreezeReading = { address: "a", symbol: "USDT", decimals: 6, issuer: "Tether", amount: null, state: "unread", readAt: 1_700_000_000, source: null };
    expect(freezeLines(t, blank)).toEqual(freezeLines(t, null));
    expect(freezeLines(t, { ...blank, amount: 5_000_000n }).join(" ")).toContain("it held 5");
    expect(freezeLines(t, { ...blank, state: "frozen" }).join(" ")).toContain("on Tether's freeze list");
  });
  it("says nothing of a freeze going backward: the address asked about sent the money", () => {
    expect(freezeLines({ ...trace("tron_trace_hamas"), direction: "backward" }, null)).toEqual([]);
  });
  it("says one address as it did, without a total", () => {
    const t = trace("eth_trace_exchange10");
    const l = t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!;
    expect(requestLetter(t, l, recordsFrom(l)!)).not.toMatch(/In all at|1 of /);
  });
});

describe("the time beside an end", () => {
  it.each(traces)("in a saved picture of the graph is the payment's into it, as in the reports: %s", (_, t) => {
    for (const [i] of t.leads.slice(0, 40).entries()) {
      const { time } = leadPayment(t, i);
      if (time !== null) expect(pngLeadLine(t, i, i + 1)).toContain(formatUtc(time));
    }
  });
  it("is not the later sweep a deposit address is known by", () => {
    const t = trace("btc_trace_payout_chain");
    const swept = t.leads.findIndex((l, i) => l.first_time !== null && leadPayment(t, i).time !== l.first_time);
    expect(swept).toBeGreaterThanOrEqual(0);
    expect(pngLeadLine(t, swept, 1)).not.toContain(formatUtc(t.leads[swept]!.first_time!));
  });
});
