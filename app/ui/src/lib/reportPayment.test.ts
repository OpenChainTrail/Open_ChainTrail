// What every report opens with and prints beside a share: the payment as on chain, a transfer's
// whole amount, a Low label's confidence, the busy address paid, and the build that made it.
import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView, Verification } from "../api/types";
import colonial from "../../fixtures/earlier/btc_trace_colonial.json";
import fanin from "../../fixtures/btc_trace_fanin.json";
import btcBackward from "../../fixtures/btc_trace_backward.json";
import silkroad from "../../fixtures/btc_trace_silkroad.json";
import hamas from "../../fixtures/tron_trace_hamas.json";
import sdny from "../../fixtures/tron_trace_sdny.json";
import { provenance } from "./export";
import { renderHtml } from "./html";
import { statusVersion, versionText } from "./madeWith";
import { toTrace } from "./model";
import { shortPdf } from "./pdfExport";
import { type Block, type ReportDoc, traceReport } from "./report";
import { busyStartNote } from "./busyStart";
import { busyReportLines, payerField, paymentLines } from "./reportPayment";
import { shortReport } from "./reportShort";
import { reportSheet, traceWorkbook } from "./workbook";
import { workbookFiles } from "./xlsx";

const when = new Date("2026-12-23T09:05:00Z");
const btc = colonial as unknown as TraceView;
const tron = hamas as unknown as AccountTraceView;

/** Every word of a document, in order. */
const said = (blocks: Block[]) => {
  const out: string[] = [];
  const walk = (v: unknown) => {
    if (typeof v === "string") out.push(v);
    else if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === "object" && !(v instanceof Uint8Array)) Object.values(v).forEach(walk);
  };
  walk(blocks);
  return out.join("\n");
};
const payment = (doc: ReportDoc) => {
  const at = doc.blocks.findIndex((b) => b.kind === "heading" && b.text.startsWith("The payment"));
  const f = doc.blocks[at + 1]!;
  if (f.kind !== "fields") throw new Error("no fields under the payment");
  return { at, rows: Object.fromEntries(f.rows.map((r) => [r.label, r.value])), after: doc.blocks[at + 2]! };
};

/** The recorded trace as if it had stopped at the address paid: a busy wallet, nothing followed. */
const stoppedAtStart = (() => {
  const r = tron.report;
  const stop = { reason: "error", detail: "the address has more than 2000 movements of USDT; raise the history limit" };
  const ends = tron.graph.nodes.filter((n) => JSON.stringify(n).includes(String((r.seed_to as { value?: string }).value ?? r.seed_to))).slice(0, 1);
  return {
    ...tron,
    graph: { nodes: ends, edges: [] },
    busy_start: {
      address: (r.seed_to as { value?: string }).value ?? r.seed_to,
      tx_count: 2529,
      token_transfer_count: 2160,
      claim: { kind: "inference", heuristic: "service.busy_wallet", confidence: "medium", evidence: ["address has 2529 transactions and 2160 token transfers (busy wallet)"] },
    },
    report: {
      ...r,
      flows: [],
      labels_seen: [],
      leads: [{ ...r.leads[0]!, address: r.seed_to, title: "Not followed", category: null, tx_hash: r.seed_tx, path: [r.seed_tx], hops: 0, amount: r.seed_amount, seed_equivalent: r.seed_amount, certain: r.seed_amount, mixed_in: null, claim: { kind: "fact", source: "TronGrid" }, kind: { kind: "unexplored", stop } }],
    },
  } as unknown as AccountTraceView;
})();

describe("the payment comes first, as the chain has it", () => {
  it.each([
    ["short", shortReport(btc, {}, when)],
    ["full", traceReport(btc, {}, when)],
  ])("date and time, amount, from, to and transaction id: %s report", (_, doc) => {
    const p = payment(doc);
    expect(p.at).toBe(1);
    expect(p.rows).toEqual({
      "Date and time": "2021-05-08 17:47 UTC",
      Amount: "74.99998307 BTC",
      From: "1DToN8Q6y31TGAz75Df729Bnujk6Xg7q5X",
      "To (output 1)": "bc1q7eqww9dmm9p48hx5yz5gcvmncu65w43wfytpsf",
      "Transaction id": "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264",
    });
  });

  it("is in the HTML file and on the Excel report sheet too", () => {
    const html = renderHtml(traceReport(btc, {}, when));
    expect(html.indexOf("The payment traced")).toBeGreaterThan(0);
    expect(html.indexOf("The payment traced")).toBeLessThan(html.indexOf("The answer"));
    const t = toTrace(btc);
    const sheet = JSON.stringify(traceWorkbook(t, {}, provenance(t, null, when), when, new Map()).sheets[0]!.rows);
    for (const x of ["2021-05-08 17:47 UTC", "1DToN8Q6y31TGAz75Df729Bnujk6Xg7q5X"]) expect(sheet).toContain(x);
  });

  it("never picks one sender from a Bitcoin transaction's many", () => {
    const t = toTrace(fanin as unknown as TraceView);
    const s = { ...t.starts[0]!, payers: { tx: "x", addresses: ["bc1a", "bc1b", "bc1c", "bc1d"], count: 40, unnamed_inputs: 0, newly_mined: false } };
    const p = payerField(t, s as never);
    expect(p.field).toEqual({ label: "From (40 addresses)", value: "bc1a\nbc1b\nbc1c\nand 37 more", mono: true });
    expect(p.note).toContain("Bitcoin does not record which of them paid which output.");
    expect(payerField(t, { ...s, payers: { ...s.payers, addresses: [], count: 0, newly_mined: true } } as never).field.value).toContain("block reward");
  });

  it("says a trace saved without the payer or the time does not hold them", () => {
    const old = payment(shortReport(btcBackward as unknown as TraceView, {}, when));
    expect(old.rows.From).toBe("not recorded in this trace; the transaction itself shows it");
    // Backward: the payment is what the trace went back from.
    expect(said(shortReport(btcBackward as unknown as TraceView, {}, when).blocks)).toContain("The payment traced back to its sources");
  });
});

describe("a transfer's whole amount beside the traced part of it", () => {
  it("stands in the transfers, what to ask for and the route, only where they differ", () => {
    const full = traceReport(tron, {}, when).blocks;
    const table = (name: string) => full.flatMap((b) => (b.kind === "table" && b.columns.some((c) => c.title === name) ? b.rows.map((r) => r.join("\n")) : []));
    const both = said(full).match(/23,605\.965105 USDT[^]*?of a 23,605\.985034 USDT transfer/);
    expect(both).not.toBeNull();
    expect(said(shortReport(tron, {}, when).blocks)).toContain("whole transfer on chain: 23,605.985034 USDT");
    // A transfer that is all traced says its amount once.
    const rows = table("Traced amount").concat(table("Amount"));
    expect(rows.length).toBeGreaterThan(0);
    for (const r of rows) {
      const m = /of a ([\d,.]+) \S+ transfer/.exec(r);
      if (m) expect(r.split(m[1]!).length).toBe(2);
    }
  });
});

describe("a Low label says so wherever its name is printed", () => {
  it.each([
    ["Bitcoin", btc, "DarkSide"],
    ["Tron, backward", sdny as unknown as AccountTraceView, "Defendant property"],
  ])("in the route and the graph: %s", (_, view, name) => {
    const full = traceReport(view, {}, when).blocks;
    const named = full
      .flatMap((b) => (b.kind === "route" ? b.steps : [])).map((s) => s.point.name).filter((n) => n.includes(name));
    expect(named.length).toBeGreaterThan(0);
    for (const n of named) expect(n).toMatch(/\(Low\)$/);
    const graph = full.find((b) => b.kind === "graph");
    if (graph?.kind !== "graph") throw new Error("no graph");
    expect(graph.picture.points.some((p) => p.lines.join(" ").includes("(Low)"))).toBe(true);
  });
});

describe("a trace that did not get past the address paid", () => {
  it.each([
    ["short", shortReport(stoppedAtStart, {}, when)],
    ["full", traceReport(stoppedAtStart, {}, when)],
  ])("names that address as the one to ask about, unidentified, and never counts nothing: %s", (_, doc) => {
    const text = said(doc.blocks);
    expect(text).toContain("The trace did not get past the address paid");
    expect(text).not.toMatch(/\b0 transfers|up to 0 steps/);
    expect(text).not.toContain("reached no exchange or other service that could be asked");
    expect(text).toMatch(/[Ff]ind out who runs it first/);
    const at = doc.blocks.findIndex((b) => b.kind === "heading" && /records|^Who to ask/i.test(b.text));
    const first = doc.blocks.slice(at).find((b) => b.kind === "table" || b.kind === "place");
    expect(first?.kind === "table" ? first.rows[0]!.join(" ") : first?.kind === "place" && first.address).toContain(toTrace(stoppedAtStart).starts[0]!.address!);
  });
});

describe("the short report's pages", () => {
  const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
  const answer: Verification = { chain: "bitcoin", scope: "answer", sources: ["mempool.space"], verified_at: 1_797_960_000, trace_tip: 1, transactions: { ...zero, checked: 3, proved: 3 }, spends: zero, addresses: zero, histories: zero, findings: [], gaps: [] };
  it("have the whole way or the graph, and the whole words for a check of the answer", async () => {
    // Drawn on two pages with the graph: the layout is asked for the same document.
    const made = await shortPdf(btc, { verification: answer, app: "0.1.0, build 67e3288" }, when);
    expect(made.pages).toBe(2);
    // The whole way is drawn, all six of its steps; the graph where a smaller trace leaves it room.
    expect(made.steps).toBeGreaterThanOrEqual(6);
    expect((await shortPdf(tron, {}, when)).picture).toBe("last");
    const points = shortReport(btc, { verification: answer }, when).blocks.find((b) => b.kind === "points");
    expect(points?.kind === "points" && points.items.at(-1)).toMatchObject({ line: "Were the facts checked? Answer's facts checked.", text: expect.not.stringContaining("…") });
  }, 60_000);
  it("point to no table the two pages do not have", () => {
    for (const v of [btc, tron, stoppedAtStart]) expect(said(shortReport(v, {}, when).blocks)).not.toMatch(/tables? below/);
  });
});

describe("the build a report names", () => {
  it("is the version and the short commit, or the version alone", () => {
    expect(versionText("0.1.0", "67e3288")).toBe("0.1.0, build 67e3288");
    expect(versionText("0.1.0+test.67e3288", "67e3288")).toBe("0.1.0, build 67e3288");
    expect(versionText("0.1.0", "")).toBe("0.1.0");
    expect(statusVersion(null)).toBeNull();
    for (const doc of [shortReport(btc, { app: "0.1.0, build 67e3288" }, when), traceReport(btc, { app: "0.1.0, build 67e3288" }, when)])
      expect(said(doc.blocks)).toContain("OpenChainTrail 0.1.0, build 67e3288");
  });
});

describe("the Excel report sheet", () => {
  it("has the report's look: a title band, ruled headings and fields, the answer on its wash", () => {
    const doc = traceReport(btc, {}, when);
    const sheet = reportSheet(doc);
    const styles = new Set(sheet.rows.flat().map((c) => (typeof c === "object" && c ? c.style : undefined)));
    for (const s of ["title", "heading", "cell", "figure", "callout-info"]) expect(styles).toContain(s);
    const files = new Map(workbookFiles([sheet], { title: "T", created: when }));
    const xml = files.get("xl/styles.xml")!;
    for (const colour of ["FF14283A", "FF2D6E8E", "FFE8F1F5"]) expect(xml).toContain(colour);
    const page = files.get("xl/worksheets/sheet1.xml")!;
    expect(page).toContain('showGridLines="0"');
    // The band and the rules run over every cell a line spans, not the first alone.
    expect(page).toMatch(/<c r="F1" s="\d+"\/>/);
  });
});

describe("a Bitcoin output paid by several senders", () => {
  it("is said to be from all of them, never one sender's transfer", () => {
    for (const v of [silkroad, colonial]) {
      const words = said(traceReport(v as unknown as TraceView, {}, when).blocks) + said(shortReport(v as unknown as TraceView, {}, when).blocks);
      expect(words).toContain("whole output on chain, from all senders together:");
      expect(words).not.toMatch(/whole transfer on chain|of a [\d,.]+ \S+ transfer/i);
      // In a table the cells hold a short mark; what it means is said once, over the table.
      for (const doc of [traceReport(v as unknown as TraceView, {}, when), shortReport(v as unknown as TraceView, {}, when, { steps: 1, services: 6 })])
        doc.blocks.forEach((b, i) => {
          if (b.kind !== "table" || !b.rows.some((r) => r.some((c) => /^of a .* output$/m.test(c)))) return;
          expect(b.rows.flat().some((c) => c.includes("whole output"))).toBe(false);
          const above = doc.blocks[i - 1]!;
          expect(above.kind === "text" && above.text).toContain("paid by all of its senders together");
        });
    }
  });
});

describe("the payment as lines to copy", () => {
  it("has the transaction, the amount and the time", () => {
    const t = toTrace(tron);
    const lines = paymentLines(t).join("\n");
    expect(lines).toContain(t.starts[0]!.txid);
    expect(lines).toContain(t.starts[0]!.address!);
    expect(lines).toMatch(/Amount: [\d,.]+ USDT/);
    expect(lines).toMatch(/Date and time: 20\d\d-/);
  });
});

describe("a busy address that was paid is what to report", () => {
  it("the copied lines hold the payment and that address, not an end past it", () => {
    const t = toTrace(stoppedAtStart);
    const n = busyStartNote(t)!;
    const lines = busyReportLines(t, n);
    expect(lines.slice(0, paymentLines(t).length)).toEqual(paymentLines(t));
    expect(lines).toContain(`Report first: the address paid, ${n.found.address}`);
    expect(lines.join("\n")).toContain("(inferred)");
    expect(lines.at(-1)).toMatch(/^No label names it: .* Whoever runs it can say whose account this payment went to\.$/);
    // Where the label data names it, it is not said to have no name.
    const claim = { kind: "attribution", source: "a-pack", confidence: "medium" } as never;
    const named = { ...t, startLabels: [{ address: n.found.address, entity: "Example Exchange", category: "exchange", claim }] } as typeof t;
    expect(busyReportLines(named, n).at(-1)).toMatch(/^A label names it: labelled “Example Exchange” .*a lead, not proof/);
  });
  it("the report's answer box says so before any share, in the full and the short report", () => {
    const past = { ...tron, busy_start: stoppedAtStart.busy_start } as AccountTraceView;
    const a = shortReport(past, {}, when).blocks.find((b) => b.kind === "answer");
    expect(a?.kind === "answer" && a.figure).toContain("An estimated share, past a busy wallet: report the address paid first.");
    for (const doc of [traceReport(past, {}, when)]) {
      const box = doc.blocks.flatMap((b) => (b.kind === "callout" && /as estimated shares/.test(b.text) ? [b.text] : []));
      expect(box).toHaveLength(1);
      expect(box[0]).toMatch(/^Report the address (you )?paid first\. Past it, as estimated shares: /);
    }
    expect(JSON.stringify(traceReport(tron, {}, when).blocks)).not.toContain("paid first. Past it");
  });
});

describe("a route is counted in transfers, never in a second kind of step", () => {
  it.each([["Bitcoin", btc], ["Tron", tron], ["several senders", silkroad as unknown as TraceView]] as const)("%s: the short report without its picture", (_, v) => {
    for (const services of [0, 6]) {
      const words = said(shortReport(v, {}, when, { steps: 0, services }).blocks);
      expect(words).toMatch(/(runs from .*: |reached it by |came from it by )(the payment itself and )?\d+ transfers?/);
      expect(words).not.toMatch(/ in \d+ steps?\. The full report/);
    }
  });
});
