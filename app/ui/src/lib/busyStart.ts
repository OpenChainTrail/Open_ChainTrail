// The start of a forward Ethereum or Tron trace is itself a busy wallet (ADR-0066): the words
// said first in the Story and printed in a report. The counts are what the source gave; that
// the address "behaves like a service" is an inference by the trace's own busy-wallet rule and
// is worded so. Nothing here changes a lead or an amount: the trace follows its start whatever
// it looks like, so past such a wallet the leads are shares, or the trace stops at its limit.

import type { BusyStartView } from "../api/types";
import { formatInt, formatUnitsShort } from "./format";
import { historyLimit } from "./meaning";
import type { Trace } from "./model";

export interface BusyStartNote {
  found: BusyStartView;
  /** One short sentence: the answer a reader needs first. */
  short: string;
  /** What that means for the amounts below, and what to report. */
  means: string;
  /** The trace stopped at this address: its history is past the trace's limit. */
  stopped: boolean;
}

export function busyStart(t: Trace): BusyStartView | null {
  return t.source.kind === "account" ? (t.source.view.busy_start ?? null) : null;
}

/** "about 2,002 transactions and 1,800 token transfers", as counted by the source. */
export function busyCounts(b: BusyStartView): string {
  const parts: string[] = [];
  if (b.tx_count > 0) parts.push(`${formatInt(b.tx_count)} transaction${b.tx_count === 1 ? "" : "s"}`);
  if (b.token_transfer_count > 0) parts.push(`${formatInt(b.token_transfer_count)} token transfer${b.token_transfer_count === 1 ? "" : "s"}`);
  return parts.join(" and ");
}

export function busyStartNote(t: Trace): BusyStartNote | null {
  const found = busyStart(t);
  if (!found || t.direction !== "forward") return null;
  const stopped = t.leads.some(
    (l) => l.address === found.address && l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null,
  );
  const paid = `${formatUnitsShort(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
  const short = `The address this payment went to behaves like a service's busy wallet (inferred): it has ${busyCounts(found)} to date.`;
  const pooled = "A wallet like that handles many people's money at once";
  const means = stopped
    ? `${pooled}, and it has more movements than this trace reads, so the ${paid} could not be followed past it. Tracing again with the same settings gives the same result. What to report is this address and this payment: only the service's own records say whose account was credited.`
    : `${pooled}, so past it the ${paid} cannot be followed as separate coins: the leads below are proportional shares of what the wallet paid out next, not this payment followed coin by coin. What to report first is this address and this payment: only the service's own records say whose account was credited.`;
  return { found, short, means, stopped };
}

/** The answer's first sentence where the address paid is a busy wallet: what to report first,
 * as page one of the report says it. The reading is still marked inferred. `own`: the Story
 * speaks to the person whose payment it is. */
export function busyHeadline(own: boolean): string {
  return own
    ? "Report the address you paid first. It looks like the wallet of an exchange or another service (inferred), so only they know whose account got your money."
    : "Report the address paid first. It looks like the wallet of an exchange or another service (inferred), so only they know whose account got the money.";
}

/** What the answer's amounts are after that sentence: estimates, or nothing past the wallet. */
export function busyAfter(n: Pick<BusyStartNote, "stopped">): string {
  return n.stopped ? "Past that address the trace could not go:" : "Past that address, as estimated shares:";
}

/** The same in a clause for the answer's own sentence, where the Story leads with something
 * more urgent (the freeze route) and keeps the long form in a fold: still "inferred". `own`: the
 * Story speaks to the person whose payment it is. */
export function busyClause(n: BusyStartNote, own: boolean): string {
  const paid = own ? "the address you paid" : "the address paid";
  return n.stopped
    ? `The trace could not go past ${paid}: it behaves like a busy wallet (inferred) with more movements than this trace reads.`
    : `These amounts are shares, because ${paid} behaves like a busy wallet (inferred).`;
}

/** The lines a report prints, the inference marked as one. */
export function busyStartReportLines(n: BusyStartNote): { reading: string; means: string; basis: string } {
  const c = n.found.claim;
  const basis =
    c.kind === "inference"
      ? `Inferred from the address's activity (confidence ${c.confidence}); no label names it here and this is not a finding about who owns it. ${c.evidence[0] ?? ""}.`
      : "";
  return { reading: n.short, means: n.means, basis };
}
