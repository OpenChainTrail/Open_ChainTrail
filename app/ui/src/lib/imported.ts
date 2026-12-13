// Traces that came in with an imported case file (independent review 2026-12-13, m4): what they
// show is what the file said, until Verify facts passes on this computer (cases.rs `import`,
// verify.rs clears the mark, as `clearsImported` does here for the page already open).

import type { CaseTraceEntry, Verification } from "../api/types";
import { verdict } from "./verification";

export const IMPORTED_BADGE = "Imported from another case file: not checked on this computer";

/** Whether the entry still carries the mark. */
export function isImported(entry: Pick<CaseTraceEntry, "imported">): boolean {
  return entry.imported === true;
}

/** Whether this check takes the mark off: only a full pass, as the service decides. */
export function clearsImported(v: Verification): boolean {
  return verdict(v).kind === "passed";
}
