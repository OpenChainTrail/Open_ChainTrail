import { describe, expect, it } from "vitest";
import type { RecordRef } from "../api/types";
import { findingTitle, hasTrace, startsSimple, toggleTrace } from "./findingForm";

const blank = { assessment: "", confidence: null, limitations: "", questions: "" } as const;

describe("the finding form's simple way", () => {
  it("opens at the Standard level only, and never over an analyst's field that holds something", () => {
    expect(startsSimple(false, blank)).toBe(true);
    expect(startsSimple(true, blank)).toBe(false);
    expect(startsSimple(false, { ...blank, assessment: "Probably an exchange" })).toBe(false);
    expect(startsSimple(false, { ...blank, confidence: "low" })).toBe(false);
    expect(startsSimple(false, { ...blank, limitations: "x" })).toBe(false);
    expect(startsSimple(false, { ...blank, questions: "x" })).toBe(false);
    expect(startsSimple(false, { ...blank, questions: "  " })).toBe(true);
  });

  it("attaches a saved trace once and takes it off again, other records kept", () => {
    const lead: RecordRef = { kind: "lead", trace: "t1", lead: 0 };
    const on = toggleTrace(toggleTrace([lead], "t1", true), "t1", true);
    expect(on).toEqual([lead, { kind: "trace", trace: "t1" }]);
    expect(hasTrace(on, "t1")).toBe(true);
    expect(hasTrace(on, "t2")).toBe(false);
    expect(toggleTrace(on, "t1", false)).toEqual([lead]);
  });
});

describe("a finding without a title", () => {
  it("takes the first words of what was written, and none from nothing", () => {
    expect(findingTitle({ title: "Mine", observation: "Other words" })).toBe("Mine");
    expect(findingTitle({ title: " ", observation: "I paid them. Then they left." })).toBe("I paid them.");
    const long = findingTitle({ title: "", observation: "word ".repeat(40) });
    expect(long).toMatch(/word…$/);
    expect(long.length).toBeLessThanOrEqual(61);
    expect(findingTitle({ title: "", observation: " \n" })).toBe("");
  });
});
