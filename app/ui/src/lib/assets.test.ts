import { describe, expect, it } from "vitest";
import { tokenStatus } from "./assets";

const OTHER = "0x1111111111111111111111111111111111111111";

describe("token status", () => {
  it("knows the official token by its contract", () => {
    expect(tokenStatus("ethereum", { symbol: "USDT", contract: "0xdAC17F958D2ee523a2206206994597C13D831ec7" })).toBe("official");
    expect(tokenStatus("ethereum", { symbol: "ETH", contract: null })).toBe("native");
  });

  it("calls a token with a known symbol on another contract a look-alike", () => {
    expect(tokenStatus("ethereum", { symbol: " usdt ", contract: OTHER })).toBe("lookalike");
    expect(tokenStatus("ethereum", { symbol: "DAI2", contract: OTHER })).toBe("other");
  });

  it("sees through invisible and direction characters (audit SEC-5)", () => {
    expect(tokenStatus("ethereum", { symbol: "USDT\u200B", contract: OTHER })).toBe("lookalike");
    expect(tokenStatus("ethereum", { symbol: "\u202EUSDT", contract: OTHER })).toBe("lookalike");
    expect(tokenStatus("ethereum", { symbol: "US\u0000DT", contract: OTHER })).toBe("lookalike");
  });
});
