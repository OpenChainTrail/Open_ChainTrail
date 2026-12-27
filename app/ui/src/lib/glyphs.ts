// Small pictures inside the graph's points, one per kind of point (before:
// every node a pale square). Display only: the picture repeats the point's colour and shape,
// and how the kind is known (a label, an inference) stays on the point's outline and in its
// details, exactly as without it.

import type { DrawnStyle, NodeStyleKey } from "./meaning";

/** Stroke paths on a 24×24 grid (round caps and joins, no fill). */
export const GLYPHS: Partial<Record<NodeStyleKey, string>> = {
  // A bank: roof, four columns, a base.
  exchange: "M3 10 12 4l9 6M5.5 10.5v7M10 10.5v7M14 10.5v7M18.5 10.5v7M3 20h18",
  // A gear: hub and eight teeth.
  service: "M12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1",
  // A question mark: the owner is not known.
  unidentified: "M8.5 9a3.5 3.5 0 1 1 5 3.2c-.9.4-1.5 1.1-1.5 2V15.5M12 19v.1",
  busy: "M8.5 9a3.5 3.5 0 1 1 5 3.2c-.9.4-1.5 1.1-1.5 2V15.5M12 19v.1",
  // Two lines crossing: funds shuffled with others'.
  mixer: "M3 7h4l10 10h4M3 17h4L17 7h4M18.5 4.5 21 7l-2.5 2.5M18.5 14.5 21 17l-2.5 2.5",
  // Code braces: a contract nobody names.
  contract: "M9 5 3.5 12 9 19M15 5l5.5 7-5.5 7",
  // The same, another shape and colour around it: a contract whose service is named.
  defi: "M9 5 3.5 12 9 19M15 5l5.5 7-5.5 7",
  // A barred circle.
  sanctioned: "M12 4a8 8 0 1 0 0 16 8 8 0 1 0 0-16M6.3 6.3l11.4 11.4",
  // A flag: somebody reported this address.
  crime: "M7 4v17M7 5h11l-3 4 3 4H7",
  // A mined block.
  mining: "M5 8h14v11H5zM5 13.5h14M12 8v11M8 5h8",
  // A coin with a plus: issued here.
  origin: "M12 4a8 8 0 1 0 0 16 8 8 0 1 0 0-16M12 8.5v7M8.5 12h7",
  // Two arrows: one asset for another.
  swap: "M4 9h15l-3.5-3.5M20 15H5l3.5 3.5",
  // A chain link: on another chain.
  remote: "M10 14l4-4M8.5 11.5 6.8 13.2a3.2 3.2 0 0 0 4.5 4.5l1.7-1.7M15.5 12.5l1.7-1.7a3.2 3.2 0 0 0-4.5-4.5L11 8",
};

/** An end the trace stopped at, at an address a label names: a name tag. */
export const LABELLED_GLYPH = "M4 5h8l8 8-7 7-9-9zM8.5 9.5v.1";

/** The picture of a point's kind in any view. */
export const drawnGlyph = (k: DrawnStyle): string | undefined => (k === "labelled" ? LABELLED_GLYPH : GLYPHS[k]);

/** A picture's path around (0, 0), its 24 by 24 grid drawn `width` wide: for a report's vectors. */
export function glyphPath(d: string, width: number): string {
  const k = width / 24;
  const n = (v: number) => String(Math.round(v * 100) / 100);
  return (d.match(/[a-z][^a-z]*/gi) ?? [])
    .map((part) => {
      const c = part[0]!;
      const relative = c === c.toLowerCase();
      const at = (v: number) => (relative ? v * k : (v - 12) * k);
      const numbers = (part.slice(1).match(/-?(?:\d+\.?\d*|\.\d+)/g) ?? []).map(Number);
      // An arc's radii are lengths and its angle and flags stay; the rest are places.
      return c + numbers.map((v, i) => (c.toLowerCase() !== "a" ? n(at(v)) : [n(v * k), n(v * k), String(v), String(v), String(v), n(at(v)), n(at(v))][i % 7]!)).join(" ");
    })
    .join("");
}

/** The picture as an SVG data address for the graph, drawn in `color`. */
export function glyphUri(key: NodeStyleKey, color: string): string | null {
  const d = GLYPHS[key];
  return d ? glyphSvg(d, color) : null;
}

export function glyphSvg(d: string, color: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="48" height="48"><path d="${d}" fill="none" stroke="${color}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}
