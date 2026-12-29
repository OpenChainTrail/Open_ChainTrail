import type { Annotation } from "../api/types";
import { itemsOf, type Trace } from "./model";

export interface ReportNoteContext {
  caseTitle?: string;
  caseNotes?: string;
  traceNote?: string;
  annotations?: Annotation[];
  inCase?: boolean;
}

/** The case's notes on addresses and transactions that this trace shows. */
export function notesFor(t: Trace, annotations: Annotation[]): Annotation[] {
  const items = itemsOf(t);
  return annotations.filter((a) => a.chain === t.chain && items.has(a.item));
}

/** How many investigator notes this trace's report will print. */
export function reportNotesCount(t: Trace, context: ReportNoteContext): number;
export function reportNotesCount(
  t: Trace,
  caseTitle?: string,
  caseNotes?: string,
  traceNote?: string,
  annotations?: Annotation[],
): number;
export function reportNotesCount(
  t: Trace,
  contextOrCaseTitle: ReportNoteContext | string | undefined,
  caseNotes?: string,
  traceNote?: string,
  annotations: Annotation[] = [],
): number {
  const context: ReportNoteContext =
    typeof contextOrCaseTitle === "object" || contextOrCaseTitle === undefined
      ? (contextOrCaseTitle ?? {})
      : { caseTitle: contextOrCaseTitle, caseNotes, traceNote, annotations };
  const ownCase = context.caseTitle && context.caseNotes?.trim() && !context.inCase ? 1 : 0;
  const ownTrace = context.traceNote?.trim() ? 1 : 0;
  return ownCase + ownTrace + notesFor(t, context.annotations ?? []).length;
}

export const notesCount = reportNotesCount;
export const countReportNotes = reportNotesCount;
