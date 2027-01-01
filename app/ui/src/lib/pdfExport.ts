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
import { SHORT_ASKED, SHORT_FITS, SHORT_PAGES, SHORT_STEPS, type ShortFit, type ShortPicture, shortReport, shortRequestBlocks } from "./reportShort";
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

/** Sizes of the trace's graph on page two, from the full one down. */
const GRAPH_SIZES = [0, 0.3, 0.6, 0.75, 1];

/** The short report as a PDF of `SHORT_PAGES` pages. Page one first: as many addresses to ask about as it holds
 * whole, in the full report's print where that does, else in the smaller one. Then page two: as many steps of the
 * route as fit, and the trace's graph where there is room for it. Where the person's details or a trace's warnings
 * fill page one, the parts follow each other over the page break, with less of each until they fit.
 * `answerPage`: the page the answer is on. */
export async function shortPdf(view: AnyTrace, ctx: TraceContext = {}, when = new Date()): Promise<{ bytes: Uint8Array; pages: number; steps: number; services: number; picture: ShortPicture; split: boolean; answerPage: number }> {
  const t = toTrace(view);
  const lay = async (fit: ShortFit, tight: boolean, picture: ShortPicture = "none", small = 0) => {
    const doc = shortReport(t, ctx, when, fit, picture, small);
    const graph = doc.blocks.find((b) => b.kind === "graph");
    // One too wide for an upright page is in the full report only, on a page of its own.
    if (picture !== "none" && (graph?.kind !== "graph" || !graphInline(graph.picture))) return null;
    const m = await renderPdfCounted({ ...doc, tight }, fontFiles());
    return { bytes: m.bytes, pages: m.pages, steps: fit.steps, services: fit.services, picture, split: fit.split === true, answerPage: 1 };
  };
  const upTo = async (fit: ShortFit, tight: boolean, kind: "answer" | "pagebreak") => {
    const doc = shortReport(t, ctx, when, fit);
    const at = doc.blocks.findIndex((b) => b.kind === kind);
    return (await renderPdfCounted({ ...doc, tight, blocks: doc.blocks.slice(0, kind === "answer" ? at + 1 : at) }, fontFiles())).pages;
  };
  const most = Math.min(SHORT_ASKED, Math.max(1, shortRequestBlocks(t, SHORT_ASKED).filter((b) => b.kind === "place").length));
  for (let services = most; services > 0; services -= 1)
    for (const [tight, bare] of [[false, false], [false, true], [true, false], [true, true]] as const) {
      if ((await upTo({ steps: 0, services, split: true, bare }, tight, "pagebreak")) !== 1) continue;
      // With no way to draw, all of it may stand on one page.
      const one = (await lay({ steps: SHORT_STEPS[0]!, services, bare }, tight))!;
      if (one.pages === 1) return one;
      for (const steps of SHORT_STEPS) {
        const fit = { steps, services, split: true, bare };
        const made = (await lay(fit, tight))!;
        if (made.pages > SHORT_PAGES) continue;
        // In the smaller print too, before the graph is left out.
        for (const print of tight ? [true] : [false, true])
          for (const small of GRAPH_SIZES) {
            const drawn = await lay(fit, print, "last", small);
            if (drawn && drawn.pages <= SHORT_PAGES) return drawn;
            if (!drawn) return made;
          }
        return made;
      }
    }
  let made: Awaited<ReturnType<typeof lay>> = null;
  for (const fit of SHORT_FITS) {
    made = (await lay(fit, true))!;
    if (made.pages <= SHORT_PAGES) break;
  }
  const at = SHORT_FITS.find((f) => f.steps === made!.steps && f.services === made!.services) ?? SHORT_FITS[0]!;
  return { ...made!, answerPage: await upTo(at, true, "answer") };
}

/** What a report's file name says of the second source (nothing where none was asked), so two copies in one folder are told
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
      return "sources-differ";
    case "nothing":
    case "unclear":
      return "";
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
  const name = reportFileName(["OpenChainTrail-short-report", ...(t.chain === "bitcoin" ? [] : [t.chain]), t.direction, seed[0]?.slice(0, 16) ?? "trace", checkInName(full)].filter(Boolean), "pdf");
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
