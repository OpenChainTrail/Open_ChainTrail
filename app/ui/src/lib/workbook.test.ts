import { describe, expect, it } from "vitest";
import type { AccountTraceView, CaseFile, CaseTraceView, TraceView } from "../api/types";
import forward from "../../fixtures/btc_trace_forward.json";
import bridge from "../../fixtures/eth_trace_bridge.json";
import exchange10 from "../../fixtures/eth_trace_exchange10.json";
import { caseChecks } from "./caseChecks";
import { leadsTable, provenance } from "./export";
import { toTrace } from "./model";
import { type Block, traceReport } from "./report";
import { ALL_SECTIONS, type ReportSection } from "./reportSections";
import { ALL_LEADS, WORKBOOK_GUIDE, caseWorkbook, columnTitle, excelTime, reportSheet, summaryBlocks, traceWorkbook } from "./workbook";
import { crc32, writeXlsx } from "./xlsx";
import { sheetRows, unzip } from "./xlsxRead.test-util";

const btc = forward as unknown as TraceView;
const eth = exchange10 as unknown as AccountTraceView;
const crossChain = bridge as unknown as AccountTraceView;
const when = new Date(1_764_100_000_000);

/** Every text a block prints. */
function texts(blocks: Block[]): string[] {
  return blocks.flatMap((b) => {
    switch (b.kind) {
      case "lead":
        return [b.made, b.report, ...b.facts.flatMap((x) => [x.label, x.value, x.more]), ...b.notes];
      case "split":
        return b.rows.flatMap((r) => [r.name, ...(r.chip ? [r.chip] : []), r.what, r.when, r.share, r.amount]).filter(Boolean);
      case "next":
        return [b.bold, b.text].filter(Boolean);
      case "strip":
        return b.points.flatMap((x, i) => [x.name, x.note, b.links[i]?.over ?? "", b.links[i]?.under ?? ""]).filter(Boolean);
      case "pay":
        return [b.n, b.title, b.figure, ...b.rows.flatMap((r) => [r.label, r.value]), b.note].filter(Boolean);
      case "lines":
        return [...b.columns.map((c) => c.title), ...b.rows.flat()];
      case "ask":
        return [b.question, b.text, ...b.rows.flatMap((r) => [r.label, r.value]), ...b.asks];
      case "title":
      case "heading":
      case "text":
        return [b.text];
      case "cover":
        return [b.title, b.subtitle, ...b.meta.flatMap((m) => [m.label, m.value])];
      case "stats":
        return b.items.flatMap((x) => [x.label, x.value, x.detail]);
      case "callout":
        return [b.text];
      case "fields":
        return b.rows.flatMap((r) => [r.label, r.value]);
      case "list":
        return b.items.map((i) => `- ${i}`);
      case "table":
        return [...b.columns.map((c) => c.title), ...b.rows.flat()];
      case "place":
        return [`${b.n}. ${b.title}`, b.figure, [b.address, b.meta, ...b.lines.map((l) => `${l.label}: ${l.text}`)].filter((x) => x !== null).join("\n")];
      case "answer":
        return [b.text, ...(b.figure ? [b.figure] : []), ...b.rows.flatMap((r) => [r.name, r.share, [r.amount, r.detail].filter(Boolean).join("; ")])];
      case "points":
        return b.items.map((x) => `- ${[x.line, x.text].filter(Boolean).join(" ")}`);
      case "note":
        return [b.title, b.text];
      case "bars":
        return b.rows.flatMap((r) => [r.label, r.share, r.detail]);
      case "route":
        // A route is a table on the sheet: its title, then a row per transfer.
        return [b.title, ...b.steps.flatMap((s) => (s.link ? [s.link.amount] : []))];
      case "graph":
        return [b.title];
      case "image":
        return [b.title];
      case "contents":
        return [];
      case "pagebreak":
        return [];
    }
  });
}

/** The workbook written and read back: each sheet's name and rows. */
function readBack(sheets: Parameters<typeof writeXlsx>[0]): Map<string, (string | number | null)[][]> {
  const files = unzip(writeXlsx(sheets, { title: "t", created: when }), crc32);
  const names = [...files.get("xl/workbook.xml")!.matchAll(/<sheet name="([^"]+)"/g)].map((m) => m[1]!);
  return new Map(names.map((n, i) => [n, sheetRows(files.get(`xl/worksheets/sheet${i + 1}.xml`)!)]));
}

const cellTexts = (rows: (string | number | null)[][]) => rows.flat().filter((c): c is string => typeof c === "string");

describe("a trace's workbook", () => {
  for (const [name, view] of [
    ["Bitcoin", btc],
    ["Ethereum", eth],
    ["a cross-chain Ethereum trace", crossChain],
  ] as const) {
    it(`holds the report's answer and key figures, and every lead, transfer and label of ${name}`, () => {
      const t = toTrace(view);
      const meta = provenance(t, null, when);
      const { doc, sheets } = traceWorkbook(t, {}, meta, when);
      const book = readBack(sheets);
      expect([...book.keys()]).toEqual(["Report", "Leads", "Small branches", "Transfers", "Labels", ALL_LEADS]);
      // The report sheet says the report's answer and key figures in the report's words and
      // order; the prose is the PDF's and the HTML report's.
      const shown = cellTexts(book.get("Report")!);
      const summary = summaryBlocks(doc.blocks);
      expect(summary.map((b) => b.kind)).toEqual(expect.arrayContaining(["cover", "stats", "callout", "bars"]));
      let at = 0;
      for (const s of texts(summary)) {
        const k = shown.indexOf(s, at);
        expect(k, `report text missing or out of order: ${s.slice(0, 80)}`).toBeGreaterThanOrEqual(0);
        at = k;
      }
      expect(shown).not.toContain("Record: what this trace was made with");
      expect(shown).not.toContain("Accounting");
      for (const g of WORKBOOK_GUIDE) expect(shown).toContain(g);
      expect(shown).toContain(doc.footer);
      // Its title row stays in view.
      expect(sheets[0]!.freeze).toBe(1);
      expect(unzip(writeXlsx(sheets, { title: "t", created: when }), crc32).get("xl/worksheets/sheet1.xml")).toContain('<pane ySplit="1" topLeftCell="A2"');
      // The leads: the CSV's columns and cells, amounts exact text, shares and hops numbers.
      const table = leadsTable(t, meta);
      const leads = book.get(ALL_LEADS)!;
      // A share is written as a percentage, in every row of the sheet.
      const sheet = sheets.find((x) => x.name === ALL_LEADS)!;
      const shareAt = leads[0]!.indexOf(columnTitle("share_of_traced"));
      for (const r of sheet.rows.slice(1)) expect(r[shareAt]).toMatchObject({ style: expect.stringMatching(/^percent/) });
      // The first sheet of them holds what a reader asks, few enough columns to print, largest first.
      const key = book.get("Leads")!;
      expect(key).toHaveLength(leads.length);
      expect(key[0]!.length).toBeLessThanOrEqual(12);
      expect(leads[0]).toEqual(expect.arrayContaining(key[0]!));
      const shares = key.slice(1).map((r) => Number(r[key[0]!.indexOf(columnTitle("share_of_traced"))] ?? 0));
      expect(shares).toEqual([...shares].sort((a, b) => b - a));
      // Beside each amount the same as a number, to sort and to add up.
      const amount = table.header.findIndex((h) => h === "amount" || h === "amount_btc");
      const title = columnTitle(table.header[amount]!);
      expect(leads[0]).toEqual(table.header.map(columnTitle).flatMap((h, i) => (i === amount ? [h, `${title}, rounded`] : [h])));
      const place = (c: number) => (c > amount ? c + 1 : c);
      expect(leads).toHaveLength(table.rows.length + 1);
      const share = table.header.indexOf("share_of_traced");
      table.rows.forEach((r, i) => {
        const row = leads[i + 1]!;
        r.forEach((v, c) => {
          if (c === share) expect(row[place(c)]).toBe(Number(v));
          else if (table.header[c]!.endsWith("_utc") && v !== "") expect(row[place(c)]).toBe(excelTime(String(v)));
          else if (table.header[c] === "confidence" && v !== "") expect(String(row[place(c)]).toLowerCase()).toBe(v);
          else expect(row[place(c)] ?? "").toBe(v);
        });
        expect(row[amount + 1]).toBe(Number(r[amount]));
      });
      expect(book.get("Transfers")).toHaveLength(t.flows.length + 1);
      expect(book.get("Small branches")).toHaveLength(t.smallBranches.length + 1);
      expect(book.get("Labels")).toHaveLength(t.labelsSeen.length + 1);
    });
  }

  it("adds up to the traced amount from its exact amounts (leads + fees + small branches)", () => {
    for (const view of [btc, eth]) {
      const t = toTrace(view);
      const { sheets } = traceWorkbook(t, {}, provenance(t, null, when), when);
      const leads = readBack(sheets).get(ALL_LEADS)!;
      const col = leads[0]!.indexOf(columnTitle(t.chain === "bitcoin" ? "amount_btc" : "seed_equivalent"));
      const decimals = t.seedAsset.decimals;
      const units = (s: string) => {
        const neg = s.startsWith("-");
        const [w, f = ""] = s.replace("-", "").split(".");
        const v = BigInt(w!) * 10n ** BigInt(decimals) + BigInt((f + "0".repeat(decimals)).slice(0, decimals) || "0");
        return neg ? -v : v;
      };
      const total = leads.slice(1).reduce((a, r) => a + units(String(r[col])), 0n);
      if (t.rule !== "poison") expect(total).toBe(t.seedAmount);
    }
  });

  it("keeps an amount's every digit (more than a spreadsheet number holds)", () => {
    const t = toTrace(crossChain);
    expect(t.seedAsset.decimals).toBe(18);
    const { sheets } = traceWorkbook(t, {}, provenance(t, null, when), when);
    const book = readBack(sheets);
    const digits = (v: unknown) => String(v).replace(/[.-]/g, "").replace(/^0+/, "").length;
    let longest = 0;
    for (const name of ["Leads", "Transfers"]) {
      const rows = book.get(name)!;
      const col = rows[0]!.indexOf("Amount");
      for (const r of rows.slice(1)) {
        expect(typeof r[col]).toBe("string");
        longest = Math.max(longest, digits(r[col]));
      }
    }
    expect(longest).toBeGreaterThan(15);
  });

  it("leaves the investigator's notes to the PDF and the HTML report, and says so", () => {
    const t = toTrace(btc);
    const ctx = { caseTitle: "C", caseNotes: "My note on the case", traceNote: "My note on the trace" };
    const { sheets } = traceWorkbook(t, ctx, provenance(t, null, when), when);
    const shown = cellTexts(readBack(sheets).get("Report")!);
    expect(shown).not.toContain("My note on the case");
    expect(shown.some((s) => s.includes("the verification of the facts and the notes) is in the PDF and the HTML report"))).toBe(true);
    // Since ADR-0192 those two have neither the accounting nor every lead's path.
    expect(shown.some((s) => /accounting|every lead's details/.test(s) && /is in the PDF/.test(s))).toBe(false);
    expect(texts(traceReport(t, ctx, when).blocks)).toContain("My note on the case");
  });

  it("keeps a trace's warnings with its key figures", () => {
    const blocks: Block[] = [
      { kind: "cover", title: "Trace report", subtitle: "s", meta: [] },
      { kind: "text", style: "warn", text: "Partial: stopped early" },
      { kind: "stats", items: [] },
      { kind: "heading", level: 2, text: "The address paid is a busy wallet" },
      { kind: "text", style: "warn", text: "Busy wallet" },
      { kind: "text", text: "What it means, at length" },
      { kind: "heading", level: 2, text: "The answer" },
      { kind: "callout", tone: "info", text: "Headline" },
      { kind: "text", style: "small", text: "How to read the bars" },
      { kind: "heading", level: 2, text: "Accounting" },
      { kind: "text", style: "warn", text: "A warning deep in the report" },
      { kind: "heading", level: 1, text: "Method: the rules" },
      { kind: "text", text: "Prose" },
    ];
    expect(summaryBlocks(blocks)).toEqual([blocks[0], blocks[1], blocks[2], blocks[3], blocks[4], blocks[6], blocks[7], blocks[8]]);
  });
});

describe("a case's workbook", () => {
  const entry = (id: string, view: TraceView | AccountTraceView) => {
    const t = toTrace(view);
    return {
      id,
      kind: t.chain === "bitcoin" ? ("bitcoin" as const) : ("account" as const),
      title: `Trace ${id}`,
      note: `Note on ${id}`,
      saved_at: 1_764_000_000,
      chain: t.chain,
      direction: t.direction,
      seed: t.seed,
      seed_amount: t.seedAmount.toString(),
      symbol: t.seedAsset.symbol,
      decimals: t.seedAsset.decimals,
      leads: t.leads.length,
      endpoints: 0,
      partial: false,
      generated_at: view.generated_at ?? 0,
      tip_height: null,
      label_digest: null,
      app_version: null,
      continued_from: null,
      request: { txid: "x", direction: t.direction },
    };
  };
  const file: CaseFile = {
    format: "chaintrail-case",
    version: 2,
    id: "2026-11-30-abc123",
    title: "Workbook",
    notes: "Secret case note",
    created_at: 1_764_000_000,
    updated_at: 1_764_000_100,
    next_trace: 4,
    traces: [entry("t1", btc), entry("t2", eth), entry("t3", btc)],
    annotations: [],
    next_finding: 1,
    findings: [],
    next_bookmark: 1,
    bookmarks: [],
  };
  const saved = (id: string, view: TraceView | AccountTraceView): CaseTraceView => ({
    case_id: file.id,
    case_title: file.title,
    entry: file.traces.find((e) => e.id === id)!,
    request: { txid: "x", direction: "forward" },
    view,
    view_state: null,
  });
  // t3 could not be read.
  const traces = [saved("t1", btc), saved("t2", eth)];
  const data = { traces, verifications: null, checks: caseChecks(file, traces, null), appVersion: "0.4.0" };

  it("has each table once for every trace that could be read, with the trace on each row", () => {
    const { sheets } = caseWorkbook(file, data, undefined, when);
    const book = readBack(sheets);
    const leads = book.get(ALL_LEADS)!;
    expect(book.get("Leads")![0]![0]).toBe("Trace");
    expect(leads[0]![0]).toBe("Trace");
    // Bitcoin's and Ethereum's columns are both there.
    expect(leads[0]).toContain("Amount (BTC)");
    expect(leads[0]).toContain("Seed equivalent");
    const ids = leads.slice(1).map((r) => r[0]);
    expect(ids.filter((x) => x === "t1")).toHaveLength(leadsTable(btc).rows.length);
    expect(ids.filter((x) => x === "t2")).toHaveLength(leadsTable(eth).rows.length);
    expect(ids).not.toContain("t3");
    expect(cellTexts(book.get("Report")!)).toContain("This saved trace could not be read, so it is not in this report.");
    const transfers = book.get("Transfers")!;
    expect(transfers).toHaveLength(toTrace(btc).flows.length + toTrace(eth).flows.length + 1);
  });

  it("leaves out what the investigator left out of the report", () => {
    const without = (...parts: ReportSection[]) => {
      const sections = new Set([...ALL_SECTIONS].filter((x) => !parts.includes(x)));
      return readBack(caseWorkbook(file, data, sections, when).sheets);
    };
    expect(cellTexts(readBack(caseWorkbook(file, data, undefined, when).sheets).get("Report")!).some((s) => s.startsWith("Left out of this report"))).toBe(false);
    const noNotes = without("notes");
    expect([...noNotes.values()].flatMap(cellTexts).some((s) => s.includes("Secret case note"))).toBe(false);
    expect(cellTexts(noNotes.get("Report")!).some((s) => s.startsWith("Left out of this report: Case notes."))).toBe(true);
    expect([...without("leads").keys()]).toEqual(["Report", "Transfers", "Labels"]);
    expect([...without("transfers").keys()]).toEqual(["Report", "Leads", "Small branches", "Labels", ALL_LEADS]);
    expect([...without("lead_details").keys()]).toEqual(["Report", "Leads", "Small branches", "Transfers", "Labels", ALL_LEADS]);
    expect([...without("labels").keys()]).toEqual(["Report", "Leads", "Small branches", "Transfers", ALL_LEADS]);
  });

  it("lays the report's tables out in columns and breaks pages between traces", () => {
    const { doc, sheets } = caseWorkbook(file, data, undefined, when);
    const sheet = reportSheet(doc);
    expect(sheet.breaks!.length).toBe(doc.blocks.filter((b) => b.kind === "pagebreak").length);
    expect(sheets[0]!.landscape).toBe(true);
  });
});

describe("a time in the workbook", () => {
  it("is a spreadsheet's own, to the minute, and other text stays text", () => {
    expect(excelTime("1970-01-01 00:00 UTC")).toBe(25_569);
    expect(excelTime("2021-05-08 12:00 UTC")).toBe(44_324.5);
    for (const text of ["", "–", "Time not known", "2021-05-08"]) expect(excelTime(text)).toBeNull();
  });
});
