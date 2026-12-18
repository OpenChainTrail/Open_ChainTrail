// Traces that came in with an imported case file (independent review 2026-12-13, m4): what they
// show is what the file said, until Verify facts passes on this computer (cases.rs `import`,
// verify.rs clears the mark, as `clearsImported` does here for the page already open).

import type { CaseTraceEntry, Verification } from "../api/types";
import { verdict } from "./verification";

export const IMPORTED_BADGE = "Imported from another case file: not checked on this computer";

/** The mark once Verify facts has passed here: the facts were checked, but the result shown (leads, amounts,
 * ends) is the file's, never re-made here (audit LA-6; verify.rs `IMPORTED_CHECKED`). */
export const IMPORTED_CHECKED_BADGE = "Imported from another case file: its facts were checked here; its result is the file's";

/** Whether the entry still carries the mark. */
export function isImported(entry: Pick<CaseTraceEntry, "imported">): boolean {
  return entry.imported === true;
}

/** Whether the entry came in with an imported case file and its facts have passed here since. */
export function isImportedChecked(entry: Pick<CaseTraceEntry, "imported" | "imported_checked">): boolean {
  return entry.imported !== true && entry.imported_checked === true;
}

/** Whether this check takes the mark off: only a full pass, as the service decides. */
export function clearsImported(v: Verification): boolean {
  return verdict(v).kind === "passed";
}
