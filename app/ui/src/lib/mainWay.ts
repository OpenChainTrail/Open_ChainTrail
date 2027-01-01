// The route the graph draws straight across (ADR-0116): the answer's own, and where the person
// followed the money on from its end (ADR-0074), the answer's route of that trace after it, and so
// on. Before, the straight line stopped at the first trace's end and every trace followed after it
// went down a step, its side routes beside it.

import { leadSpine, nodeForLead } from "./graph";
import { type Board, joinedId } from "./join";
import type { MEdge, Trace } from "./model";
import { answerLead } from "./story";

interface Way {
  nodes: Set<string>;
  edges: Set<string>;
}

/** The points and transfers of the straight route, by their ids on the board; undefined where no money went anywhere. */
export function mainWay(first: Trace, board: Board): Way | undefined {
  const lead = answerLead(first);
  if (lead === null) return undefined;
  const way = direct(first, lead);
  let end = nodeForLead(first, lead)?.id ?? null;
  for (const f of [...board.follows].sort((a, b) => a.n - b.n)) {
    // One followed from a point beside the route leaves the route as it is.
    if (f.at !== end || !board.offsets.has(f.n)) continue;
    const next = answerLead(f.trace);
    if (next === null) continue;
    const on = direct(f.trace, next);
    const seeds = new Set(f.trace.graph.nodes.filter((n) => n.seed).map((n) => n.id));
    const there = (id: string) => (seeds.has(id) ? f.at : joinedId(f.n, id));
    for (const id of on.nodes) way.nodes.add(there(id));
    for (const id of on.edges) way.edges.add(joinedId(f.n, id));
    const last = nodeForLead(f.trace, next)?.id;
    if (last !== undefined) end = there(last);
  }
  return way;
}

/** A lead's main way from the start, without the rounds the money made back to the start before it left for good:
 * they are side routes, and on a straight line they would be drawn over it. */
function direct(t: Trace, lead: number): Way {
  const spine = leadSpine(t, lead);
  const forward = t.direction === "forward";
  const into = new Map<string, MEdge>();
  for (const e of t.graph.edges) if (spine.edges.has(e.id) && e.source !== e.target) into.set(forward ? e.target : e.source, e);
  const starts = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  const first = [...spine.nodes].find((id) => starts.has(id));
  const end = nodeForLead(t, lead);
  if (!end || first === undefined || !into.has(first) || starts.has(end.id)) return spine;
  const way: Way = { nodes: new Set([end.id]), edges: new Set() };
  for (let at = end.id; !starts.has(at); ) {
    const e = into.get(at);
    const from = e && (forward ? e.source : e.target);
    if (!e || from === undefined || way.nodes.has(from)) return spine;
    way.edges.add(e.id);
    way.nodes.add(from);
    at = from;
  }
  return way;
}
