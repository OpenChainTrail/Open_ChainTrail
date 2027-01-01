// A trace that carries on by itself on the other chain (ADR-0104 addendum, ADR-0125): where a forward
// trace's money went through a bridge that delivered it, or into a swap network whose payment
// out the other chain shows, the trace "Continue on …" would start is started when the trace
// finishes, as a trace followed on the same board (ADR-0074). It is the very same request, a
// listed task that can be stopped, with its own places, amounts and facts check: nothing is added
// across chains, and the first trace's ends and amounts stay as they are. Pure: which traces, in
// what order, and the words; the board starts them.

import { listedFirst } from "./labelNotes";
import { CHAIN_NAMES } from "./assets";
import type { Chain } from "../api/types";
import { bridgedAmount, continueRoute } from "./cross";
import { type FollowRoute, isFollowRoute } from "./follow";
import { formatShare } from "./format";
import { type MLead, type Trace, isAtStart } from "./model";
import { storyAnswer } from "./story";
import { swapNotes } from "./swaps";

/** At most this many traces are started by themselves for one trace: the largest first. The rest
 * keep their "Continue on …" button. A trace carried on is not carried on again by itself. */
export const MAX_CARRY = 2;

export interface CarryOn {
  /** The lead of the trace it goes on from. */
  lead: number;
  /** The chain it goes on on. */
  chain: Chain;
  /** How the link across is known: the bridge's deposit and its delivery, both read from the
   * ledgers, the swap service's own record with the payment out read from the other chain, or what
   * the payer's own address got there, which is likely the same money (ADR-0184). */
  by: "bridge" | "swap" | "own_address";
  /** A swap: what its record is called where it is not the network's own, and whether the payment
   * out is one that fits the record, not one the record names (ADR-0125). */
  record?: string;
  inferred?: boolean;
  route: FollowRoute;
  /** The part of the first trace's money that went that way, in its own units: less than the
   * lead's where a contract passed on only a part of the payment (ADR-0117), and for each of several
   * payments into a swap that ended at one address. */
  equiv: bigint;
  /** The task's and the section's name. */
  label: string;
}

function chainOf(r: FollowRoute): Chain {
  return r.page === "trace" ? "bitcoin" : r.chain;
}

/** The traces to start by themselves for a trace that has just finished, largest lead first.
 * `past`: the trace is itself one taken on through a service, or a look past a sweep: none. */
export function carryOns(t: Trace, past = false): CarryOn[] {
  if (t.direction !== "forward" || past) return [];
  const found: CarryOn[] = [];
  const add = (lead: number, by: CarryOn["by"], route: unknown, crossed?: bigint, swap: Pick<CarryOn, "record" | "inferred"> = {}) => {
    const l: MLead | undefined = t.leads[lead];
    if (!l || isAtStart(l) || !route || !isFollowRoute(route as FollowRoute)) return;
    const r = route as FollowRoute;
    if (found.some((f) => JSON.stringify(f.route) === JSON.stringify(r))) return;
    const chain = chainOf(r);
    const equiv = crossed !== undefined && crossed < l.amount ? (l.equiv * crossed) / l.amount : l.equiv;
    found.push({ lead, chain, by, route: r, label: `Carried on on ${CHAIN_NAMES[chain]}`, equiv, ...swap });
  };
  t.leads.forEach((l, i) => {
    for (const e of l.bridgeExits ?? []) if (e.arrival?.status === "arrived") add(i, "bridge", continueRoute(e, l.mixed_in), bridgedAmount(e));
  });
  for (const n of swapNotes(t)) {
    const lead = n.leads[0];
    if (lead === undefined) continue;
    const record = n.found.service === "THORChain" ? {} : { record: n.basis };
    // A payment the service gave back went to its sender: offered as a button, never started unasked.
    const by = n.found.record.status === "own_address" ? "own_address" : "swap";
    for (const o of n.outs) if (o.next && !o.out.refund && !o.possible) add(lead, by, o.next.route, BigInt(n.found.traced), o.inferred ? { ...record, inferred: true } : record);
  }
  return found
    .sort((a, b) => (a.equiv === b.equiv ? a.lead - b.lead : a.equiv > b.equiv ? -1 : 1))
    .slice(0, MAX_CARRY);
}

/** The line under the Story's headline while it runs. */
export function carryRunning(c: Pick<CarryOn, "chain" | "by" | "record" | "inferred">): string {
  const record = c.record ?? "the swap network's record";
  const swapped = c.inferred ? `${record} states the payment out, and that chain shows one that fits` : `${record} names the payment out, and that chain shows it`;
  const how = c.by === "bridge" ? "the bridge delivered it there" : c.by === "own_address" ? "the payer's own address likely got the money there" : swapped;
  return `Carrying on on ${CHAIN_NAMES[c.chain]}: ${how}…`;
}

/** What the carried-on trace found, in one line: its own answer in its short form, said as that
 * trace's. `first`: the trace it was carried on from. */
export function carryLine(first: Trace, c: Pick<CarryOn, "chain" | "by" | "equiv" | "record" | "inferred">, result: Trace): string {
  const share = `${formatShare(c.equiv, first.shareBase)} of this`;
  const own = "to the payer's own address (inferred)";
  const how = c.by === "bridge" ? "through a bridge" : c.by === "own_address" ? own : `through a swap (${c.inferred ? "which payment there is this one's is inferred" : c.record ? `named by ${c.record}` : "the network's own record, not a ledger fact"})`;
  return `${share} ${c.by === "own_address" ? "likely " : ""}went on to ${CHAIN_NAMES[c.chain]} ${how}. Traced on there, as a trace of its own: ${listedFirst(result)}${storyAnswer(result).short}`;
}

// Which results have just finished in this window: the board starts a carry-on only for those,
// once. A trace shown again from memory reads nothing on its own.
const fresh = new WeakSet<object>();

/** Called by the trace pages when a trace has just finished here, whole. */
export function markFresh(result: object): void {
  fresh.add(result);
}

/** Whether to carry this result on now; true once. */
export function takeFresh(result: object): boolean {
  return fresh.delete(result);
}

// What the board carried on for a result, as the Story says it: published by the board, which
// holds the followed traces, and read under the Story's headline.
export type CarryState =
  | { kind: "running"; stop: () => void }
  | { kind: "done"; trace: Trace }
  | { kind: "failed" };

export interface Carried {
  carry: CarryOn;
  state: CarryState;
}

const carried = new WeakMap<object, readonly Carried[]>();
const listeners = new Set<() => void>();

export function publishCarried(result: object, list: readonly Carried[]): void {
  const before = carried.get(result) ?? [];
  if (before.length === list.length && before.every((b, i) => b.carry === list[i]!.carry && b.state.kind === list[i]!.state.kind)) return;
  carried.set(result, list);
  for (const f of listeners) f();
}

const NONE: readonly Carried[] = [];

export function carriedOf(result: object): readonly Carried[] {
  return carried.get(result) ?? NONE;
}

export function watchCarried(f: () => void): () => void {
  listeners.add(f);
  return () => listeners.delete(f);
}
