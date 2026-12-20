import { describe, expect, it } from "vitest";
import home from "../views/Home.tsx?raw";
import { DOCUMENTED_SEEDS, isDocumentedCase } from "./documented";

describe("the documented cases' seeds (ADR-0089)", () => {
  it("are every case the start page offers, and only those", () => {
    const cards = home.slice(home.indexOf("const BTC_EXAMPLES"), home.indexOf("const DEMO_RECORDED"));
    const seeds = [...cards.matchAll(/(?:txid|hash): "((?:0x)?[0-9a-f]{64})"/g)].map((m) => m[1]);
    expect(new Set(seeds)).toEqual(DOCUMENTED_SEEDS);
  });

  it("reads a seed as the report writes it", () => {
    expect(isDocumentedCase("fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264:1")).toBe(true);
    expect(isDocumentedCase("06c0bbde913f3e24d5ccdf4698c5ed04d6c2949c62badf0eae45523e7c820e23 → TL192dbA29m2pyaug7m7gHCurzGbzFnLEx (USDT)")).toBe(true);
    expect(isDocumentedCase("26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13 → TFqKYwMTj38fodaYJ7cYnMcFDF7ds9xyUy (USDT)")).toBe(false);
  });
});
