// Leads that say the same of the same address, as one: the results panel's rows and the reports' tables.

import { type MLead, type Trace, isAllocated } from "./model";

/** Something that can be grouped: a lead (Bitcoin view or model) with its amount. */
interface Groupable<A> {
  title: string;
  address: { value: string } | string | null;
  amount: A;
  asset?: { contract: string | null };
}

/** Leads with the same outcome at the same address (coins of one wallet stopped at the hop
 * limit, say): one row with the total, its members listed on request. Account leads are also
 * kept apart by asset (an exchange reached in ETH and in USDT is two rows). */
export interface LeadGroup<L, A> {
  key: string;
  members: { lead: L; index: number }[];
  amount: A;
}

export function groupLeads<A extends number | bigint, L extends Groupable<A>>(list: { lead: L; index: number }[]): LeadGroup<L, A>[] {
  const by = new Map<string, LeadGroup<L, A>>();
  const out: LeadGroup<L, A>[] = [];
  for (const x of list) {
    const a = x.lead.address;
    const where = a === null ? null : typeof a === "string" ? a : a.value;
    const key = where ? `${x.lead.title}|${where}|${x.lead.asset?.contract ?? ""}` : `#${x.index}`;
    let g = by.get(key);
    if (!g) {
      g = { key, members: [], amount: (typeof x.lead.amount === "bigint" ? 0n : 0) as A };
      by.set(key, g);
      out.push(g);
    }
    g.members.push(x);
    g.amount = ((g.amount as number) + (x.lead.amount as number)) as A;
  }
  return out;
}

/** What a group's row says of its leads together: the whole amount, allocated where a part of it is, and how much
 * of it is certain. A lead that was mixed with nothing is certain in full. */
export function groupedLead(t: Trace, g: LeadGroup<MLead, bigint>): MLead {
  const leads = g.members.map((x) => x.lead);
  const head = leads.reduce((a, b) => (b.equiv > a.equiv ? b : a));
  const equiv = leads.reduce((s, l) => s + l.equiv, 0n);
  const mixed = head.mixed_in ?? leads.find((l) => l.mixed_in !== null)?.mixed_in ?? null;
  const certain = leads.some((l) => l.certain != null)
    ? leads.reduce((s, l) => s + (isAllocated(t, l) ? (l.certain ?? 0n) : l.amount), 0n)
    : head.certain;
  return { ...head, amount: g.amount, equiv, mixed_in: mixed, certain };
}
