import { describe, expect, it } from "vitest";
import { customLimits, fromParams, otherSeed, toAccountRequest } from "./accountForm";

const H = `0x${"ab".repeat(32)}`;
const TO = "0x57efff6c3ef1891662c04adfd0fb92aeda736456";
const USDT = "0xdac17f958d2ee523a2206206994597c13d831ec7";
const form = (over = {}) => ({ ...fromParams({ chain: "ethereum", hash: H, to: TO, token: USDT, direction: "forward" }), ...over });

describe("account trace form", () => {
  it("builds the request: seed, rule, limits, minimum in base units of the traced asset", () => {
    const r = toAccountRequest("ethereum", form({ rule: "fifo", min: "0.5", maxHops: "5" }), 6);
    expect(r).toMatchObject({
      chain: "ethereum",
      hash: H,
      to: TO,
      token: USDT,
      direction: "forward",
      rule: "fifo",
      max_hops: 5,
      max_addresses: 60,
      max_history: 2000,
      min_units: "500000",
    });
  });

  it("drops every payment's share once another transfer is chosen", () => {
    const f = form({ share: "5", mixed: H, chained: true, more: [{ hash: H, to: TO, share: "7", mixed: H }] });
    const r = toAccountRequest("ethereum", otherSeed(f, { to: USDT, token: "" }), 18);
    expect(r).toMatchObject({ to: USDT, share_units: null, more: [{ hash: H, to: TO }] });
    expect(JSON.stringify(r)).not.toContain('"7"');
  });

  it("keeps a continuation's share and mixing as given (base units, any size)", () => {
    const share = "340282366920938463463374607431768211455";
    const r = toAccountRequest("ethereum", form({ share, mixed: H, from: `${H} → ${TO} (USDT)` }), 6);
    expect(r).toMatchObject({ share_units: share, mixed_in: H, continued_from: `${H} → ${TO} (USDT)` });
  });

  it("says what is wrong instead of guessing, and in which field", () => {
    const cases: [ReturnType<typeof toAccountRequest>, string, RegExp][] = [
      [toAccountRequest("ethereum", form({ hash: "nope" }), 6), "hash", /transaction hash/],
      [toAccountRequest("ethereum", form({ hash: TO }), 6), "hash", /address, not a transaction hash/],
      [toAccountRequest("tron", form({ to: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" }), 6), "hash", /no 0x/],
      [toAccountRequest("ethereum", form({ to: "" }), 6), "to", /address the transaction paid/],
      [toAccountRequest("ethereum", form({ to: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t" }), 6), "to", /Ethereum address/],
      [toAccountRequest("ethereum", form({ token: "USDT" }), 6), "token", /contract address/],
      [toAccountRequest("ethereum", form({ maxHops: "0" }), 6), "maxHops", /between 1 and 100/],
      [toAccountRequest("ethereum", form({ maxAddresses: "5000" }), 6), "maxAddresses", /between 1 and 2,000/],
      [toAccountRequest("ethereum", form({ maxHistory: "5" }), 6), "maxHistory", /between 10 and 100,000/],
      [toAccountRequest("ethereum", form({ min: "0.1234567" }), 6), "min", /at most 6 decimals/],
      [toAccountRequest("ethereum", form({ min: "1" }), null), "min", /decimals are not known/],
    ];
    for (const [r, field, message] of cases) {
      expect(r).toMatchObject({ field });
      expect("message" in r ? r.message : "").toMatch(message);
    }
  });

  it("accepts Tron hashes without 0x and the native coin without a token", () => {
    const tron = { ...form(), hash: "cd".repeat(32), to: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", token: "" };
    expect(toAccountRequest("tron", tron, null)).toMatchObject({ chain: "tron", token: null, min_units: null });
  });

  it("names limits that are not the defaults", () => {
    expect(customLimits(form(), "USDT")).toEqual([]);
    expect(customLimits(form({ maxAddresses: "200", min: "10", checkAddresses: false }), "USDT")).toEqual([
      "max addresses 200",
      "branches under 10 USDT ignored",
      "address checks off",
    ]);
  });
});
