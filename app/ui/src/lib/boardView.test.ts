import { describe, expect, it } from "vitest";
import { openingView } from "./boardView";

describe("the tab a new trace opens on (ADR-0068)", () => {
  it("opens on the story at the Standard level, whatever tab was chosen last (review 5, m4)", () => {
    expect(openingView("standard", null)).toBe("story");
    expect(openingView("standard", "route")).toBe("story");
    expect(openingView("standard", "graph")).toBe("story");
  });

  it("keeps the tab chosen last at the Advanced level, else the graph", () => {
    expect(openingView("advanced", null)).toBe("graph");
    expect(openingView("advanced", "route")).toBe("route");
    expect(openingView("advanced", "story")).toBe("story");
  });
});
