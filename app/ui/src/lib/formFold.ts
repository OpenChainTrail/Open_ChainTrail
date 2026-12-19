// The trace form folds to one line once a trace has run (review gaps, stage 5): the answer and
// the canvas get the screen; the line says what was traced and opens the form again.

import { formatUtc, formatUtcDate, shortId } from "./format";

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
}

/** "Forward from 3a1b2c…d4e5 · 2,000 USDT paid to THQKid…AmpaUE · Tron". */
export function foldSummary(f: FoldFacts): string {
  const head = `${f.direction === "forward" ? "Forward" : "Backward"} from ${shortId(f.id)}`;
  const what = f.to
    ? `${f.amount ? `${f.amount} ` : ""}paid to ${shortId(f.to, 8, 6)}`
    : f.vout !== null && f.vout !== undefined
      ? `${f.amount ? `${f.amount}, ` : ""}output ${f.vout}`
      : (f.amount ?? null);
  return [head, what, f.chain].filter(Boolean).join(" · ");
}

/**
 * Said under the folded form when a trace is shown from memory (its link was opened again):
 * the reader must know that nothing was read again and how old the result is (review 4).
 * `tracedAt` is the result's `generated_at`, in seconds.
 */
export function shownAgainNote(tracedAt: number, now: Date = new Date()): string {
  // In UTC, as every other time in the app (review 5: "5:56 AM" stood beside UTC times).
  const full = formatUtc(tracedAt);
  const sameDay = formatUtcDate(tracedAt) === formatUtcDate(now.getTime() / 1000);
  const when = sameDay ? full.slice(11) : full;
  return `Shown as traced at ${when}. Nothing was read again; newer movements are not in it.`;
}

/**
 * What a running trace says before it can measure its own pace, so that the first minute is
 * not a bare timer (review 4: a three-minute Tron trace gave no idea how long it would take).
 * No promise: how long depends on how busy the addresses are and on the free data sources.
 */
export function waitNote(chain: "bitcoin" | "ethereum" | "rollup" | "tron"): string {
  const usual =
    chain === "bitcoin"
      ? "Most Bitcoin traces take under a minute"
      : chain === "tron"
        ? "A Tron trace often takes a few minutes, because the free Tron source answers slowly"
        : "A trace here often takes a minute or two";
  return `${usual}; one through very busy addresses takes longer. You can open other pages meanwhile: the trace goes on and stays listed at the bottom of the window.`;
}
