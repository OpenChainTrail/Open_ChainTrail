// A trace from several starts (ADR-0095): what the app says about them, in one place.
//
// Several payments are traced as one trace with one accounting. Where money of one start was
// paid on in a payment that is itself another start, the engine ends that part in a lead with
// the stop reason `at_start` and follows the payment from its own start only. The sum of those
// leads is what the starts count twice; shares are shares of the rest (`Trace.shareBase`).
//
// Everything here is read from the report: the starts it lists, their sum, the `at_start` leads.

import { formatInt, formatUnits, formatUnitsShort, formatUtcDate, shortId } from "./format";
import { type MStart, type Trace, countedTwice, severalStarts } from "./model";

/** Starts listed before "and N more" where a list has to stay short. */
export const STARTS_SHOWN = 5;

const short = (t: Trace, v: bigint) => `${formatUnitsShort(v, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;
const exact = (t: Trace, v: bigint) => `${formatUnits(v, t.seedAsset.decimals)} ${t.seedAsset.symbol}`;

export interface StartsAnswer {
  /** "3 payments, 65,000.00 USDT in all." */
  line: string;
  /** Where starts overlap: "25,000.00 USDT of that passed from one start into another, so it is
   * counted once: 40,000.00 USDT is followed here." Else null. */
  twice: string | null;
  /** The longer explanation, opened on click. */
  more: string[];
}

/** What a trace from several starts says first; null for a trace from one start. */
export function startsAnswer(t: Trace): StartsAnswer | null {
  if (!severalStarts(t)) return null;
  const n = t.starts.length;
  const twice = countedTwice(t);
  const back = t.direction === "backward";
  const more = [
    back
      ? `The ${formatInt(n)} payments are traced back as one trace, with one accounting: each source holds its money once, whichever of the payments it reached.`
      : `The ${formatInt(n)} payments are followed as one trace, with one accounting: each end holds its money once, whichever of the payments it came from.`,
  ];
  if (twice > 0n)
    more.push(
      back
        ? `Traced back, part of one payment came out of a payment that is itself another start of this trace. Adding the payments up counts that money twice (${exact(t, twice)}), so the trace takes it from that start only, and every share below is a share of ${exact(t, t.shareBase)}.`
        : `Part of one payment was paid on in a payment that is itself another start of this trace. Adding the payments up counts that money twice (${exact(t, twice)}), so the trace follows it from that start only, and every share below is a share of ${exact(t, t.shareBase)}.`,
    );
  return {
    line: `${formatInt(n)} payments, ${short(t, t.seedAmount)} in all.`,
    twice:
      twice > 0n
        ? `${short(t, twice)} of that passed from one start into another, so it is counted once: ${short(t, t.shareBase)} is ${back ? "traced back" : "followed"} here.`
        : null,
    more,
  };
}

/** A start in a few words: "transaction 1a2b3c4d…5e6f70 to bc1q…, 1.50 BTC". */
export function startText(t: Trace, s: MStart): string {
  const to = s.address ? ` ${t.direction === "backward" && t.chain === "bitcoin" ? "paying" : "to"} ${shortId(s.address, 8, 6)}` : "";
  const out = s.vout !== null ? `:${s.vout}` : "";
  const part = s.traced < s.amount ? ` (${exact(t, s.traced)} of it traced)` : "";
  const day = s.time !== null ? `, ${formatUtcDate(s.time)}` : "";
  return `${shortId(s.txid, 8, 6)}${out}${to}, ${exact(t, s.amount)}${part}${day}`;
}

/** One row per start for a table: number, transaction, paid by, paid to, time, amount, traced. */
export interface StartRow {
  n: number;
  txid: string;
  vout: number | null;
  from: string | null;
  to: string | null;
  time: number | null;
  amount: bigint;
  traced: bigint;
}

export function startRows(t: Trace): StartRow[] {
  return t.starts.map((s, i) => ({ n: i + 1, txid: s.txid, vout: s.vout, from: s.from, to: s.address, time: s.time, amount: s.amount, traced: s.traced }));
}

/** The first start and how many more, for a line that names the trace's start: "1a2b…5e6f → bc1q… + 2 more". */
export function startsShort(first: string, more: number): string {
  return more > 0 ? `${first} + ${formatInt(more)} more` : first;
}
