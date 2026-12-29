import { describe, expect, it } from "vitest";
import { followWork, isFollowRoute } from "./follow";
import { fromParams as btcForm, toRequest } from "./btcForm";
import { fromParams as accountForm, toAccountRequest } from "./accountForm";
import type { FollowRoute } from "./follow";

const BTC = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";
const ETH_HASH = `0x${"ab".repeat(32)}`;
const ETH_TO = "0x57efff6c3ef1891662c04adfd0fb92aeda736456";
const TRON_HASH = "cd".repeat(32);
const TRON_TO = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";

describe("Follow from here", () => {
  it("follows only trace routes that carry parameters", () => {
    expect(isFollowRoute({ page: "trace", params: { txid: BTC, direction: "forward" } })).toBe(true);
    expect(isFollowRoute({ page: "trace", params: null })).toBe(false);
    expect(isFollowRoute({ page: "atrace", chain: "ethereum", params: null })).toBe(false);
    expect(isFollowRoute({ page: "address", address: ETH_TO })).toBe(false);
  });

  it("builds the Bitcoin request and task key as the trace form does", () => {
    const params = { txid: BTC, vout: 1, direction: "forward" as const, maxHops: 3 };
    const route = { page: "trace", params } as FollowRoute;
    const work = followWork(route);
    expect(work).toMatchObject({ chain: "bitcoin" });
    expect(work?.key).toMatch(/^btc_trace:/);
    expect(work?.req).toEqual(toRequest(btcForm(params)));
  });

  it("builds Ethereum and Tron account requests and keys", () => {
    const ethereum = {
      page: "atrace",
      chain: "ethereum",
      params: { chain: "ethereum", hash: ETH_HASH, to: ETH_TO, direction: "forward" as const },
    } as FollowRoute;
    const ethWork = followWork(ethereum);
    expect(ethWork).toMatchObject({ chain: "account" });
    expect(ethWork?.key).toMatch(/^account_trace:/);
    expect(ethWork?.req).toEqual(toAccountRequest("ethereum", accountForm({
      chain: "ethereum",
      hash: ETH_HASH,
      to: ETH_TO,
      direction: "forward",
    }), null));

    const tron = {
      page: "atrace",
      chain: "tron",
      params: { chain: "tron", hash: TRON_HASH, to: TRON_TO, direction: "forward" as const },
    } as FollowRoute;
    const tronWork = followWork(tron);
    expect(tronWork).toMatchObject({ chain: "account" });
    expect(tronWork?.key).toMatch(/^account_trace:/);
  });

  it("uses the full link for keys and rejects bad transaction ids", () => {
    const first = { page: "trace", params: { txid: BTC, vout: 1, direction: "forward" as const } } as FollowRoute;
    const same = { page: "trace", params: { txid: BTC, vout: 1, direction: "forward" as const } } as FollowRoute;
    const payment = { page: "trace", params: { txid: BTC, vout: 2, direction: "forward" as const } } as FollowRoute;
    const limit = { page: "trace", params: { txid: BTC, vout: 1, direction: "forward" as const, maxHops: 3 } } as FollowRoute;
    expect(followWork(first)?.key).toBe(followWork(same)?.key);
    expect(followWork(first)?.key).not.toBe(followWork(payment)?.key);
    expect(followWork(first)?.key).not.toBe(followWork(limit)?.key);

    expect(followWork({ page: "trace", params: { txid: "not-an-id", direction: "forward" } })).toBeNull();
    expect(followWork({
      page: "atrace",
      chain: "ethereum",
      params: { chain: "ethereum", hash: "not-a-hash", to: ETH_TO, direction: "forward" },
    })).toBeNull();
  });
});
