// The trace form folds to one line once a trace has run: the answer and
// the canvas get the screen; the line says what was traced and opens the form again.

import type { StillToRead } from "../api/types";
import { formatUtc, formatUtcDate, formatUtcTime, shortId } from "./format";

export interface FoldFacts {
  /** "Bitcoin", "Tron", … */
  chain: string;
  direction: "forward" | "backward";
  /** The seed transaction. */
  id: string;
  /** The recipient traced, when one was given. */
  to?: string | null;
  /** The output traced (Bitcoin), when one was given. */
  vout?: number | null;
  /** "2,000 USDT", when the trace knows it. */
  amount?: string | null;
  /** More payments traced together with this one (ADR-0095): how many. */
  more?: number;
}

/** The line's facts as the result shown has them: its direction, and the recipient or output of
 * its own start where the request named one. A result is made for its request, so the two agree;
 * the demo shows a recorded trace for any id, and the line must not say "Forward… output 1" over
 * an answer that was traced back. */
export function factsOfResult(asked: FoldFacts, result: { direction: "forward" | "backward"; start?: { vout: number | null; address: string | null } }): FoldFacts {
  const start = result.start;
  return {
    ...asked,
    direction: result.direction,
    to: asked.to ? (start?.address ?? asked.to) : asked.to,
    vout: asked.vout !== null && asked.vout !== undefined ? (start?.vout ?? asked.vout) : asked.vout,
  };
}

/** The form as the result shown was made: its direction, recipient and output from the line's
 * facts (`factsOfResult`). Opened again with "Edit", the form must not show "Where did it go?,
 * output 1" over an answer that was traced back from output 0, which the demo's recorded trace
 * for any id can be. Nothing else of the form changes. */
export function formAsTraced<T extends { direction: "forward" | "backward"; to: string; vout?: string }>(form: T, facts: FoldFacts): T {
  const out = { ...form, direction: facts.direction, to: facts.to ?? form.to };
  if (form.vout !== undefined && facts.vout !== null && facts.vout !== undefined) out.vout = String(facts.vout);
  return out;
}

/** "Forward from 3a1b2c…d4e5 · 2,000 USDT paid to THQKid…AmpaUE · Tron". */
export function foldSummary(f: FoldFacts): string {
  const head = `${f.direction === "forward" ? "Forward" : "Backward"} from ${shortId(f.id)}`;
  const what = f.to
    ? `${f.amount ? `${f.amount} ` : ""}paid to ${shortId(f.to, 8, 6)}`
    : f.vout !== null && f.vout !== undefined
      ? `${f.amount ? `${f.amount}, ` : ""}output ${f.vout}`
      : (f.amount ?? null);
  // Several starts: the first one named, then how many more; the amount is of all together.
  if (f.more && f.more > 0) {
    const first = f.to ? ` paid to ${shortId(f.to, 8, 6)}` : f.vout !== null && f.vout !== undefined ? `, output ${f.vout}` : "";
    const all = `${f.more + 1} payments${f.amount ? `, ${f.amount} in all` : ""}`;
    return [`${head}${first} + ${f.more} more`, all, f.chain].join(" · ");
  }
  return [head, what, f.chain].filter(Boolean).join(" · ");
}

/**
 * Said under the folded form when a trace is shown from memory (its link was opened again):
 * the reader must know that nothing was read again and how old the result is.
 * `tracedAt` is the result's `generated_at`, in seconds.
 */
export function shownAgainNote(tracedAt: number, now: Date = new Date()): string {
  // In UTC, as every other time in the app (before: "5:56 AM" stood beside UTC times).
  const sameDay = formatUtcDate(tracedAt) === formatUtcDate(now.getTime() / 1000);
  const when = sameDay ? formatUtcTime(tracedAt) : formatUtc(tracedAt);
  return `Shown as traced at ${when}. Nothing was read again; newer movements are not in it.`;
}

/**
 * What a running trace says before it can measure its own pace, so that the first minute is
 * not a bare timer (before: a three-minute Tron trace gave no idea how long it would take).
 * No promise: how long depends on how busy the addresses are and on the free data sources.
 */
/** How long the usual trace of a chain takes at most, as `waitNote` words it. */
const USUAL_MS = { bitcoin: 60_000, ethereum: 120_000, rollup: 120_000, tron: 300_000 } as const;

export function waitNote(chain: "bitcoin" | "ethereum" | "rollup" | "tron", elapsedMs = 0): string {
  // Past the time it names, the sentence about most traces is no longer about this one.
  if (elapsedMs > USUAL_MS[chain])
    return "This trace is taking longer than most: it goes through busy addresses, or a free data source answers slowly. You can open other pages meanwhile: the trace goes on and stays listed at the bottom of the window.";
  const usual =
    chain === "bitcoin"
      ? "Most Bitcoin traces take under a minute"
      : chain === "tron"
        ? "A Tron trace often takes a few minutes, because the free Tron source answers slowly"
        : "A trace here often takes a minute or two";
  return `${usual}; one through very busy addresses takes longer. You can open other pages meanwhile: the trace goes on and stays listed at the bottom of the window.`;
}

/** What a running trace has done so far, as its page says it under the clock. */
export interface RunningCounts {
  /** Transactions read (Bitcoin) or address histories read (Ethereum, Tron, the rollups). */
  read: number;
  /** Branches still waiting to be followed. */
  waiting: number;
  leads: number;
  /** Bitcoin: the most transactions still to read. */
  toRead?: StillToRead | null;
}

/** The most transactions a running Bitcoin trace still reads, as things stand now. */
export function stillToRead(t: StillToRead): number {
  return t.budget + (t.on_chain ? t.chain : 0);
}

/**
 * The bound of a running Bitcoin trace in words. A long chain of payments is read outside the
 * limit the person set (before: "207 transactions read (it stops at 100 …)").
 */
function bound(t: StillToRead | null | undefined, max: string): string {
  if (!t || (!t.on_chain && t.budget > 0))
    return ` (it stops at ${max}, the “Max transactions to fetch” limit, unless a long chain of payments turns up)`;
  if (!t.on_chain) return ` (the “Max transactions to fetch” limit of ${max} is reached: it is finishing)`;
  const more = stillToRead(t).toLocaleString("en-US");
  return t.budget > 0
    ? `, at most ${more} more (it follows a long chain of payments, read besides the “Max transactions to fetch” limit of ${max})`
    : `, at most ${more} more (the “Max transactions to fetch” limit of ${max} is reached; only the long chain of payments goes on)`;
}

const count = (n: number, one: string, many: string) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

/**
 * The line under a running trace's clock (before: "0 address histories read (budget 60),
 * 1 branch queued" stood still for 30 seconds and "budget" meant nothing to a first-time user).
 * Before the first count it says what the trace waits on; after, the counts in plain words with
 * the limit named as the form names it.
 */
export function runningText(kind: "bitcoin" | "account", c: RunningCounts | null, limit: number): string {
  const max = limit.toLocaleString("en-US");
  if (kind === "account") {
    if (!c || c.read === 0)
      return "Reading the first address's history. It comes from the free source page by page, so at a busy address this first step alone can take a minute or more.";
    return `${count(c.read, "address", "addresses")} read (it stops at ${max}, the “Max addresses” limit), ${c.waiting === 0 ? "none" : `${c.waiting.toLocaleString("en-US")} more`} waiting, ${count(c.leads, "lead", "leads")} so far.`;
  }
  if (!c || c.read === 0)
    return "Reading the first transaction. Transactions are kept on this computer once fetched, so repeat traces are much faster.";
  return `${count(c.read, "transaction", "transactions")} read${bound(c.toRead, max)}, ${c.waiting === 0 ? "no branch" : count(c.waiting, "branch", "branches")} waiting, ${count(c.leads, "lead", "leads")} so far.`;
}

/**
 * Whether a trace link asks before it reads anything. A trace starts by itself only where the
 * person asked for it in this window a moment ago (`askedHere` in `lib/linkIntent.ts`: a
 * "Trace…" link or button pressed here). Opened any other way (a new window, a reload, Back
 * and Forward, a pasted or saved link) while neither this window nor the app holds its result,
 * the link shows its form filled in, with "Trace" to press: it would send the trace's lookups
 * unasked, take as long as the first time, and could replace a result that was checked. The
 * demo's recorded traces hold nothing and answer at once: they run.
 */
export function asksBeforeRetrace(askedHere: boolean, held: boolean, demo: boolean): boolean {
  return !askedHere && !held && !demo;
}

/** Said where an opened trace link waits for "Trace". */
export const RETRACE_ASK =
  "This link names a trace, and its result is not held here (the link was opened in a new window or from outside, OpenChainTrail was restarted, or many traces were made since). Nothing has been read yet: pressing Trace sends the trace's lookups and can take as long as the first time.";
