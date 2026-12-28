import { describe, expect, it } from "vitest";
import home from "../views/Home.tsx?raw";
import btcSilkRoad from "../../fixtures/btc_trace_silkroad.json";
import tronHamas from "../../fixtures/tron_trace_hamas.json";
import ethExchange from "../../fixtures/eth_trace_exchange10.json";
import type { AccountTraceView, TraceView } from "../api/types";
import { DOCUMENTED_SEEDS, documentSays, mostStoppedAt, sameDocumentNote, isDocumentedCase } from "./documented";
import { fromAccount, fromBtc } from "./model";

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
    expect(past.short).toContain("went past");
    expect(past.short).not.toContain("stopped");
    expect(past.claims).toHaveLength(1);
  });

  it("says most of it stopped at the document's address only where most of it did", () => {
    const a = "bc1qq2euq8pw950klpjcawuy4uj39ym43hs6cfsegq";
    const lead = (address: string, equiv: bigint) => ({ address, equiv });
    expect(mostStoppedAt({ leads: [lead(a, 85n), lead("x", 15n)], shareBase: 100n })).toEqual([a]);
    // A small part left there on a trace taken further: the sentence would contradict the list.
    expect(mostStoppedAt({ leads: [lead(a, 7n), lead("x", 78n)], shareBase: 100n })).toEqual(["x"]);
    expect(mostStoppedAt({ leads: [lead(a, 30n), lead(a, 25n), lead("x", 45n)], shareBase: 100n })).toEqual([a]);
    // Exactly half is not most of it.
    expect(mostStoppedAt({ leads: [lead(a, 50n), lead("x", 50n)], shareBase: 100n })).toEqual([]);
  });
});

describe("a label read from the case's own document", () => {
  it("is said to be that document's word, not a second source", () => {
    const t = fromAccount(tronHamas as unknown as AccountTraceView);
    const labelled = t.leads.find((l) => l.claim.kind === "attribution")!;
    expect(sameDocumentNote(t, labelled)).toBe(
      "The label “Binance” rests on the same record as this case: the two are one statement, so neither confirms the other.",
    );
    // The same from a list that has a number for a name: the document's own number says it.
    const numbered = JSON.parse(JSON.stringify(tronHamas).replace(/"court-[a-z-]+"/g, '"list-900"').replace(/https:\/\/www.justice.gov[^"]*/g, "document-00000042")) as AccountTraceView;
    const n = fromAccount(numbered);
    expect(sameDocumentNote(n, n.leads.find((l) => l.claim.kind === "attribution")!)).toContain("neither confirms the other");
    // An end named by how it moved the money, or a trace with no such label, has no such line.
    expect(sameDocumentNote(t, t.leads.find((l) => l.claim.kind === "inference"))).toBeNull();
    const other = fromAccount(ethExchange as unknown as AccountTraceView);
    for (const l of other.leads) expect(sameDocumentNote(other, l)).toBeNull();
    // The exchange's own list naming it as well is a second source: a different document.
    const own = { ...labelled, claim: { ...labelled.claim, source: "ex-binance", url: "https://www.binance.com/en/proof-of-reserves" } } as typeof labelled;
    expect(sameDocumentNote(t, own)).toBeNull();
  });
});
