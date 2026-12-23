// A large trace drawn whole (ADR-0082): the main routes stand point by point, and everything that
// leaves them is gathered where it leaves, one bundle to a point ("+57 addresses"). A bundle opens
// one step at a time: the points right behind it are drawn, and what goes on from each of those is
// a bundle of its own. Pure: `buildDisplay` in lib/graph.ts draws what this says.
//
// Nothing is left out: every point is drawn or in exactly one bundle, and a bundle says how many
// it stands for and how much of the money goes into it.

import type { MEdge, Trace } from "./model";

/** The most points of the main routes drawn one by one before any bundle is opened. */
export const MAIN_POINTS = 24;
/** The most routes looked at: the largest ends of a trace. */
const MAIN_ROUTES = 12;

const PREFIX = "bundle:";
export const isBundleId = (id: string) => id.startsWith(PREFIX);

/** The points on the way to the largest ends, as many whole routes as fit in `MAIN_POINTS`: the
 * largest end's always, however long it is, and always those to the ends in `first` (a warning is
 * never gathered into a count). `spine`: a lead's way from the start. */
export function mainPoints(t: Trace, spine: (lead: number) => ReadonlySet<string>, first: readonly number[] = []): Set<string> {
  const main = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  const largest = t.leads
    .map((l, i) => ({ i, equiv: l.equiv }))
    .sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : a.i - b.i))
    .slice(0, MAIN_ROUTES);
  const must = new Set([...(largest[0] ? [largest[0].i] : []), ...first]);
  for (const i of [...must, ...largest.map((l) => l.i)]) {
    const more = [...spine(i)].filter((id) => !main.has(id));
    if (must.has(i) || main.size + more.length <= MAIN_POINTS) for (const id of more) main.add(id);
  }
  return main;
}

/** Which bundle each point not in `drawn` is in: that of the drawn point its money came from, by
 * its largest transfer at every step. `expanded` opens bundles a step, which draws more points:
 * they are added to `drawn`. One point alone is drawn itself, never as a bundle of one. */
export function bundles(
  visible: Iterable<string>,
  drawn: Set<string>,
  parents: ReadonlyMap<string, readonly MEdge[]>,
  children: ReadonlyMap<string, readonly MEdge[]>,
  toward: (e: MEdge) => string,
  away: (e: MEdge) => string,
  expanded: ReadonlySet<string>,
): Map<string, string[]> {
  const queue = [...drawn].filter((id) => expanded.has(PREFIX + id));
  for (let id = queue.pop(); id !== undefined; id = queue.pop())
    for (const e of children.get(id) ?? []) {
      const next = away(e);
      if (drawn.has(next)) continue;
      drawn.add(next);
      if (expanded.has(PREFIX + next)) queue.push(next);
    }
  const owner = new Map<string, string | null>();
  const ownerOf = (id: string): string | null => {
    const way: string[] = [];
    let at: string | null = id;
    let found: string | null = null;
    while (at !== null) {
      if (drawn.has(at)) {
        found = at;
        break;
      }
      const known = owner.get(at);
      if (known !== undefined) {
        found = known;
        break;
      }
      // Money going round in a circle: met before, so it leads nowhere drawn.
      owner.set(at, null);
      way.push(at);
      let largest: MEdge | undefined;
      for (const e of parents.get(at) ?? []) if (!largest || e.equiv > largest.equiv) largest = e;
      at = largest ? toward(largest) : null;
    }
    for (const w of way) owner.set(w, found);
    return found;
  };
  const out = new Map<string, string[]>();
  for (const id of visible) {
    if (drawn.has(id)) continue;
    const at = ownerOf(id);
    if (at === null) {
      drawn.add(id);
      continue;
    }
    const key = PREFIX + at;
    (out.get(key) ?? out.set(key, []).get(key)!).push(id);
  }
  for (const [key, members] of out)
    if (members.length === 1) {
      drawn.add(members[0]!);
      out.delete(key);
    }
  return out;
}
