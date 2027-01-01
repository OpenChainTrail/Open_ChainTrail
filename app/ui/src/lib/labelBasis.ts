// What a label says: what the address is thought to be, whether that is a label or this program's own match, and what the
// label does not establish. Never where the name comes from (ADR-0170): that is kept in the project's own records. A
// label is never a fact of the ledger, and it is worded so.

import type { Chain, LabelView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { isAddressOf } from "./explorer";
import { isListing, sanctionsList } from "./quiet";

type Stated = Pick<LabelView, "entity" | "pack" | "basis" | "role" | "listed_from" | "listed_to">;

/** The label's warning (what it does not establish), or null. */
export function labelCaution(label: Pick<LabelView, "caution">): string | null {
  const text = label.caution?.trim();
  return text ? text : null;
}

/** What a caution comes to in a few words, the weightiest first. The whole of it stays one click away and in
 * every export. */
const SHORT: readonly (readonly [RegExp, string])[] = [
  [/took it off the sanctions list/, "Not sanctioned now."],
  [/address itself is not named there|the listing does not print it/, "The sanctions list does not name this address."],
  [/customer's role, not the exchange's/, "A customer's address, not the exchange itself."],
  [/affidavit|allegation|not a judgment/, "An allegation, not a judgment."],
  [/retired that day|stopped using such wallets|hot wallet's key had leaked/, "Not used by the exchange after the theft."],
  [/court(?:'s)? finding/, "Not a court finding."],
  [/not (?:been )?(?:verified|checked)|could not be checked|^Not verified/, "Not verified."],
  [/was not confirmed\. A person who received/, "Not confirmed."],
  [/use the same wallets|wallet may serve both/, "Two companies use this wallet."],
  [/for other companies|client's|one of its clients|has customers of its own|customer of BitGo's|one company's address there/, "It can belong to a client of the service."],
  [/payment processor/i, "The business paid is its customer."],
  [/for a swap|for one swap/, "Used for one swap."],
  [/passes swaps on/, "It passes swaps on."],
  [/^The ShapeShift DAO/, "Not the ShapeShift exchange."],
  [/one sign only|itself uncertain/, "Weak evidence."],
  [/not a customer's address/, "Not confirmed by the company."],
  [/to one of its (?:customers|players)|whichever customer|given to customers|gave its customers|one customer's/, "Likely a customer's deposit address."],
  [/project's own (?:match|finding)|'s match|not confirmed|not the service's/, "Not confirmed by the company."],
  [/(?:may have|can) retired?|out of date|short time only/, "It can be out of date."],
  [/privacy wallet|done nothing wrong/, "Not a sign of wrongdoing."],
  [/front-running bots/, "Some senders returned the funds."],
  [/says nothing about who/, "The holder is not known."],
];
/** A caution this has no words for: its first sentence where that is short. */
const SHORT_ENOUGH = 60;

export function shortCaution(caution: string): string {
  const known = SHORT.find(([says]) => says.test(caution));
  if (known) return known[1];
  const first = /^.*?[.](?=\s|$)/.exec(caution)?.[0] ?? caution;
  return first.length <= SHORT_ENOUGH ? first : "Check before relying on it.";
}

/** A label's statement for a tooltip, with its warning if it carries one. */
export function labelTooltip(label: Stated & Pick<LabelView, "caution">): string {
  const caution = labelCaution(label);
  return `${labelStatement(label)}${caution ? ` Caution: ${caution}` : ""}`;
}

/** The short tag before a label's name. */
export function basisTag(label: Pick<LabelView, "basis" | "pack" | "listed_to">): string {
  if (label.basis === "user") return "Your label";
  if (isListing(label)) return label.listed_to ? "Sanctions list, removed" : "Sanctions list";
  if (label.listed_to) return "Past label";
  if (label.basis === "derived") return "Matched";
  return "Label";
}

/** One sentence: whose the address is thought to be, and for which time. */
export function labelStatement(label: Stated): string {
  // "Nexo's account at Kraken" is the name shown already (ADR-0196): only what its role adds to it.
  const more = label.role?.startsWith(label.entity) ? label.role.slice(label.entity.length).replace(/^[;\s]+/, "") : label.role;
  const role = more ? ` (${more})` : "";
  const from = label.listed_from ? ` from ${label.listed_from}` : "";
  if (label.basis === "user") return `You labelled this address as ${label.entity}${role}.`;
  if (isListing(label)) {
    // Taken off the list: said with both dates, never as a listing still in force (ADR-0080:
    // OFAC listed Tornado Cash on 2022-08-08 and removed it on 2025-03-21).
    if (label.listed_to) return `This address was on ${sanctionsList(label)} as ${label.entity}${role}${from} until ${label.listed_to}.`;
    return `This address is on ${sanctionsList(label)} as ${label.entity}${role}${label.listed_from ? `, since ${label.listed_from}` : ""}.`;
  }
  if (label.listed_to)
    return `Labelled as ${label.entity}${role}${from} until ${label.listed_to}. Later transfers can be someone else's.`;
  if (label.basis === "derived") return `Matched to ${label.entity}${role}.`;
  return `Labelled as ${label.entity}${role}.`;
}

/** Labels that read the same on one line: one name, category, confidence and tag (before: "Binance · Exchange · High"
 * five times). Each one's own time, role and warning are kept. */
export interface LabelGroup {
  /** The first label of the group, whose name, category, confidence and tag the line shows. */
  head: LabelView;
  /** Every label of the group that says something of its own, in the order given (the head first). */
  labels: LabelView[];
  /** The distinct cautions of its labels, in order. */
  cautions: string[];
}

/** Labels grouped by what their line shows, in the order of each group's first label. */
export function groupLabels(labels: LabelView[]): LabelGroup[] {
  const groups = new Map<string, LabelGroup>();
  const all = new Map<string, LabelView[]>();
  for (const l of labels) {
    const key = JSON.stringify([l.entity, l.category, l.confidence, basisTag(l)]);
    const g = groups.get(key);
    if (!g) groups.set(key, { head: l, labels: [l], cautions: [] });
    else if (!g.labels.some((x) => labelStatement(x) === labelStatement(l))) g.labels.push(l);
    all.set(key, [...(all.get(key) ?? []), l]);
  }
  return [...groups].map(([key, g]) => ({
    ...g,
    cautions: [...new Set(all.get(key)!.map(labelCaution).filter((c): c is string => c !== null))],
  }));
}

/** Where a wrong label is reported and a name suggested: a prefilled issue on the project's tracker, which
 * is public (docs/LABEL_CORRECTIONS.md). The one place for this address. */
export const REPORT_LABEL_BASE = "https://github.com/OpenChainTrail/Open_ChainTrail/issues/new";

export function reportLabelHref(label: Pick<LabelView, "entity">, address: string): string {
  const q = new URLSearchParams({ template: "wrong-label.yml", title: `Wrong label: ${label.entity}`, address });
  return `${REPORT_LABEL_BASE}?${q.toString()}`;
}

/** The form to suggest a name for an address no label names (ADR-0129), filled in with the address and its
 * chain and nothing else of the trace; null where the text is not an address of that chain. The parameters
 * are the ids of the form's fields (`.github/ISSUE_TEMPLATE/suggest-a-name.yml`). */
export function suggestNameHref(chain: Chain, address: string): string | null {
  if (!isAddressOf(chain, address)) return null;
  const q = new URLSearchParams({ template: "suggest-a-name.yml", address, chain: CHAIN_NAMES[chain] });
  return `${REPORT_LABEL_BASE}?${q.toString()}`;
}
