import { describe, expect, it } from "vitest";
import home from "../views/Home.tsx?raw";
import btcSilkRoad from "../../fixtures/btc_trace_silkroad.json";
import type { TraceView } from "../api/types";
import { DOCUMENTED_SEEDS, PASSED_TEXT, documentSays, mostStoppedAt, isDocumentedCase } from "./documented";
import { fromBtc } from "./model";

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

  it("says what the court document says about the addresses a trace reached, as its claim", () => {
    const t = fromBtc(btcSilkRoad as unknown as TraceView);
    const says = documentSays(t.seed, t.leads.map((l) => l.address ?? ""))!;
    expect(says.document).toContain("3:20-cv-07811");
    expect(says.short).toMatch(/^The forfeiture complaint says /);
    // Only the addresses the trace reached, each with the paragraph that names it.
    expect(says.claims.map((c) => c.address)).toEqual(["1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN", "1BADznNF3W1gi47R65MQs754KB7zTaGuYZ"]);
    for (const c of says.claims) expect(c.says).toMatch(/paragraph \d+/);
    // Nothing for a trace that is not a documented case, or that reached none of its addresses.
    expect(documentSays("26e235cb572f4241f3d6d87970baed8f169cca5b138d1b377441a4831c0ebd13:0", ["1BBqjKsYuLEUE9Y5WzdbzCtYzCiQgHqtPN"])).toBeNull();
    expect(documentSays(t.seed, ["bc1qelsewhere"])).toBeNull();
  });

  it("does not say a trace stopped at the document's address when it went on past it", () => {
    const seed = "fc78327d4e46dac01dc313067b1ac7f274cdb3a07ea9f28f6f71473145f1b264:1";
    const a = "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq";
    expect(documentSays(seed, [a], [a])!.short).toContain("stopped at");
    const past = documentSays(seed, [a], ["bc1qelsewhere"])!;
    expect(past.short).toBe(PASSED_TEXT);
    expect(past.claims).toHaveLength(1);
  });

  it("says most of it stopped at the document's address only where most of it did", () => {
    const a = "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq";
    const lead = (address: string, equiv: bigint) => ({ address, equiv });
    expect(mostStoppedAt({ leads: [lead(a, 85n), lead("x", 15n)], shareBase: 100n })).toEqual([a]);
    // A small part left there on a trace taken further: the sentence would contradict the list.
    expect(mostStoppedAt({ leads: [lead(a, 7n), lead("x", 78n)], shareBase: 100n })).toEqual(["x"]);
    expect(mostStoppedAt({ leads: [lead(a, 30n), lead(a, 25n), lead("x", 45n)], shareBase: 100n })).toEqual([a]);
  });
});
