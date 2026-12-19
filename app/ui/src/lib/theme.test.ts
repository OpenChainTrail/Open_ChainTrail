import { describe, expect, it } from "vitest";
import source from "../styles.css?raw";
import { THEME_CHOICES, parseThemeChoice, resolveTheme } from "./theme";

describe("the theme choice", () => {
  it("is the system's unless light or dark was chosen", () => {
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });

  it("reads anything unknown as the system's", () => {
    expect(parseThemeChoice("dark")).toBe("dark");
    expect(parseThemeChoice("light")).toBe("light");
    for (const v of [null, undefined, "", "night", 1]) expect(parseThemeChoice(v)).toBe("system");
    expect(THEME_CHOICES.map((c) => c.value)).toEqual(["system", "light", "dark"]);
  });
});

/** The declarations of the first rule whose selector line is exactly `selector {`. */
function block(selector: string): string {
  const start = source.indexOf(`${selector} {\n`);
  expect(start, selector).toBeGreaterThanOrEqual(0);
  const open = source.indexOf("{", start);
  return source
    .slice(open + 1, source.indexOf("}", open))
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.startsWith("--") || l.startsWith("color-scheme"))
    .join("\n");
}

describe("styles.css and the theme", () => {
  it("has the same dark colours for the system's dark theme and the chosen one", () => {
    // Before the script runs the system's theme shows (no flash); after, <html data-theme> decides.
    const system = block('  :root:not([data-theme="light"])');
    const chosen = block(':root[data-theme="dark"]');
    expect(chosen.split("\n").length).toBeGreaterThan(20);
    expect(system).toBe(chosen);
  });

  it("draws River, Route and 3D as night only in the dark theme (and in report pictures)", () => {
    const night = source.slice(source.indexOf("/* The night look"));
    const selector = night.slice(night.indexOf("*/") + 2, night.indexOf("{")).trim();
    expect(selector.split(",").map((s) => s.trim())).toEqual([
      ':root[data-theme="dark"] .night',
      ':root[data-theme="dark"] .scene',
      ".scene.scene-night",
    ]);
    expect(night.slice(0, night.indexOf("}"))).toContain("--night: 1;");
    // No rule gives the night colours to every theme any more.
    expect(source).not.toMatch(/^\.night \{\n\s+--paper/m);
    expect(source).not.toMatch(/^\.scene \{[^}]*--paper/m);
  });
});
