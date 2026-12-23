import { describe, expect, it } from "vitest";
import { GLYPHS, glyphUri } from "./glyphs";
import { graphStyle } from "./graph";
import { NODE_STYLES, type NodeStyleKey } from "./meaning";

describe("graph pictures and contrast", () => {
  it("every picture is a well-formed SVG for a kind of point the graph has", () => {
    for (const k of Object.keys(GLYPHS) as NodeStyleKey[]) {
      expect(NODE_STYLES[k]).toBeDefined();
      const uri = glyphUri(k, "#ffffff")!;
      expect(uri.startsWith("data:image/svg+xml;utf8,")).toBe(true);
      const svg = decodeURIComponent(uri.slice(uri.indexOf(",") + 1));
      expect(svg).toMatch(/^<svg [^>]*><path d="[MmLlHhVvCcAaZz0-9 .,-]+" [^>]*\/><\/svg>$/);
    }
    expect(glyphUri("seed", "#fff")).toBeNull();
  });

  it("an exchange, an unidentified service and a mixer carry their picture on the graph", () => {
    const style = graphStyle({ ink: "#000000", muted: "#555555", surface: "#ffffff", trail: "#336699", route: "#4433cc", select: "#111111", labelled: "#aa4477", nodes: Object.fromEntries(Object.keys(NODE_STYLES).map((k) => [k, "#777777"])) as never });
    for (const k of ["exchange", "unidentified", "mixer"]) {
      const s = (style.find((b) => b.selector === `node.${k}`) as { style?: Record<string, unknown> } | undefined)?.style ?? {};
      expect(String(s["background-image"])).toContain("data:image/svg+xml");
    }
  });
});
