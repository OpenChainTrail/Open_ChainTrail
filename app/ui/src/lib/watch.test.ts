import { describe, expect, it } from "vitest";
import type { LabelView, WatchView, WatchedMove, WatchedView } from "../api/types";
import { anyOf, followRoute, isWatched, moveText, noticeText, watchedText } from "./watch";

const A = `0x${"1".repeat(40)}`;
const B = `0x${"2".repeat(40)}`;
const move = (more: Partial<WatchedMove> = {}): WatchedMove => ({
  tx_hash: "0xab",
  time: 100,
  to: B,
  to_label: null,
  receivers: 1,
  asset: { symbol: "ETH", decimals: 18, contract: null },
  amount: "5803583266702948831402",
  ...more,
});
const wallet = (more: Partial<WatchedView> = {}): WatchedView => ({
  chain: "ethereum",
  address: A,
  label: null,
  coins: ["ETH", "USDT", "USDC"],
  since: 0,
  checked: 0,
  problem: null,
  busy: false,
  moved: 0,
  new: 0,
  moves: [],
  ...more,
});
const view = (...wallets: WatchedView[]): WatchView => ({ wallets, new: 0, most: 20 });

describe("watched wallets", () => {
  it("says what stayed, in the coins it reads, and never more", () => {
    expect(anyOf(["BTC"])).toBe("BTC");
    expect(watchedText(wallet(), 5 * 3_600_000)).toBe("No ETH, USDT or USDC has left since you started watching (5 h ago)");
    expect(watchedText(wallet(), 5_000)).toBe("Watching from now on");
  });

  it("does not say that nothing left where it could not read all", () => {
    expect(watchedText(wallet({ busy: true }), 5 * 3_600_000)).toBe("Pays out too often to watch");
    expect(watchedText(wallet({ busy: true, moved: 1200 }))).toBe("1,200 or more payments out");
    expect(watchedText(wallet({ moved: 1 }))).toBe("1 payment out");
  });

  it("says a payment by its amount and receiver", () => {
    expect(moveText(move())).toBe("5,803.58 ETH to 0x222222…222222");
    expect(moveText(move({ to_label: { entity: "Binance" } as LabelView }))).toContain("to Binance");
    expect(moveText(move({ to: null, receivers: 3 }))).toContain("to 3 addresses");
  });

  it("gives notice only of what was not seen", () => {
    expect(noticeText(null)).toBeNull();
    expect(noticeText(view(wallet({ moved: 2, new: 0, moves: [move()] })))).toBeNull();
    expect(noticeText(view(wallet({ moved: 1, new: 1, moves: [move()] })))).toBe("Money left a wallet you watch, 0x111111…111111: 5,803.58 ETH to 0x222222…222222.");
    expect(noticeText(view(wallet({ new: 1 }), wallet({ new: 4 })))).toBe("Money left 2 wallets you watch.");
  });

  it("follows one receiver by a trace, several from the transaction", () => {
    expect(followRoute("ethereum", move())).toMatchObject({ page: "atrace", params: { hash: "0xab", to: B, direction: "forward" } });
    expect(followRoute("bitcoin", move())).toMatchObject({ page: "trace", params: { txid: "0xab", to: B } });
    expect(followRoute("bitcoin", move({ to: null, receivers: 2 }))).toEqual({ page: "tx", txid: "0xab" });
  });

  it("knows a wallet however its letters are written, and its chain", () => {
    const v = view(wallet({ address: `0x${"ab".repeat(20)}` }));
    expect(isWatched(v, "ethereum", `0x${"AB".repeat(20)}`)).toBe(true);
    expect(isWatched(v, "base", `0x${"ab".repeat(20)}`)).toBe(false);
  });
});
