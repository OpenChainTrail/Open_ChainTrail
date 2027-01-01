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
  if (label.basis === "derived") return "Our match";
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
    if (label.listed_to) return `This address was on ${sanctionsList(label)} as ${label.entity}${role}${from} until ${label.listed_to}, when it was taken off. A listing is not proof of who holds the keys.`;
    return `This address is on ${sanctionsList(label)} as ${label.entity}${role}${label.listed_from ? `, listed since ${label.listed_from}` : ""}. A listing is not proof of who holds the keys.`;
  }
  if (label.listed_to)
    return `This address is labelled as ${label.entity}${role}${from} until ${label.listed_to}. The label holds for transfers in that time; later ones may belong to someone else.`;
  if (label.basis === "derived") return `OpenChainTrail matched this address to ${label.entity}${role}. It is the app's own inference: a lead, not proof.`;
  return `This address is labelled as ${label.entity}${role}: a lead, not proof.`;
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
