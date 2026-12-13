// The trace form folds to one line once a trace has run (review gaps, stage 5): the answer and
// the canvas get the screen; the line says what was traced and opens the form again.

import { shortId } from "./format";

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
