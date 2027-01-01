import { describe, expect, it } from "vitest";
import { GLYPHS, SIGNS, type Sign, categoryGlyph, glyphSvg, glyphUri, signOf } from "./glyphs";
import { graphStyle } from "./graph";
import { CATEGORY_ORDER, NODE_STYLES, type NodeStyleKey, categoryStyle } from "./meaning";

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

  it("every kind of label has a picture of its own", () => {
    for (const s of Object.keys(SIGNS) as Sign[]) expect(decodeURIComponent(glyphSvg(SIGNS[s], "#ffffff"))).toMatch(/<path d="[MmLlHhVvCcAaZz0-9 .,-]+" /);
    const pictures = CATEGORY_ORDER.map((c) => categoryGlyph(c, true));
    expect(pictures).not.toContain(undefined);
    expect(new Set(pictures).size).toBe(CATEGORY_ORDER.length);
    for (const c of CATEGORY_ORDER) {
      const own = categoryStyle(c);
      // The graph's point carries the same one.
      const sign = signOf(own ?? "address", c, true);
      expect(sign ? SIGNS[sign] : GLYPHS[own!]).toBe(categoryGlyph(c, true));
    }
    // A service nobody names keeps its question mark, and a trace's start its own look.
    expect(signOf("unidentified", "unknown_service", false)).toBeNull();
    expect(signOf("seed", "scam", true)).toBeNull();
  });

  it("an exchange, an unidentified service and a mixer carry their picture on the graph", () => {
    const style = graphStyle({ ink: "#000000", muted: "#555555", surface: "#ffffff", trail: "#336699", route: "#4433cc", select: "#111111", labelled: "#aa4477", nodes: Object.fromEntries(Object.keys(NODE_STYLES).map((k) => [k, "#777777"])) as never });
    for (const k of ["exchange", "unidentified", "mixer"]) {
      const s = (style.find((b) => b.selector === `node.${k}`) as { style?: Record<string, unknown> } | undefined)?.style ?? {};
      expect(String(s["background-image"])).toContain("data:image/svg+xml");
    }
  });
});
