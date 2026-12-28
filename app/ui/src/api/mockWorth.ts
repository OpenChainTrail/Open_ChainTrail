// The demo's prices: what `coin_worth` answered for each demo payment when they were recorded
// (2026-12-28). A payment of none of these has no price, as in the app.

import type { WorthRequest, WorthView } from "./types";

const RECORDED: Record<string, WorthView> = {
  "bitcoin||1604439361": { usd_micros: 14027777166, how: { kind: "between", from: 1603929600, to: 1604534400 }, source: "mempool.space" },
  "bitcoin||1620496070": { usd_micros: 54364327968, how: { kind: "between", from: 1620259200, to: 1620864000 }, source: "mempool.space" },
  "bitcoin||1622171171": { usd_micros: 39011758096, how: { kind: "between", from: 1622073600, to: 1622678400 }, source: "mempool.space" },
  "bitcoin||1795643738": { usd_micros: 60199000000, how: { kind: "hour", time: 1795640400 }, source: "mempool.space" },
  "bitcoin||1795650244": { usd_micros: 60018000000, how: { kind: "hour", time: 1795647600 }, source: "mempool.space" },
  "bitcoin||1795653776": { usd_micros: 60377000000, how: { kind: "hour", time: 1795651200 }, source: "mempool.space" },
  "bitcoin||1797017000": { usd_micros: 46760000000, how: { kind: "hour", time: 1797015600 }, source: "mempool.space" },
  "bitcoin||1797020000": { usd_micros: 46612000000, how: { kind: "hour", time: 1797019200 }, source: "mempool.space" },
  "bitcoin||1797277211": { usd_micros: 46681000000, how: { kind: "hour", time: 1797274800 }, source: "mempool.space" },
  "bitcoin||1797331811": { usd_micros: 44900000000, how: { kind: "hour", time: 1797328800 }, source: "mempool.space" },
  "bitcoin||1797942055": { usd_micros: 45224000000, how: { kind: "hour", time: 1797940800 }, source: "mempool.space" },
  "bitcoin||1798126411": { usd_micros: 48994000000, how: { kind: "hour", time: 1798124400 }, source: "mempool.space" },
  "ethereum|0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2|1705014659": { usd_micros: 2616804578, how: { kind: "pool", time: 1705014659 }, source: "Uniswap" },
  "ethereum||1649041718": { usd_micros: 3500036821, how: { kind: "pool", time: 1649041718 }, source: "Uniswap" },
  "ethereum||1796747999": { usd_micros: 1415178108, how: { kind: "pool", time: 1796747999 }, source: "Uniswap" },
  "ethereum||1798030079": { usd_micros: 1523899500, how: { kind: "pool", time: 1798030079 }, source: "Uniswap" },
  "ethereum||1798031447": { usd_micros: 1523550903, how: { kind: "pool", time: 1798031447 }, source: "Uniswap" },
  "optimism||1789608351": { usd_micros: 2434894657, how: { kind: "pool", time: 1789608351 }, source: "Uniswap" },
};

const DOLLARS = [
  "0xdac17f958d2ee523a2206206994597c13d831ec7",
  "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
  "0xaf88d065e77c8cc2239327c5edb3a432268e5831",
  "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t",
];

export function coinWorth(req: WorthRequest): WorthView | null {
  if (req.contract && DOLLARS.includes(req.contract)) return { usd_micros: 1_000_000, how: { kind: "assumed" }, source: "" };
  return RECORDED[`${req.chain}|${req.contract ?? ""}|${req.time}`] ?? null;
}
