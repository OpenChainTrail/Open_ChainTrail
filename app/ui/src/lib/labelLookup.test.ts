import { describe, expect, it } from "vitest";
import { labelLookupRequest } from "./labelLookup";

describe("labelLookupRequest", () => {
  it("names the trace's chain, so a rollup address is not looked up as Ethereum's", () => {
    const address = "0x00000000000000000000000000000000000000aa";
    expect(labelLookupRequest(address, "base")).toEqual({ address, chain: "base" });
    expect(labelLookupRequest(address, "ethereum")).toEqual({ address, chain: "ethereum" });
  });
});
