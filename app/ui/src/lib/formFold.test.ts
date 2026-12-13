import { describe, expect, it } from "vitest";
import { foldSummary } from "./formFold";

describe("folded trace form", () => {
  it("says the direction, the seed, what was paid and the chain", () => {
    const s = foldSummary({
      chain: "Tron",
      direction: "forward",
      id: "06c0bb000000000000000000000000000000000000000000000000000000abcd",
      to: "THQKidZh0000000000000000000AmpaUE",
      amount: "2,000 USDT",
    });
    expect(s).toMatch(/^Forward from 06c0bb/);
    expect(s).toContain("2,000 USDT paid to THQKidZh");
    expect(s.endsWith("· Tron")).toBe(true);
  });
  it("names the output on Bitcoin and the backward direction", () => {
    const s = foldSummary({ chain: "Bitcoin", direction: "backward", id: "ab".repeat(32), vout: 1 });
    expect(s).toMatch(/^Backward from abab/);
    expect(s).toContain("output 1");
  });
});
