// How a point of a trace is named where there is little room: the Story's step lines, the
// graph's captions, the Route table, the river's ends (review 5, designer M1).
//
// Two rules, both display only (the label itself, its source and its basis are unchanged and
// shown in full in the details and the reports):
// - A court caption is long ("Defendant property, United States v. 280 Virtual Currency
//   Accounts (D.D.C. 1:20-cv-02396)"): in a line it is its first words ("Defendant property"),
//   the whole caption a click away.
// - Where two different addresses in one view carry the same name, each gets its short address
//   ("Defendant property 0x8bb6…1fc5 → Defendant property 0x742b…4ca9"), so the steps and the
//   points can be told apart.

import { shortId } from "./format";
import type { Trace } from "./model";

/** Captions of US court cases and forfeiture notices: the words before the case's own name. */
const CAPTIONS: RegExp[] = [
  // "Defendant property, United States v. …", "Seized funds, United States v. …"
  /^(.{4,60}?), (?:United States|U\.S\.|USA) v\. /,
  // "Property in a US forfeiture notice (…)", "Property named in a forfeiture case, W.D. Wash. (…)"
  /^(Property (?:named )?in a (?:US )?forfeiture (?:case|notice))[ ,(]/,
];

/** A label's name for a line: a court caption's first words, any other name as it is. */
export function shortLabel(name: string): string {
  for (const re of CAPTIONS) {
    const m = re.exec(name);
    if (m) return m[1]!;
  }
  return name;
}

/** Whether `shortLabel` leaves words out (the full name is then shown on click). */
export function isShortened(name: string): boolean {
  return shortLabel(name) !== name;
}

/** A point to name: its name in the view (a label, a lead's title or a short address) and the
 * address it stands for, when it is one. */
export interface Named {
  key: string;
  name: string;
  address: string | null;
}

/** Each point's name for one view: `shortLabel`, and the short address where another address
 * in the view reads the same. A point whose name is its address is left as it is. */
export function distinctNames(points: Named[]): Map<string, string> {
  const addressesOf = new Map<string, Set<string>>();
  for (const p of points) {
    if (!p.address || isAddressName(p)) continue;
    const n = shortLabel(p.name);
    (addressesOf.get(n) ?? addressesOf.set(n, new Set()).get(n)!).add(p.address);
  }
  const out = new Map<string, string>();
  for (const p of points) {
    if (!p.address || isAddressName(p)) {
      out.set(p.key, p.name);
      continue;
    }
    const n = shortLabel(p.name);
    out.set(p.key, (addressesOf.get(n)?.size ?? 0) > 1 ? `${n} ${shortId(p.address, 6, 4)}` : n);
  }
  return out;
}

function isAddressName(p: Named): boolean {
  return !!p.address && (p.name === p.address || p.name === shortId(p.address, 8, 6) || p.name === shortId(p.address, 6, 4));
}

const cache = new WeakMap<Trace, Map<string, string>>();

/** Every point's name for lines in one trace (graph node id → name), worked out once per trace:
 * every view of the trace names a point the same way. */
export function traceNames(t: Trace): Map<string, string> {
  let names = cache.get(t);
  if (!names) {
    names = distinctNames(t.graph.nodes.map((n) => ({ key: n.id, name: n.label.replace(/\n/g, " "), address: n.address })));
    cache.set(t, names);
  }
  return names;
}
