// Where a lead's money is known to have gone on to another chain: the swap network's own record (ADR-0104)
// or the bridge's arrival, each shown by the other chain. The way on is there, so the end offers that one
// step and never a trace "through" the pool that swapped it.

import { CHAIN_NAMES } from "./assets";
import { continueRoute } from "./cross";
import type { MLead, Trace } from "./model";
import type { Route } from "./route";
import { swapAt, swapNotes } from "./swaps";

export interface WayOn {
  route: Route;
  /** "Continue on Ethereum". */
  label: string;
}

export function goesOn(t: Trace, lead: MLead | undefined): WayOn[] {
  if (!lead || t.direction !== "forward") return [];
  const swapped = swapAt(swapNotes(t), t.leads.indexOf(lead))?.outs.flatMap((o) => (o.next ? [o.next] : [])) ?? [];
  const crossed = (lead.bridgeExits ?? []).flatMap((e) => {
    const route = continueRoute(e, lead.mixed_in);
    return route && e.arrival?.status === "arrived" ? [{ route, label: `Continue on ${CHAIN_NAMES[e.arrival.chain]}` }] : [];
  });
  return [...swapped, ...crossed];
}

/** Whether going on there is the first thing to do: most of the money went that way, so the page's main button
 * follows it and the report to hand over, which could only say where it left this chain, is the second one. */
export function wayOnFirst(t: Trace): boolean {
  return (
    swapNotes(t).some((n) => n.outs.some((o) => o.next && !o.possible)) &&
    t.leads.filter((l) => goesOn(t, l).length > 0).reduce((s, l) => s + l.equiv, 0n) * 2n > t.shareBase
  );
}
