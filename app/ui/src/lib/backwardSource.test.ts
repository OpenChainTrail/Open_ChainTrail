import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial_backward.json";
import ronin from "../../fixtures/eth_trace_ronin_backward.json";
import { fromAccount, fromBtc } from "./model";
import { traceBlocks } from "./report";
import { storyAnswer } from "./story";

// A trace backward from money that a crime's label lies in the way of: the answer always names the source it
// found. A source that is a crime's own stays first; where the coins were only bought at an exchange, the
// crime on the way is said first and the exchange right after it. Both are real traces.
describe("a backward answer names its source, whatever lay on the way", () => {
  const cases = [
    { name: "Ronin", view: ronin as unknown as AccountTraceView, trace: fromAccount(ronin as unknown as AccountTraceView), source: "LAZARUS GROUP", way: "Ronin bridge exploiter 8", share: "100.00%", first: "source" },
    { name: "Colonial", view: colonial as unknown as TraceView, trace: fromBtc(colonial as unknown as TraceView), source: "Gemini", way: "Colonial Pipeline ransom", share: "92.51%", first: "way" },
  ];

  const opensRight = (text: string, { source, way, first }: (typeof cases)[number]) => {
    const [s, w] = [text.indexOf(`“${source}”`), text.indexOf(way)];
    expect(s).toBeGreaterThan(-1);
    expect(w).toBeGreaterThan(-1);
    expect(s < w).toBe(first === "source");
  };

  it.each(cases)("$name: on screen, short and in full", (c) => {
    const a = storyAnswer(c.trace);
    for (const text of [a.short, a.headline]) {
      opensRight(text, c);
      expect(text).toContain(`${c.share} `);
    }
  });

  it.each(cases)("$name: in the report's answer", (c) => {
    const text = JSON.stringify(traceBlocks(c.view, {}), (_, v) => (typeof v === "bigint" ? String(v) : v));
    opensRight(text.slice(text.indexOf(c.first === "source" ? c.share : "passed through")), c);
  });
});
