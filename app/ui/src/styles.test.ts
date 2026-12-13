import { describe, expect, it } from "vitest";
import source from "./styles.css?raw";
import { DIM_TEXT_OPACITY } from "./lib/graph";

// A merge can drop a closing brace and the build still passes, nesting every later rule under
// the open one so none of them match (found after a merge, 2026-12-12). Each rule must close.
describe("styles.css", () => {
  it("closes every block it opens", () => {
    // The file itself, not an empty stand-in (vite.config.ts `test.css`).
    expect(source.length).toBeGreaterThan(10_000);
    const css = source
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g, '""');
    let depth = 0;
    let line = 1;
    let worst = { depth: 0, line: 0 };
    for (const ch of css) {
      if (ch === "\n") line++;
      else if (ch === "{") depth++;
      else if (ch === "}") depth--;
      expect(depth, `a "}" with no block open, line ${line} (comments removed)`).toBeGreaterThanOrEqual(0);
      // Nesting deeper than an @media or @supports around a rule is a brace left open.
      if (depth > worst.depth) worst = { depth, line };
    }
    expect(depth, "a block is left open at the end").toBe(0);
    expect(worst.depth, `blocks nested ${worst.depth} deep near line ${worst.line}`).toBeLessThanOrEqual(3);
  });
});

const hex = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const lum = (h: string) => {
  const [r, g, b] = hex(h).map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
};
const mix = (a: string, b: string, t: number) =>
  `#${hex(a)
    .map((x, i) => Math.round(t * x + (1 - t) * hex(b)[i]!).toString(16).padStart(2, "0"))
    .join("")}`;
const contrast = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

/** The theme's colours as styles.css sets them: light first, then dark. */
function themes(): Record<string, string>[] {
  const dark = source.indexOf("prefers-color-scheme: dark");
  const vars = (part: string) => Object.fromEntries([...part.matchAll(/--([a-z_-]+):\s*(#[0-9a-f]{6})/g)].map((m) => [m[1]!, m[2]!]));
  return [vars(source.slice(0, dark)), vars(source.slice(dark))];
}

describe("graph contrast (review rerun 2026-12-13)", () => {
  it("dimmed labels on the graph read at 4.5:1 or more in both themes", () => {
    for (const v of themes()) {
      for (const bg of [v.surface!, v.paper!]) {
        expect(contrast(mix(v.ink!, bg, DIM_TEXT_OPACITY), bg)).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

});
