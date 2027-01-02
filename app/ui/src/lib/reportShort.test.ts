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
import type { Block } from "./report";
import { traceReport } from "./report";
import { paperReport } from "./reportPaper";
import { ASK_SHARE_PCT, SHORT_ABOUT, SHORT_FITS, SHORT_PAGES, answerBlock, shortCautions, shortFacts, shortReport, shortRequestBlocks } from "./reportShort";
import { mainRouteLead, routeLeads } from "./reportSections";
import { EMPTY_ABOUT } from "./reportAbout";
import { answerLead, outcomeGroup, sharesNote, storyAnswer } from "./story";
import { sharesCaution } from "./shortAnswer";
import { nameQualityNote } from "./namedBy";
import { busyStartNote, stoppedAtStart } from "./busyStart";
import { routeSteps, routeTitle, payerNotKnown } from "./reportParts";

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

  it("names the swap service that holds the coin under who to ask, at every fit (ADR-0125)", async () => {
    const near = (await import("../../fixtures/synthetic-btc_trace_near_intents.json")).default as unknown as AnyTrace;
    const under = (blocks: Block[], title: string) => {
      const at = blocks.findIndex((b) => b.kind === "heading" && b.text.replace(/: .+$/, "") === title);
      const next = blocks.findIndex((b, i) => i > at && b.kind === "heading");
      return blocks.slice(at, next).flatMap(words).join("\n");
    };
    const said = [...SHORT_FITS.map((fit) => under(shortReport(near, {}, when, fit).blocks, "Who to ask"))];
    for (const s of said) {
      expect(s).toMatch(/NEAR Intents\n[^]*Swap service, known from NEAR's public ledger/);
      expect(s).not.toContain("No company was identified");
    }
    // Where no ledger says the service holds it, nobody is named.
    const unread = structuredClone(near) as TraceView;
    unread.swaps![0]!.record = { status: "not_read", reason: "no answer" };
    expect(under(shortReport(unread, {}, when).blocks, "Who to ask")).toContain("No company was identified");
  });

  it("names SideShift under who to ask, as the Story does, where its own list says what came out (ADR-0143)", async () => {
    const listed = (await import("../../fixtures/synthetic-eth_trace_payout_listed.json")).default as unknown as AnyTrace;
    const under = (blocks: Block[], title: string) => {
      const at = blocks.findIndex((b) => b.kind === "heading" && b.text.replace(/: .+$/, "") === title);
      const next = blocks.findIndex((b, i) => i > at && b.kind === "heading");
      return blocks.slice(at, next).flatMap(words).join("\n");
    };
    for (const s of [...SHORT_FITS.map((fit) => under(shortReport(listed, {}, when, fit).blocks, "Who to ask"))]) {
      expect(s).toContain("SideShift");
      expect(s).not.toContain("No company was identified");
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

  it("numbers the steps of the whole route, the ones left out counted", async () => {
    const eth = (await import("../../fixtures/synthetic-eth_trace_forward.json")).default as unknown as AnyTrace;
    const numbers = (n: number) => {
      const b = shortReport(eth, {}, when, { steps: n, services: 0 }).blocks.find((x) => x.kind === "route");
      return b?.kind === "route" ? b.steps.flatMap((s) => (s.link ? [s.link.n] : [])) : [];
    };
    const all = numbers(24);
    expect(all).toEqual(all.map((_, i) => i + 1));
    expect(all.length).toBeGreaterThan(3);
    expect(numbers(3)).toEqual([1, all.length - 1, all.length]);
    expect(numbers(1)).toEqual([all.length]);
  });

  it("opens with how far to rely on it in one line, and explains nothing at its end (ADR-0191)", () => {
    for (const [name, v] of traces) {
      const { blocks } = shortReport(v, {}, when);
      expect(blocks[1], name).toEqual({ kind: "text", style: "small", text: SHORT_ABOUT });
      expect(JSON.stringify(blocks), name).not.toContain("How to read this");
    }
    expect(SHORT_ABOUT).toMatch(/leads, not proof/);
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
    const answer = short.find((b) => b.kind === "answer");
    const bars = full.find((b) => b.kind === "bars");
    if (answer?.kind !== "answer" || bars?.kind !== "bars") throw new Error("no answer");
    // The same places and the same whole: a group of services is told apart by name, never added to.
    const sum = (rows: { permille: number }[]) => rows.reduce((n, r) => n + r.permille, 0);
    expect(Math.abs(sum(answer.rows) - sum(bars.rows))).toBeLessThanOrEqual(answer.rows.length);
    expect([...new Set(answer.rows.map((r) => r.tone))].sort()).toEqual([...new Set(bars.rows.map((r) => r.tone))].sort());
    // What the trace could not finish is said in both.
    const warn = (bs: Block[]) => bs.filter((b) => b.kind === "text" && b.style === "warn");
    for (const b of warn(short)) expect(warn(full)).toContainEqual(b);
    const partial = warn(full).filter((b) => b.kind === "text" && !b.text.includes("payout chain"));
    for (const b of partial) expect(warn(short)).toContainEqual(b);
    expect(short.some((b) => b.kind === "graph" || b.kind === "image")).toBe(false);
  });

  it("names each service with how it is known, and points to the Excel report for the rest", () => {
    const t = toTrace(hamas as unknown as AccountTraceView);
    const services = t.leads.filter((l) => ["exchange", "service", "contract"].includes(outcomeGroup(l)));
    expect(services.length).toBeGreaterThan(0);
    const blocks = shortRequestBlocks(t, 1);
    const places = blocks.flatMap((b) => (b.kind === "place" ? [b] : []));
    expect(places).toHaveLength(1);
    expect(places[0]!.meta).toMatch(/label|inferred|on-chain/i);
    expect(places[0]!.meta).toMatch(/amount (on-chain|is an estimated share)/);
    expect(places[0]!.lines[0]).toMatchObject({ label: "Paid in by", text: expect.stringMatching(/^[0-9a-f]{64}/) });
    if (services.length > 1) expect(words(blocks[blocks.length - 1]!).join(" ")).toContain("in the Excel report");
  });

  it("keeps the look-alike caution of the full report, without its list of movements (ADR-0059)", () => {
    const full = paperReport(poison as unknown as AccountTraceView, {}, when).blocks;
    const short = shortReport(poison as unknown as AccountTraceView, {}, when).blocks;
    const at = full.findIndex((b) => b.kind === "heading" && b.text === "Look-alike address");
    const part = full.slice(at, at + 5).filter((b) => b.kind !== "list");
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
    expect(words(shortRequestBlocks(none, 3)[1]!).join(" ")).toContain("No company was identified");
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

  it("says in plain words when no second source was asked", () => {
    const f = shortFacts(toTrace(sdny as unknown as AccountTraceView), {});
    expect(f).toMatchObject({ line: "Second source: not asked.", bad: false });
    const doc = shortReport(sdny as unknown as AccountTraceView, {}, when);
    // Right under the answer it is about, before anything else on page one, and once.
    const answered = doc.blocks.findIndex((b) => b.kind === "answer");
    expect(doc.blocks[answered + 1]).toEqual({ kind: "text", style: "small", text: f.line });
    expect(JSON.stringify(doc.blocks).split("Second source:")).toHaveLength(2);
    expect(doc.blocks.flatMap(words).join(" ")).toContain("Names are leads, not proof");
    // A check that found a wrong fact is no line among others: it stands over the answer.
    const wrong = shortReport(sdny as unknown as AccountTraceView, { recorded: { outcome: "wrong", at: 1 } } as never, when).blocks;
    const at = wrong.findIndex((b) => b.kind === "callout" && b.tone === "bad" && b.text.startsWith("Second source: differs."));
    expect(at).toBeGreaterThan(0);
    expect(at).toBeLessThan(wrong.findIndex((b) => b.kind === "answer"));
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
  it("names the largest service in full even with room for one", () => {
    for (const [name, v] of traces) {
      const t = toTrace(v);
      if (!t.leads.some((l) => ["exchange", "service"].includes(outcomeGroup(l)))) continue;
      // Payments out of nobody knows where name no address: nobody to ask.
      if (t.leads.every((l) => payerNotKnown(t, l) || !["exchange", "service"].includes(outcomeGroup(l)))) continue;
      const place = shortRequestBlocks(t, 0).find((b) => b.kind === "place");
      if (place?.kind !== "place") throw new Error(name);
      expect(place.address, name).toMatch(/^[0-9a-zA-Z]{26,}$/);
      expect(place.lines[0]!.text, name).toMatch(/^(0x)?[0-9a-f]{64}/);
      expect(place.meta, name).toMatch(/\d{4}-\d\d-\d\d/);
    }
  });
});

describe("page one of the short report is complete by itself (ADR-0167)", () => {
  const all = Object.entries(import.meta.glob<{ default: AnyTrace }>("../../fixtures/*trace*.json", { eager: true }));
  it("has the payment, the answer, who to ask and what to know before the break, for every trace", () => {
    for (const [file, { default: v }] of all) {
      const { blocks } = shortReport(v, {}, when);
      const at = (f: (b: Block) => boolean) => blocks.findIndex(f);
      const order = [
        at((b) => b.kind === "cover"),
        at((b) => b.kind === "fields" || b.kind === "table"),
        at((b) => b.kind === "answer"),
        at((b) => b.kind === "heading" && /^(?:Who to ask|Still to identify)/.test(b.text)),
        // Left out where the trace has nothing to warn of (the next describe has that rule).
        ...(shortCautions(toTrace(v), {}, null).some((c) => c.line !== shortFacts(toTrace(v), {}).line) ? [at((b) => b.kind === "points")] : []),
        at((b) => b.kind === "pagebreak"),
      ];
      expect(order.every((x, i) => x >= 0 && (i === 0 || x > order[i - 1]!)), `${file} ${order.join()}`).toBe(true);
    }
  });
  it("keeps the two apart in the line on the ones without an entry too", () => {
    const seen = new Set<string>();
    for (const [file, { default: v }] of all) {
      for (const most of [1, 2, 7]) {
        for (const [, title, list] of JSON.stringify(shortRequestBlocks(toTrace(v), most)).matchAll(/(Also to ask|Also to identify): (.*?of the traced amount)\./g)) {
          seen.add(title!);
          for (const one of list!.split("of the traced amount; ")) expect(/owner unknown|name not known|not identified|^Likely service|^Unknown/i.test(one), `${file}: ${title}: ${one}`).toBe(title === "Also to identify");
        }
      }
    }
    expect([...seen].sort()).toEqual(["Also to ask", "Also to identify"]);
  });
  it("lists under who to ask only ends with a name, and the others as still to identify, for every trace", () => {
    let unknown = 0;
    for (const [file, { default: v }] of all) {
      let under = "";
      for (const b of shortRequestBlocks(toTrace(v), 7)) {
        if (b.kind === "heading") under = b.text;
        if (b.kind !== "place") continue;
        const nobody = /owner unknown|not identified|^Likely service|^Unknown|^Sent to a contract|^The address paid|payments to other people/i.test(b.title) && !b.lines.some((l) => l.label === "Possibly");
        expect(under, `${file}: ${b.title}`).toMatch(nobody ? /^Still to identify/ : /^Who to ask/);
        if (nobody) unknown += 1;
      }
    }
    expect(unknown).toBeGreaterThan(5);
  });
  it("names every address of the company that got the most, whatever its share", () => {
    const t = toTrace(all.find(([f]) => f.endsWith("btc_trace_payout_chain.json"))![1].default);
    const places = shortRequestBlocks(t, 7).flatMap((b) => (b.kind === "place" ? [b] : []));
    expect(places.map((p) => p.figure.split(" · ")[1])).toEqual(["58.79%", "20.01%", "0.14%"]);
    expect(places.every((p) => p.title === "Likely Changelly (swap service)")).toBe(true);
    // The services past a possible payout chain are not among them, and are said to be there.
    expect(JSON.stringify(shortReport(all.find(([f]) => f.endsWith("btc_trace_payout_chain.json"))![1].default, {}, when).blocks)).toContain("turns out not to be a service's payments to other people");
  });
  it("says how a name is known beside the figure or in its row, never as a fact", () => {
    for (const [file, { default: v }] of all) {
      const t = toTrace(v);
      const a = answerBlock(t);
      if (a.kind !== "answer") throw new Error(file);
      a.rows.forEach((r) => {
        if (!/^(Likely|Possibly)/.test(r.name)) return;
        expect(`${r.detail} ${a.figure}`, `${file}: ${r.name}`).toMatch(/(inferred|label), (high|medium|low) confidence/);
      });
    }
  });
});

describe("what to know before relying on it", () => {
  it("has no heading over nothing, and says to act quickly where the money is still held", () => {
    const files = import.meta.glob<{ default: unknown }>("../../fixtures/*_trace_*.json", { eager: true });
    const seen = { none: 0, held: 0 };
    for (const [file, m] of Object.entries(files)) {
      const t = toTrace(m.default as AnyTrace);
      for (const fit of SHORT_FITS) {
        const blocks = shortReport(m.default as AnyTrace, {}, new Date(0), fit).blocks;
        const i = blocks.findIndex((b) => b.kind === "heading" && b.text === "What to know before relying on this");
        const items = blocks.flatMap((b) => (b.kind === "points" ? b.items : []));
        if (i < 0) seen.none += 1;
        expect(i >= 0, file).toBe(items.length > 0);
        if (i >= 0) expect(blocks[i + 1]!.kind, file).toBe("points");
      }
      const text = shortRequestBlocks(t, 3).map((b) => (b.kind === "text" ? b.text : "")).join(" ");
      if (text.includes("Act quickly")) {
        seen.held += 1;
        expect(text, file).toContain(t.leads[storyAnswer(t).outcomes[0]!.leads[0]!]!.address);
      }
    }
    expect(seen.held).toBeGreaterThan(0);
    expect(seen.none).toBeGreaterThan(0);
  });

  it("keeps how sure a name is where the largest end is another one", () => {
    let seen = 0;
    for (const [, m] of Object.entries(import.meta.glob<{ default: unknown }>("../../fixtures/*_trace_*.json", { eager: true }))) {
      const t = structuredClone({ ...toTrace(m.default as AnyTrace), source: null }) as unknown as ReturnType<typeof toTrace>;
      t.source = toTrace(m.default as AnyTrace).source;
      const other = t.leads.find((l) => outcomeGroup(l) === "held" || outcomeGroup(l) === "open");
      if (!other || t.direction !== "forward") continue;
      const more = t.leads.reduce((a, l) => a + l.equiv, 1n);
      t.shareBase += more - other.equiv;
      t.seedAmount += more - other.equiv;
      other.equiv = more;
      const quality = nameQualityNote(t);
      if (!quality || t.leads[storyAnswer(t).outcomes[0]!.leads[0]!] !== other) continue;
      seen += 1;
      expect(shortCautions(t, {}, null).map((x) => `${x.line} ${x.text}`).join(" ")).toContain(/^.+?\.(?= |$)/.exec(quality)![0]);
    }
    expect(seen).toBeGreaterThan(0);
  });

  it("has a line for every caution the trace itself has, in every recorded trace", () => {
    const seen = { mixed: 0, quality: 0, lookalike: 0 };
    const files = import.meta.glob<{ default: unknown }>("../../fixtures/*_trace_*.json", { eager: true });
    for (const [file, m] of Object.entries(files)) {
      const t = toTrace(m.default as AnyTrace);
      const items = shortCautions(t, {}, null);
      const words = items.map((x) => `${x.line} ${x.text}`).join("\n");
      const mixed = sharesCaution(sharesNote(t));
      if (mixed && !stoppedAtStart(t, busyStartNote(t))) {
        seen.mixed += 1;
        expect(items, file).toContainEqual(mixed);
      }
      const quality = nameQualityNote(t);
      if (quality) {
        seen.quality += 1;
        expect(words.split(/^.+?\.(?= |$)/.exec(quality)![0]).length, `${file}: once`).toBe(2);
      }
      const like = t.source.kind === "account" ? t.source.view.lookalike : null;
      if (like) {
        seen.lookalike += 1;
        const line = items.find((x) => x.line === "An address here looks almost like another one.");
        expect(line?.text, file).toContain(like.address);
        expect(line?.text, file).toContain(like.like);
      }
    }
    for (const [k, n] of Object.entries(seen)) expect(n, k).toBeGreaterThan(0);
  });
});

describe("where the rest is (ADR-0192)", () => {
  // The full report lists no transfers and not every place any more: only the Excel report does.
  it.each(traces)("sends nobody to the full report for what it no longer has: %s", (_name, view) => {
    const said = JSON.stringify(shortReport(view, {}, when).blocks);
    for (const x of said.match(/[^.;(]*full report[^.;)]*/gi) ?? []) expect(x).not.toMatch(/transfer|place|transaction|payment|smaller|lists|the rest/i);
  });
});
