// What a label says, in words that name who says it (ADR-0044). A label is never a fact of the
// ledger: "OKX lists this address as its own" is the exchange's statement, and it is worded so.

import { whose } from "./format";
import type { Chain, LabelView } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { isAddressOf } from "./explorer";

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
  if (label.basis === "official_act") return label.listed_to ? "Official record, removed" : "Official record";
  if (label.basis === "user") return "Your label";
  if (label.basis === "derived") return "Our match";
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
      if (label.as_of)
        return `${label.entity} lists this address as its own${role}${since}, in its list as read on ${label.as_of}. It is the entity's own statement, not checked on the ledger; an older list may be out of date.`;
      return `${label.entity} lists this address as its own${role}${since}. It is the entity's own statement, not checked on the ledger.`;
    }
    case "official_act":
      // Taken off the list: said with both dates, never as a record still in force (ADR-0080:
      // OFAC listed Tornado Cash on 2022-08-08 and removed it on 2025-03-21).
      if (label.listed_to)
        return `An official record (a sanctions list or a court document) named this address as ${label.entity}${role}${label.listed_from ? ` from ${label.listed_from}` : ""} until ${label.listed_to}, when the authority took it off its list. It was the authority's statement, not proof of who holds the keys.`;
      return `An official record (a sanctions list or a court document) names this address as ${label.entity}${role}${label.listed_from ? `, listed since ${label.listed_from}` : ""}. It is the authority's statement, not proof of who holds the keys.`;
    case "ledger":
      return `Read from the ledger: ${label.entity}${role}.`;
    case "research":
      return `Published research attributes this address to ${label.entity}${role}: a lead, not proof.`;
    case "user":
      return `You labelled this address as ${label.entity}${role}.`;
    case "derived":
      return `OpenChainTrail matched this address to ${label.entity}${role} by reading on the ledger the transactions a document names. It is the app's own inference, not the document's or ${whose(label.entity)} statement: a lead, not proof.`;
    default:
      return `A third-party label names this address as ${label.entity}${role}: a lead, not proof.`;
  }
}

/** Labels that read the same on one line: one name, category, confidence and basis tag, with
 * every source that gives it (before: "Binance · Exchange · High · Own list" five times, once
 * per pack). Each source stays listed, with its own pack, date, note and caution. */
export interface LabelGroup {
  /** The first label of the group, whose name, category, confidence and tag the line shows. */
  head: LabelView;
  /** Every label in the group, in the order given (the head first). */
  sources: LabelView[];
  /** The distinct cautions of its sources, in order. */
  cautions: string[];
}

/** Labels grouped by what their line shows, in the order of each group's first label. */
export function groupLabels(labels: LabelView[]): LabelGroup[] {
  const groups = new Map<string, LabelGroup>();
  for (const l of labels) {
    const key = JSON.stringify([l.entity, l.category, l.confidence, basisTag(l)]);
    const g = groups.get(key);
    if (g) g.sources.push(l);
    else groups.set(key, { head: l, sources: [l], cautions: [] });
  }
  return [...groups.values()].map((g) => ({
    ...g,
    cautions: [...new Set(g.sources.map(labelCaution).filter((c): c is string => c !== null))],
  }));
}

/** "5 sources" beside a line that more than one source gives; empty for one. */
export function sourcesCount(g: LabelGroup): string {
  return g.sources.length > 1 ? `${g.sources.length} sources` : "";
}

/** Categories that say an address took part in a crime: their source and date are shown
 * beside the tag, never only in a tooltip. */
const CRIME: ReadonlySet<string> = new Set(["scam", "ransomware", "hack", "darknet", "terrorist_financing", "forfeiture"]);

export function isCrimeCategory(category: string): boolean {
  return CRIME.has(category);
}

/** Who a label comes from, short: the source's host name, or the pack's name. */
function labelSourceShort(label: Pick<LabelView, "source" | "pack">): string {
  try {
    const u = new URL(label.source);
    if (u.protocol === "http:" || u.protocol === "https:") return u.hostname.replace(/^www\./, "");
  } catch {
    // not a URL: fall back to the pack
  }
  return label.pack;
}

/** "per ransomwhe.re, 2022-02-15": shown beside a crime label's tag. */
export function labelPer(label: Pick<LabelView, "source" | "pack" | "as_of">): string {
  return `per ${labelSourceShort(label)}${label.as_of ? `, ${label.as_of}` : ""}`;
}

/** Where a wrong label is reported and a name suggested: a prefilled issue on the project's tracker, which
 * is public (docs/LABEL_CORRECTIONS.md). The one place for this address. */
export const REPORT_LABEL_BASE = "https://github.com/OpenChainTrail/Open_ChainTrail/issues/new";

export function reportLabelHref(label: Pick<LabelView, "pack" | "entity">, address: string): string {
  const q = new URLSearchParams({
    template: "wrong-label.yml",
    title: `Wrong label: ${label.entity} (${label.pack})`,
    address,
    pack: label.pack,
  });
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
