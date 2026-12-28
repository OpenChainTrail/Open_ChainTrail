// How good a name is, said wherever the answer uses it: a name of a whole group of addresses, and a name the company has
// not confirmed. Where a name comes from is never said (ADR-0170).

import type { MLead, Trace } from "./model";
import { labelCaution, labelStatement } from "./labelBasis";
import { nameRecord, ownLabel } from "./model";
import { isConfirmed } from "./quiet";
import { shortLabel } from "./names";
import { canBeAsked, outcomeGroup } from "./story";

/** Whether the lead's name is one given to a group of addresses, not to this one alone. */
export function groupName(t: Trace, l: MLead): boolean {
  return Boolean(nameRecord(t, l)?.label.named_by);
}

/** The share of the traced amount, in percent, from which a lead's name is spoken of here. */
const SPOKEN_PCT = 5n;

/** One sentence under the answer, where a real part of it ends at such names; else null. */
export function groupedNamesNote(t: Trace): string | null {
  const names = new Set<string>();
  for (const l of [...t.leads].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))) {
    if (!canBeAsked(outcomeGroup(l)) || l.equiv * 100n < t.shareBase * SPOKEN_PCT) continue;
    const name = groupName(t, l) ? nameRecord(t, l)?.label.entity : null;
    if (name) names.add(shortLabel(name));
  }
  if (names.size === 0) return null;
  const all = [...names].map((n) => `“${n}”`);
  const list = all.length > 1 ? `${all.slice(0, -1).join(", ")} and ${all[all.length - 1]!}` : all[0]!;
  return `${list} ${all.length > 1 ? "are names" : "is a name"} of a group of addresses, not confirmed by the service: such a group can take in someone else's address. Ask the service to confirm the address is its own.`;
}

/** How good the name of the answer's largest end is, in one sentence, where the service has not confirmed it: the
 * headline says such a name as plainly as a good one. */
export function nameQualityNote(t: Trace): string | null {
  const grouped = groupedNamesNote(t);
  if (grouped) return grouped;
  const l = [...t.leads].filter((x) => canBeAsked(outcomeGroup(x)) && !x.pastChain && x.equiv * 10n >= t.shareBase).sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0))[0];
  const r = l ? nameRecord(t, l) : null;
  if (!r || r.label.basis === "user" || r.label.basis === "official_act" || r.label.basis === "ledger" || isConfirmed(r.label)) return null;
  const caution = labelCaution(r.label);
  if (!caution) return null;
  const first = /^.*?\.(?=\s+[A-Z]|$)/.exec(caution)?.[0] ?? caution;
  const from = !r.from ? "" : ownLabel(t, l!)?.same ? " (taken here from the label on another address)" : " (its label is on another address)";
  return `How sure the name “${shortLabel(r.label.entity)}” is${from}: ${first} A lead, not proof.`;
}

/** What an inferred name rests on, for a report's details and the lead's own card: the address that carries
 * the label and what that label does not establish. Null for an end with a label of its own. */
export function nameFromText(t: Trace, l: Pick<MLead, "address" | "claim" | "title">): { address: string; says: string; caution: string | null } | null {
  const r = nameRecord(t, l);
  if (!r?.from) return null;
  const { label } = r;
  return {
    address: r.from,
    says: `${ownLabel(t, l)?.same ? `A label on this address gives the same name. The end was worked out from the label on another address, ${r.from}` : `The label is on another address, ${r.from}`}. Of that address: ${labelStatement(label)}`,
    caution: labelCaution(label),
  };
}

/** Said beside a lead's basis in a records table; empty where the name is not of that kind. */
export function namedByCell(t: Trace, l: MLead): string {
  return groupName(t, l) ? "; the name is of a group of addresses: ask if it is theirs" : "";
}
