// An end the traced coins reached a year or more after the payment the trace starts from: the
// time is read from the chain, and what it means for the reader is said beside the end. Coins
// that lay or moved for so long may have been sold or passed on by hand, so the account that
// received them at the end need not be the one of whoever was paid at the start.

import { isAtStart, type Trace } from "./model";
import { leadPayment } from "./routeTable";

const DAY = 86_400;
/** From this many days on, an end is said to be late. */
export const LATE_DAYS = 365;

/** When the seed transfer was made, where the report says. */
export function seedTime(t: Trace): number | null {
  if (t.source.kind === "bitcoin") {
    const times = t.source.view.report.seed_outputs.flatMap((o) => (o.time != null ? [o.time] : []));
    return times.length > 0 ? Math.min(...times) : null;
  }
  const r = t.source.view.report;
  return r.seed_time ?? t.graph.edges.find((e) => e.role.role === "seed")?.time ?? null;
}

/** Whole years from the traced payment to the first traced coin at this end; null under a year,
 * backward, or where a time is not known. */
export function yearsLate(t: Trace, leadIndex: number): number | null {
  const l = t.leads[leadIndex];
  const start = t.direction === "forward" ? seedTime(t) : null;
  // When the money arrived, never the later transaction a service was known by.
  const time = l ? leadPayment(t, leadIndex).time : null;
  if (!l || isAtStart(l) || start === null || time === null) return null;
  const days = Math.floor((time - start) / DAY);
  return days >= LATE_DAYS ? Math.floor(days / 365.25) || 1 : null;
}

const years = (n: number) => `${n} year${n === 1 ? "" : "s"}`;

/** The line under a service's name where a report says whom to ask. */
export function lateCell(t: Trace, leadIndex: number): string | null {
  const n = yearsLate(t, leadIndex);
  return n === null ? null : `Reached ${years(n)} after the payment traced: the coins may have changed hands on the way`;
}

/** The sentence behind a part of the answer all of whose ends are late; null where one is not. */
export function lateSentence(t: Trace, leads: number[]): string | null {
  const all = leads.map((i) => yearsLate(t, i));
  if (all.length === 0 || all.some((n) => n === null)) return null;
  const least = Math.min(...all.map((n) => n!));
  return `The coins got there ${years(least)}${all.length > 1 && all.some((n) => n !== least) ? " or more" : ""} after the payment traced, so they may have changed hands on the way.`;
}
