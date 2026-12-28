// One rule decides each answer: the name a trace is saved under, its headline, what to report and the
// times beside its ends say the same thing wherever they are read.
import { describe, expect, it } from "vitest";
import { formatUtc } from "./format";
import type { AnyTrace } from "./graph";
import { pngLeadLine } from "./export";
import { freezeLines } from "./freezeRoute";
import { type Trace, toTrace } from "./model";
import { recordsFrom, requestLetter } from "./nextSteps";
import { leadPayment } from "./routeTable";
import { savedTitle } from "./savedTitle";
import { storyAnswer } from "./story";

const files = import.meta.glob<{ default: unknown }>(["../../fixtures/*_trace_*.json", "../../fixtures/earlier/*_trace_*.json"], { eager: true });
const traces: [string, Trace][] = Object.entries(files).map(([f, m]) => [f.replace("../../", ""), toTrace(m.default as AnyTrace)]);
const trace = (name: string) => traces.find(([f]) => f === `fixtures/${name}.json`)![1];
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
