import { afterEach, describe, expect, it, vi } from "vitest";
import { PARKED_VIEWS, STANDARD_VIEWS, levelViews, moreViews, openingView, shownView } from "./boardView";

describe("the tab a new trace opens on (ADR-0068)", () => {
  it("opens on the story at the Standard level, whatever tab was chosen last", () => {
    expect(openingView("standard", null)).toBe("story");
    expect(openingView("standard", "route")).toBe("story");
    expect(openingView("standard", "graph")).toBe("story");
  });

  it("keeps the tab chosen last at the Advanced level, else the graph", () => {
    expect(openingView("advanced", null)).toBe("graph");
    expect(openingView("advanced", "timeline")).toBe("timeline");
    expect(openingView("advanced", "story")).toBe("story");
  });
});

describe("the tabs of each level (ADR-0089)", () => {
  it("shows Story and Graph as tabs at the Standard level, nothing under More views", () => {
    expect(STANDARD_VIEWS).toEqual(["story", "graph"]);
    expect(moreViews("standard")).toEqual([]);
    expect(levelViews("standard")).toEqual(["story", "graph"]);
    expect(shownView("standard", "timeline")).toBe("story");
  });

  it("keeps every view a tab at the Advanced level", () => {
    expect(moreViews("advanced")).toEqual([]);
    expect(levelViews("advanced")).toEqual(["story", "graph", "timeline"]);
  });
});

describe("the parked views (ADR-0184)", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("are shown at no level: a saved Route, River or 3D opens on the story", () => {
    for (const level of ["standard", "advanced"] as const)
      for (const v of PARKED_VIEWS) {
        expect(levelViews(level)).not.toContain(v);
        expect(shownView(level, v)).toBe("story");
        expect(openingView("advanced", v)).toBe("graph");
      }
  });

  it("come back where they stood for whoever works on them", () => {
    vi.stubGlobal("localStorage", { getItem: (k: string) => (k === "chaintrail-parked-views" ? "1" : null) });
    expect(moreViews("standard")).toEqual(["route", "river", "space"]);
    expect(levelViews("standard")).toEqual(["story", "graph", "route", "river", "space"]);
    expect(levelViews("advanced")).toEqual(["story", "graph", "route", "river", "space", "timeline"]);
    expect(shownView("standard", "space")).toBe("space");
  });
});
