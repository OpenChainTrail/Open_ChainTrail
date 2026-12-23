import { afterEach, describe, expect, it, vi } from "vitest";
import {
  CANVAS_MIN,
  loadLayout,
  patchLayout,
  DEFAULT_LAYOUT,
  DETAILS_MAX,
  DETAILS_MIN,
  DETAILS_STEP,
  RAIL,
  SIDE_DEFAULT,
  SIDE_MAX,
  SIDE_MIN,
  UNDER_MAX,
  SIDE_STEP,
  clampDetails,
  clampSide,
  defaultSide,
  parseLayout,
  sideIsHidden,
  splitterKey,
} from "./layout";

describe("the board's layout (ADR-0036 stage 6)", () => {
  it("keeps the results panel within its limits, and the graph beside it wide enough", () => {
    expect(clampSide(100)).toBe(SIDE_MIN);
    expect(clampSide(5000)).toBe(SIDE_MAX);
    expect(clampSide(412.6)).toBe(413);
    // In a board 900 pixels wide the panel leaves the graph its minimum.
    expect(clampSide(700, 900)).toBe(900 - CANVAS_MIN - RAIL);
    // A board too narrow for both still gives the panel its own minimum (the styles stack them below that).
    expect(clampSide(700, 500)).toBe(SIDE_MIN);
    expect(clampDetails(0)).toBe(DETAILS_MIN);
    expect(clampDetails(99)).toBe(DETAILS_MAX);
  });

  it("reads a stored layout, and falls back to the default for anything else", () => {
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout("not json")).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout("[1]")).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout('"wide"')).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout(JSON.stringify({ side: 520, sideHidden: true, details: 40 }))).toEqual({ ...DEFAULT_LAYOUT, side: 520, sideHidden: true, details: 40 });
    expect(parseLayout(JSON.stringify({ under: "timeline", underSize: 55 }))).toEqual({ ...DEFAULT_LAYOUT, under: "timeline", underSize: 55 });
    expect(parseLayout(JSON.stringify({ under: "story", underSize: 99 }))).toEqual({ ...DEFAULT_LAYOUT, under: null, underSize: UNDER_MAX });
    // Out of range or of the wrong kind: clamped, or the default.
    expect(parseLayout(JSON.stringify({ side: 99999, sideHidden: "yes", details: "half" }))).toEqual({ ...DEFAULT_LAYOUT, side: SIDE_MAX });
    expect(parseLayout(JSON.stringify({ side: null }))).toEqual(DEFAULT_LAYOUT);
    // Details at full height unless the person turned it off.
    expect(DEFAULT_LAYOUT.detailsFull).toBe(true);
    expect(parseLayout(JSON.stringify({ detailsFull: false })).detailsFull).toBe(false);
    expect(parseLayout(JSON.stringify({ detailsFull: "no" })).detailsFull).toBe(true);
    // The overview is on unless it was turned off.
    expect(parseLayout(JSON.stringify({ minimap: false })).minimap).toBe(false);
    expect(parseLayout(JSON.stringify({ minimap: "no" })).minimap).toBe(true);
  });

  it("knows the width the styles give the panel before any choice", () => {
    expect(defaultSide(1440)).toBe(SIDE_DEFAULT);
    expect(defaultSide(1181)).toBe(SIDE_DEFAULT);
    expect(defaultSide(1180)).toBe(340);
    expect(defaultSide(950)).toBe(340);
  });

  it("folds the results panel in a window too narrow for both, unless the person chose", () => {
    expect(sideIsHidden({ sideHidden: null }, 1440)).toBe(false);
    expect(sideIsHidden({ sideHidden: null }, 1100)).toBe(false);
    expect(sideIsHidden({ sideHidden: null }, 1024)).toBe(true);
    // Stacked under the graph: always there.
    expect(sideIsHidden({ sideHidden: null }, 900)).toBe(false);
    expect(sideIsHidden({ sideHidden: false }, 1024)).toBe(false);
    expect(sideIsHidden({ sideHidden: true }, 1440)).toBe(true);
    expect(parseLayout(JSON.stringify({ sideHidden: false })).sideHidden).toBe(false);
  });

  it("folds it on the Route tab in a window under 1440 px, where its table is cramped beside it", () => {
    expect(sideIsHidden({ sideHidden: null }, 1280, true)).toBe(true);
    expect(sideIsHidden({ sideHidden: null }, 1439, true)).toBe(true);
    expect(sideIsHidden({ sideHidden: null }, 1440, true)).toBe(false);
    expect(sideIsHidden({ sideHidden: null }, 900, true)).toBe(false);
    // Opened by the person, it stays open.
    expect(sideIsHidden({ sideHidden: false }, 1280, true)).toBe(false);
  });

  it("moves a splitter by the keyboard: a step per arrow, Home and End to the limits", () => {
    const side = { min: SIDE_MIN, max: SIDE_MAX, step: SIDE_STEP };
    expect(splitterKey("ArrowLeft", 400, side, "ArrowLeft", "ArrowRight")).toBe(400 + SIDE_STEP);
    expect(splitterKey("ArrowRight", 400, side, "ArrowLeft", "ArrowRight")).toBe(400 - SIDE_STEP);
    expect(splitterKey("ArrowLeft", SIDE_MAX - 3, side, "ArrowLeft", "ArrowRight")).toBe(SIDE_MAX);
    expect(splitterKey("Home", 400, side, "ArrowLeft", "ArrowRight")).toBe(SIDE_MIN);
    expect(splitterKey("End", 400, side, "ArrowLeft", "ArrowRight")).toBe(SIDE_MAX);
    expect(splitterKey("a", 400, side, "ArrowLeft", "ArrowRight")).toBeNull();
    const details = { min: DETAILS_MIN, max: DETAILS_MAX, step: DETAILS_STEP };
    expect(splitterKey("ArrowDown", 58, details, "ArrowDown", "ArrowUp")).toBe(63);
    expect(splitterKey("ArrowUp", DETAILS_MIN, details, "ArrowDown", "ArrowUp")).toBe(DETAILS_MIN);
  });
});

describe("a layout without storage", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("keeps every change until the page is closed", () => {
    const fail = () => {
      throw new Error("storage unavailable");
    };
    vi.stubGlobal("localStorage", { getItem: fail, setItem: fail });
    vi.stubGlobal("window", { dispatchEvent: () => true });
    patchLayout({ details: DETAILS_MIN });
    patchLayout({ minimap: false });
    expect(loadLayout().details).toBe(DETAILS_MIN);
    expect(loadLayout().minimap).toBe(false);
  });
});
