// Saving reports as HTML files (ADR-0036 stage 5; one trace's since ADR-0085): the same report as
// the PDF (`pdfExport.ts`), written by `html.ts`. Needs neither pdf-lib nor the fonts. The PDF
// is tagged for a screen reader (`pdfTags.ts`); the HTML file is the same report as one web page.

import { madeWith } from "./madeWith";
import type { CaseFile } from "../api/types";
import { type CaseReportData, caseScenes, loadCaseReportData, logReport, recordedFor, reportFileName, reportLogText } from "./caseReportData";
import { caseReportDoc } from "./caseReportDoc";
import { download } from "./export";
import type { AnyTrace } from "./graph";
import { renderHtml } from "./html";
import { toTrace, fileSeed } from "./model";
import { type TraceContext, traceReport } from "./report";
import { type ReportSection } from "./reportSections";
import { scenePicture } from "./scenePicture";
import { sceneInReports } from "./scenePref";

/** The HTML report on one trace as text (the report that is saved, and the evidence bundle's). */
export async function traceReportHtml(view: AnyTrace, ctx: TraceContext = {}, log?: { case: string; trace: string }): Promise<string> {
  const t = toTrace(view);
  const recorded = log && !ctx.verification ? await recordedFor(log.case, log.trace) : {};
  const doc = traceReport(t, { ...ctx, ...recorded, ...(await madeWith()), scene: sceneInReports() ? await scenePicture(t) : null });
  return renderHtml(doc);
}

/** Saves an HTML report on one trace: the blocks of its PDF report. `log` as for `exportTracePdf`. */
export async function exportTraceHtml(view: AnyTrace, ctx: TraceContext = {}, log?: { case: string; trace: string }): Promise<string> {
  const t = toTrace(view);
  const html = await traceReportHtml(view, ctx, log);
  const seed = fileSeed(t).split(/[^0-9a-zA-Z]+/).filter(Boolean);
  const name = reportFileName(["OpenChainTrail-report", ...(t.chain === "bitcoin" ? [] : [t.chain]), t.direction, seed[0]?.slice(0, 16) ?? "trace"], "html");
  const result = await download(name, html, "text/html;charset=utf-8");
  await logReport(log?.case, `Report on saved trace ${log?.trace ?? ""} saved (HTML)`, result);
  return result;
}

/** Saves an HTML report on a whole case. `data` and `sections` as for `exportCasePdf`. */
export async function exportCaseHtml(file: CaseFile, data?: CaseReportData, sections?: ReadonlySet<ReportSection>): Promise<string> {
  const read = data ?? (await loadCaseReportData(file));
  const doc = caseReportDoc(file, read, sections, new Date(), await caseScenes(read));
  const result = await download(reportFileName(["OpenChainTrail-case", file.title, file.id], "html"), renderHtml(doc), "text/html;charset=utf-8");
  await logReport(file.id, reportLogText("HTML", sections), result);
  return result;
}
