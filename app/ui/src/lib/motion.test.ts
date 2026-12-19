import { describe, expect, it } from "vitest";
import { parseMotion, startsStill } from "./motion";

describe("the motion choice is kept (review 5, m3)", () => {
  it("reads only the two choices", () => {
    expect(parseMotion("still")).toBe("still");
    expect(parseMotion("moving")).toBe("moving");
    expect(parseMotion("paused")).toBeNull();
    expect(parseMotion(null)).toBeNull();
  });
  it("starts still where the investigator stopped it, moving where they started it", () => {
    expect(startsStill("still", false)).toBe(true);
    expect(startsStill("moving", false)).toBe(false);
    expect(startsStill("moving", false, true)).toBe(false);
  });
  it("before any choice, moves except where a table is the main content", () => {
    expect(startsStill(null, false)).toBe(false);
    expect(startsStill(null, false, true)).toBe(true);
  });
  it("with the system's reduce-motion setting on, every view starts still", () => {
    expect(startsStill("moving", true)).toBe(true);
    expect(startsStill(null, true)).toBe(true);
  });
});
