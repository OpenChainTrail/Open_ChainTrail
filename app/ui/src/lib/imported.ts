// Traces that came in with an imported case file: what they
// show is what the file said, until Check secondary source passes on this computer (cases.rs `import`,
// verify.rs clears the mark, as `clearsImported` does here for the page already open).

import type { CaseTraceEntry, Verification } from "../api/types";
import { verdict } from "./verification";

export const IMPORTED_BADGE = "Imported from another case file: not checked on this computer";

/** The mark once Check secondary source has passed here: the facts were checked, but the result shown (leads, amounts,
 * ends) is the file's, never re-made here (verify.rs `IMPORTED_CHECKED`). */
export const IMPORTED_CHECKED_BADGE = "Imported from another case file: its facts were checked here; its result is the file's";

/** Whether the entry still carries the mark. */
export function isImported(entry: Pick<CaseTraceEntry, "imported">): boolean {
  return entry.imported === true;
}

/** Whether the entry came in with an imported case file and its facts have passed here since. */
export function isImportedChecked(entry: Pick<CaseTraceEntry, "imported" | "imported_checked">): boolean {
  return entry.imported !== true && entry.imported_checked === true;
}

/** Where a trace came from, as every report prints it (ADR-0088 part B): absent for a trace made
 * on this computer. */
export type ImportedMark = "not_checked" | "checked";

/** The mark of a saved trace's entry, for its reports. */
export function importedMark(entry: Pick<CaseTraceEntry, "imported" | "imported_checked">): ImportedMark | undefined {
  return isImported(entry) ? "not_checked" : isImportedChecked(entry) ? "checked" : undefined;
}

/** The mark in a report's words: the badge, then what it means for the result printed. */
export function importedReportText(mark: ImportedMark): string {
  return mark === "not_checked"
    ? `${IMPORTED_BADGE}. What this report shows of it is what the file said: its facts were not checked on the computer that made this report.`
    : `${IMPORTED_CHECKED_BADGE}.`;
}

/** The same inside a file of data (JSON, CSV, picture), which can be handed on without any
 * report beside it. */
export function importedFileText(mark: ImportedMark): string {
  return importedReportText(mark).replaceAll("this report", "this file");
}

/** The same in an evidence bundle's README. */
export function importedBundleText(mark: ImportedMark): string {
  return importedReportText(mark).replaceAll("this report", "this bundle");
}

/** Whether this check takes the mark off: only a full pass, as the service decides. */
export function clearsImported(v: Verification): boolean {
  return verdict(v).kind === "passed";
}
