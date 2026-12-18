// What a screen reader says for a lead or a point of a picture (audit A11Y-1, A11Y-3). An
// aria-label replaces what is on screen, so it must carry the same marks the row shows: the
// kind of end, the category, the confidence, how we know it (the basis badge's own word:
// "On-chain fact", "Inferred", "Label") and, after mixing or a swap, the allocation tag. The
// words are the visible ones, so a label or an inference is never read out as a fact.

import type { Claim } from "../api/types";
import { formatShare, formatUnits, shortId } from "./format";
import { CONFIDENCE_NAMES, categoryName, describeClaim, leadKindName } from "./meaning";
import { type MLead, type MNode, type Trace, allocationTag, certainPart, isAllocated, isCertain } from "./model";

/** An exact amount in words: all 8 decimals for BTC (as before), every significant one else. */
export function exactText(t: Trace, amount: bigint, a: { symbol: string; decimals: number }): string {
  return `${formatUnits(amount, a.decimals, t.chain === "bitcoin" ? 8 : 2)} ${a.symbol}`;
}

/** The basis badge's word ("On-chain fact", "Inferred", "Label"). */
export function basisWord(claim: Claim): string {
  return describeClaim(claim).kind;
}

/** A lead's marks as the row shows them, in its order: kind, category, confidence, basis,
 * the allocation tag, "fact whatever the rule" and the certain part. */
export function leadMarks(t: Trace, lead: MLead): string[] {
  const marks = [leadKindName(lead.kind, t.chain)];
  if (lead.category) marks.push(categoryName(lead.category));
  marks.push(`${CONFIDENCE_NAMES[lead.confidence]} confidence`);
  marks.push(basisWord(lead.claim));
  if (isAllocated(t, lead)) marks.push(allocationTag(t));
  if (lead.mixed_in && isCertain(lead)) marks.push("fact whatever the rule");
  const part = certainPart(lead);
  if (part !== null) marks.push(`at least ${formatUnits(part, lead.asset.decimals)} ${lead.asset.symbol} certain`);
  return marks;
}

/** The accessible name of a lead row: title, amount, share, address, then its marks.
 * `count`: the row stands for this many leads at one address (the amount is their total). */
export function leadSpoken(t: Trace, lead: MLead, count?: number): string {
  const many = count !== undefined ? `, ${count} ${t.chain === "bitcoin" ? "coins" : "leads"}, total` : "";
  const where = lead.address ? `, ${shortId(lead.address)}` : "";
  return `${lead.title}${many}: ${exactText(t, lead.amount, lead.asset)}, ${formatShare(lead.equiv, t.seedAmount)}${where}; ${leadMarks(t, lead).join(", ")}`;
}

/** The marks spoken after the name of a point of a picture: its lead's marks, or "Label" for
 * a labelled point where no lead ends; nothing for a plain address. */
export function pointMarks(t: Trace, leadIndex: number | null | undefined, labelled: boolean): string[] {
  const lead = leadIndex == null ? undefined : t.leads[leadIndex];
  if (lead) return leadMarks(t, lead);
  return labelled ? ["Label"] : [];
}

/** A graph node in words: its drawn label (name, short id, amount) and its marks. */
export function nodeSpoken(t: Trace, n: Pick<MNode, "entity" | "lead">, drawn: string): string {
  const marks = pointMarks(t, n.lead?.index, !!n.entity);
  const text = drawn.replace(/\n/g, ", ");
  return marks.length ? `${text}; ${marks.join(", ")}` : text;
}

/** An end of a route (River, Transit map) in words: name, marks, share and amount. */
export function endSpoken(t: Trace, name: string, leadIndex: number | null, labelled: boolean, rest: string): string {
  const marks = pointMarks(t, leadIndex, labelled);
  return `${name}${marks.length ? ` (${marks.join(", ")})` : ""}: ${rest}`;
}
