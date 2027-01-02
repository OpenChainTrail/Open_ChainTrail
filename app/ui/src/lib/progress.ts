// What a running account trace is reading now (before: a Tron trace whose count stayed at 0
// for half a minute looked hung). The engine names each request as it starts (`Reading`, in
// `TraceProgress.reading`), so the page says what it waits on while a slow source answers,
// beside the counts: whose history and which page of it, which transaction, which address.

import type { Reading, TraceProgress, Waiting } from "../api/types";
import { formatInt, looksLikeAccountAddress, shortId, plural } from "./format";

/** A token's name as the trace knows it: its symbol, or its contract (shortened). */
function assetName(asset: string): string {
  return looksLikeAccountAddress(asset) ? `token ${shortId(asset)}` : asset;
}

/** What is being read now, as a line of the running trace's page: "Reading the history of
 * THQKidZh…baCb7u (USDT), page 3". */
export function readingText(r: Reading): string {
  switch (r.kind) {
    case "history":
      return `Reading the history of ${shortId(r.address)} (${assetName(r.asset)}), page ${formatInt(r.page)}${r.movements > 0 ? `: ${formatInt(r.movements)} of at most ${formatInt(r.most)} movements read` : ""}`;
    case "transaction":
      return `Reading transaction ${shortId(r.hash)}`;
    case "address":
      return `Checking wallet ${shortId(r.address)}`;
    case "balances":
      return `Reading the balance of ${shortId(r.address)} at some blocks`;
    case "finishing":
      return "Nothing is left to follow: the last lookups for the result";
  }
}

/** The running trace's reading line, or null when it says none (Bitcoin, before the first
 * answer, a facts check). */
export function readingNow(p: TraceProgress | null): string | null {
  if (p?.waiting) return `${p.reading && p.reading.kind !== "finishing" ? `${readingText(p.reading)}. ` : ""}${waitingForSource(p.waiting)}`;
  return p?.reading ? readingText(p.reading) : null;
}

/** Said while a source has not answered for a while: a free source that has had enough requests
 * refuses for about half a minute, and the trace goes on by itself. Never "nothing is left". */
export function waitingForSource(w: Waiting): string {
  return `Waiting for ${w.source}, ${formatInt(w.seconds)} s so far. Free sources ask for a pause after many requests, often half a minute; the trace goes on by itself.`;
}

/** When a page first saw the history being read now: whose, and at what time (ms). */
export interface HistorySeen {
  key: string;
  since: number;
  /** The movements read already at that time: a page can open in the middle of a history, and the pace is
   * that of what was read since. */
  before: number;
  /** The page being read, and when its reading began: the pace is that of the pages before it. */
  page: number;
  pageAt: number;
}

export function historySeen(before: HistorySeen | null, p: TraceProgress | null, now: number): HistorySeen | null {
  const r = p?.reading;
  if (r?.kind !== "history") return null;
  const key = `${r.address} ${r.asset}`;
  if (before?.key !== key) return { key, since: now, before: r.movements, page: r.page, pageAt: now };
  return before.page === r.page ? before : { ...before, page: r.page, pageAt: now };
}

/** The most seconds one address's history can still take at the pace of its own pages: a trace
 * reads no more than `most` movements of it. Null before two pages were read, or where it is
 * under a few seconds. Told at each page and counted down from there: a page the source is slow
 * to answer never makes the time longer second by second. */
export function historyLeft(seen: HistorySeen | null, p: TraceProgress | null, now: number): number | null {
  const r = p?.reading;
  if (!seen || r?.kind !== "history" || r.page < 3) return null;
  const read = r.movements - seen.before;
  // Nothing timed yet: this page opened on the page being read now.
  if (read <= 0 || seen.pageAt <= seen.since) return null;
  const left = ((seen.pageAt - seen.since) / 1000) * ((r.most - r.movements) / read) - (now - seen.pageAt) / 1000;
  return left >= 5 ? Math.round(left) : null;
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

/** How far an account trace is: the wallets done of those it has reached. Null while only the first is known,
 * and once nothing is left to follow. */
export function walletsText(p: TraceProgress | null, backward = false): string | null {
  const w = p?.wallets;
  if (!w || w.known < 2 || p.reading?.kind === "finishing") return null;
  return `${formatInt(w.checked)} of ${formatInt(w.known)} wallets checked. More can turn up on the way${backward ? " back" : ""}.`;
}

/** A running trace in the strip of running work: what it reads, then its counts. */
export function traceTaskText(p: TraceProgress): string {
  const w = p.wallets && p.wallets.known > 1 ? p.wallets : null;
  const counts = `${w ? `${formatInt(w.checked)} of ${plural(w.known, "wallet")} checked` : `${formatInt(p.txs_examined)} read`}, ${plural(p.leads, "lead")} so far`;
  if (p.waiting) return `waiting for ${p.waiting.source}, ${formatInt(p.waiting.seconds)} s · ${counts}`;
  return p.reading ? `${readingShort(p.reading)} · ${counts}` : counts;
}
