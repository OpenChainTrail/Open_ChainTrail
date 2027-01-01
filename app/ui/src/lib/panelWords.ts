// The results panel's words: the Story's own ("places", "steps", "estimated
// share"), never the trade's ("leads", "hops", "endpoint", "pro-rata"), which stay in
// files and in the glossary. Display only: the same things, counted the same way.

import { formatInt, plural } from "./format";
import { type MLead, type Trace, RULE_NAMES, allocationTag, isAllocated, leadKind, mostlyCertain } from "./model";
import { placesOf } from "./story";

/** A lead's kind: "Where it ended" for an endpoint. */
export function kindWords(t: Trace, l: MLead): string {
  if (l.stopLabel || l.kind.kind !== "endpoint") return leadKind(t, l);
  return t.direction === "forward" ? "Where it ended" : "Where it came from";
}

/** "3 steps", "at the start". */
export function stepsText(hops: number): string {
  if (hops === 0) return "at the start";
  return plural(hops, "step");
}

/** What marks an amount as a share of mixed funds. */
export function shareTag(t: Trace): string {
  return t.chain === "bitcoin" || t.rule === "pro_rata" ? "estimated share" : allocationTag(t);
}

/** How the shares are worked out, where the panel names the rule. Null where no
 * amount of the trace is a share: "Mixed money" over money that met no other money is false. */
export function ruleWords(t: Trace): { term: string; rule: string } | null {
  if (!t.leads.some((l) => isAllocated(t, l))) return null;
  const certain = mostlyCertain(t);
  if (certain) return { term: "Mixed money", rule: `${certain} of the amount is certain, the rest is an estimated share` };
  return { term: "Mixed money", rule: t.rule === "pro_rata" ? "amounts are estimated shares" : `amounts are shares by the ${RULE_NAMES[t.rule]} rule` };
}

/** How many of a summary bar's leads: the places they are at, as the Story counts. */
export function barCount(t: Trace, leads: readonly number[]): string {
  return plural(placesOf(t, leads), "place");
}

/** Several leads at one place: "40 coins", "3 payments". */
export function sameplaceWords(t: Trace, n: number): string {
  const many = t.chain === "bitcoin" ? "coins" : "payments";
  return `${formatInt(n)} ${many}`;
}
