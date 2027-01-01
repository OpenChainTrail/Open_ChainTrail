// The wallets the person watches (ADR-0199): one list for the whole window, and its words. The Rust
// side keeps it, decides when a wallet is due and what counts as money leaving (`ct-service/src/watch.rs`).

import { useSyncExternalStore } from "react";
import { call } from "../api/client";
import type { Chain, WatchView, WatchedMove, WatchedView } from "../api/types";
import { formatInt, formatUnitsShort, plural, shortId, tokenSymbol } from "./format";
import { formatAgo } from "./recent";
import { type Route } from "./route";

/** How often the program is asked whether a wallet is due; it asks the chain far less often. */
const ASK_MS = 60_000;

export interface WatchState {
  view: WatchView | null;
  checking: boolean;
  error: unknown;
}

let state: WatchState = { view: null, checking: false, error: null };
const listeners = new Set<() => void>();
const set = (next: Partial<WatchState>) => {
  state = { ...state, ...next };
  listeners.forEach((f) => f());
};
/** Counts the changes the person made: a check that began before one answers with the list as it was. */
let changes = 0;

export const useWatch = (): WatchState =>
  useSyncExternalStore(
    (f) => (listeners.add(f), () => void listeners.delete(f)),
    () => state,
  );

async function change(ask: () => Promise<WatchView>): Promise<void> {
  changes++;
  try {
    set({ view: await ask(), error: null });
  } catch (error) {
    set({ error });
  }
}

export const readWatched = () => change(() => call("watch_list", {}));
export const watchWallet = (chain: Chain, address: string) => change(() => call("watch_add", { chain, address }));
export const stopWatching = (chain: Chain, address: string) => change(() => call("watch_remove", { chain, address }));
export const sawMoves = () => change(() => call("watch_seen", {}));

export async function checkWatched(now: boolean): Promise<void> {
  if (state.checking || !state.view?.wallets.length) return;
  const before = changes;
  set({ checking: true });
  try {
    const view = await call("watch_check", { now });
    if (before === changes) set({ view, error: null });
    else await readWatched();
  } catch (error) {
    set({ error });
  } finally {
    set({ checking: false });
  }
}

/** Reads the list and checks it for as long as the window is open. */
export function keepWatching(): () => void {
  void readWatched().then(() => checkWatched(false));
  const timer = setInterval(() => void checkWatched(false), ASK_MS);
  return () => clearInterval(timer);
}

export const isWatched = (view: WatchView | null, chain: Chain, address: string): boolean =>
  view?.wallets.some((w) => w.chain === chain && (w.address === address || (w.address.startsWith("0x") && w.address === address.toLowerCase()))) ?? false;

/** "ETH, USDT or USDC". */
export function anyOf(coins: readonly string[]): string {
  return coins.length < 2 ? coins.join("") : `${coins.slice(0, -1).join(", ")} or ${coins[coins.length - 1]}`;
}

/** What a watched wallet did since it was put on the list. */
export function watchedText(w: WatchedView, now = Date.now()): string {
  if (w.moved > 0) return w.busy ? `${formatInt(w.moved)} or more payments out` : `${plural(w.moved, "payment")} out`;
  if (w.busy) return "Pays out too often to watch";
  const since = formatAgo(w.since * 1000, now);
  return since === "just now" ? "Watching from now on" : `No ${anyOf(w.coins)} has left since you started watching (${since})`;
}

/** "5,803.58 ETH to 0x1111…1111". */
export function moveText(m: WatchedMove): string {
  const to = m.to ? shortId(m.to) : `${formatInt(m.receivers)} addresses`;
  return `${formatUnitsShort(m.amount, m.asset.decimals)} ${tokenSymbol(m.asset.symbol)} to ${m.to_label?.entity ?? to}`;
}

/** Where a payment out is followed: its trace, or the transaction where several were paid. */
export function followRoute(chain: Chain, m: WatchedMove): Route {
  if (chain === "bitcoin") {
    return m.to
      ? { page: "trace", params: { txid: m.tx_hash, to: m.to, direction: "forward", run: true } }
      : { page: "tx", txid: m.tx_hash };
  }
  if (!m.to) return { page: "atx", chain, hash: m.tx_hash };
  return {
    page: "atrace",
    chain,
    params: { chain, hash: m.tx_hash, to: m.to, token: m.asset.contract ?? undefined, direction: "forward", run: true },
  };
}

/** The one line said on every page while there is money the person has not seen leave. */
export function noticeText(view: WatchView | null): string | null {
  const moved = (view?.wallets ?? []).filter((w) => w.new > 0);
  const first = moved[0];
  if (!first) return null;
  if (moved.length > 1) return `Money left ${formatInt(moved.length)} wallets you watch.`;
  const who = first.label?.entity ?? shortId(first.address);
  return first.new === 1 && first.moves[0] ? `Money left a wallet you watch, ${who}: ${moveText(first.moves[0])}.` : `Money left a wallet you watch, ${who}: ${formatInt(first.new)} payments.`;
}
