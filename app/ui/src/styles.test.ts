import { describe, expect, it } from "vitest";
import source from "./lib/stylesSource";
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

describe("graph contrast", () => {
  it("dimmed labels on the graph read at 4.5:1 or more in both themes", () => {
    for (const v of themes()) {
      for (const bg of [v.surface!, v.paper!]) {
        expect(contrast(mix(v.ink!, bg, DIM_TEXT_OPACITY), bg)).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

});

// One type scale of six steps, body text 15 px, nothing under 13 px; a
// rule takes a step, never a size of its own (the 3D scene's floating names keep theirs). Above the
// steps stand two sizes for the one thing a page is about (ADR-0201): its heading, and the amount of a place.
describe("one type scale", () => {
  const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
  const steps = Object.fromEntries([...css.matchAll(/--text-(xs|s|m|l|xl|xxl):\s*([\d.]+)rem/g)].map((m) => [m[1]!, Number(m[2]) * 16]));
  it("has six steps, from 13 px, with 15 px for body text", () => {
    expect(Object.keys(steps)).toEqual(["xs", "s", "m", "l", "xl", "xxl"]);
    const px = Object.values(steps);
    expect([...px].sort((a, b) => a - b)).toEqual(px);
    expect(steps.xs).toBeGreaterThanOrEqual(13);
    expect(steps.m).toBe(15);
    expect(/body \{[^}]*font-size: var\(--text-m\)/.test(css)).toBe(true);
  });
  it("sizes every text with a step", () => {
    const own = [...css.matchAll(/([^{}]+)\{[^}]*?font-size:\s*([^;]+);/g)]
      .filter((m) => !/^var\(--(text-|head)/.test(m[2]!.trim()) && m[2]!.trim() !== "inherit")
      .map((m) => `${m[1]!.trim()}: ${m[2]!.trim()}`);
    expect(own).toEqual([".scene-name: 0.75rem", ".scene-name.scene-guide: 0.75rem", ".graph-name: calc(var(--text-xs) * var(--big, 1))"]);
  });
  it("keeps the largest sizes for headings and the one amount", () => {
    const large = [...css.matchAll(/([^{}]+)\{[^}]*?font-size:\s*var\(--head/g)].flatMap((m) => m[1]!.split(",").map((s) => s.trim()));
    expect(large.filter((s) => !/h[12]$/.test(s)).sort()).toEqual([".details-figure > strong", ".story-headline"]);
  });
  it("draws an address or an amount in the mono face at the size of the text around it", () => {
    expect(/\.mono \{[^}]*font-size/.test(css)).toBe(false);
  });
});
