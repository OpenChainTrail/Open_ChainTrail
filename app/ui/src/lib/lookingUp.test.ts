import { describe, expect, it } from "vitest";
import { SLOW_AFTER, lookingUpText } from "./lookingUp";

describe("what a look-up says while it runs", () => {
  it("names the blockchains in the order they are asked", () => {
    expect(lookingUpText("ab".repeat(32))).toBe("Looking for this payment on Bitcoin, then on Tron…");
    expect(lookingUpText(`0x${"ab".repeat(32)}`)).toMatch(/on Ethereum, then on Arbitrum One, Base and OP Mainnet…$/);
    expect(lookingUpText("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")).toBe("Looking this up…");
  });

  it("says that a source is slow only after a while", () => {
    expect(lookingUpText("ab".repeat(32), SLOW_AFTER - 1)).not.toMatch(/slow/);
    expect(lookingUpText("ab".repeat(32), SLOW_AFTER)).toMatch(/A source is slow to answer right now/);
  });
});
