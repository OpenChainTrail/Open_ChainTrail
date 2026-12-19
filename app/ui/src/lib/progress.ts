// What a running account trace is reading now (review 5: a Tron trace whose count stayed at 0
// for half a minute looked hung). The engine names each request as it starts (`Reading`, in
// `TraceProgress.reading`), so the page says what it waits on while a slow source answers,
// beside the counts: whose history and which page of it, which transaction, which address.

import type { Reading, TraceProgress } from "../api/types";
import { formatInt, looksLikeAccountAddress, shortId } from "./format";

/** A token's name as the trace knows it: its symbol, or its contract (shortened). */
function assetName(asset: string): string {
  return looksLikeAccountAddress(asset) ? `token ${shortId(asset)}` : asset;
}

/** What is being read now, as a line of the running trace's page: "Reading the history of
 * THQKidZh…baCb7u (USDT), page 3". */
export function readingText(r: Reading): string {
  switch (r.kind) {
    case "history":
      return `Reading the history of ${shortId(r.address)} (${assetName(r.asset)}), page ${formatInt(r.page)}`;
    case "transaction":
      return `Reading transaction ${shortId(r.hash)}`;
    case "address":
      return `Checking how busy ${shortId(r.address)} is`;
    case "balances":
      return `Reading the balance of ${shortId(r.address)} at some blocks`;
    case "finishing":
      return "Almost done: the last lookups for the result";
  }
}

/** The running trace's reading line, or null when it says none (Bitcoin, before the first
 * answer, a facts check). */
export function readingNow(p: TraceProgress | null): string | null {
  return p?.reading ? readingText(p.reading) : null;
}

/** The same in the strip of running work, where it follows "Trace … running ·". */
export function readingShort(r: Reading): string {
  switch (r.kind) {
    case "history":
      return `history of ${shortId(r.address)}, page ${formatInt(r.page)}`;
    case "transaction":
      return `transaction ${shortId(r.hash)}`;
    case "address":
      return `checking ${shortId(r.address)}`;
    case "balances":
      return `balance of ${shortId(r.address)}`;
    case "finishing":
      return "last lookups";
  }
}

/** A running trace in the strip of running work: what it reads, then its counts. */
export function traceTaskText(p: TraceProgress): string {
  const counts = `${formatInt(p.txs_examined)} read, ${formatInt(p.leads)} lead${p.leads === 1 ? "" : "s"} so far`;
  return p.reading ? `${readingShort(p.reading)} · ${counts}` : counts;
}
