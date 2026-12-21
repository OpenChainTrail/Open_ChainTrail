// The Bitcoin address page's transaction list: older pages are added below the newest
// ("Show older transactions"), and "Only payments out" hides the rows that did not spend from
// the address. The filter works on the rows loaded, and the line above the table says so: a
// row that is not loaded is not known to be absent.

import type { TxBrief } from "../api/types";
import { formatInt } from "./format";

/** Rows without repeats (a page boundary can move while new transactions arrive). */
export function mergeRows(shown: readonly TxBrief[], older: readonly TxBrief[]): TxBrief[] {
  const seen = new Set(shown.map((t) => t.txid));
  return [...shown, ...older.filter((t) => !seen.has(t.txid))];
}

/** A payment out: the address had less after the transaction than before it. */
export function isPaymentOut(t: TxBrief): boolean {
  return t.net < 0;
}

export function shownRows(rows: readonly TxBrief[], outOnly: boolean): TxBrief[] {
  return outOnly ? rows.filter(isPaymentOut) : [...rows];
}

export interface OlderBatch {
  transactions: readonly TxBrief[];
  more: boolean;
}

export interface OlderSearch {
  rows: TxBrief[];
  more: boolean;
  pages: number;
  found: boolean;
  stopped: boolean;
}

/** Load older pages one at a time until a payment out is found, the history ends, or Stop. */
export async function findOlderPayments(
  initial: readonly TxBrief[],
  load: (after: string) => Promise<OlderBatch>,
  shouldStop: () => boolean = () => false,
): Promise<OlderSearch> {
  let rows = [...initial];
  let more = true;
  let pages = 0;
  while (!shouldStop()) {
    const last = rows[rows.length - 1];
    if (!last) return { rows, more: false, pages, found: false, stopped: false };
    const batch = await load(last.txid);
    pages++;
    const before = rows.length;
    rows = mergeRows(rows, batch.transactions);
    // A page that adds nothing would be asked for again for ever.
    more = batch.more && rows.length > before;
    if (shownRows(batch.transactions, true).length > 0) {
      return { rows, more, pages, found: true, stopped: false };
    }
    if (!more) return { rows, more: false, pages, found: false, stopped: false };
  }
  return { rows, more, pages, found: false, stopped: true };
}

/** "Showing the 50 most recent of 250 transactions", and what the filter leaves of them. */
export function listNote(loaded: number, total: number, more: boolean, outOnly: boolean, shown: number): string {
  const base = !more
    ? `All ${formatInt(loaded)} transaction${loaded === 1 ? "" : "s"}`
    : total > loaded
      ? `The ${formatInt(loaded)} most recent of ${formatInt(total)} transactions`
      : `The ${formatInt(loaded)} most recent transactions`;
  if (!outOnly) return `${base}.`;
  return `${base}: ${formatInt(shown)} of them ${shown === 1 ? "is a payment" : "are payments"} out.${more ? " Older ones are not loaded yet." : ""}`;
}
