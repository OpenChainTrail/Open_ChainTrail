// Which of the person's own notes a trace's report prints, and how many: apart from `report.ts`,
// which loads only when a report is made, so that the button naming the count need not load it.

import type { Annotation } from "../api/types";
import { itemsOf, type Trace } from "./model";

/** The case's notes on addresses and transactions that this trace shows. */
export function notesFor(t: Trace, annotations: Annotation[]): Annotation[] {
  const items = itemsOf(t);
  return annotations.filter((a) => a.chain === t.chain && items.has(a.item));
}

/** How many notes this trace's report prints: on the case, on the trace and on what it shows. */
export function reportNotesCount(t: Trace, n: { caseTitle?: string; caseNotes?: string; traceNote?: string; annotations?: Annotation[] }): number {
  return (n.caseTitle && n.caseNotes?.trim() ? 1 : 0) + (n.traceNote?.trim() ? 1 : 0) + notesFor(t, n.annotations ?? []).length;
}
