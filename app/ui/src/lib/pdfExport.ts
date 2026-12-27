// Saving PDF reports (ADR-0014). Loaded only when a report is made: it brings pdf-lib and the
// fonts (bundled into this chunk, so the desktop app needs no file access to read them).

import type { CaseFile } from "../api/types";
import { type CaseReportData, caseScenes, loadCaseReportData, logReport, recordedFor, reportFileName, reportLogText } from "./caseReportData";
import { caseReportDoc } from "./caseReportDoc";
import { download } from "./export";
import type { AnyTrace } from "./graph";
import { toTrace, fileSeed } from "./model";
import { madeWith } from "./madeWith";
import { fontFiles } from "./fonts";
import { graphInline, renderPdf, renderPdfCounted } from "./pdf";
import { SHORT_FITS, type ShortFit, SHORT_PAGES, type ShortPicture, shortReport } from "./reportShort";
import { scenePicture } from "./scenePicture";
import { sceneInReports } from "./scenePref";
import { verdict } from "./verification";
import { type TraceContext, traceReport } from "./report";
import { trifleRows } from "./reportParts";
import { type ReportSection } from "./reportSections";

/** The PDF report on one trace as bytes (the report that is saved, and the evidence bundle's). */
export async function traceReportPdf(view: AnyTrace, ctx: TraceContext = {}, log?: { case: string; trace: string }): Promise<Uint8Array> {
  const t = toTrace(view);
  const recorded = log && !ctx.verification ? await recordedFor(log.case, log.trace) : {};
  const doc = traceReport(t, { ...ctx, ...recorded, ...(await madeWith()), scene: sceneInReports() ? await scenePicture(t) : null });
  // The answer starts on page one where it can, its last bars over the page if they must.
  const answer = doc.blocks.findIndex((b) => b.kind === "callout" && b.tone === "info");
  const blocks = trifleRows(doc.blocks).map((b, i) => ((b.kind === "callout" || b.kind === "bars") && answer >= 0 && (i === answer || i === answer + 1) ? { ...b, flow: true } : b));
  return renderPdf({ ...doc, blocks }, fontFiles());
}

/** Saves a PDF report on one trace (with its case notes when it is saved in a case). `log`:
 * the case and saved trace it belongs to, to note the report in the case's activity, and to
 * say how the trace's latest recorded check came out when none was run just now. */
export async function exportTracePdf(view: AnyTrace, ctx: TraceContext = {}, log?: { case: string; trace: string }): Promise<string> {
  const t = toTrace(view);
  const pdf = await traceReportPdf(view, ctx, log);
  const seed = fileSeed(t).split(/[^0-9a-zA-Z]+/).filter(Boolean);
  const name = reportFileName(["OpenChainTrail-report", ...(t.chain === "bitcoin" ? [] : [t.chain]), t.direction, seed[0]?.slice(0, 16) ?? "trace"], "pdf");
  // A copy in a plain ArrayBuffer, as Blob wants it.
  const result = await download(name, new Uint8Array(pdf), "application/pdf");
  await logReport(log?.case, `Report on saved trace ${log?.trace ?? ""} saved (PDF)`, result);
  return result;
}

/** Steps of the route a short report keeps before its answer may be cut by the page break. */
const ROUTE_STEPS_KEPT = 2;

/** The short report as a PDF of `SHORT_PAGES` pages: with as much of the route and as many services as
 * fit, and with the trace's graph where there is room for it, on the first page or at the end. `cut`:
 * the answer's bars were let go over the page break. */
export async function shortPdf(view: AnyTrace, ctx: TraceContext = {}, when = new Date()): Promise<{ bytes: Uint8Array; pages: number; steps: number; services: number; picture: ShortPicture; cut: boolean; answerPage: number | null }> {
  const t = toTrace(view);
  let made = { bytes: new Uint8Array() as Uint8Array, pages: 0, steps: 0, services: 0, picture: "none" as ShortPicture, cut: false, answerPage: null as number | null };
  // Per fit: with the picture, without it, and last with the answer's bars free to end a page
  // between two rows, before the next fit leaves out steps of the route.
  // The graph is worth the closing guide's longer form, which says nothing more than the brief one.
  const tries: { picture: ShortPicture; flow?: boolean | "all"; brief?: boolean; small?: number; guideFirst?: boolean }[] = [
    ...[{}, { brief: true }, { brief: true, small: 0.3 }, { brief: true, small: 0.6 }, { brief: true, small: 0.75 }, { brief: true, small: 1 }].flatMap((how) => (["answer", "first", "last"] as const).map((picture) => ({ picture, ...how }))),
    { picture: "last", brief: true, guideFirst: true },
    { picture: "last", brief: true, small: 1, guideFirst: true },
    { picture: "none" },
    { picture: "none", brief: true },
    { picture: "none", flow: true },
    { picture: "none", flow: true, brief: true },
  ];
  // The answer cut by the page break reads worse than a route with its middle steps left to the full
  // report: every fit that draws steps of the route is tried whole, the answer on page one, before
  // anything is cut.
  const some = SHORT_FITS.filter((f) => f.steps >= ROUTE_STEPS_KEPT);
  const few = SHORT_FITS.filter((f) => f.steps < ROUTE_STEPS_KEPT);
  const order = [some, few].flatMap((fits) => [false, true].flatMap((flow) => fits.flatMap((fit) => tries.filter((x) => (x.flow ?? false) === flow).map((how) => ({ fit, how })))));
  const last = { fit: SHORT_FITS[SHORT_FITS.length - 1]!, how: { picture: "none" as ShortPicture, flow: "all" as const, brief: true } };
  const lay = async (fit: ShortFit, how: (typeof tries)[number], tight = true) => {
    const { picture, flow = false, brief = false, small = 0, guideFirst = false } = how;
    const doc = shortReport(t, ctx, when, brief ? { ...fit, brief, guideFirst } : fit, picture, flow, small);
    const at = doc.blocks.findIndex((b) => b.kind === "graph");
    const graph = doc.blocks[at];
    // One too wide for an upright page is in the full report only, on a page of its own.
    if (picture !== "none" && (graph?.kind !== "graph" || !graphInline(graph.picture))) return null;
    const m = await renderPdfCounted({ ...doc, blocks: trifleRows(doc.blocks), tight }, fontFiles());
    const ordinal = doc.blocks.slice(0, at).filter((b) => b.kind === "heading" || b.kind === "graph").length;
    const answer = doc.blocks.findIndex((b) => b.kind === "bars");
    const heads = doc.blocks.slice(0, Math.max(0, answer)).filter((b) => b.kind === "heading" || b.kind === "graph").length;
    const answerPage = answer < 0 ? null : (m.headingPages[heads - 1] ?? null);
    const early = answerPage === null || answerPage === 1;
    const placed = (picture !== "first" && picture !== "answer") || m.headingPages[ordinal] === 1;
    return { made: { bytes: m.bytes, pages: m.pages, steps: fit.steps, services: fit.services, picture, cut: flow !== false, answerPage }, fits: m.pages <= SHORT_PAGES && early && placed, early, twoPages: m.pages <= SHORT_PAGES };
  };
  // What does not fit bare and brief does not fit with a picture either: one layout says it.
  const bare = new Map<ShortFit, boolean>();
  let over = false;
  let spare: typeof made | null = null;
  for (const { fit, how } of [...order, last]) {
    if (!how.flow) {
      // What stands before the answer is the same at every fit: over the page once, over it always.
      if (over) continue;
      if (!bare.has(fit)) {
        const b = (await lay(fit, { picture: "none", brief: true }))!;
        bare.set(fit, b.fits);
        over = !b.early;
      }
      if (over || !bare.get(fit)) continue;
    }
    const x = await lay(fit, how);
    if (!x) continue;
    made = x.made;
    if (x.fits) {
      // The same report in the full report's larger print, where its pages hold it.
      const larger = await lay(fit, how, false);
      return larger?.fits ? larger.made : made;
    }
    if (x.twoPages) spare ??= x.made;
  }
  // No layout has the answer on page one: the fullest that fits its pages.
  return spare ?? made;
}

/** What a report's file name says of the check it prints, so two copies in one folder are told
 * apart without opening them. */
export function checkInName(ctx: Pick<TraceContext, "verification" | "recorded">): string {
  const kind = ctx.verification ? verdict(ctx.verification).kind : (ctx.recorded && ctx.recorded !== "unknown" ? ctx.recorded.outcome : "nothing");
  switch (kind) {
    case "passed":
      return "facts-checked";
    case "answer":
      return "answer-checked";
    case "payment":
      return "payment-checked";
    case "wrong":
    case "differs":
      return "wrong-facts-found";
    case "nothing":
    case "unclear":
      return "not-checked";
    default:
      return "partly-checked";
  }
}

/** Saves the short report on one trace (ADR-0061): the answer, the route, who to ask for records
 * and how to read it, to hand over beside the full report. Laid out with less of the route and
 * fewer services, step by step, until it fits `SHORT_PAGES` pages. `log` as for `exportTracePdf`. */
export async function exportShortPdf(view: AnyTrace, ctx: TraceContext = {}, log?: { case: string; trace: string }): Promise<string> {
  const t = toTrace(view);
  const recorded = log && !ctx.verification ? await recordedFor(log.case, log.trace) : {};
  const full = { ...ctx, ...recorded, ...(await madeWith()) };
  const { bytes: pdf } = await shortPdf(t, full);
  const seed = fileSeed(t).split(/[^0-9a-zA-Z]+/).filter(Boolean);
  const name = reportFileName(["OpenChainTrail-short-report", ...(t.chain === "bitcoin" ? [] : [t.chain]), t.direction, seed[0]?.slice(0, 16) ?? "trace", checkInName(full)], "pdf");
  const result = await download(name, new Uint8Array(pdf), "application/pdf");
  await logReport(log?.case, `Short report on saved trace ${log?.trace ?? ""} saved (PDF)`, result);
  return result;
}

/** Saves a PDF report on a whole case: its notes and findings, and every saved trace as it was
 * found. `data`: what the check before the report already read (read here when absent);
 * `sections`: the parts to print (all when absent). A 3D picture of each trace only when
 * reports are to carry it (`caseScenes` reads `sceneInReports`). */
export async function exportCasePdf(file: CaseFile, data?: CaseReportData, sections?: ReadonlySet<ReportSection>): Promise<string> {
  const read = data ?? (await loadCaseReportData(file));
  const doc = caseReportDoc(file, read, sections, new Date(), await caseScenes(read));
  const pdf = await renderPdf(doc, fontFiles());
  const result = await download(reportFileName(["OpenChainTrail-case", file.title, file.id], "pdf"), new Uint8Array(pdf), "application/pdf");
  await logReport(file.id, reportLogText("PDF", sections), result);
  return result;
}
