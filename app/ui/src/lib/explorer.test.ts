import { describe, expect, it } from "vitest";
import { explorerLink } from "./explorer";

describe("explorer links (ADR-0086)", () => {
  it("name the explorer of each account chain and build the page from the address alone", () => {
    const a = "0xf71afe21b6c3a4b3f5f1f8b1d6f7b3d4c4a0e1f2";
    expect(explorerLink("ethereum", a)).toEqual({ name: "Etherscan", url: `https://etherscan.io/address/${a}` });
    expect(explorerLink("arbitrum", a)?.url).toBe(`https://arbiscan.io/address/${a}`);
    expect(explorerLink("optimism", a)?.url).toBe(`https://optimistic.etherscan.io/address/${a}`);
    expect(explorerLink("base", a)?.url).toBe(`https://basescan.org/address/${a}`);
    const btc = "34xp4vRoCGJym3xR7yCVPFHoCNxv4Twseo";
    expect(explorerLink("bitcoin", btc)).toEqual({ name: "Blockchain.com", url: `https://www.blockchain.com/explorer/addresses/btc/${btc}` });
    const segwit = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
    expect(explorerLink("bitcoin", segwit)?.url).toContain(segwit);
    const tron = "TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy";
    expect(explorerLink("tron", tron)).toEqual({ name: "Tronscan", url: `https://tronscan.org/#/address/${tron}` });
  });

  it("give none for text that is not an address of the chain", () => {
    expect(explorerLink("bitcoin", "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh/../x")).toBeNull();
    expect(explorerLink("bitcoin", "0xf71afe21b6c3a4b3f5f1f8b1d6f7b3d4c4a0e1f2")).toBeNull();
    expect(explorerLink("ethereum", "0x1234")).toBeNull();
    expect(explorerLink("ethereum", "0xf71afe21b6c3a4b3f5f1f8b1d6f7b3d4c4a0e1f2/../x")).toBeNull();
    expect(explorerLink("tron", "0xf71afe21b6c3a4b3f5f1f8b1d6f7b3d4c4a0e1f2")).toBeNull();
  });
});
