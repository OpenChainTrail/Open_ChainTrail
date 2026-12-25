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
