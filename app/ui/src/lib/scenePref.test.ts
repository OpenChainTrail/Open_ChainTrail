import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { sceneInReports, setSceneInReports } from "./scenePref";

describe("the 3D picture report preference", () => {
  let stored: Map<string, string>;

  beforeEach(() => {
    stored = new Map([["chaintrail-parked-views", "1"]]);
    vi.stubGlobal("localStorage", { getItem: (key: string) => stored.get(key) ?? null });
    vi.stubGlobal("window", {
      localStorage: {
        getItem: (key: string) => stored.get(key) ?? null,
        setItem: (key: string, value: string) => stored.set(key, value),
        removeItem: (key: string) => stored.delete(key),
      },
    });
  });

  afterEach(() => vi.unstubAllGlobals());

  it("starts off, turns on, and removes the entry when turned off", () => {
    expect(sceneInReports()).toBe(false);

    setSceneInReports(true);
    expect(sceneInReports()).toBe(true);
    expect(stored.has("chaintrail-report-scene")).toBe(true);
    expect(stored.get("chaintrail-report-scene")).toBe("1");

    setSceneInReports(false);
    expect(sceneInReports()).toBe(false);
    expect(stored.has("chaintrail-report-scene")).toBe(false);
  });

  it("counts for nothing while the 3D view is parked (ADR-0185)", () => {
    setSceneInReports(true);
    stored.delete("chaintrail-parked-views");
    expect(sceneInReports()).toBe(false);
  });

  it("reads every stored value except 1 as off", () => {
    for (const value of ["", "0", "true", "yes", "01", " 1"]) {
      stored.set("chaintrail-report-scene", value);
      expect(sceneInReports()).toBe(false);
    }
  });

  it("fails quietly when reading or writing localStorage", () => {
    vi.stubGlobal("window", {
      localStorage: {
        getItem: () => {
          throw new Error("read denied");
        },
        setItem: () => {
          throw new Error("write denied");
        },
        removeItem: () => {
          throw new Error("remove denied");
        },
      },
    });

    expect(sceneInReports()).toBe(false);
    expect(() => setSceneInReports(true)).not.toThrow();
    expect(() => setSceneInReports(false)).not.toThrow();
  });
});
