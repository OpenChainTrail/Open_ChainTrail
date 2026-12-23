// The main route alone (ADR-0116, in place of the bundles of ADR-0082): it stands point by point,
// and everything that leaves it is gathered where it leaves, one bundle to a point ("+57
// addresses"). Pure: `buildDisplay` in lib/graph.ts draws what this says.
//
// Nothing is left out: every point is drawn or in exactly one bundle, and a bundle says how many
// it stands for and how much of the money goes into it.

import type { MEdge, Trace } from "./model";

/** The most points of a large trace's main routes: those not drawn quietly where it is seen whole. */
const MAIN_POINTS = 24;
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

/** The largest transfer that brought money to a point. */
function largestInto(id: string, parents: ReadonlyMap<string, readonly MEdge[]>): MEdge | undefined {
  let largest: MEdge | undefined;
  for (const e of parents.get(id) ?? []) if (!largest || e.equiv > largest.equiv) largest = e;
  return largest;
}

/** The points not in `drawn`, by the drawn point their money came from, by its largest transfer at
 * every step. One that leads nowhere drawn, or is alone, is drawn itself. */
function owners(visible: Iterable<string>, drawn: Set<string>, parents: ReadonlyMap<string, readonly MEdge[]>, toward: (e: MEdge) => string): Map<string, string[]> {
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
      const largest = largestInto(at, parents);
      at = largest ? toward(largest) : null;
    }
    for (const w of way) owner.set(w, found);
    return found;
  };
  const out = new Map<string, string[]>();
  for (const id of visible) {
    if (drawn.has(id)) continue;
    const at = ownerOf(id);
    if (at === null) drawn.add(id);
    else (out.get(at) ?? out.set(at, []).get(at)!).push(id);
  }
  for (const [at, members] of out)
    if (members.length === 1) {
      drawn.add(members[0]!);
      out.delete(at);
    }
  return out;
}

/** The bundle at a point after `opened` routes were drawn out of it. */
export const bundleAt = (at: string, opened = 0) => `${PREFIX}${at}${opened > 0 ? ` ${opened + 1}` : ""}`;

/** Which bundle each point not in `drawn` is in: that of the drawn point its money came from, by its
 * largest transfer at every step. A bundle in `expanded` opens one whole route at a time, the one
 * to its largest end (`worth`: how much ended at a point, 0 where nothing did), added to `drawn`,
 * and the rest of it is a bundle again (`bundleAt`). */
export function routeBundles(
  visible: ReadonlySet<string>,
  drawn: Set<string>,
  parents: ReadonlyMap<string, readonly MEdge[]>,
  toward: (e: MEdge) => string,
  worth: (id: string) => bigint,
  expanded: ReadonlySet<string>,
): Map<string, { at: string; members: string[] }> {
  const opened = new Map<string, number>();
  for (;;) {
    const out = new Map<string, { at: string; members: string[] }>();
    let more = false;
    for (const [at, members] of owners(visible, drawn, parents, toward)) {
      const times = opened.get(at) ?? 0;
      const key = bundleAt(at, times);
      if (!expanded.has(key)) {
        out.set(key, { at, members });
        continue;
      }
      more = true;
      opened.set(at, times + 1);
      let id: string | null = members.reduce((a, b) => (worth(b) > worth(a) ? b : a));
      while (id !== null && !drawn.has(id)) {
        drawn.add(id);
        const e: MEdge | undefined = largestInto(id, parents);
        id = e ? toward(e) : null;
      }
    }
    if (!more) return out;
  }
}
