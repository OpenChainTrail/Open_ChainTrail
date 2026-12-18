// Issuer freeze lists (ADR-0051): the words for what the official token contracts answered.
// A freeze is a fact about the contract: these words never say who holds the address or why it
// was frozen.

import type { FreezeView } from "../api/types";
import { formatUtc, formatUtcDate, shortId } from "./format";

/** Said once beside any freeze list answer. */
export const FREEZE_CAVEAT =
  "A freeze says nothing about who holds the address or why: issuers freeze victims', exchanges' and thieves' addresses alike.";

/** When the answer was read: the block (Ethereum, rollups) or the time (Tron). */
function freezeWhen(f: FreezeView): string {
  return f.block !== null ? `at block ${f.block.toLocaleString("en-US")}, read ${formatUtc(f.read_at)}` : `read ${formatUtc(f.read_at)}`;
}

/** The answer in one sentence, or that the sources disagree (then no answer is given). */
export function freezeLine(f: FreezeView): string {
  const list = `${f.issuer}'s ${f.asset.symbol} freeze list`;
  if (f.check === "disagrees")
    return `${list}: ${f.source} and ${f.checked_by ?? "the second source"} disagree, so no answer is given. Look again later.`;
  return f.listed
    ? `On ${list} (${freezeWhen(f)}): this address cannot send ${f.asset.symbol} in the official contract.`
    : `Not on ${list} (${freezeWhen(f)}).`;
}

/**
 * Where it was put on the list, when the chain keeps history: a listing, not necessarily the latest.
 * A listing the second source was asked about and does not confirm is not stated: both answers, no verdict.
 */
export function listingLine(f: FreezeView): string | null {
  const l = f.listing;
  if (!f.listed || f.check === "disagrees" || !l) return null;
  const when = l.time !== null ? ` on ${formatUtcDate(l.time)}` : "";
  const block = `block ${l.block.toLocaleString("en-US")}`;
  const where = l.tx_hash ? `in transaction ${shortId(l.tx_hash)} (${block})` : `in ${block}`;
  if (f.listing_checked === false)
    return `When it was put on the list is not given: ${f.source} places the listing ${where}${when}, and ${f.checked_by ?? "the second source"} does not confirm it there.`;
  // Not asked, or it could not answer: said so, never shown as checked (audit DC-2).
  const confirmed =
    f.listing_checked === true && f.checked_by ? `, confirmed by ${f.checked_by}` : " (not checked by a second source)";
  return `Put on the list ${where}${when}${confirmed}. An address can be taken off and put back: this is one listing, not necessarily the latest.`;
}

/** Who checked it, or why nobody did. */
export function checkLine(f: FreezeView): string {
  if (f.check === "agrees") return `Read from ${f.source}; ${f.checked_by} gave the same answer.`;
  if (f.check === "disagrees") return `Read from ${f.source}; ${f.checked_by} answered otherwise.`;
  return `Read from ${f.source}; not checked by a second source${f.check_note ? ` (${f.check_note})` : ""}.`;
}

/** The lines for a copied freeze request: only lists the address is on, or that it is on none. */
export function freezeSummaryLines(freezes: FreezeView[] | null | undefined): string[] {
  if (!freezes || freezes.length === 0) return [];
  const on = freezes.filter((f) => f.listed && f.check !== "disagrees");
  const unsure = freezes.filter((f) => f.check === "disagrees");
  const lines = on.map((f) => `${freezeLine(f)} ${checkLine(f)}${listingLine(f) ? ` ${listingLine(f)}` : ""}`);
  if (on.length === 0 && unsure.length === 0)
    lines.push(`Not on ${freezes.map((f) => `${f.issuer}'s ${f.asset.symbol}`).join(" or ")} freeze list (${freezeWhen(freezes[0]!)}).`);
  lines.push(...unsure.map(freezeLine));
  return lines;
}
