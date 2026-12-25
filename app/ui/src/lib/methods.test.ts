import { describe, expect, it } from "vitest";
import type { AccountTxView, TransferView } from "../api/types";
import { calledText, movedByCall, standardMethod } from "./methods";

const USDT = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t";
const transfer = (contract: string, symbol: string): TransferView =>
  ({ index: 0, kind: "token", from: "TA", to: "TB", from_label: null, to_label: null, asset: { symbol, decimals: 6, contract }, amount: "1" }) as TransferView;
const tx = (to: string, transfers: TransferView[], method = "0xa9059cbb") => ({ to, method, transfers }) as Pick<AccountTxView, "to" | "method" | "transfers">;

describe("a called contract and its method without source names", () => {
  it("names the token standard's methods by their id, as probable", () => {
    expect(standardMethod("0xA9059CBB")).toBe("probably a token transfer");
    expect(standardMethod("0x12345678")).toBeNull();
  });
  it("says an issuer's own token contract by its address, any other only by the name it gives itself", () => {
    expect(calledText("tron", tx(USDT, [transfer(USDT, "USDT")]), null, false)).toBe(
      "This is Tether's own USDT contract (known by its address). What it did: it sent tokens; the value moved is in the transfers below.",
    );
    const fake = "TFakeUsdtContract11111111111111111";
    expect(calledText("tron", tx(fake, [transfer(fake, "USDT")]), null, false)).toBe(
      "This is the contract of the token that calls itself USDT (a name any token can take). What it did: it sent tokens; the value moved is in the transfers below.",
    );
    // No transfer of that token beside it: only what the method's id says.
    expect(calledText("tron", tx(USDT, []), null, false)).toContain("What it did: it probably sent tokens");
    // The overview above it says the same: certain only where the called token recorded a transfer.
    expect(movedByCall(tx(USDT, [transfer(USDT, "USDT")]))).toBe(true);
    expect(movedByCall(tx(USDT, []))).toBe(false);
    expect(movedByCall(tx(USDT, [transfer(fake, "USDT")]))).toBe(false);
    expect(calledText("tron", tx(fake, [], "0x12345678"), null, false)).toBe("What it did: a function; the value moved is in the transfers below.");
    expect(calledText("tron", tx(fake, [], "0x12345678"), null, true)).toBe("What it did: 0x12345678; the value moved is in the transfers below.");
  });
});
