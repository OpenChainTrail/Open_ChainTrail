// "Checked" is said of the facts. The name on the answer's own end is a label or an inference, which no
// check of facts covers, so it is said beside the check's result, on screen and in the reports
// ("Checked" beside "Likely ProBit" read as if the name were).

import { CONFIDENCE_NAMES } from "./meaning";
import type { Trace } from "./model";
import { nameInTitle, shortLabel } from "./names";
import { answerLead } from "./story";

/** The name the answer rests on, with what kind of statement it is; null where the answer names nobody. */
export function nameOutsideCheck(t: Trace): string | null {
  const i = answerLead(t);
  const l = i === null ? undefined : t.leads[i];
  if (!l) return null;
  const at = l.stopLabel ?? l.restLabel;
  const name = at ? shortLabel(at.entity) : l.kind.kind === "endpoint" ? nameInTitle(l.title) : null;
  const claim = at ? at.claim : l.claim;
  if (name === null || (claim.kind !== "inference" && claim.kind !== "attribution")) return null;
  const quoted = at ? `“${name}”` : name;
  return `The name ${quoted} is ${claim.kind === "inference" ? "an inference" : "a label"} (${CONFIDENCE_NAMES[claim.confidence]} confidence), not a fact this check covers.`;
}
