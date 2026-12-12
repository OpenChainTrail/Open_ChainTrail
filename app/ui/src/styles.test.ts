import { describe, expect, it } from "vitest";
import source from "./styles.css?raw";

// A merge can drop a closing brace and the build still passes, nesting every later rule under
// the open one so none of them match (found after a merge, 2026-12-12). Each rule must close.
describe("styles.css", () => {
  it("closes every block it opens", () => {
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
