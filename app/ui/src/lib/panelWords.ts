// The results panel's words at the Standard level: the Story's own ("places", "steps", "estimated
// share"), never the trade's ("leads", "hops", "endpoint", "pro-rata"), which stay at the
// Advanced level and in the glossary. Display only: the same things, counted the same way.

import { formatInt, plural } from "./format";
import { hopsText } from "./meaning";
import { type MLead, type Trace, RULE_NAMES, allocationTag, isAllocated, leadKind, mostlyCertain } from "./model";
import { placesOf } from "./story";

/** A lead's kind: "Where it ended" for an endpoint. */
export function kindWords(t: Trace, l: MLead, advanced: boolean): string {
  if (advanced || l.stopLabel || l.kind.kind !== "endpoint") return leadKind(t, l);
  return t.direction === "forward" ? "Where it ended" : "Where it came from";
}

/** "3 steps", "at the start"; at Advanced "3 hops". */
export function stepsText(hops: number, maxHops: number, advanced: boolean): string {
  if (advanced || hops === 0) return hopsText(hops, maxHops);
  // More steps than the limit is not a mistake: said so that it does not read as one.
  const beyond = hops > maxHops ? ` (more than the limit of ${maxHops}: steps where only change moved on do not count toward it)` : "";
  return `${plural(hops, "step")}${beyond}`;
}

/** What marks an amount as a share of mixed funds. */
export function shareTag(t: Trace, advanced: boolean): string {
  return !advanced && (t.chain === "bitcoin" || t.rule === "pro_rata") ? "estimated share" : allocationTag(t);
}

/** How the shares are worked out, where the panel names the rule. Null at the Standard level where no
 * amount of the trace is a share: "Mixed money" over money that met no other money is false. */
export function ruleWords(t: Trace, advanced: boolean): { term: string; rule: string } | null {
  if (advanced) return { term: "Allocation", rule: `${RULE_NAMES[t.rule]}${t.rule === "pro_rata" ? " (default)" : ""}` };
  if (!t.leads.some((l) => isAllocated(t, l))) return null;
  const certain = mostlyCertain(t);
  if (certain) return { term: "Mixed money", rule: `${certain} of the amount is certain, the rest is an estimated share` };
  return { term: "Mixed money", rule: t.rule === "pro_rata" ? "amounts are estimated shares" : `amounts are shares by the ${RULE_NAMES[t.rule]} rule` };
}

/** The same beside the Story's answer, in one line. */
export function sharesLine(t: Trace, advanced: boolean): string {
  if (t.chain !== "bitcoin" && t.rule === "poison") return "Amounts are upper bounds";
  if (advanced) return "Amounts are shares";
  const certain = mostlyCertain(t);
  return certain ? `Mixed money: ${certain} of the amount is certain, the rest is an estimated share` : "The money was mixed: amounts are estimates";
}

/** How many of a summary bar's leads: at Standard the places they are at, as the Story counts. */
export function barCount(t: Trace, leads: readonly number[], advanced: boolean): string {
  return advanced ? plural(leads.length, "lead") : plural(placesOf(t, leads), "place");
}

/** Several leads at one place: "40 coins", "3 payments". */
export function sameplaceWords(t: Trace, n: number, advanced: boolean): string {
  const many = t.chain === "bitcoin" ? "coins" : advanced ? "leads" : "payments";
  return `${formatInt(n)} ${many}`;
}
