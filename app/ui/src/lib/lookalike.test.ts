import { describe, expect, it } from "vitest";
import type { LookalikeView } from "../api/types";
import { GLOSSARY } from "./glossary";
import { LOOKALIKE_LIMITS, LOOKALIKE_LIMITS_SHORT, addressLead, alikeParts, lookalikeFact, lookalikeMarks, lookalikeMoves, lookalikeReading, lookalikeReportLines, lookalikeRows, sharedShort } from "./lookalike";
import { describeClaim } from "./meaning";
import { ruleFor } from "./rules";

const REAL = "0xabc4567890123456789012345678901234def012";
const COPY = "0xabc4000000000000000000000000000000def012";
const WALLET = "0x1111111111111111111111111111111111111111";
const ETH = { symbol: "ETH", decimals: 18, contract: null };

const found: LookalikeView = {
  wallet: WALLET,
  address: COPY,
  like: REAL,
  like_is_wallet: false,
  shared_start: 4,
  shared_end: 6,
  first_seen: { tx_hash: "0x02", time: 1_700_001_320, incoming: true, asset: ETH, amount: "1" },
  like_first_seen: { tx_hash: "0x01", time: 1_700_001_200, incoming: false, asset: ETH, amount: "5000000000000000000" },
  paid: 1,
  first_paid: { tx_hash: "0x03", time: 1_700_001_440, incoming: false, asset: ETH, amount: "7000000000000000000" },
  claim: { kind: "inference", heuristic: "address.lookalike", confidence: "low", evidence: ["a", "b"] },
};

describe("look-alike addresses (ADR-0059)", () => {
  it("cuts an address where the comparison cuts it", () => {
    expect(alikeParts(COPY, 4, 6)).toEqual({ lead: "0x", start: "abc4", middle: "000000000000000000000000000000", end: "def012" });
    const tron = alikeParts("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", 3, 4);
    expect([tron.lead, tron.start, tron.end]).toEqual(["T", "R7N", "Lj6t"]);
    expect(addressLead("bc1qxyz")).toBe("");
    // Counts larger than the address never overlap.
    const all = alikeParts("0xabcd", 9, 9);
    expect(all.start + all.middle + all.end).toBe("abcd");
  });

  it("states the characters as a fact and the reading only as possible", () => {
    const fact = lookalikeFact(found, "The address this trace starts at");
    expect(fact).toContain("the same first 4 and last 6 characters (after “0x”)");
    expect(fact).not.toMatch(/possibl|poison|trick|copy/i);
    for (const l of [found, { ...found, like_is_wallet: true, like: WALLET, like_first_seen: null }]) {
      const reading = lookalikeReading(l);
      expect(reading).toMatch(/^Possibly a copy of .*\(address poisoning\)\.$/);
      expect(reading.length).toBeLessThan(80);
      expect(reading).not.toMatch(/\b(was|were|is) (tricked|a scam|poisoned)/i);
    }
    expect(LOOKALIKE_LIMITS).toContain("which of the two is the copy");
    expect(LOOKALIKE_LIMITS_SHORT).toMatch(/^Not shown: which one is the copy/);
  });

  it("gives the screen a few words and one row per movement", () => {
    expect(sharedShort(found)).toBe("First 4 and last 6 characters match");
    expect(sharedShort({ shared_start: 0, shared_end: 5 })).toBe("Last 5 characters match");
    const rows = lookalikeRows(found);
    expect(rows.map((r) => r.label)).toEqual(["Earlier address, first seen", "Later address, first seen", "Paid to the later address"]);
    expect(rows.every((r) => r.text.length < 60)).toBe(true);
    expect(lookalikeRows({ ...found, paid: 0, first_paid: null }).at(-1)).toEqual({ label: "Paid to the later address", text: "Nothing, among the movements read", tx: null });
  });

  it("lists the movements read, with their transactions", () => {
    const moves = lookalikeMoves(found);
    expect(moves).toHaveLength(3);
    expect(moves[0]).toContain(`a transfer of 5.00 ETH from ${WALLET} to ${REAL} (transaction 0x01)`);
    expect(moves[1]).toContain(`${COPY} sent ${WALLET} 0.000000000000000001 ETH (transaction 0x02)`);
    expect(moves[2]).toContain("One transfer from the wallet to the later address");
    expect(lookalikeMoves({ ...found, paid: 0, first_paid: null })[2]).toContain("No transfer from the wallet");
  });

  it("prints the report's lines with the reading marked inferred", () => {
    const r = lookalikeReportLines(found);
    expect(r.addresses.map((a) => a.value)).toEqual([COPY, REAL, WALLET]);
    expect(r.reading).toMatch(/^Inferred, low confidence\. Possibly/);
  });

  it("marks both addresses of a pair on an address page", () => {
    const marks = lookalikeMarks([found]);
    expect(marks.get(COPY)?.title).toBe(`Looks like ${REAL}`);
    expect(marks.get(REAL)).toEqual({ tag: "came first", title: `The earlier address; ${COPY} looks like it` });
    expect(lookalikeMarks(undefined).size).toBe(0);
    const own = lookalikeMarks([{ ...found, like_is_wallet: true, like: WALLET }]);
    expect([...own.keys()]).toEqual([COPY]);
  });

  it("has its rule, its name and its glossary word", () => {
    expect(ruleFor("address.lookalike")?.section).toBe("4.6");
    expect(describeClaim(found.claim).headline).toContain("look-alike address check");
    expect(GLOSSARY.find((e) => e.id === "lookalike")?.rules).toEqual(["address.lookalike"]);
  });
});
