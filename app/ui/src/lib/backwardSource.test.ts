import { describe, expect, it } from "vitest";
import type { AccountTraceView, TraceView } from "../api/types";
import colonial from "../../fixtures/btc_trace_colonial_backward.json";
import ronin from "../../fixtures/eth_trace_ronin_backward.json";
import { fromAccount, fromBtc } from "./model";
import { traceBlocks } from "./report";
import { storyAnswer } from "./story";

// A trace backward from money that a crime's label lies in the way of: the source it found is the answer and
// is named first, and the label on the way comes after it. Both are real traces.
describe("a backward answer names its source, whatever lay on the way", () => {
  const cases = [
    { name: "Ronin", view: ronin as unknown as AccountTraceView, trace: fromAccount(ronin as unknown as AccountTraceView), source: "LAZARUS GROUP", way: "Ronin bridge exploiter 8", share: "100.00%" },
    { name: "Colonial", view: colonial as unknown as TraceView, trace: fromBtc(colonial as unknown as TraceView), source: "Gemini", way: "Colonial Pipeline ransom", share: "92.51%" },
  ];

  it.each(cases)("$name: on screen, short and in full", ({ trace, source, way, share }) => {
    const a = storyAnswer(trace);
    for (const text of [a.short, a.headline]) {
      const [first, rest] = text.split("On the way");
      expect(first).toContain(`${share} `);
      expect(first).toContain(`“${source}”`);
      expect(first).not.toContain(way);
      expect(rest).toContain(way);
    }
  });

  it.each(cases)("$name: in the report's answer", ({ view, source, way }) => {
    const text = JSON.stringify(traceBlocks(view, {}), (_, v) => (typeof v === "bigint" ? String(v) : v));
    const at = text.indexOf(`“${source}”`);
    expect(at).toBeGreaterThan(-1);
    expect(at).toBeLessThan(text.indexOf("On the way"));
    expect(text.indexOf(way, text.indexOf("On the way"))).toBeGreaterThan(-1);
  });
});
