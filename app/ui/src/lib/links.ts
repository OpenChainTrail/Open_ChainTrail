// Companies that have to do with the one an end is named after (ADR-0151): the words are the built-in list's
// (`data/linked-services.toml`), each with its source. Said beside a name; no name, share or confidence changes by it.

import type { CompanyLinkView } from "../api/types";
import { whose } from "./format";
import { type MLead, type Trace, nameRecord } from "./model";
import { canBeAsked, outcomeGroup } from "./story";

/** What is on record about the company an end is named after. Where coins go next is said only to
 * somebody who follows them forward. */
export function linksAt(t: Trace, l: Pick<MLead, "address" | "claim">): CompanyLinkView[] {
  const links = nameRecord(t, l)?.label.links ?? [];
  return t.direction === "forward" ? links : links.filter((x) => x.kind !== "trades_through");
}

/** The most such sentences under one answer. */
const SHOWN = 2;

/** The sentences under the answer: for the ends that hold a tenth of the amount or more, largest first. */
export function linkedNotes(t: Trace): CompanyLinkView[] {
  const out = new Map<string, CompanyLinkView>();
  for (const l of [...t.leads].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))) {
    if (l.pastChain || l.equiv * 10n < t.shareBase || !canBeAsked(outcomeGroup(l))) continue;
    for (const x of linksAt(t, l)) out.set(x.text, x);
  }
  return [...out.values()].slice(0, SHOWN);
}

/** Who to contact about an end: the company named, or those the list says are to be asked for it. */
export function askedFor(t: Trace, l: Pick<MLead, "address" | "claim">, called: string): string[] {
  const ask = linksAt(t, l).find((x) => x.ask.length > 0)?.ask;
  return ask ?? [called];
}

/** "Contact HTX's compliance team", "Contact the compliance teams of both HitBTC and Changelly". */
export function contactTeam(who: readonly string[], team = "compliance team"): string {
  return who.length === 1 ? `Contact ${whose(who[0]!)} ${team}` : `Contact the ${team}s of both ${who.join(" and ")}`;
}

/** The host of a source, as the link's words. */
export function sourceName(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, "");
  } catch {
    return url;
  }
}

/** A label's links as plain text, for a report. */
export function linksText(links: readonly CompanyLinkView[]): string {
  return links.map((x) => `${x.text} (Source: ${x.sources.map(sourceName).join(", ")}, read ${x.checked}.)`).join(" ");
}
