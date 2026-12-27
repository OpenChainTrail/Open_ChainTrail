// What a screen reader says for a point of a picture. An aria-label
// replaces what is on screen, so it must carry the same marks a lead's row shows: the kind of
// end, the category, the confidence, how we know it (the basis badge's own word: "On-chain
// fact", "Inferred", "Label") and, after mixing or a swap, the allocation tag. The words are the
// visible ones, so a label or an inference is never read out as a fact. A lead's row in the
// results has no aria-label: its own words are its name, marks included.

import type { Claim } from "../api/types";
import { formatUnits } from "./format";
import { CONFIDENCE_NAMES, categoryName, describeClaim } from "./meaning";
import { leadCategory } from "./leadNames";
import { type MLead, type MNode, type Trace, allocationTag, certainPart, isAllocated, isCertain, leadKind, saysConfidence } from "./model";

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
  const marks = [leadKind(t, lead)];
  if (lead.category) marks.push(leadCategory(lead));
  if (lead.stopLabel) marks.push(`Label: ${categoryName(lead.stopLabel.category)}`);
  if (saysConfidence(lead)) marks.push(`${CONFIDENCE_NAMES[lead.confidence]} confidence`, basisWord(lead.claim));
  if (isAllocated(t, lead)) marks.push(allocationTag(t));
  if (lead.mixed_in && isCertain(lead)) marks.push("fact whatever the rule");
  const part = certainPart(lead);
  if (part !== null) marks.push(`at least ${formatUnits(part, lead.asset.decimals)} ${lead.asset.symbol} certain`);
  return marks;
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

/** An end of a route (River, Transit map) in words. It starts with what the picture shows of
 * the end, its share and then its name (people using voice control say what they
 * see, so the spoken name begins with it), then the lead's marks and the amount. */
export function endSpoken(
  t: Trace,
  share: string,
  name: string,
  leadIndex: number | null,
  labelled: boolean,
  amount: string,
  shown: string = share,
): string {
  const marks = pointMarks(t, leadIndex, labelled);
  return `${shown} ${name}${marks.length ? ` (${marks.join(", ")})` : ""}: ${share} of the traced amount, ${amount}`;
}
