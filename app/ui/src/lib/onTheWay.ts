// A labelled address a forward trace went through (ADR-0141). Most of the money can reach an
// address the reader came to ask about, a seizure address for example, and the trace then go a
// step further: an answer that speaks only of where the trace stopped loses it.

import type { Claim } from "../api/types";
import { documentSays } from "./documented";
import type { MLead, Trace } from "./model";

/** Percent of the traced amount that must have reached the address before the answer opens with it. */
export const ON_THE_WAY_PERCENT = 50n;

export interface OnTheWay {
  address: string;
  entity: string;
  category: MLead["category"];
  claim: Claim;
  /** How much of the traced amount reached it, each part counted once. */
  equiv: bigint;
}

/** What reached an address, without what may have come back to it: a payment from a place the
 * address's own money can have got to is left out, so the same coins are never counted twice. */
function reached(t: Trace, address: string): bigint {
  const after = new Set([address]);
  const queue = [address];
  while (queue.length > 0) {
    const at = queue.pop()!;
    for (const f of t.flows)
      if (f.from === at && f.to && !after.has(f.to)) {
        after.add(f.to);
        queue.push(f.to);
      }
  }
  const sum = t.flows.reduce((s, f) => (f.to === address && !(f.from && after.has(f.from)) ? s + f.equiv : s), 0n);
  return sum > t.shareBase ? t.shareBase : sum;
}

/** The labelled address most of a forward trace's money reached before it went on, or null: the one a
 * documented case's own document names, else the last one reached. A name of low confidence never opens an
 * answer, and the start is where the question began, not an answer to it. */
export function onTheWay(t: Trace): OnTheWay | null {
  if (t.direction !== "forward" || t.shareBase <= 0n) return null;
  const starts = new Set(t.starts.map((s) => s.address));
  const goneOn = new Set(t.flows.flatMap((f) => (f.from && f.from !== f.to ? [f.from] : [])));
  const step = (address: string) => Math.min(...t.flows.filter((f) => f.to === address).map((f) => f.hop));
  const found = t.labelsSeen
    .filter((l) => l.entity && l.claim.kind !== "fact" && l.claim.confidence !== "low" && !starts.has(l.address) && goneOn.has(l.address))
    .map((l) => ({ address: l.address, entity: l.entity, category: l.category, claim: l.claim, equiv: reached(t, l.address) }))
    .filter((l) => l.equiv * 100n >= t.shareBase * ON_THE_WAY_PERCENT)
    .sort((a, b) => step(b.address) - step(a.address) || (b.equiv > a.equiv ? 1 : b.equiv < a.equiv ? -1 : 0));
  const named = new Set(documentSays(t.seed, found.map((l) => l.address))?.claims.map((c) => c.address));
  return found.find((l) => named.has(l.address)) ?? found[0] ?? null;
}
