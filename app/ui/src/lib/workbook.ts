// What an Excel export holds (ADR-0037): the report's answer and key figures (ADR-0067:
// the opening of the same blocks as the PDF and the HTML file, `summaryBlocks`; the
// prose stays in those two), then the trace's data as tables to sort, filter and add up: every
// lead (the CSV's columns), every transfer the trace followed, the small branches it did not
// follow and the labels it met. A case's workbook has each table once for all its saved traces,
// with the trace on every row, and leaves out the parts the investigator left out of the report.
//
// Amounts are exact decimal text, never spreadsheet numbers: a spreadsheet keeps 15
// significant digits, and an amount in wei has up to 27. Hops and shares are numbers.

import type { CaseFile } from "../api/types";
import { type CaseReportData } from "./caseReportData";
import { isDemo } from "./demo";
import { importedMark } from "./imported";
import { caseReportDoc } from "./caseReportDoc";
import { type Provenance, leadsTable, provenance } from "./export";
import { formatUtc, plainUnits } from "./format";
import type { AnyTrace } from "./graph";
import { CONFIDENCE_NAMES, categoryName, describeClaim } from "./meaning";
import { stepOf, type Trace, changeAlsoEnd, LABEL_PLACE_WORDS, labelPlace, labelRecord, severalStarts, toTrace, traceLabels } from "./model";
import { isStartsNote, startRows } from "./starts";
import { labelCaution, labelStatement } from "./labelBasis";
import { ABOUT_HEADING } from "./reportAbout";
import { flowRoleText } from "./reportParts";
import { isPaymentHeading } from "./reportPayment";
import { type Block, type ReportDoc, type TraceContext, traceReport } from "./report";
import { type ReportSection } from "./reportSections";
import type { Cell, CellStyle, Sheet } from "./xlsx";
import { fetchedPacks, packFrom } from "./labelUpdate";

/** Said under the title of every workbook. */
export const WORKBOOK_GUIDE = [
  "This workbook holds the report's answer and key figures (this sheet) and the trace data as tables on the next sheets: Leads, Transfers, Small branches and Labels, and last every column kept for each lead. The rest of the report (what was traced, the record of what it was made with, the verification of the facts, the accounting, every lead's details and path, the method and the notes) is in the PDF and the HTML report, made from the same trace.",
  "Every amount is exact decimal text in its asset (spreadsheet numbers keep only 15 significant digits, so an amount is never stored as one). The column after it, \"rounded\", holds it as a number, to sort and add up: a sum of it is rounded too. Shares and counts of steps are numbers.",
];

/** Said where the PDF and the HTML report have a picture. */
export const PICTURE_ELSEWHERE =
  "This picture is in the PDF and the HTML report. Everything it draws is in this workbook as rows: the leads, and every transfer on the Transfers sheet.";

/** Columns of the report sheet: labels, then values over the rest. */
const REPORT_WIDTHS = [30, 46, 34, 18, 18, 38];
const SPAN = REPORT_WIDTHS.length;

const TEXT_STYLE: Record<NonNullable<Extract<Block, { kind: "text" }>["style"]>, CellStyle> = {
  normal: "wrap",
  bold: "bold",
  small: "small",
  warn: "warn",
};

/** Parts of a trace's opening whose warning the report sheet keeps (ADR-0066's busy start). */
const OPENING_PARTS = /^The address paid is a busy wallet$/;

/** The headings an answer stands under: one trace's, a case's first page and each payment's own. */
const ANSWERS = /^(?:The answers?\b|The payments at a glance$|Payment \d+ \(trace )/;
/** What stands under it, on the same page. */
const ANSWER_PARTS = /^(?:Who to ask|What to know before)/;

/** The blocks of the report sheet: the cover, what was left out, the details the
 * person making the report gave for its first page (ADR-0068 point 9), and for each trace its
 * warnings, key figures and answer, in the report's own words and order. Everything
 * else is prose for the PDF and the HTML report, or rows on the data sheets. */
export function summaryBlocks(blocks: Block[]): Block[] {
  const out: Block[] = [];
  // Headings wait until something under them is kept.
  let pending: Block[] = [];
  /** Where the blocks are: a trace's opening (before its first part), the answers, the person's
   * own details for the first page (ADR-0068 point 9), or elsewhere. */
  let at: "opening" | "payment" | "answer" | "about" | "other" = "opening";
  /** A case report's answers name each trace's payment: once is enough on this sheet. */
  let paymentsSaid = false;
  const keep = (b: Block) => {
    out.push(...pending, b);
    pending = [];
  };
  for (const b of blocks) {
    switch (b.kind) {
      case "cover":
      case "title":
        out.push(b);
        break;
      case "heading":
        if (b.level === 1) {
          pending = [b];
          at = "opening";
        } else if (b.level === 2 && b.text === ABOUT_HEADING) {
          pending = [...pending, b];
          at = "about";
        } else if (b.level === 2 && isPaymentHeading(b.text)) {
          at = paymentsSaid ? "opening" : "payment";
          if (!paymentsSaid) pending = [...pending, b];
        } else if (b.level === 2 && at !== "answer" && at !== "other" && OPENING_PARTS.test(b.text)) {
          pending = [...pending, b];
          at = "opening";
        } else if (b.level === 2 && (ANSWERS.test(b.text) || (at === "answer" && ANSWER_PARTS.test(b.text)))) {
          pending = [...pending, b];
          at = "answer";
          if (b.text.startsWith("Payment ")) paymentsSaid = true;
        } else if (b.level === 3 && at === "answer") {
          pending = [...pending.filter((x) => !(x.kind === "heading" && x.level === 3)), b];
          paymentsSaid = true;
        } else at = "other";
        break;
      case "stats":
      case "answer":
        keep(b);
        break;
      case "place":
      case "points":
        if (at === "answer") keep(b);
        break;
      case "callout":
      case "bars":
        if (at !== "other") keep(b);
        break;
      case "fields":
      case "note":
      case "table":
        if (at === "about" || at === "payment" || at === "answer") keep(b);
        break;
      case "text":
        if (b.style === "bold" && b.text.startsWith("Left out of this report")) keep(b);
        else if (at === "about" || at === "payment") keep(b);
        else if (at !== "other" && (b.style === "warn" || (at === "answer" && (b.style === "small" || isStartsNote(b.text))))) keep(b);
        break;
      default:
        break;
    }
  }
  return out;
}

/** The report sheet: the report's answer and key figures (`summaryBlocks`), its title row kept
 * in view. */
export function summarySheet(doc: ReportDoc): Sheet {
  return { ...reportSheet({ ...doc, blocks: summaryBlocks(doc.blocks) }), freeze: 1 };
}

/** The report's blocks as rows of one sheet, in their order. */
export function reportSheet(doc: ReportDoc): Sheet {
  const rows: Cell[][] = [];
  const breaks: number[] = [];
  const line = (v: string, style: CellStyle) => rows.push([{ v, style, span: SPAN }]);
  let guided = false;
  for (const b of doc.blocks) {
    switch (b.kind) {
      case "title":
        line(b.text, "title");
        if (!guided) {
          for (const g of WORKBOOK_GUIDE) line(g, "small");
          guided = true;
        }
        break;
      case "cover":
        line(b.title, "title");
        if (!guided) {
          for (const g of WORKBOOK_GUIDE) line(g, "small");
          guided = true;
        }
        line(b.subtitle, "bold");
        for (const m of b.meta) rows.push([{ v: m.label, style: "label" }, { v: m.value, style: "cell", span: SPAN - 1 }]);
        break;
      case "stats":
        rows.push([]);
        for (const x of b.items) rows.push([{ v: x.label, style: "figureLabel" }, { v: x.value, style: "figure" }, { v: x.detail, style: "figureText", span: SPAN - 2 }]);
        break;
      case "callout":
        line(b.text, `callout-${b.tone}`);
        break;
      case "graph":
      case "image":
        // A picture does not fit a sheet's cells: the sheets hold what it draws.
        rows.push([]);
        line(b.title, "heading");
        line(PICTURE_ELSEWHERE, "small");
        break;
      case "contents":
        // A sheet has no pages to point to.
        break;
      case "heading":
        if (b.level <= 2 && rows.length > 0) rows.push([]);
        line(b.text, "heading");
        break;
      case "text":
        line(b.text, TEXT_STYLE[b.style ?? "normal"]);
        break;
      case "fields":
        for (const f of b.rows) rows.push([{ v: f.label, style: "label" }, { v: f.value, style: f.mono ? "cellMono" : "cell", span: SPAN - 1 }]);
        break;
      case "list":
        for (const item of b.items) line(`- ${item}`, b.mono ? "mono" : "wrap");
        break;
      case "table":
        rows.push(b.columns.map((c): Cell => ({ v: c.title, style: "header" })));
        for (const r of b.rows) rows.push(r.map((v, i): Cell => ({ v, style: b.columns[i]?.mono ? "cellMono" : "cell" })));
        break;
      case "place":
        rows.push([{ v: `${b.n}. ${b.title}`, style: "label" }, { v: b.figure, style: "cell" }, { v: [b.address, b.meta, ...b.lines.map((l) => `${l.label}: ${l.text}`)].filter((x) => x !== null).join("\n"), style: "cell", span: SPAN - 2 }]);
        break;
      case "answer":
        line(b.text, "bold");
        if (b.figure) line(b.figure, "wrap");
        for (const r of b.rows) rows.push([{ v: r.name, style: "figureText" }, { v: r.share, style: "figure" }, { v: [r.amount, r.detail].filter(Boolean).join("; "), style: "figureText", span: SPAN - 2 }]);
        break;
      case "points":
        for (const x of b.items) line(`- ${[x.line, x.text].filter(Boolean).join(" ")}`, "wrap");
        break;
      case "note":
        line(b.title, "label");
        line(b.text, "note");
        break;
      case "bars":
        for (const r of b.rows) rows.push([{ v: r.label, style: "figureText" }, { v: r.share, style: "figure" }, { v: r.detail, style: "figureText", span: SPAN - 2 }]);
        break;
      case "route": {
        // The route as a table: a picture does not fit a sheet's cells (ADR-0047).
        line(b.title, "bold");
        rows.push(["Order", "From", "To", "Traced amount", "What", "Time and transaction"].map((v): Cell => ({ v, style: "header" })));
        let step = 0;
        b.steps.forEach((s, i) => {
          const next = b.steps[i + 1];
          // Steps of the path left out here: said in a row of its own, in the picture's words.
          if (!s.link && next && s.gap) line(s.gap, "small");
          if (!s.link || !next) return;
          step += 1;
          const at = (p: typeof s.point) => (p.address ? `${p.name}\n${p.address}` : p.name);
          rows.push([
            { v: String(step), style: "cell" },
            { v: at(s.point), style: "cell" },
            { v: at(next.point), style: "cell" },
            { v: s.link.amount, style: "cell" },
            { v: `${s.link.what} (${s.link.basis})${s.link.inferred ? "; not wholly an on-chain fact" : ""}`, style: "cell" },
            { v: `${s.link.when}\n${s.link.tx}`, style: "cellMono" },
          ]);
        });
        for (const n of b.notes) line(n, "small");
        break;
      }
      case "pagebreak":
        if (rows.length > 0) breaks.push(rows.length);
        break;
    }
  }
  rows.push([]);
  line(doc.footer, "small");
  return { name: "Report", widths: REPORT_WIDTHS, rows, breaks, landscape: true, fitRows: true, page: true };
}

/** A table: its header and rows. */
interface Table {
  header: string[];
  rows: Cell[][];
}

/** Tables of several traces as one, with the trace on every row; columns that only some
 * traces have (Bitcoin's, Ethereum's) are each in the union, empty where they do not apply. */
function joinTables(parts: { id: string | null; table: Table }[], numeric: ReadonlySet<string>): Table {
  const multi = parts.some((p) => p.id !== null);
  const header: string[] = multi ? ["trace"] : [];
  for (const p of parts) for (const h of p.table.header) if (!header.includes(h)) header.push(h);
  const rows: Cell[][] = [];
  for (const p of parts) {
    const at = p.table.header.map((h) => header.indexOf(h));
    for (const r of p.table.rows) {
      const row: Cell[] = new Array(header.length).fill(null);
      if (multi) row[0] = p.id ?? "";
      r.forEach((v, i) => {
        const name = p.table.header[i] ?? "";
        const col = at[i] ?? -1;
        if (col < 0) return;
        row[col] = numeric.has(name) && typeof v === "string" && v !== "" && Number.isFinite(Number(v)) ? Number(v) : v;
      });
      rows.push(row);
    }
  }
  return { header, rows };
}

/** Titles that are not just the column's id with spaces. */
const COLUMN_TITLES: Readonly<Record<string, string>> = {
  amount_btc: "Amount (BTC)",
  amount_btc_rounded: "Amount (BTC), rounded",
  amount_rounded: "Amount, rounded",
  traced_rounded: "Traced, rounded",
  whole_transfer: "Whole transfer on chain",
  time_utc: "Time (UTC)",
  first_seen_utc: "First seen (UTC)",
  identified_by: "Identified by (a later transaction)",
  taken_utc: "Taken (UTC)",
  sha256_as_taken: "SHA-256 as taken",
  source_url: "Source URL",
  as_of: "As of",
  hop: "Step",
  hops: "Steps from the start",
  at_least_traced_whatever_the_rule: "At least traced, whatever the rule",
};

/** The heading a data sheet shows over a column. The ids (the CSV's names) stay what the code
 * and the CSV use; only the sheet's first row is written for a person. */
export function columnTitle(id: string): string {
  const known = COLUMN_TITLES[id];
  if (known) return known;
  const words = id.replace(/_/g, " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/** Amount columns followed by the same amount as a number. */
const ROUNDED = new Set(["amount", "amount_btc", "traced"]);

/** The table with a number beside each amount, to sort and to add up; the exact text stays. */
function withNumbers(t: Table): Table {
  const at = new Set(t.header.flatMap((h, i) => (ROUNDED.has(h) ? [i] : [])));
  if (at.size === 0) return t;
  const number = (v: Cell): Cell => (typeof v === "string" && /^\d+(\.\d+)?$/.test(v) ? Number(v) : "");
  return {
    header: t.header.flatMap((h, i) => (at.has(i) ? [h, `${h}_rounded`] : [h])),
    rows: t.rows.map((r) => r.flatMap((v, i) => (at.has(i) ? [v, number(v)] : [v]))),
  };
}

/** A cell as a person reads it in a spreadsheet: a share as a percentage, a time as a date that
 * sorts, a confidence with its capital. The CSV keeps the plain values. */
function shown(column: string, v: Cell): Cell {
  if (column === "share_of_traced" && typeof v === "number") return { v, style: "percent" };
  if (column === "confidence" && typeof v === "string") return v.charAt(0).toUpperCase() + v.slice(1);
  if (column.endsWith("_utc") && typeof v === "string") {
    const at = excelTime(v);
    return at === null ? v : { v: at, style: "time" };
  }
  return v;
}

/** "2021-05-08 14:30 UTC" as a spreadsheet's own time (days since 1899-12-30); null: not one. */
export function excelTime(text: string): number | null {
  const m = /^(\d{4})-(\d\d)-(\d\d) (\d\d):(\d\d) UTC$/.exec(text);
  if (!m) return null;
  const [y, mo, d, h, min] = m.slice(1).map(Number) as [number, number, number, number, number];
  return Date.UTC(y, mo - 1, d, h, min) / 86_400_000 + 25_569;
}

/** A data sheet: header row frozen and filtered, widths from the content. */
function dataSheet(name: string, exact: Table): Sheet {
  const t = withNumbers(exact);
  const titles = t.header.map(columnTitle);
  const widths = titles.map((h, i) => {
    let w = h.length + 2;
    for (const r of t.rows.slice(0, 200)) {
      const v = r[i];
      const s = v === null || v === undefined ? "" : typeof v === "object" ? String(v.v) : t.header[i] === "share_of_traced" ? "100.00%" : String(v);
      w = Math.max(w, Math.min(s.length + 2, 60));
    }
    return Math.min(60, Math.max(8, w));
  });
  return { name, header: true, widths, rows: [titles, ...t.rows.map((r) => r.map((v, i) => shown(t.header[i]!, v)))] };
}

/** Columns written as numbers. */
const NUMERIC = new Set(["hops", "hop", "share_of_traced", "output"]);

/** Said in the Pictures sheet's last column: a sheet holds no picture. */
export const PICTURE_IN_REPORTS = "In the PDF and HTML reports, at this place";

/** The investigator's pictures (ADR-0075) in the order the report prints them, each with the
 * part it is in, its caption, their words and its fingerprint; null when the report has none. */
export function picturesSheet(doc: ReportDoc): Sheet | null {
  const rows: Cell[][] = [];
  for (const b of doc.blocks)
    if (b.kind === "image" && b.picture) {
      const x = b.picture;
      rows.push([
        x.id,
        x.part,
        x.supplied ? "supplied by the person making this report" : "taken in OpenChainTrail",
        x.shows,
        x.taken,
        x.words,
        x.cropped ? "a part of the picture as taken" : "",
        x.sha256,
        PICTURE_IN_REPORTS,
      ]);
    }
  if (rows.length === 0) return null;
  return dataSheet("Pictures", {
    header: ["picture", "part", "made", "what_it_shows", "taken_utc", "words_of_the_person_making_the_report", "cropped", "sha256_as_taken", "where"],
    rows,
  });
}

/** Every transfer the trace followed, in the order the trace has them. */
export function transfersTable(view: AnyTrace): Table {
  const t = toTrace(view);
  const account = t.chain !== "bitcoin";
  const header = [
    "hop",
    "transaction",
    "time_utc",
    "from",
    "to",
    ...(account
      ? ["asset", "asset_contract", "amount", "seed_equivalent", "seed_asset", "whole_transfer", "at_least_traced_whatever_the_rule"]
      : ["from_coin", "to_coin", "amount_btc", "whole_transfer"]),
    "role",
    "peel_chain",
    "mixed_in",
    "note",
  ];
  const rows: Cell[][] = t.flows.map((f) => [
    stepOf(t, f.hop),
    f.txid,
    f.time !== null ? formatUtc(f.time) : "",
    f.from ?? "",
    f.to ?? "",
    ...(account
      ? [
          f.asset.full ?? f.asset.symbol,
          f.asset.contract ?? "",
          plainUnits(f.amount, f.asset.decimals),
          plainUnits(f.equiv, t.seedAsset.decimals),
          t.seedAsset.symbol,
          f.transfer !== null ? plainUnits(f.transfer, f.asset.decimals) : "",
          f.certain !== null && f.certain !== undefined ? plainUnits(f.certain, f.asset.decimals) : "",
        ]
      : [f.from_coin ?? "", f.to_coin ?? "", plainUnits(f.amount, 8), f.transfer !== null ? plainUnits(f.transfer, 8) : ""]),
    flowRoleText(f.role) + changeAlsoEnd(t, f.role, f.to),
    f.peel ? "yes" : "",
    f.mixed_in ?? "",
    f.note ?? "",
  ]);
  return { header, rows };
}

/** The branches the trace did not follow (under its minimum), largest first. */
export function smallBranchesTable(view: AnyTrace): Table {
  const t = toTrace(view);
  const header = ["transaction", "output", "address", "asset", "asset_contract", "amount", "hop", "mixed_in"];
  const rows: Cell[][] = [...t.smallBranches]
    .sort((a, b) => (b.amount > a.amount ? 1 : b.amount < a.amount ? -1 : 0))
    .map((s) => [
      s.txid,
      s.vout ?? "",
      s.address ?? "",
      s.asset.symbol,
      s.asset.contract ?? "",
      plainUnits(s.amount, s.asset.decimals),
      stepOf(t, s.hop),
      s.mixed_in ?? (t.chain === "bitcoin" ? "" : "not recorded"),
    ]);
  return { header, rows };
}

/** The labelled addresses the trace met (on the way, at its ends and at its start), each with
 * the basis of its label, who stands behind it and its caution (ADR-0083). */
export function labelsTable(view: AnyTrace): Table {
  const t = toTrace(view);
  const header = ["address", "entity", "category", "where", "basis", "source", "confidence", "as_of", "source_url", "stated_by", "caution"];
  // Only where the trace took packs from a fetched label file (ADR-0130): which file each is from.
  const data = t.source.view.data?.labels;
  const fetched = data && fetchedPacks(data) ? data : null;
  if (fetched) header.push("pack_from");
  const from = (id: string) => fetched?.packs.find((p) => p.id === id);
  const rows: Cell[][] = traceLabels(t).map((s) => {
    const record = labelRecord(t, s.address, s.claim);
    const pack = s.claim.kind === "attribution" ? from(s.claim.source) : undefined;
    return [
      s.address,
      s.entity || "(not named)",
      categoryName(s.category),
      LABEL_PLACE_WORDS[labelPlace(t, s.address)],
      describeClaim(s.claim).kind,
      s.claim.kind === "attribution" ? s.claim.source : "",
      s.claim.kind === "fact" ? "" : CONFIDENCE_NAMES[s.claim.confidence],
      s.claim.kind === "attribution" ? (s.claim.as_of ?? "") : "",
      s.claim.kind === "attribution" ? (s.claim.url ?? "") : "",
      record ? labelStatement(record) : "",
      record ? (labelCaution(record) ?? "") : "",
      ...(fetched ? [pack ? packFrom(pack, fetched) : ""] : []),
    ];
  });
  return { header, rows };
}

/** Every start of a trace from several starts (ADR-0095): the payment, and how much of it is traced. */
export function startsTable(view: AnyTrace): Table {
  const t = toTrace(view);
  const header = ["start", "transaction", "output", "paid_by", "paid_to", "time_utc", "amount", "traced", "asset"];
  if (!severalStarts(t)) return { header, rows: [] };
  const d = t.seedAsset.decimals;
  return {
    header,
    rows: startRows(t).map((s) => [
      s.n,
      s.txid,
      s.vout ?? "",
      s.from ?? "",
      s.to ?? "",
      s.time !== null ? formatUtc(s.time) : "",
      plainUnits(s.amount, d),
      plainUnits(s.traced, d),
      t.seedAsset.symbol,
    ]),
  };
}

interface TraceData {
  /** The saved trace's id in a case; null for a trace on its own. */
  id: string | null;
  trace: Trace;
  meta: Provenance;
}

/** The leads with every column there is, after the other sheets. */
export const ALL_LEADS = "Leads, every column";

/** The columns of the Leads sheet: what a reader asks of a lead, in the order they ask it. */
const KEY_COLUMNS = ["trace", "lead", "category", "address", "amount", "amount_btc", "asset", "share_of_traced", "first_seen_utc", "confidence", "basis", "transaction"];

/** The leads as a sheet that can be read and printed: the key columns, each trace's largest first. */
function keyLeads(all: Table): Table {
  const header = KEY_COLUMNS.filter((c) => all.header.includes(c));
  const at = header.map((c) => all.header.indexOf(c));
  const trace = all.header.indexOf("trace");
  const order = new Map<Cell, number>();
  if (trace >= 0) for (const r of all.rows) if (!order.has(r[trace]!)) order.set(r[trace]!, order.size);
  const share = all.header.indexOf("share_of_traced");
  const size = (r: Cell[]) => (typeof r[share] === "number" ? (r[share] as number) : -1);
  const rows = [...all.rows].sort((a, b) => (trace >= 0 ? order.get(a[trace]!)! - order.get(b[trace]!)! : 0) || size(b) - size(a));
  return { header, rows: rows.map((r) => at.map((i) => r[i] ?? null)) };
}

/** The data sheets, with the parts picked (all when absent). */
function dataSheets(traces: TraceData[], has: (s: ReportSection) => boolean): Sheet[] {
  const sheets: Sheet[] = [];
  let leads: Table | null = null;
  const each = (f: (v: AnyTrace, meta: Provenance) => Table) => traces.map((x) => ({ id: x.id, table: f(x.trace, x.meta) }));
  if (has("leads")) {
    leads = joinTables(each((v, m) => leadsTable(v, m)), NUMERIC);
    sheets.push(dataSheet("Leads", keyLeads(leads)));
    sheets.push(dataSheet("Small branches", joinTables(each(smallBranchesTable), NUMERIC)));
  }
  // The starts of a trace from several (ADR-0095); a trace from one start has its start in the report.
  if (traces.some((x) => severalStarts(x.trace))) sheets.push(dataSheet("Starts", joinTables(each(startsTable), NUMERIC)));
  if (has("transfers")) sheets.push(dataSheet("Transfers", joinTables(each(transfersTable), NUMERIC)));
  if (has("labels")) sheets.push(dataSheet("Labels", joinTables(each(labelsTable), NUMERIC)));
  if (leads) sheets.push(dataSheet(ALL_LEADS, leads));
  return sheets;
}

/** The workbook on one trace: its report, then its data. */
export function traceWorkbook(
  view: AnyTrace,
  ctx: TraceContext,
  meta: Provenance,
  generatedAt = new Date(),
  /** The record of each trace followed on from it (ADR-0074), by its number. */
  followedMeta: ReadonlyMap<number, Provenance> = new Map(),
): { doc: ReportDoc; sheets: Sheet[] } {
  const t = toTrace(view);
  const doc = traceReport(t, ctx, generatedAt);
  // The traces followed on from it: their rows after its own, the "trace" column saying whose.
  const followed = ctx.followed ?? [];
  const data: TraceData[] = [
    { id: followed.length > 0 ? "1" : null, trace: t, meta },
    ...followed.map((f) => ({ id: String(f.n), trace: f.trace, meta: followedMeta.get(f.n) ?? meta })),
  ];
  const pictures = picturesSheet(doc);
  return { doc, sheets: [summarySheet(doc), ...dataSheets(data, () => true), ...(pictures ? [pictures] : [])] };
}

/** The workbook on a case: its report with the parts picked, then the data of every saved
 * trace that could be read (one that could not is said so in the report). */
export function caseWorkbook(
  file: CaseFile,
  data: CaseReportData,
  sections?: ReadonlySet<ReportSection>,
  generatedAt = new Date(),
): { doc: ReportDoc; sheets: Sheet[] } {
  const doc = caseReportDoc(file, data, sections, generatedAt);
  const traces: TraceData[] = [];
  for (const e of file.traces) {
    const saved = data.traces.find((x) => x.entry.id === e.id);
    if (!saved) continue;
    const t = toTrace(saved.view);
    traces.push({ id: e.id, trace: t, meta: provenance(t, null, generatedAt, isDemo(), importedMark(e)) });
  }
  const has = (s: ReportSection) => !sections || sections.has(s);
  const pictures = picturesSheet(doc);
  return { doc, sheets: [summarySheet(doc), ...dataSheets(traces, has), ...(pictures ? [pictures] : [])] };
}
