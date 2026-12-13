// What a label says, in words that name who says it (ADR-0044). A label is never a fact of the
// ledger: "OKX lists this address as its own" is the exchange's statement, and it is worded so.

import type { LabelView } from "../api/types";

type Stated = Pick<LabelView, "entity" | "basis" | "role" | "listed_from" | "listed_to" | "as_of">;

/** The label's warning in its source's terms (what the label does not establish), or null. */
export function labelCaution(label: Pick<LabelView, "caution">): string | null {
  const text = label.caution?.trim();
  return text ? text : null;
}

/** A label's statement for a tooltip: who says so, the warning if it carries one, the source. */
export function labelTooltip(label: Stated & Pick<LabelView, "caution" | "source">): string {
  const caution = labelCaution(label);
  return `${labelStatement(label)}${caution ? ` Caution: ${caution}` : ""} Source: ${label.source}`;
}

/** The short tag before a label's name. */
export function basisTag(label: Pick<LabelView, "basis" | "listed_to">): string {
  if (label.basis === "entity_published") return label.listed_to ? "Listed before" : "Own list";
  if (label.basis === "official_act") return "Official list";
  if (label.basis === "user") return "Your label";
  return "Label";
}

/** One sentence: who says the address is whose, and for which time. */
export function labelStatement(label: Stated): string {
  const role = label.role ? ` (${label.role})` : "";
  switch (label.basis ?? null) {
    case "entity_published": {
      if (label.listed_to) {
        const from = label.listed_from ? `from ${label.listed_from} ` : "";
        return `${label.entity} listed this address as its own${role} ${from}until ${label.listed_to}, and lists it no more. The label holds for transfers in that time; later ones may belong to someone else.`;
      }
      const since = label.listed_from ? `, listed since ${label.listed_from}` : "";
      const seen = label.as_of ? `, last read on ${label.as_of}` : "";
      return `${label.entity} lists this address as its own${role}${since}${seen}. It is the entity's own statement, not checked on the ledger.`;
    }
    case "official_act":
      return `An official list names this address as ${label.entity}${role}${label.listed_from ? `, listed since ${label.listed_from}` : ""}. It is the authority's statement, not proof of who holds the keys.`;
    case "ledger":
      return `Read from the ledger: ${label.entity}${role}.`;
    case "research":
      return `Published research attributes this address to ${label.entity}${role}: a lead, not proof.`;
    case "user":
      return `You labelled this address as ${label.entity}${role}.`;
    default:
      return `A third-party label names this address as ${label.entity}${role}: a lead, not proof.`;
  }
}
