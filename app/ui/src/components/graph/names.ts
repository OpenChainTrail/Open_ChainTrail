// The captions shown over the graph while the view is too small to draw them all, and the one
// under the pointer.

import type cytoscape from "cytoscape";
import type { Core, EdgeSingular } from "cytoscape";
import { bigScreen } from "./draw";
import { PAD, type Box, type CaptionLine, type PlacedCaption, placeCaptions } from "../../lib/graphFit";

/** A caption shown over the graph while captions are not drawn (ADR-0089): a point's under
 * it, an amount above its line, where they are on the canvas. */
export type Peek = { id: string; text: string; x: number; y: number; edge: boolean };

export function peekOf(cy: Core, id: string | null): Peek | null {
  if (!id) return null;
  const el = cy.getElementById(id);
  if (el.empty() || !el.visible()) return null;
  const text = String(el.data("label") ?? "").trim();
  if (!text) return null;
  if (el.isNode()) {
    const p = el.renderedPosition();
    return { id, text, x: p.x, y: p.y + el.renderedOuterHeight() / 2 + 4, edge: false };
  }
  const m = (el as EdgeSingular).renderedMidpoint();
  return { id, text, x: m.x, y: m.y - 6, edge: true };
}

/** A caption drawn over the graph while the view is too small for them all: its lines, and where
 * its top left corner is on the canvas. */
export type Named = PlacedCaption & { lines: string[] };

/** Points drawn this large or larger hold a quarter of the money or more (`nodeSize` in lib/graph.ts). */
const LARGE = 41;
/** Under this zoom points are drawn larger than the room between them. */
const CROWDED_ZOOM = 0.12;
/** So many of the largest ends are named first in a large graph drawn whole. */
const ENDS_NAMED = 2;
/** The most captions looked at for a place (the rest are the smallest points of a large graph). */
const NAMED_MOST = 60;
/** The legend's button, in the bottom left corner. */
const legendBox = (h: number) => ({ x1: 0, y1: h - PAD.bottom, x2: 116, y2: h });
let measuring: CanvasRenderingContext2D | null = null;

/** The captions of the points that matter most, where they are clear of each other: what is
 * chosen, the start, the points a label names (warnings first), the main route and what holds a large
 * part of the money, then the ends and the other points, the largest first. */
export function namedPoints(cy: Core, marks: readonly Box[]): Named[] {
  measuring ??= document.createElement("canvas").getContext("2d");
  if (!measuring) return [];
  const big = bigScreen(cy);
  (cy.container()?.parentElement ?? null)?.style.setProperty("--big", String(big));
  measuring.font = `${NAMED_PX * big}px "Atkinson Hyperlegible Next", system-ui, sans-serif`;
  const ctx = measuring;
  // Where the rest is gathered in counts, the largest ends off the chosen route are named before
  // the points it only passes.
  const ends = cy.nodes(".bundle").empty() ? [] : cy.nodes(".lead").not(".path").toArray().sort((a, b) => Number(b.data("size") ?? 0) - Number(a.data("size") ?? 0)).slice(0, ENDS_NAMED).map((n) => n.id());
  const rank = (n: cytoscape.NodeSingular) => {
    if (n.selected()) return 0;
    if (n.hasClass("seed")) return 1;
    // The answer's own end, before the points on the way to it.
    if (n.hasClass("path") && n.hasClass("lead")) return 1.5;
    const named = Number(n.data("named") ?? 0);
    if (named > 0) return 4 - named;
    if (ends.includes(n.id())) return 3.4;
    // How many a bundle stands for is said before the points the route only passes.
    if (n.hasClass("bundle")) return 3.5;
    if (n.hasClass("path")) return 4;
    // A quarter of the money or more before the many small ends: an end or a group of branches
    // first, then an address it only passed through. A smaller one of those comes after every end.
    const end = n.hasClass("lead") || n.hasClass("group");
    if (Number(n.data("size") ?? 0) >= LARGE) return end ? 4.2 : 4.4;
    return n.hasClass("lead") ? 5 : 6;
  };
  const w = cy.width();
  const h = cy.height();
  const visible: cytoscape.NodeSingular[] = [];
  cy.nodes().forEach((n) => {
    const p = n.renderedPosition();
    if (p.x >= 0 && p.y >= 0 && p.x <= w && p.y <= h) visible.push(n);
  });
  /** Half the width and height a point takes. A quiet point keeps the room of its own size only, and
   * so does every one off the chosen route where hundreds are drawn a few pixels apart: as large as
   * they are drawn they would leave the names no room. */
  const halfOf = (n: cytoscape.NodeSingular) => {
    const own = n.hasClass("quiet") || (cy.zoom() < CROWDED_ZOOM && !n.hasClass("path") && !n.hasClass("seed")) ? (Number(n.data("size") ?? 0) * cy.zoom()) / 2 : Infinity;
    return { x: Math.min(own, n.renderedOuterWidth() / 2), y: Math.min(own, n.renderedOuterHeight() / 2) };
  };
  const points = visible.map((n) => {
    const p = n.renderedPosition();
    const r = halfOf(n);
    return { id: n.id(), box: { x1: p.x - r.x, x2: p.x + r.x, y1: p.y - r.y, y2: p.y + r.y } };
  });
  const ranked = [...visible]
    .sort((a, b) => rank(a) - rank(b) || Number(b.data("size") ?? 0) - Number(a.data("size") ?? 0))
    .slice(0, NAMED_MOST);
  const ways = linesSeen(cy, w, h);
  /** One line too wide for a caption: cut there, so never chosen where two lines hold it whole. */
  const cut = (ls: string[]) => ls.some((l) => ctx.measureText(l).width > NAMED_WIDEST * big);
  /** A point's caption, its name on one line or on two, and how many lines the name takes. */
  const words = (n: cytoscape.NodeSingular, wrap: boolean): { text: string[]; whole: number } => {
    // A swap's two amounts too wide for one line stand one over the other, never cut.
    const text = String(n.data("short") ?? n.data("label") ?? "").split("\n").flatMap((l, i) => (i > 0 && cut([l]) && l.includes(" → ") ? l.split(/(?<= →) /) : [l]));
    if (!wrap || n.hasClass("seed")) return { text, whole: 1 };
    // "Likely service" over its address: narrower, a line more. A long name of several words the
    // same way: whole where one line cut it, and half as wide.
    const id = / (\S+…\S+)$/.exec(text[0]!);
    const two = id ? [text[0]!.slice(0, id.index), id[1]!] : ctx.measureText(text[0]!).width > NAMED_LONG * big ? halves(text[0]!) : null;
    return two ? { text: [...two, ...text.slice(1)], whole: 2 } : { text, whole: 1 };
  };
  const size = (ls: string[]) => ({ w: Math.min(NAMED_WIDEST * big, Math.ceil(Math.max(...ls.map((l) => ctx.measureText(l).width)))) + 8, h: ls.length * NAMED_LINE * big + 2 });
  const place = (wrap: boolean): Named[] => {
    const said = new Map<string, { text: string[]; other: string[]; whole: number }>();
    const items = ranked.map((n) => {
      // One line that would be cut is never the usual shape where two lines hold it whole.
      const flip = cut(words(n, wrap).text) && !cut(words(n, !wrap).text);
      const { text, whole } = words(n, flip ? !wrap : wrap);
      const { text: other } = words(n, flip ? wrap : !wrap);
      said.set(n.id(), { text, other, whole });
      const p = n.renderedPosition();
      return { id: n.id(), x: p.x, y: p.y, r: halfOf(n).y, ...(n.hasClass("seed") ? { start: true } : rank(n) >= 5 ? { plain: true } : {}), ...(rank(n) < 5 ? { key: true } : {}), ...(Number(n.data("size") ?? 0) >= LARGE ? { large: true } : {}), ...size(text), ...(other.length !== text.length && !cut(other) ? { other: size(other) } : {}), ...(text.length > whole ? { less: size(text.slice(0, whole)) } : {}) };
    });
    return placeCaptions(items, points, { width: w, height: h }, [legendBox(h), ...marks], ways).map((p) => {
      const { text, other, whole } = said.get(p.id)!;
      return { ...p, lines: p.less ? text.slice(0, whole) : p.other ? other : text };
    });
  };
  const usual = place(false);
  // A name without its amount counts half.
  const shown = (v: Named[]) => v.reduce((k, n) => k + (n.less ? 1 : 2), 0);
  if (shown(usual) === 2 * ranked.length) return usual;
  // A name or an amount with no place: narrower captions, where they leave more in the picture.
  const narrow = place(true);
  // A name more is not worth two amounts less.
  const more = shown(narrow) - shown(usual);
  return more > 0 || (more === 0 && narrow.length > usual.length) ? narrow : usual;
}
/** The lines in view as they are drawn, corner to corner: a name stands clear of them where it can. */
export function linesSeen(cy: Core, w: number, h: number): CaptionLine[] {
  const out: CaptionLine[] = [];
  const at = (p: { x: number; y: number }) => ({ x: p.x * cy.zoom() + cy.pan().x, y: p.y * cy.zoom() + cy.pan().y });
  cy.edges().forEach((e) => {
    if (e.isLoop() || !e.visible()) return;
    const way = [e.sourceEndpoint(), ...((e.segmentPoints?.() as { x: number; y: number }[] | undefined) ?? []), e.targetEndpoint()].map(at);
    for (let i = 1; i < way.length; i++) {
      const [a, b] = [way[i - 1]!, way[i]!];
      if (Math.max(a.x, b.x) < 0 || Math.min(a.x, b.x) > w || Math.max(a.y, b.y) < 0 || Math.min(a.y, b.y) > h) continue;
      out.push({ x1: a.x, y1: a.y, x2: b.x, y2: b.y });
    }
  });
  return out;
}
/** A name split at the space nearest its middle, or null where it has none. */
function halves(name: string): [string, string] | null {
  const at = [...name.matchAll(/ /g)].map((m) => m.index).sort((a, b) => Math.abs(a - name.length / 2) - Math.abs(b - name.length / 2))[0];
  return at === undefined ? null : [name.slice(0, at), name.slice(at + 1)];
}
/** Names wider than this take two lines where room is short. */
const NAMED_LONG = 120;
/** Their size on screen (the styles' `--text-xs`), the height of a line and the widest one. */
const NAMED_PX = 13;
const NAMED_LINE = 16;
const NAMED_WIDEST = 170;
