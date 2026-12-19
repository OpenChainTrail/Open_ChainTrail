import { describe, expect, it } from "vitest";
import type { TraceView } from "../api/types";
import large from "../../fixtures/btc_trace_large.json";
import { toTrace } from "../lib/model";
import { joinedId } from "../lib/join";
import { closing, followedEquiv, parseFollows } from "./Follows";

const kept = { n: 2, at: "bc1qexample", from: "bc1qex…mple", href: "#/trace?txid=ab&vout=0&dir=forward&share=100&run=1", equiv: "100", amount: "100" };

describe("the traces a board followed (ADR-0074)", () => {
  it("keeps only what can be read back: numbers, ids, a trace's own page and amounts in base units", () => {
    expect(parseFollows([kept])).toEqual([kept]);
    expect(parseFollows(null)).toEqual([]);
    expect(parseFollows([{ ...kept, n: 1 }])).toEqual([]);
    expect(parseFollows([{ ...kept, href: "https://example.org/" }])).toEqual([]);
    expect(parseFollows([{ ...kept, href: "#/labels" }])).toEqual([]);
    expect(parseFollows([{ ...kept, equiv: "1.5" }])).toEqual([]);
    expect(parseFollows([{ ...kept, at: "" }])).toEqual([]);
    // One entry a number.
    expect(parseFollows([kept, { ...kept, at: "other" }])).toHaveLength(1);
    expect(parseFollows(Array.from({ length: 20 }, (_, i) => ({ ...kept, n: i + 2 })))).toHaveLength(8);
  });

  it("states a followed trace's share in the first trace's terms, never more than the lead's", () => {
    const t = toTrace(large as unknown as TraceView);
    // The whole lead followed: its share.
    expect(followedEquiv({ equiv: "500", amount: t.seedAmount.toString() }, t)).toBe(500n);
    // One deposit of two: half of it.
    expect(followedEquiv({ equiv: "500", amount: (t.seedAmount * 2n).toString() }, t)).toBe(250n);
    // A trace of more than the lead (it cannot be): the lead's share at most.
    expect(followedEquiv({ equiv: "500", amount: (t.seedAmount / 2n).toString() }, t)).toBe(500n);
  });

  it("closes a followed trace with every trace followed from it", () => {
    const list = [
      { n: 2, at: "a" },
      { n: 3, at: joinedId(2, "x") },
      { n: 4, at: joinedId(3, "y") },
      { n: 5, at: "b" },
    ];
    expect([...closing(list, 2)].sort()).toEqual([2, 3, 4]);
    expect([...closing(list, 5)]).toEqual([5]);
  });
});
