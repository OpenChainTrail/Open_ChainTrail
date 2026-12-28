import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial.json";
import further from "../../fixtures/btc_trace_colonial_further.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import large from "../../fixtures/btc_trace_large.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import backward from "../../fixtures/btc_trace_backward.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import { shortPdf } from "./pdfExport";
import poison from "../../fixtures/synthetic-eth_trace_forward_poison.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { fontFiles } from "./fonts";
import type { AnyTrace } from "./graph";
import { toTrace } from "./model";
import { renderPdfCounted } from "./pdf";
import { type Block, traceReport } from "./report";
import { ASK_SHARE_PCT, SHORT_FITS, SHORT_PAGES, shortFactsBlock, shortReport, shortRequestBlocks } from "./reportShort";
import { mainRouteLead, routeLeads } from "./reportSections";
import { EMPTY_ABOUT } from "./reportAbout";
import { answerLead, outcomeGroup } from "./story";
import { routeSteps, routeTitle } from "./reportParts";

const when = new Date(Date.UTC(2026, 0, 1));
const traces: [string, AnyTrace][] = [
  ["colonial", colonial as unknown as TraceView],
  ["colonial, one step further", further as unknown as TraceView],
  ["fanin", fanin as unknown as TraceView],
  ["large", large as unknown as TraceView],
  ["silkroad", silkroad as unknown as TraceView],
  ["backward", backward as unknown as TraceView],
  ["bridge", bridge as unknown as AccountTraceView],
  ["exchange10", exchange10 as unknown as AccountTraceView],
  ["hamas", hamas as unknown as AccountTraceView],
  ["sdny", sdny as unknown as AccountTraceView],
  ["poison", poison as unknown as AccountTraceView],
];

/** Every string a block prints. */
function words(b: Block): string[] {
  const out: string[] = [];
  const walk = (v: unknown) => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === "object" && !(v instanceof Uint8Array)) Object.values(v).forEach(walk);
  };
  walk(b);
  return out;
}

describe("the short report (ADR-0061)", () => {
  it("names the traces followed from it and says the full report has them, never folding them into its answer (ADR-0074)", () => {
    const t = toTrace(colonial as unknown as TraceView);
    const doc = shortReport(t, { followed: [{ n: 2, from: "bc1qex…mple", trace: toTrace(large as unknown as TraceView) }] });
    const said = doc.blocks.filter((b) => b.kind === "text").map((b) => (b.kind === "text" ? b.text : ""));
    expect(said.some((x) => x.includes("trace 2 from bc1qex…mple") && x.includes("not part of this answer; the full report has them"))).toBe(true);
    expect(shortReport(t).blocks.length).toBe(doc.blocks.length - 1);
  });

  it("names the swap service that holds the coin under who to ask, at every fit and in the full report (ADR-0125)", async () => {
    const near = (await import("../../fixtures/synthetic-btc_trace_near_intents.json")).default as unknown as AnyTrace;
    const under = (blocks: Block[], title: string) => {
      const at = blocks.findIndex((b) => b.kind === "heading" && b.text === title);
      const next = blocks.findIndex((b, i) => i > at && b.kind === "heading");
      return blocks.slice(at, next).flatMap(words).join("\n");
    };
    const said = [...SHORT_FITS.map((fit) => under(shortReport(near, {}, when, fit).blocks, "Who to ask for records")), under(traceReport(near, {}, when).blocks, "For a records request")];
    for (const s of said) {
      expect(s).toContain("NEAR Intents\nSwap service, known from NEAR's public ledger");
      expect(s).not.toContain("reached no exchange or other service");
    }
    // Where no ledger says the service holds it, nobody is named.
    const unread = structuredClone(near) as TraceView;
    unread.swaps![0]!.record = { status: "not_read", reason: "no answer" };
    expect(under(shortReport(unread, {}, when).blocks, "Who to ask for records")).toContain("reached no exchange or other service");
  });

  it("names SideShift under who to ask, as the Story does, where its own list says what came out (ADR-0143)", async () => {
    const listed = (await import("../../fixtures/synthetic-eth_trace_payout_listed.json")).default as unknown as AnyTrace;
    const under = (blocks: Block[], title: string) => {
      const at = blocks.findIndex((b) => b.kind === "heading" && b.text === title);
      const next = blocks.findIndex((b, i) => i > at && b.kind === "heading");
      return blocks.slice(at, next).flatMap(words).join("\n");
    };
    for (const s of [...SHORT_FITS.map((fit) => under(shortReport(listed, {}, when, fit).blocks, "Who to ask for records")), under(traceReport(listed, {}, when).blocks, "For a records request")]) {
      expect(s).toContain("SideShift");
      expect(s).not.toContain("reached no exchange or other service");
    }
  });

  it("keeps the last payment of the main route, however few steps have room", async () => {
    const eth = (await import("../../fixtures/synthetic-eth_trace_forward.json")).default as unknown as AnyTrace;
    const steps = (n: number) => {
      const b = shortReport(eth, {}, when, { steps: n, services: 0 }).blocks.find((x) => x.kind === "route");
      return b?.kind === "route" ? b.steps : [];
    };
    const all = steps(24);
    for (const n of [1, 2, 3]) {
      const s = steps(n);
      expect(s.filter((x) => x.link)).toHaveLength(n);
      expect(s.slice(-2)).toEqual(all.slice(-2));
      expect(s[0]!.point).toEqual(all[0]!.point);
      expect(s.filter((x) => x.gap)).toHaveLength(1);
    }
  });

  it.each(traces)("fits two pages: %s", async (_name, view) => {
    let pages = Infinity;
    for (const fit of SHORT_FITS) {
      pages = (await renderPdfCounted(shortReport(view, {}, when, fit), fontFiles())).pages;
      if (pages <= SHORT_PAGES) break;
    }
    expect(pages).toBeLessThanOrEqual(SHORT_PAGES);
  }, 60_000);

  it.each(traces)("unchecked with page-one details fits two pages: %s", async (_name, view) => {
    const about = {
      ...EMPTY_ABOUT,
      name: "Case owner",
      reference: "Case reference 2026-123",
      own_address: "1ExampleOwnAddress",
      what_happened: "Funds were sent to an address and the victim wants the route recorded for a report.",
    };
    const { pages } = await shortPdf(view, { about }, when);
    expect(pages).toBeLessThanOrEqual(SHORT_PAGES);
  }, 60_000);

  it.each(traces)("says the answer in the full report's own words: %s", (_name, view) => {
    const full = traceReport(view, {}, when).blocks;
    const short = shortReport(view, {}, when).blocks;
    const same = (kind: Block["kind"]) => expect(short.filter((b) => b.kind === kind && kind !== "text")[0]).toEqual(full.filter((b) => b.kind === kind)[0]);
    same("stats");
    same("bars");
    expect(short.find((b) => b.kind === "callout")).toEqual(full.find((b) => b.kind === "callout"));
    // What the trace could not finish is said in both.
    const warn = (bs: Block[]) => bs.filter((b) => b.kind === "text" && b.style === "warn");
    expect(warn(short)).toEqual(warn(full).slice(0, warn(short).length));
    expect(short.some((b) => b.kind === "graph" || b.kind === "image")).toBe(false);
  });

  it("names each service with how it is known, and points to the full report for the rest", () => {
    const t = toTrace(hamas as unknown as AccountTraceView);
    const services = t.leads.filter((l) => ["exchange", "service", "contract"].includes(outcomeGroup(l)));
    expect(services.length).toBeGreaterThan(0);
    const blocks = shortRequestBlocks(t, 1);
    const table = blocks.find((b) => b.kind === "table");
    if (table?.kind !== "table") throw new Error("no table");
    expect(table.rows).toHaveLength(1);
    expect(table.rows[0]![0]).toMatch(/label|inferred|on-chain/i);
    expect(table.rows[0]![4]).toMatch(/\((allocated|on-chain)\)/);
    if (services.length > 1) expect(words(blocks[blocks.length - 1]!).join(" ")).toContain("in the full report");
  });

  it("keeps the look-alike caution of the full report, without its list of movements (ADR-0059)", () => {
    const full = traceReport(poison as unknown as AccountTraceView, {}, when).blocks;
    const short = shortReport(poison as unknown as AccountTraceView, {}, when).blocks;
    const at = full.findIndex((b) => b.kind === "heading" && b.text === "Look-alike address");
    const part = full.slice(at, at + 6).filter((b) => b.kind !== "list");
    if (at < 0) return expect(short.some((b) => b.kind === "heading" && b.text === "Look-alike address")).toBe(false);
    for (const b of part) expect(short).toContainEqual(b);
  });

  it("names every service of a large share, however few rows there is room for", () => {
    let cut = 0;
    for (const [name, v] of traces) {
      const t = toTrace(v);
      const large = t.leads.filter(
        (l) => ["exchange", "service", "contract"].includes(outcomeGroup(l)) && BigInt(l.equiv) * 100n >= BigInt(t.shareBase) * BigInt(ASK_SHARE_PCT),
      );
      for (const services of [0, 1, 2, 3]) {
        const said = shortRequestBlocks(t, services).flatMap(words).join(" ");
        for (const l of large) expect(said, `${name}, ${services} rows`).toContain(l.address!);
        if (large.length > services && services > 0) cut += 1;
      }
    }
    expect(cut).toBeGreaterThan(0);
  });

  it("says a trace without a service has none to ask", () => {
    const none = traces.map(([, v]) => toTrace(v)).find((t) => !t.leads.some((l) => ["exchange", "service", "contract"].includes(outcomeGroup(l))));
    if (!none) return;
    expect(words(shortRequestBlocks(none, 3)[1]!).join(" ")).toContain("no exchange or other service");
  });

  it("prints the start in full on its first page, whatever the heading shortens (ADR-0085)", () => {
    for (const [name, v] of traces) {
      const t = toTrace(v);
      const doc = shortReport(v, { heading: `Saved trace c1: ${t.seed.slice(0, 8)}…` }, when);
      const first = doc.blocks.slice(0, doc.blocks.findIndex((b) => b.kind === "stats"));
      const said = first.flatMap(words);
      for (const s of t.starts) for (const x of [s.txid, ...(s.address ? [s.address] : [])]) expect(said, name).toContain(x);
      expect(t.seed.replace(/^0x/, "").length, name).toBeGreaterThanOrEqual(34);
    }
  });

  it("says in plain words when the facts were not checked, and what to do", () => {
    const b = shortFactsBlock(toTrace(sdny as unknown as AccountTraceView), {});
    if (b.kind !== "callout") throw new Error("no callout");
    expect(b.tone).toBe("caution");
    expect(b.text).toContain("Not checked");
    expect(b.text).toContain("Verify facts");
    const doc = shortReport(sdny as unknown as AccountTraceView, {}, when);
    expect(doc.blocks).toContainEqual(b);
    expect(doc.blocks.flatMap(words).join(" ")).toContain("Leads are leads, not proof");
  });
});

describe("the person's notes in the short report", () => {
  const notes = (ctx: object) => shortReport(colonial as unknown as TraceView, ctx, when).blocks.filter((b) => b.kind === "note");
  it("prints what was ticked, and none unasked", () => {
    expect(notes({})).toEqual([]);
    const [n] = notes({ traceNote: "I sent it after a phone call." });
    expect(n).toMatchObject({ kind: "note", text: "I sent it after a phone call." });
  });
  it("cuts a long one and counts the ones left, saying where the rest is", () => {
    const [n] = notes({ traceNote: "x".repeat(2000) });
    expect(n!.kind === "note" && n!.text).toMatch(/^x{400}… \(the rest is in the full report\)$/);
  });
});

describe("the route a short report pictures", () => {
  it("is the answer's own where the only service got next to nothing", () => {
    // Before: a 0.21% unnamed service was "the main route" beside a 9.54% end in the answer.
    const t = toTrace(large as unknown as TraceView);
    const i = mainRouteLead(t)!;
    expect(t.leads[i]!.equiv * 100n).toBeGreaterThan(t.shareBase);
    expect(i).toBe(answerLead(t));
    // A real share still leads to the service a request would go to.
    const h = toTrace(hamas as unknown as AccountTraceView);
    expect(outcomeGroup(h.leads[mainRouteLead(h)!]!)).toBe("exchange");
  });
  it("is the answer's own where that is several times what the largest service did", async () => {
    // Before: the answer said 71.71% and the route under it was an 11.81% one.
    const { default: back } = await import("../../fixtures/synthetic-tron_trace_backward.json");
    const t = toTrace(back as unknown as AccountTraceView);
    expect(mainRouteLead(t)).toBe(answerLead(t));
    expect(outcomeGroup(t.leads[mainRouteLead(t)!]!)).not.toBe("exchange");
  });
  it("is the full report's main route too, and the one the screen opens on, for every trace", () => {
    // Before: the 270-point trace's full report told a 10% route, the short one and the graph a 9.54% one.
    for (const [name, v] of traces) {
      const t = toTrace(v);
      expect(routeLeads(t)[0], name).toBe(mainRouteLead(t));
      if (routeSteps(t, answerLead(t)!)) expect(mainRouteLead(t), name).toBe(answerLead(t));
    }
  });
  it("is the answer's own also where a service got a real share: its route is the full report's second", () => {
    const h = toTrace(hamas as unknown as AccountTraceView);
    // The answer's end no service, 60% of the money; 30% at the exchange.
    const base = h.shareBase;
    const [a, b] = [h.leads[0]!, h.leads[1]!];
    const rest = { ...a, title: "Funds at rest (still held)", kind: { kind: "at_rest" } as never, category: null, equiv: (base * 60n) / 100n };
    const t = { ...h, leads: [{ ...b, equiv: (base * 30n) / 100n }, rest] };
    expect(answerLead(t)).toBe(1);
    expect(mainRouteLead(t)).toBe(1);
    expect(routeLeads(t)).toEqual([1, 0]);
  });
  it("goes to the largest service where the answer is money still at the address paid, which has no way to tell", () => {
    // Before: the short report of such a payment, a real part of it at a bridge, had no route at all.
    const v = traces.find(([name]) => name === "bridge")![1];
    const t = toTrace(v);
    expect(routeSteps(t, answerLead(t)!)).toBeNull();
    expect(outcomeGroup(t.leads[mainRouteLead(t)!]!)).toBe("service");
    expect(routeLeads(t)).toEqual([mainRouteLead(t)]);
    expect(JSON.stringify(shortReport(v, {}).blocks)).toContain('"kind":"route"');
  });
  it("says what reached its end by every way, where one coin's share is a part of it", () => {
    const t = toTrace(silkroad as unknown as TraceView);
    expect(routeTitle(t, mainRouteLead(t)!)).toMatch(/3\.60% of the traced amount by this way; 68\.31% .* in all\)$/);
  });
  it("names the largest service in full even with no room for the wide table", () => {
    for (const [name, v] of traces) {
      const t = toTrace(v);
      if (!t.leads.some((l) => ["exchange", "service"].includes(outcomeGroup(l)))) continue;
      const words = JSON.stringify(shortRequestBlocks(t, 0));
      expect(words, name).toContain('"kind":"table"');
      expect(words, name).toMatch(/"[0-9a-zA-Z]{26,}\\n[0-9a-fx]{64,}\\n\d{4}-/);
    }
  });
});
