import { describe, expect, it } from "vitest";
import { chainFor, chainsForAddress, needsChainChoice } from "./labelChain";

const HEX = "0x00000000000000000000000000000000000000aa";

describe("the chain of a label on the Labels page (audit LA-11)", () => {
  it("offers Ethereum and each rollup for a 0x address, one chain for the others", () => {
    expect(chainsForAddress(HEX)).toEqual(["ethereum", "arbitrum", "optimism", "base"]);
    expect(chainsForAddress("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")).toEqual(["tron"]);
    expect(chainsForAddress("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")).toEqual(["bitcoin"]);
    expect(needsChainChoice(HEX)).toBe(true);
    expect(needsChainChoice("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa")).toBe(false);
    expect(needsChainChoice("")).toBe(false);
  });

  it("keeps the chain chosen while the address can be on it", () => {
    expect(chainFor(HEX, "base")).toBe("base");
    expect(chainFor(HEX)).toBe("ethereum");
    expect(chainFor(HEX, "tron")).toBe("ethereum");
    expect(chainFor("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "base")).toBe("tron");
  });
});
