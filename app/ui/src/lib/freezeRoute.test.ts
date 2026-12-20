import { describe, expect, it } from "vitest";
import type { FreezeView, TokenBalanceView } from "../api/types";
import { freezable, freezeRouteLine, heldNow } from "./freezeRoute";

const USDT = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const usdt = (amount: string, contract = USDT): TokenBalanceView => ({ asset: { symbol: "USDT", decimals: 6, contract }, amount });
const freeze = (listed: boolean, check: FreezeView["check"] = "agrees"): FreezeView => ({
  asset: { symbol: "USDT", decimals: 6, contract: USDT },
  issuer: "Tether",
  listed,
  block: null,
  read_at: 1_766_000_000,
  source: "TronGrid",
  listing: null,
  check,
  checked_by: "Tronscan",
  check_note: null,
  listing_checked: null,
});

describe("the freeze route (ADR-0084)", () => {
  it("says what an address holds now and that it is not frozen, with what to do", () => {
    const [h] = heldNow("tron", [usdt("21836000000")], [freeze(false)]);
    expect(h!.state).toBe("not_frozen");
    expect(freezable(h!)).toBe(true);
    expect(freezeRouteLine(h!, "This address")).toBe(
      "This address holds 21,836.00 USDT now, and it is not on Tether's freeze list. Tether can freeze USDT at an address when the police ask: tell them quickly, with this address. It may be a service's wallet that holds other people's funds too.",
    );
  });

  it("says a frozen address is frozen, and asks for nothing", () => {
    const [h] = heldNow("tron", [usdt("5000000")], [freeze(true)]);
    expect(freezable(h!)).toBe(false);
    expect(freezeRouteLine(h!, "This address")).toMatch(/is on Tether's freeze list: it cannot send USDT/);
    expect(freezeRouteLine(h!, "This address")).not.toMatch(/police/);
  });

  it("never states a freeze the sources disagree on, nor one not read", () => {
    const [unsure] = heldNow("tron", [usdt("5000000")], [freeze(true, "disagrees")]);
    expect(unsure!.state).toBe("unsure");
    expect(freezeRouteLine(unsure!, "This address")).toMatch(/is not known \(the sources disagree\)/);
    const [unread] = heldNow("tron", [usdt("5000000")], null);
    expect(freezeRouteLine(unread!, "This address")).toMatch(/Tether's freeze list was not read/);
  });

  it("leaves out look-alike tokens, other tokens and empty balances", () => {
    expect(heldNow("tron", [usdt("5000000", "TXLAQ63Xg1NAzckPwKHvzw7CSEmLMEqcdj")], [freeze(false)])).toEqual([]);
    expect(heldNow("tron", [usdt("0")], [freeze(false)])).toEqual([]);
    expect(heldNow("tron", null, null)).toEqual([]);
  });
});
