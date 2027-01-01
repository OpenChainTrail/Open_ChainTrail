import { describe, expect, it } from "vitest";
import { customLimits, fromParams, toRequest } from "./btcForm";

const TX = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264";

const form = (over: object = {}) => ({
  ...fromParams({ txid: TX, direction: "forward" }),
  ...over,
});

describe("Bitcoin trace form checks", () => {
  it("refuses wrong transaction and recipient kinds", () => {
    const cases = [
      [`0x${TX}`, "txid", /Ethereum transaction hash/],
      ["TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "txid", /Tron address/],
      ["bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kygt080", "txid", /address, not a transaction id/],
    ] as const;

    for (const [txid, field, message] of cases) {
      const result = toRequest(form({ txid }));
      expect(result).toMatchObject({ field });
      expect("message" in result ? result.message : "").toMatch(message);
    }

    expect(toRequest(form({ vout: "1", to: "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kygt080" }))).toMatchObject({
      field: "vout",
      message: expect.stringContaining("either"),
    });
  });

  it("checks payment numbers and accepts both boundaries", () => {
    expect(toRequest(form({ vout: "1.5" }))).toMatchObject({
      field: "vout",
      message: expect.stringContaining("whole number"),
    });
    expect(toRequest(form({ vout: "4294967296" }))).toMatchObject({
      field: "vout",
      message: expect.stringContaining("too large"),
    });
    expect(toRequest(form({ vout: "4294967295" }))).toMatchObject({
      vout: 4294967295,
    });
  });

  it("checks the minimum against the whole bitcoin supply", () => {
    expect(toRequest(form({ minBtc: "no amount" }))).toMatchObject({
      field: "minBtc",
      message: expect.stringContaining("amount in BTC"),
    });
    expect(toRequest(form({ minBtc: "21000000" }))).toMatchObject({
      min_sats: 21000000 * 100000000,
    });
    expect(toRequest(form({ minBtc: "21000000.00000001" }))).toMatchObject({
      field: "minBtc",
      message: expect.stringContaining("all bitcoin"),
    });
  });

  it("accepts and refuses trace limits at their boundaries", () => {
    for (const maxHops of ["1", "100"]) {
      expect(toRequest(form({ maxHops }))).toMatchObject({ max_hops: Number(maxHops) });
    }
    for (const maxHops of ["0", "101"]) {
      expect(toRequest(form({ maxHops }))).toMatchObject({
        field: "maxHops",
        message: expect.stringContaining("between 1 and 100"),
      });
    }
    expect(toRequest(form({ maxTxs: "5000" }))).toMatchObject({ max_txs: 5000 });
    expect(toRequest(form({ maxTxs: "5001" }))).toMatchObject({
      field: "maxTxs",
      message: expect.stringContaining("between 1 and 5000"),
    });
    expect(toRequest(form({ maxHops: "", maxTxs: "" }))).toMatchObject({
      max_hops: 12,
      max_txs: 150,
    });
  });

  it("takes a Bitcoin transaction id from an explorer link", () => {
    expect(toRequest(form({ txid: `https://mempool.space/tx/${TX}` }))).toMatchObject({ txid: TX });
  });

  it("names only limits that differ from the defaults", () => {
    expect(customLimits(form())).toEqual([]);
    expect(customLimits(form({ maxHops: "1" }))).toEqual(["at most 1 step"]);
    expect(customLimits(form({ maxHops: "3" }))).toEqual(["at most 3 steps"]);
    expect(customLimits(form({
      maxTxs: "250",
      minBtc: "0.01",
      checkAddresses: false,
    }))).toEqual([
      "max transactions 250",
      "branches under 0.01 BTC ignored",
      "address checks off",
    ]);
  });

  it("uses defaults and marks limits carried by a link", () => {
    expect(fromParams(null)).toMatchObject({
      txid: "",
      vout: "",
      to: "",
      direction: "forward",
      maxHops: "12",
      maxTxs: "150",
      minBtc: "",
      checkAddresses: true,
      linkLimits: false,
    });

    expect(fromParams({
      txid: TX,
      direction: "forward",
      maxHops: 12,
      maxTxs: 150,
      minBtc: "",
      checkAddresses: true,
    }).linkLimits).toBe(false);

    expect(fromParams({
      txid: TX,
      direction: "forward",
      maxHops: 3,
    }).linkLimits).toBe(true);
    expect(fromParams({
      txid: TX,
      direction: "forward",
      maxTxs: 250,
    }).linkLimits).toBe(true);
    expect(fromParams({
      txid: TX,
      direction: "forward",
      minBtc: "0.01",
    }).linkLimits).toBe(true);
    expect(fromParams({
      txid: TX,
      direction: "forward",
      checkAddresses: false,
    }).linkLimits).toBe(true);
  });
});
