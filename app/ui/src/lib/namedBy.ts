// A name that a third party's grouping of addresses gives a wallet, said as that party's wherever
// the answer uses it (before: "99.61% reached exchanges: HitBTC, Poloniex" read as the services'
// own, and only a tooltip said that a website had named the wallets by addresses spent together).

import { whose } from "./format";
import type { MLead, Trace } from "./model";
import { labelCaution, labelStatement } from "./labelBasis";
import { nameRecord, ownLabel } from "./model";
import { shortLabel } from "./names";
import { canBeAsked, outcomeGroup } from "./story";

/** The third party whose grouping gave the lead's name, or null. */
export function namedBy(t: Trace, l: MLead): string | null {
  return nameRecord(t, l)?.label.named_by ?? null;
}

/** The share of the traced amount, in percent, from which a lead's name is spoken of here. */
const SPOKEN_PCT = 5n;

/** One sentence under the answer, where a real part of it ends at such names; else null. */
export function groupedNamesNote(t: Trace): string | null {
  const by = new Map<string, Set<string>>();
  for (const l of [...t.leads].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))) {
    if (!canBeAsked(outcomeGroup(l)) || l.equiv * 100n < t.shareBase * SPOKEN_PCT) continue;
    const who = namedBy(t, l);
    const name = who ? nameRecord(t, l)?.label.entity : null;
    if (!who || !name) continue;
    by.set(who, (by.get(who) ?? new Set()).add(shortLabel(name)));
  }
  if (by.size === 0) return null;
  const said = [...by].map(([who, names]) => {
    const all = [...names].map((n) => `“${n}”`);
    const list = all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all[all.length - 1]!}` : all[0]!;
    return `${list} ${all.length > 1 ? "are names" : "is a name"} ${who} gives by grouping addresses, not the service's own word; its groups can take in someone else's address.`;
  });
  return `${said.join(" ")} Ask the service to confirm the address is its own.`;
}

/** How good the name of the answer's largest end is, in one sentence of its own source's caution, where that
 * source is neither the service itself, an official record nor the ledger: the headline says the name as
 * plainly as a good one ("Gemini" from a dashboard's list, "ProBit" from another chain's page). */
export function nameQualityNote(t: Trace): string | null {
  const grouped = groupedNamesNote(t);
  if (grouped) return grouped;
  const l = [...t.leads].filter((x) => canBeAsked(outcomeGroup(x)) && !x.pastChain && x.equiv * 10n >= t.shareBase).sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))[0];
  const r = l ? nameRecord(t, l) : null;
  if (!r || (r.label.basis && !["third_party", "derived", "research"].includes(r.label.basis))) return null;
  const caution = labelCaution(r.label);
  if (!caution) return null;
  const first = /^.*?\.(?=\s+[A-Z]|$)/.exec(caution)?.[0] ?? caution;
  const from = !r.from ? "" : ownLabel(t, l!)?.same ? " (taken here from the label on another address)" : " (its label is on another address)";
  return `Where the name “${shortLabel(r.label.entity)}” comes from${from}: ${first} A lead, not proof.`;
}

/** What an inferred name rests on, for a report's details and the lead's own card: the address that carries
 * the label, who says so and what it does not establish. Null for an end with a label of its own. */
export function nameFromText(t: Trace, l: Pick<MLead, "address" | "claim" | "title">): { address: string; says: string; caution: string | null } | null {
  const r = nameRecord(t, l);
  if (!r?.from) return null;
  const { label } = r;
  const who = label.named_by
    ? ` The name is ${whose(label.named_by)}, given by grouping addresses; the link in the evidence is where the ledger was read, not a page that names the wallet.`
    : "";
  return {
    address: r.from,
    says: `${ownLabel(t, l)?.same ? `A label on this address gives the same name. The end was worked out from the label on another address, ${r.from}` : `The label is on another address, ${r.from}`}. Of that address: ${labelStatement(label)}${who}`,
    caution: labelCaution(label),
  };
}

/** Said beside a lead's basis in a records table; empty where the name is not of that kind. */
export function namedByCell(t: Trace, l: MLead): string {
  const who = namedBy(t, l);
  return who ? `; the name is ${whose(who)}, from grouping addresses: ask if it is theirs` : "";
}
