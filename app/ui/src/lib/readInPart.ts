// Addresses with more movements than a trace reads of one address that it followed all the same: the traced
// money had left again within the movements it did read, so the later ones change nothing about where it went
// (TRACING.md §4.5 rule 4c). Said wherever the trace says what it read, with the numbers it rests on.

import type { ReadInPart } from "../api/types";
import { formatInt, formatUtcDate } from "./format";
import type { Trace } from "./model";

function parts(t: Trace): ReadInPart[] {
  return t.source.kind === "account" ? (t.source.view.report.read_in_part ?? []) : [];
}

/** What was read of `address` and why that is enough, or null: it was read whole, or not followed. */
export function readInPart(t: Trace, address: string): string | null {
  const read = parts(t).filter((r) => r.address.value === address);
  return read.length === 0 ? null : read.map((p) => said(p, read.length > 1)).join(" ");
}

/** `several`: the address was read in part in more than one coin, so each sentence names its own. */
function said(p: ReadInPart, several: boolean): string {
  const rest = BigInt(p.left) > 0n ? ", all but a part smaller than any branch this trace follows" : "";
  return `It has more movements${several ? ` of ${p.asset.symbol}` : ""} than this trace reads of one address, so its first ${formatInt(p.movements)} were read, up to ${formatUtcDate(p.last_time)}: the traced money had left again by then${rest}, so what came later does not change where it went.`;
}

/** Every history read so, one sentence each, for the record of what a trace read. */
export function readInPartLines(t: Trace): string[] {
  const all = parts(t);
  return all.map((p) => `${p.address.value}: ${said(p, all.filter((x) => x.address.value === p.address.value).length > 1)}`);
}
