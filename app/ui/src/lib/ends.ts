// "Find and filter" (ADR-0146): every place the money ended as a list that can be searched, narrowed
// to a kind and ticked, beside the graph. Pure. The kinds, their order, their words and their sums
// are the Story's own (`storyAnswer` in lib/story.ts), so the list never says another thing than the
// answer; a place is an address, with everything that ended there under one kind.

import { amountQuery, findNodes, nodeForLead } from "./graph";
import { type MAsset, type MEdge, type MLead, type Trace, groupByAsset } from "./model";
import { leadPayment } from "./routeTable";
import { type Outcome, storyAnswer } from "./story";

/** The list is offered from this many places: fewer are read at a glance in the results. */
export const LIST_FROM = 6;

/** One place the money ended (forward) or came from (backward). */
export interface End {
  /** Tells the rows apart: the point and the kind. */
  key: string;
  /** Its point of the trace, by its own id: what a tick draws the route to. */
  node: string;
  /** The kind it is counted under: an outcome of the Story's answer. */
  kind: string;
  /** Its leads (indexes into `Trace.leads`), the largest first. */
  leads: number[];
  /** Seed equivalent of them together. */
  equiv: bigint;
  amounts: { asset: MAsset; amount: bigint }[];
}

export interface Ends {
  list: End[];
  kinds: Outcome[];
}

/** Every end, the largest first. Money counted at another start (ADR-0095) is no end and not in it. */
export function endsOf(t: Trace): Ends {
  const kinds = storyAnswer(t).outcomes.filter((o) => o.leads.length > 0);
  const at = new Map<string, End>();
  for (const o of kinds)
    for (const i of o.leads) {
      const node = nodeForLead(t, i)?.id;
      if (node === undefined) continue;
      const key = `${o.key}|${node}`;
      const end = at.get(key) ?? at.set(key, { key, node, kind: o.key, leads: [], equiv: 0n, amounts: [] }).get(key)!;
      const l = t.leads[i]!;
      end.leads.push(i);
      end.equiv += l.equiv;
      end.amounts = groupByAsset([...end.amounts, { asset: l.asset, amount: l.amount }]);
    }
  const list = [...at.values()].sort((a, b) => (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  for (const e of list) e.leads.sort((a, b) => (t.leads[b]!.equiv > t.leads[a]!.equiv ? 1 : t.leads[b]!.equiv < t.leads[a]!.equiv ? -1 : a - b));
  return { list, kinds };
}

export type EndOrder = "largest" | "newest" | "name";

export interface EndFilter {
  text: string;
  /** Kinds chosen; none chosen is every kind. */
  kinds: ReadonlySet<string>;
  order: EndOrder;
  /** Only the ends at these points (a group of the graph), or null. */
  within: ReadonlySet<string> | null;
}

/** An amount typed whole ("0.5" finds 0.5 and 0.51, never 10.5), in the asset's own units. */
function amountFits(text: string, amounts: End["amounts"]): boolean {
  return amounts.some(({ asset, amount }) => {
    const q = amountQuery(text, asset.decimals);
    if (!q || q.typed > asset.decimals) return false;
    const step = 10n ** BigInt(asset.decimals - q.typed);
    return amount - (amount % step) === q.units;
  });
}

/** What a place can be found by in words: every name it has on the screen, its label and its ids. */
const words = (l: MLead, kind: string) => [l.title, l.plain, l.stopLabel?.entity, l.address, l.txid, kind].filter(Boolean).join("\n").toLowerCase();

const timeOf = (t: Trace, e: End) => Math.max(...e.leads.map((i) => leadPayment(t, i).time ?? 0));

/** The ends the search and the kinds leave, in the order chosen. */
export function filterEnds(t: Trace, { list, kinds }: Ends, f: EndFilter, nameOf: (e: End) => string): End[] {
  const text = f.text.trim().toLowerCase();
  const kindName = new Map(kinds.map((k) => [k.key, k.label]));
  // A few digits are an amount; an address or an id can be all digits only when long.
  const digits = /^[\d.,\s]+$/.test(text) && text.length < 8;
  const found = list.filter(
    (e) =>
      (f.kinds.size === 0 || f.kinds.has(e.kind)) &&
      (f.within === null || f.within.has(e.node)) &&
      (text === "" || amountFits(text, e.amounts) || (!digits && e.leads.some((i) => words(t.leads[i]!, kindName.get(e.kind) ?? "").includes(text)))),
  );
  if (f.order === "newest") return found.sort((a, b) => timeOf(t, b) - timeOf(t, a));
  if (f.order === "name") {
    const names = new Map(found.map((e) => [e.key, nameOf(e)]));
    return found.sort((a, b) => names.get(a.key)!.localeCompare(names.get(b.key)!));
  }
  return found;
}

/** Points on the way that a search finds and no end stands at, best match first. */
export function onTheWay(t: Trace, ends: Ends, text: string) {
  const at = new Set(ends.list.map((e) => e.node));
  return findNodes(t, text).filter((n) => !at.has(n.id) && !n.lead);
}

/** The ticked points that hiding `off` hides too: those themselves and every one whose drawn route
 * goes through them. Left ticked, they stayed in the graph with no line to them. */
export function behind(t: Trace, ticked: Iterable<string>, off: readonly string[]): string[] {
  return [...ticked].filter((id) => {
    const way = routesOf(t, [id]).nodes;
    return off.some((x) => way.has(x));
  });
}

/** The largest route from the start to each of these points, together: what ticking them draws. */
export function routesOf(t: Trace, ids: Iterable<string>): { nodes: Set<string>; edges: Set<string> } {
  const fwd = t.direction === "forward";
  const seeds = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  const into = new Map<string, MEdge>();
  for (const e of t.graph.edges) {
    if (e.source === e.target) continue;
    const at = fwd ? e.target : e.source;
    const best = into.get(at);
    if (!best || e.equiv > best.equiv) into.set(at, e);
  }
  const nodes = new Set<string>();
  const edges = new Set<string>();
  for (const id of ids) {
    // Met before: the rest of the way is drawn already (and money going in a circle ends here).
    for (let at: string | undefined = id; at !== undefined && !nodes.has(at); ) {
      nodes.add(at);
      const e: MEdge | undefined = seeds.has(at) ? undefined : into.get(at);
      if (!e) break;
      edges.add(e.id);
      at = fwd ? e.source : e.target;
    }
  }
  return { nodes, edges };
}
