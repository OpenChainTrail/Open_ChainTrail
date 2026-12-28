// What the label data says about a trace's points beyond what its record carries (the service's `label_notes`, read from the label data the trace
// used as it ended). Display only: no lead, share or verdict changes.
//
// - The start's label: a backward trace from a Tornado Cash deposit called the pool "Start:
//   0xd90e2f…24f31b" although a High label names it. The label is said as a label.
// - The listing dates of a sanctions label, beside the dates of the traced transfers at that
//   address: before or after the designation is a compliance reader's first question. Both dates
//   are what their sources say (the chain; the list, as its pack records it), and the comparison
//   is worded as one of two dates, never as whether the sanctions applied.

import type { EntityCategory, ListingView } from "../api/types";
import { formatInt, formatUtcDate } from "./format";
import { CONFIDENCE_NAMES, categoryName } from "./meaning";
import { listedAt, type MLabelSeen, type Trace } from "./model";

/** The start's label in one line, said as a label ("labelled … : a lead, not proof"); null when
 * the trace's start has none the record does not already show. */
export function startLabelText(t: Trace): string | null {
  const l = t.startLabels[0];
  if (!l) return null;
  return `${l.address}: ${labelWords(l)}`;
}

/** Who sent a forward trace's payment, where a label names them (the engine follows the payment and never
 * looks the payer up): one line for under the answer and beside "From" in every report. Of several labelled
 * addresses a Bitcoin payment was spent from, each name once. Null where no label names one. */
export function senderText(t: Trace): string | null {
  if (t.direction !== "forward") return null;
  const seen = new Set<string>();
  const senders = (t.source.view.label_notes?.senders ?? []).filter((l) => {
    const key = `${l.entity} ${l.category}`;
    return !seen.has(key) && !!seen.add(key);
  });
  if (senders.length === 0) return null;
  const said = senders.slice(0, SENDERS_SHOWN).map((l) => labelWords({ address: l.address.value, entity: l.entity, category: l.category, claim: l.claim }, false));
  const more = senders.length - said.length;
  return `Sent from an address ${said.join("; and from one ")}${more > 0 ? `; and from ${formatInt(more)} more with another label` : ""}. A lead, not proof of who holds it.${serviceSent(senders.map((l) => l.category))}`;
}

/** Which packs the sender's names are from, for "More about this answer". */
export function senderPacks(t: Trace): string | null {
  if (senderText(t) === null) return null;
  const packs = new Set((t.source.view.label_notes?.senders ?? []).flatMap((l) => (l.claim.kind === "attribution" ? [`“${l.claim.source}”`] : [])));
  return packs.size === 0 ? null : `The sender's name is from the label pack${packs.size === 1 ? "" : "s"} ${[...packs].join(", ")}.`;
}

/** A name such as "Bridgers" means nothing to somebody who only sees that it paid: what such a service
 * does, and what that says about their own payment. Said only where every labelled payer is one. */
function serviceSent(categories: EntityCategory[]): string {
  const all = (...of: EntityCategory[]) => categories.every((c) => of.includes(c));
  if (all("bridge", "dex", "swap_service")) return " Such a service takes in one coin and pays out another, or the same one on another chain. If this was your payment, it went out through that service, not straight from your own wallet.";
  if (all("exchange")) return " If this was your payment, it was a withdrawal from an account there: that company has a record of it.";
  return "";
}

const SENDERS_SHOWN = 3;

/** `proof`: with what a label is not, where nothing after it says so, and the pack it is from (`senderPacks` says that
 * where the line itself is in plain view). */
export function labelWords(l: MLabelSeen, proof = true): string {
  const where =
    l.claim.kind === "attribution"
      ? `, a label ${proof ? `from the “${l.claim.source}” pack,` : "of"} ${CONFIDENCE_NAMES[l.claim.confidence].toLowerCase()} confidence`
      : "";
  return `labelled “${l.entity || categoryName(l.category)}” (${categoryName(l.category)}${where})${proof ? ": a lead, not proof of who holds it" : ""}`;
}

/** The traced transfers' times at an address (Unix seconds), oldest first: the trace's flows
 * from or to it, and the traced payment itself where the address is the start. */
export function timesAt(t: Trace, address: string): number[] {
  const out: number[] = [];
  for (const f of t.flows) if (f.time !== null && (f.from === address || f.to === address)) out.push(f.time);
  for (const e of t.graph.edges) if (e.role.role === "seed" && e.time !== null && (e.from === address || e.to === address)) out.push(e.time);
  if (t.source.kind === "bitcoin") {
    for (const o of t.source.view.report.seed_outputs) if (o.time !== null && o.address?.value === address) out.push(o.time);
  } else {
    // Older saved reports may lack the seed's ends.
    const r = t.source.view.report;
    if (r.seed_time !== null && r.seed_time !== undefined && (r.seed_to?.value === address || r.seed_from?.value === address)) out.push(r.seed_time);
  }
  return [...new Set(out)].sort((a, b) => a - b);
}

/** Days from one ISO date to another (UTC). */
function daysBetween(from: string, to: string): number {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86_400_000);
}

const dayWord = (n: number) => (n === 1 ? "1 day" : `${formatInt(n)} days`);

/** Where a set of transfer days falls against a listing: a statement about two dates. */
export function againstListing(days: string[], listing: Pick<ListingView, "listed_from" | "listed_to">): string {
  if (days.length === 0) return "The trace has no time for its transfers at this address, so they cannot be set against these dates.";
  const first = days[0]!;
  const last = days[days.length - 1]!;
  const when = first === last ? `on ${first}` : `between ${first} and ${last}`;
  const head = `The traced transfers at this address were made ${when} (UTC, read from the chain)`;
  const from = listing.listed_from;
  const to = listing.listed_to;
  if (from && last < from) {
    const gap = daysBetween(last, from);
    return `${head}: ${first === last ? `${dayWord(gap)} ` : ""}before the listing date.`;
  }
  if (from && first === from && last === from)
    return `${head}: on the listing date itself; whether before or after the listing cannot be told from the dates.`;
  if (from && first < from) return `${head}: some before the listing date, some on or after it.`;
  if (to && first > to) return `${head}: after the date the source stopped listing the address.`;
  if (to && last > to) return `${head}: some while the source listed the address, some after it stopped.`;
  if (from) {
    const gap = daysBetween(from, first);
    return `${head}: ${first === last && gap > 0 ? `${dayWord(gap)} ` : ""}${gap > 0 ? "after" : "on or after"} the listing date.`;
  }
  return to ? `${head}: while the source listed the address.` : `${head}.`;
}

export interface ListingNote {
  address: string;
  entity: string;
  pack: string;
  /** "listed from 2022-04-14" (and "to …"), as the pack records it. */
  dates: string;
  /** The traced transfers there against those dates. */
  against: string;
}

/** One note per sanctions label of the trace that has listing dates. */
export function listingNotes(t: Trace): ListingNote[] {
  return t.listings.map((l) => {
    const dates =
      l.listed_from && l.listed_to
        ? `listed from ${l.listed_from} to ${l.listed_to}`
        : l.listed_from
          ? `listed from ${l.listed_from}`
          : l.listed_to
            ? `listed until ${l.listed_to}`
            : "listed (since when is not recorded)";
    return {
      address: l.address,
      entity: l.entity,
      pack: l.pack,
      dates,
      against: againstListing([...new Set(timesAt(t, l.address).map((s) => formatUtcDate(s)))], l),
    };
  });
}

/** A listing note as one sentence, for lines and reports. */
export function listingSentence(n: ListingNote): string {
  return `${n.entity} (${n.address}): on a sanctions list, ${n.dates} as the “${n.pack}” pack records it. ${n.against}`;
}

/** The addresses a forward trace was paid to that are a listed person's deposit address at a service. A trace
 * follows its own start whatever its label, so it goes on there (a remainder still at the address, too); one
 * that ends there and nowhere else is `MLead.listed` alone. */
export function listedStarts(t: Trace): { address: string; person: string; service: string }[] {
  if (t.direction !== "forward") return [];
  const whole = (a: string) => t.leads.length > 0 && t.leads.every((l) => l.address === a);
  const paid = t.graph.nodes.flatMap((n) => (n.seed && n.address ? [n.address] : []));
  // A trace of a whole Bitcoin transaction starts at the transaction's point.
  if (t.source.kind === "bitcoin") paid.push(...t.source.view.report.seed_outputs.flatMap((o) => (o.address ? [o.address.value] : [])));
  return [...new Set(paid)].filter((a) => !whole(a)).flatMap((address) => {
    const at = listedAt(t.source.view.label_notes, address);
    return at ? [{ address, ...at }] : [];
  });
}

/** The ends at a listed person's deposit address at a service (ADR-0165): the listing, said before the answer
 * itself. One sentence an address, the largest first; null where the trace has none. */
export function listedCustomerText(t: Trace): string | null {
  const notes = listingNotes(t);
  const lines = new Map<string, string>();
  for (const s of listedStarts(t)) {
    const n = notes.find((x) => x.address === s.address);
    lines.set(
      s.address,
      `On a sanctions list: ${s.person}${n ? `, ${n.dates}` : ""}, with the address paid, ${s.address}. A label calls that address their deposit address at ${s.service}: what is paid out of it is the service's own money, so what follows may be payments to its other customers.`,
    );
  }
  for (const l of [...t.leads].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))) {
    if (!l.address || !l.listed || lines.has(l.address)) continue;
    const n = notes.find((x) => x.address === l.address);
    lines.set(
      l.address,
      `On a sanctions list: ${l.listed.person}${n ? `, ${n.dates}` : ""}, with the address ${l.address}. A label calls that address their deposit address at ${l.listed.service}: what is paid out of it is the service's own money, so the trace does not go on from there.`,
    );
  }
  const more = lines.size - LISTED_SHOWN;
  return lines.size === 0 ? null : `${[...lines.values()].slice(0, LISTED_SHOWN).join(" ")}${more > 0 ? ` The same at ${formatInt(more)} more address${more === 1 ? "" : "es"}.` : ""}`;
}

const LISTED_SHOWN = 2;

/** The same in a few words, to open a line that gives the answer in one; "" where there is nothing to say. */
export function listedFirst(t: Trace): string {
  const who = [...new Set([...listedStarts(t).map((s) => s.person), ...t.leads.flatMap((l) => (l.listed ? [l.listed.person] : []))])];
  return who.length === 0 ? "" : `On a sanctions list: ${who[0]}${who.length > 1 ? ` and ${formatInt(who.length - 1)} more` : ""}. `;
}

/** The note for one address, if it has one. */
export function listingFor(t: Trace, address: string | null | undefined): ListingNote | null {
  if (!address) return null;
  return listingNotes(t).find((n) => n.address === address) ?? null;
}

/** Said with every listing note: what the two dates do and do not show. */
export const LISTING_GUIDE =
  "Both dates are what their sources say: the transfer's from the chain, the listing's from the sanctions list as the label pack records it. Comparing them is not a legal finding: whether a restriction applied to these funds is for a legal or compliance team.";
