// The report on a case, written from what `caseReportData.ts` read. Apart from it so that the pages
// that read a case's records do not load the report's writer.

import type { CaseFile } from "../api/types";
import type { CaseReportData } from "./caseReportData";
import { type CaseReportOptions, type ReportDoc, type ScenePicture, caseReport } from "./report";
import type { ReportSection } from "./reportSections";

/** The report on the case from what was read, with the parts picked. */
export function caseReportDoc(
  file: CaseFile,
  data: CaseReportData,
  sections?: ReadonlySet<ReportSection>,
  generatedAt = new Date(),
  scenes?: ReadonlyMap<string, ScenePicture>,
): ReportDoc {
  const options: CaseReportOptions = { sections, checks: data.checks, verifications: data.verifications, appVersion: data.appVersion, app: data.app, scenes, pictures: data.pictures, freezes: data.freezes };
  return caseReport(file, data.traces, generatedAt, options);
}
