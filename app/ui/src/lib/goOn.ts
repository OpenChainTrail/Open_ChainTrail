// "Follow it further": where a real part of the traced money stopped at the trace's own limit (its steps, or
// how many transactions or addresses it reads), going on is the Story's main button. A reader who sees "15% was
// not followed further" with no way on beside it takes a setting for an answer. And the same
// for the address paid being just past what a trace reads of one address: one button reads on.
//
// Both start the same trace again with a higher limit, so there is one result with one accounting
// (what was read before comes from the local cache). Nothing here says what will be found.

import { busyStart, busyStartNote, stoppedAtStart } from "./busyStart";
import { formatInt, formatShare, plural } from "./format";
import { type Trace, isAtStart } from "./model";
import { bandText } from "./verification";
import { DEFAULT_MAX_ADDRESSES, DEFAULT_MAX_HISTORY, DEFAULT_MAX_HOPS, DEFAULT_MAX_TXS, type Route } from "./route";

/** The smallest part stopped at a limit, in percent of the traced amount, that makes going on the main button. */
export const GO_ON_PERCENT = 10n;
/** The most movements one press reads of one address: past it the wait is long enough to choose on the form. */
export const READ_ON_MOST = 20_000;

const MOST = { hops: 100, addresses: 2_000, txs: 5_000 };

export interface GoOn {
  /** What stopped, in one sentence. */
  line: string;
  label: string;
  route: Route;
}

/** The leads that stopped at a limit of the trace, not at an address a label names (that stop has its own
 * words), nor past a possible payout chain. */
export function limitLeads(t: Trace): number[] {
  return t.leads.flatMap((l, i) =>
    !isAtStart(l) && !l.stopLabel && !l.pastChain && l.kind.kind === "unexplored" && (l.kind.stop.reason === "hop_limit" || l.kind.stop.reason === "budget") ? [i] : [],
  );
}

/** The next step up: the usual limit where the trace ran under it, else twice what it had. */
const raised = (now: number, usual: number, most: number) => Math.min(most, now < usual ? usual : now * 2);

/** The same trace with higher limits, or null: too little stopped at a limit, or `here` (the page's own
 * route) is not a trace that can be asked for again. */
export function goOn(t: Trace, here: Route): GoOn | null {
  if ((here.page !== "trace" && here.page !== "atrace") || !here.params || here.params.look) return null;
  const leads = limitLeads(t);
  const equiv = leads.reduce((s, i) => s + t.leads[i]!.equiv, 0n);
  if (t.shareBase <= 0n || equiv * 100n < t.shareBase * GO_ON_PERCENT) return null;
  const reasons = new Set(leads.map((i) => (t.leads[i]!.kind.kind === "unexplored" ? (t.leads[i]!.kind as { stop: { reason: string } }).stop.reason : "")));
  if (t.config.maxHops >= MOST.hops && reasons.has("hop_limit") && !reasons.has("budget")) return null;
  const steps = t.config.maxHops;
  const more = reasons.has("hop_limit") ? raised(steps, DEFAULT_MAX_HOPS, MOST.hops) : steps;
  const btc = here.page === "trace";
  const reads = btc ? (here.params.maxTxs ?? DEFAULT_MAX_TXS) : (here.params.maxAddresses ?? DEFAULT_MAX_ADDRESSES);
  // More steps reach more places: what it may read goes up with them.
  const read = raised(reads, btc ? DEFAULT_MAX_TXS : DEFAULT_MAX_ADDRESSES, btc ? MOST.txs : MOST.addresses);
  if (more === steps && read === reads) return null;
  // This page's link asked for that much already (a recorded trace answers with what it has).
  if (more > steps && !reasons.has("budget") && (here.params.maxHops ?? DEFAULT_MAX_HOPS) >= more) return null;
  const route: Route =
    here.page === "trace"
      ? { ...here, params: { ...here.params, maxHops: more, maxTxs: read, run: true } }
      : { ...here, params: { ...here.params, maxHops: more, maxAddresses: read, run: true } };
  const forward = t.direction === "forward";
  const what = btc ? "transactions" : "addresses";
  const limit = reasons.has("hop_limit") ? `after ${plural(steps, "step")}` : `after reading ${formatInt(reads)} ${what}`;
  return {
    line: `${formatShare(equiv, t.shareBase)} stopped at this trace's own limit, ${limit}, not at an end.`,
    label: `${forward ? "Follow it further" : "Trace it further back"} (${more > steps ? `up to ${more} steps` : `up to ${formatInt(read)} ${what}`})`,
    route,
  };
}

/** The history limit that takes the whole of the address paid, by the source's own counts with room to
 * spare; null where they are only "at least" or too many for one press. */
export function historyToRead(t: Trace): number | null {
  const b = busyStart(t);
  if (!b || t.source.kind !== "account") return null;
  if (b.claim.kind === "inference" && b.claim.evidence.some((e) => /at least/.test(e))) return null;
  const count = t.seedAsset.contract !== null ? b.token_transfer_count : b.tx_count;
  const now = t.source.view.report.config.max_history;
  const need = Math.ceil((count * 1.1) / 500) * 500;
  return need > now && need <= READ_ON_MOST ? need : null;
}

/** How long reading a Tron wallet of `movements` to its end and going on takes, in minutes: about 0.65
 * for each 1,000 movements (200 a page), then the addresses it paid, where the two free keys count.
 * From one payment to a wallet of 2,211, ADR-0114: 366, 384 and 630 s without keys, 133 and 227 s with them. */
export function tronReadOnWait(movements: number, keys = false): string {
  const read = (movements / 1000) * 0.65;
  const band = (low: number, high: number) => bandText({ low: Math.round((read + low) * 60), high: Math.round((read + high) * 60) });
  // Only the time that is this person's, where both keys are saved.
  if (keys) return `On Tron that takes ${band(0.8, 2.5)}.`;
  return `On Tron that takes ${band(4, 10)}, or ${band(0.8, 2.5)} with its two free keys (Settings). “Verify facts” on every fact can then take over half an hour without them.`;
}

/** The trace is stopped at the address paid by so little that reading on is the thing to do: the count
 * is known and at most twice what the trace read. Then that button is the page's main one, and the
 * report to hand over a plain one: it could only say that nothing was followed. */
export function readsOnFirst(t: Trace): boolean {
  if (t.direction !== "forward" || t.source.kind !== "account" || !stoppedAtStart(t, busyStartNote(t))) return false;
  const all = historyToRead(t);
  return all !== null && all <= 2 * t.source.view.report.config.max_history;
}

/** Where the trace got no further than the address paid because it is a little past what a trace reads: the
 * same trace, reading all of it. */
export function readOn(t: Trace, here: Route, keys = false): GoOn | null {
  if (here.page !== "atrace" || !here.params || !stoppedAtStart(t, busyStartNote(t))) return null;
  const all = historyToRead(t);
  if (all === null) return null;
  const b = busyStart(t)!;
  const wait = t.chain === "tron" ? ` ${tronReadOnWait(t.seedAsset.contract !== null ? b.token_transfer_count : b.tx_count, keys)}` : "";
  return {
    line: `Tracing again with up to ${formatInt(all)} movements instead of ${formatInt(here.params.maxHistory ?? DEFAULT_MAX_HISTORY)} can go past it${wait === "" ? ", and takes longer." : `.${wait}`} Past this address the amounts are shares of everything it paid out, not this payment followed coin by coin.`,
    label: "Read all of its movements and go on",
    route: { ...here, params: { ...here.params, maxHistory: all, run: true } },
  };
}
