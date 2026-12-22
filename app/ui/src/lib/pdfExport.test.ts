import { describe, expect, it } from "vitest";
import type { Verification } from "../api/types";
import { checkInName } from "./pdfExport";

const zero = { checked: 0, proved: 0, agreed: 0, mismatched: 0, unverified: 0 };
const v = (over: Partial<Verification>): Verification => ({
  chain: "bitcoin",
  sources: ["mempool.space"],
  verified_at: 1,
  trace_tip: 1,
  transactions: { ...zero, checked: 1, proved: 1 },
  spends: zero,
  addresses: zero,
  findings: [],
  gaps: [],
  ...over,
});

describe("the short report's file name says which check it prints", () => {
  it("for a check run now, one from the case's log, or none", () => {
    expect(checkInName({ verification: v({}) })).toBe("facts-checked");
    expect(checkInName({ verification: v({ scope: "answer" }) })).toBe("answer-checked");
    expect(checkInName({ verification: v({ gaps: ["stopped by the user after 1 of 9"] }) })).toBe("partly-checked");
    expect(checkInName({})).toBe("not-checked");
    expect(checkInName({ recorded: "unknown" })).toBe("not-checked");
    expect(checkInName({ recorded: { at: 1, outcome: "answer", wrong: 0, unverified: 0, gaps: 0 } })).toBe("answer-checked");
    expect(checkInName({ recorded: { at: 1, outcome: "wrong", wrong: 1, unverified: 0, gaps: 0 } })).toBe("wrong-facts-found");
  });
});
