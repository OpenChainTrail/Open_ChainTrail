// Recently opened addresses, transactions and traces (ADR-0036, stage 1), so the investigator
// picks them from a list instead of pasting them again. Kept in this window's local storage
// only: never sent anywhere, never part of a case or an export.

import { useEffect, useState } from "react";
import type { Chain } from "../api/types";
import { CHAIN_NAMES } from "./assets";
import { formatUtcDate, shortId } from "./format";
import { type Route, href } from "./route";

export type RecentKind = "address" | "transaction" | "trace" | "saved trace";

export interface RecentItem {
  /** Where it opens (a hash link). Also its identity: one entry per link. */
  href: string;
  kind: RecentKind;
  /** The chain it is on; a saved trace names its case instead. */
  chain: Chain | null;
  label: string;
  /** Milliseconds since 1970 when it was last opened. */
  at: number;
}

const KEY = "chaintrail-recent";
const EVENT = "chaintrail-recent-changed";
/** Most items kept. */
export const RECENT_MAX = 12;

/** The recent-list entry for a page, if it is one worth listing (not home, lists or settings). */
export function recentEntry(route: Route): Omit<RecentItem, "at"> | null {
  switch (route.page) {
    case "address":
      return { href: href(route), kind: "address", chain: "bitcoin", label: route.address };
    case "tx":
      return { href: href(route), kind: "transaction", chain: "bitcoin", label: route.txid };
    case "aaddress":
      return { href: href(route), kind: "address", chain: route.chain, label: route.address };
    case "atx":
      return { href: href(route), kind: "transaction", chain: route.chain, label: route.hash };
    case "trace": {
      const p = route.params;
      if (!p?.txid) return null;
      // Reopened with its settings filled in, not run again on its own.
      const link = href({ page: "trace", params: { ...p, run: undefined } });
      const dir = p.direction === "backward" ? "Backward" : "Forward";
      const at = p.vout !== undefined ? `:${p.vout}` : p.to ? ` to ${shortId(p.to)}` : "";
      // A trace from several starts (ADR-0095) is named by its first and how many more.
      const more = p.more && p.more.length > 0 ? ` + ${p.more.length} more` : "";
      return { href: link, kind: "trace", chain: "bitcoin", label: `${dir} from ${shortId(p.txid)}${at}${more}` };
    }
    case "atrace": {
      const p = route.params;
      if (!p?.hash) return null;
      const link = href({ page: "atrace", chain: route.chain, params: { ...p, run: undefined } });
      const dir = p.direction === "backward" ? "Backward" : "Forward";
      return {
        href: link,
        kind: "trace",
        chain: route.chain,
        label: `${dir} from ${shortId(p.hash)} to ${shortId(p.to)}${p.more && p.more.length > 0 ? ` + ${p.more.length} more` : ""}`,
      };
    }
    default:
      return null;
  }
}

/** Whether two entries are the same thing to the reader: the same link, or the same kind,
 * chain and words (a trace's link written two ways, from the address bar and from its form,
 * showed twice). */
function same(a: RecentItem, b: RecentItem): boolean {
  return a.href === b.href || (a.kind === b.kind && a.chain === b.chain && a.label === b.label);
}

/** The list with `item` first (an earlier entry for the same thing replaced), at most `max`. */
export function withRecent(list: RecentItem[], item: RecentItem, max = RECENT_MAX): RecentItem[] {
  return [item, ...list.filter((r) => !same(r, item))].slice(0, max);
}

function valid(x: unknown): x is RecentItem {
  const r = x as Partial<RecentItem> | null;
  return (
    !!r &&
    typeof r.href === "string" &&
    r.href.startsWith("#/") &&
    typeof r.label === "string" &&
    typeof r.at === "number" &&
    (r.kind === "address" || r.kind === "transaction" || r.kind === "trace" || r.kind === "saved trace") &&
    (r.chain === null || (typeof r.chain === "string" && r.chain in CHAIN_NAMES))
  );
}

export function loadRecent(): RecentItem[] {
  try {
    const v: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    // A list kept before the rule above loses its repeats: the newest of each stays.
    return Array.isArray(v) ? v.filter(valid).filter((r, i, all) => all.findIndex((x) => same(x, r)) === i).slice(0, RECENT_MAX) : [];
  } catch {
    return [];
  }
}

function store(list: RecentItem[]): void {
  try {
    if (list.length) localStorage.setItem(KEY, JSON.stringify(list));
    else localStorage.removeItem(KEY);
  } catch {
    /* storage unavailable: nothing is remembered */
  }
  window.dispatchEvent(new Event(EVENT));
}

export function addRecent(item: Omit<RecentItem, "at">): void {
  store(withRecent(loadRecent(), { ...item, at: Date.now() }));
}

/** A case, or one trace of it, was deleted: it and its name leave the list too (each entry's label holds them). */
export function forgetRecentCase(id: string, trace?: string): void {
  const link = href(trace === undefined ? { page: "case", id } : { page: "ctrace", id, trace });
  const gone = (h: string) => h === link || h.startsWith(`${link}/`) || h.startsWith(`${link}?`);
  const kept = loadRecent().filter((r) => !gone(r.href));
  if (kept.length !== loadRecent().length) store(kept);
}

export function clearRecent(): void {
  store([]);
}

/** The recent list, kept up to date when it changes here or in another window. */
export function useRecent(): RecentItem[] {
  const [list, setList] = useState(loadRecent);
  useEffect(() => {
    const on = () => setList(loadRecent());
    window.addEventListener(EVENT, on);
    window.addEventListener("storage", on);
    return () => {
      window.removeEventListener(EVENT, on);
      window.removeEventListener("storage", on);
    };
  }, []);
  return list;
}

/** "5 min ago", "yesterday", or the date (UTC, as every date in the app). */
export function formatAgo(at: number, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - at) / 1000));
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86_400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 2 * 86_400) return "yesterday";
  return formatUtcDate(at / 1000);
}
