// A name that a third party's grouping of addresses gives a wallet, said as that party's wherever
// the answer uses it (before: "99.61% reached exchanges: HitBTC, Poloniex" read as the services'
// own, and only a tooltip said that a website had named the wallets by addresses spent together).

import { whose } from "./format";
import type { MLead, Trace } from "./model";
import { labelCaution, labelStatement } from "./labelBasis";
import { nameRecord } from "./model";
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

/** What an inferred name rests on, for a report's details and the lead's own card: the address that carries
 * the label, who says so and what it does not establish. Null for an end with a label of its own. */
export function nameFromText(t: Trace, l: Pick<MLead, "address" | "claim">): { address: string; says: string; caution: string | null } | null {
  const r = nameRecord(t, l);
  if (!r?.from) return null;
  const { label } = r;
  const who = label.named_by
    ? ` The name is ${whose(label.named_by)}, given by grouping addresses; the link in the evidence is where the ledger was read, not a page that names the wallet.`
    : "";
  return {
    address: r.from,
    says: `The label is on another address, ${r.from}. Of that address: ${labelStatement(label)}${who}`,
    caution: labelCaution(label),
  };
}

/** Said beside a lead's basis in a records table; empty where the name is not of that kind. */
export function namedByCell(t: Trace, l: MLead): string {
  const who = namedBy(t, l);
  return who ? `; the name is ${whose(who)}, from grouping addresses: ask if it is theirs` : "";
}
