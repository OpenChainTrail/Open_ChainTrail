import { describe, expect, it } from "vitest";
import { STANDARD_VIEWS, levelViews, moreViews, openingView, shownView } from "./boardView";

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

describe("the tabs of each level (ADR-0089)", () => {
  it("shows Story, Graph and Route as tabs at the Standard level, River and 3D under More views", () => {
    expect(STANDARD_VIEWS).toEqual(["story", "graph", "route"]);
    expect(moreViews("standard")).toEqual(["river", "space"]);
    // Both pictures are still there, one click away, after the tabs.
    expect(levelViews("standard")).toEqual(["story", "graph", "route", "river", "space"]);
    expect(shownView("standard", "space")).toBe("space");
    expect(shownView("standard", "timeline")).toBe("story");
  });

  it("keeps every view a tab at the Advanced level", () => {
    expect(moreViews("advanced")).toEqual([]);
    expect(levelViews("advanced")).toEqual(["story", "graph", "route", "river", "space", "timeline"]);
  });
});
