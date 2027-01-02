// The start of a forward Ethereum or Tron trace is itself a busy wallet (ADR-0066): the words
// said first in the Story and printed in a report. The counts are what the source gave; that
// the address "behaves like a service" is an inference by the trace's own busy-wallet rule and
// is worded so. Nothing here changes a lead or an amount: the trace follows its start whatever
// it looks like, so past such a wallet the leads are shares, or the trace stops at its limit.

import type { BusyStartView } from "../api/types";
import { formatCount, formatInt, formatUnitsShort } from "./format";
import { historyLimit } from "./meaning";
import type { Trace } from "./model";
import { readInPart } from "./readInPart";
import { paidUnits } from "./storyMoney";

export interface BusyStartNote {
  found: BusyStartView;
  /** One short sentence: the answer a reader needs first. */
  short: string;
  /** What that means for the amounts below, and what to report. */
  means: string;
  /** The same as a report prints it: its answer box repeats what to report, and its records request
   * says why. */
  printed: string;
  /** The trace stopped at this address: its history is past the trace's limit. */
  stopped: boolean;
  /** Its activity is on a large service's scale (the rule's high band); below that, the wallet of whoever
   * was paid is as fair a reading, and both are said. */
  large: boolean;
}

/** Whether nothing was followed past the address paid: every lead of the trace is at it. */
export function stoppedAtStart(t: Trace, n: BusyStartNote | null): boolean {
  return n !== null && n.stopped && t.leads.every((l) => l.address === n.found.address);
}

export function busyStart(t: Trace): BusyStartView | null {
  return t.source.kind === "account" ? (t.source.view.busy_start ?? null) : null;
}

/** "2,002 transactions and at least 1,000 token transfers", as counted by the source. */
export function busyCounts(b: BusyStartView): string {
  const parts: string[] = [];
  if (b.tx_count > 0) parts.push(`${formatCount(b.tx_count, b.tx_count_at_least)} transaction${b.tx_count === 1 ? "" : "s"}`);
  if (b.token_transfer_count > 0) parts.push(`${formatCount(b.token_transfer_count, b.token_transfer_count_at_least)} token transfer${b.token_transfer_count === 1 ? "" : "s"}`);
  return parts.join(" and ");
}

export function busyStartNote(t: Trace): BusyStartNote | null {
  const found = busyStart(t);
  if (!found || t.direction !== "forward") return null;
  const stopped = t.leads.some(
    (l) => l.address === found.address && l.kind.kind === "unexplored" && historyLimit(l.kind.stop) !== null,
  );
  const paid = `${formatUnitsShort(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
  const large = found.claim.kind === "inference" && found.claim.confidence === "high";
  const counts = busyCounts(found);
  const short = large
    ? `The address this payment went to behaves like a service's busy wallet (inferred): it has ${counts} to date.`
    : `The address this payment went to is a busy wallet: it has ${counts} to date. That fits a service's shared wallet, such as an exchange's, and also a collecting wallet of whoever was paid (inferred).`;
  const pooled = large ? "A wallet like that handles many people's money at once" : "Many payments pass through a wallet like that";
  const ask = large ? "only the service's own records say whose account was credited" : "if it is a service's, only its own records say whose account was credited";
  const amounts = stopped
    ? `${pooled}, and it has more movements than this trace reads, so the ${paid} could not be followed past it. Tracing again with the same settings gives the same result; a higher history limit may go past it.`
    : `${pooled}, so past it the ${paid} cannot be followed as separate coins: the leads below are proportional shares of what the wallet paid out next, not this payment followed coin by coin.`;
  const inPart = readInPart(t, found.address);
  const means = `${amounts} What to report${stopped ? "" : " first"} is this address and this payment: ${ask}.${inPart ? ` ${inPart}` : ""}`;
  const printed = `${amounts.replace(" of what the wallet paid out next", "")} Report this address and this payment first.`;
  return { found, short, means, printed, stopped, large };
}

/** The answer's first sentence where the address paid is a busy wallet: where the money went, as far as anybody
 * knows. What to do about it is a step, not the answer. The reading is still marked inferred. `own`: the Story
 * speaks to the person whose payment it is. */
export function busyHeadline(n: Pick<BusyStartNote, "large">, own: boolean): string {
  const went = `${own ? "Your money" : "The money"} went to a busy wallet`;
  return n.large ? `${went}, likely an exchange's or another service's (inferred). Its name is not known.` : `${went}. Its owner is not known.`;
}

/** What to do there, a step a line: never to ask the owner, whom nobody knows. */
export function busySteps(own: boolean, tell: boolean): string[] {
  return [
    `If the money was stolen, report it${tell ? " in your country" : ""} now, with this report. Give the address ${own ? "you paid" : "paid"}: an official request can find out who runs it.`,
    ...(tell ? ["If you sent it from an exchange or an app, tell them too."] : []),
  ];
}

/** The whole answer where nothing was followed past the address paid: one sentence, in place of the
 * "not followed" ones that said the same thing three ways. */
export function busyStoppedText(t: Trace, own: boolean): string {
  const limit = t.leads.reduce((m, l) => Math.max(m, (l.kind.kind === "unexplored" && historyLimit(l.kind.stop)?.limit) || 0), 0);
  const paid = `${paidUnits(t.seedAmount, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
  return `Where ${own ? `your ${paid}` : `the ${paid} paid`} went from there is not known: the address has more than the ${formatInt(limit)} movements this trace reads of one address.`;
}

/** What the answer's amounts are after that sentence: estimates, or nothing past the wallet. */
export function busyAfter(n: Pick<BusyStartNote, "stopped">): string {
  return n.stopped ? "Past that address the trace could not go:" : "Past that address, as estimated shares:";
}

/** Both in one short line, for a report's answer box: the report says right above it that the address
 * is a busy wallet, and its first page has no room to say it twice. */
export function busyFirst(n: Pick<BusyStartNote, "stopped">, own: boolean): string {
  return `Report the address ${own ? "you paid" : "paid"} first. ${n.stopped ? "The trace stopped there:" : "Past it, as estimated shares:"}`;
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
  return { reading: n.short, means: n.printed, basis };
}
