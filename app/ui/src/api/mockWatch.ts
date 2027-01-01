// The demo's watched wallets, kept while the page is open. `&watch=moved` starts with two, one of
// which has paid out since (made up), to see the list and the notice.

import type { Commands, WatchView, WatchedView } from "./types";

const HOUR = 3_600;
const nowSecs = () => Math.floor(Date.now() / 1000);
const ETH = { symbol: "ETH", decimals: 18, contract: null };

function wallet(chain: WatchedView["chain"], address: string, more: Partial<WatchedView> = {}): WatchedView {
  const coins = chain === "bitcoin" ? ["BTC"] : chain === "tron" ? ["TRX", "USDT"] : chain === "ethereum" ? ["ETH", "USDT", "USDC"] : ["ETH", "USDC"];
  return { chain, address, label: null, coins, since: nowSecs(), checked: nowSecs(), problem: null, busy: false, moved: 0, new: 0, moves: [], ...more };
}

let wallets: WatchedView[] | null = null;

function start(): WatchedView[] {
  if (new URLSearchParams(window.location.search).get("watch") !== "moved") return [];
  const since = nowSecs() - 30 * HOUR;
  return [
    wallet("ethereum", "0x1111111111111111111111111111111111111111", {
      since,
      moved: 1,
      new: 1,
      moves: [{ tx_hash: `0x${"ab".repeat(32)}`, time: nowSecs() - 2 * HOUR, to: "0x2222222222222222222222222222222222222222", to_label: null, receivers: 1, asset: ETH, amount: "1250500000000000000000" }],
    }),
    wallet("ethereum", "0x3333333333333333333333333333333333333333", { since }),
  ];
}

export function mockWatch(name: string, req: unknown): WatchView {
  wallets ??= start();
  const { chain, address } = req as Commands["watch_add"][0];
  const same = (w: WatchedView) => w.chain === chain && w.address === address;
  if (name === "watch_add" && !wallets.some(same)) wallets = [...wallets, wallet(chain, address)];
  if (name === "watch_remove") wallets = wallets.filter((w) => !same(w));
  if (name === "watch_seen") wallets = wallets.map((w) => ({ ...w, new: 0 }));
  if (name === "watch_check") wallets = wallets.map((w) => ({ ...w, checked: nowSecs() }));
  return { wallets, new: 0, most: 20 };
}
