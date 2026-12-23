// The trace graph: Cytoscape with a left-to-right dagre layout (time flows to the right).
// Draws the *display* graph (lib/graph.ts buildDisplay), not the raw report graph.
//
// One Cytoscape instance lives for the whole trace. When the drawn graph changes, it is
// updated in place: if only edges or labels change nothing moves; if nodes are added or
// removed, the layout is recomputed and nodes glide to their new places (so the reader can
// follow what moved) instead of the picture being replaced.

import { type KeyboardEvent, type RefObject, useEffect, useRef, useState } from "react";
import { onThemeChange } from "../lib/theme";
import { CAMERA_MAX_ZOOM, CAMERA_MIN_ZOOM, type Camera, cameraOf, panFor } from "../lib/camera";
import cytoscape, { type Core, type EdgeSingular, type Position } from "cytoscape";
import { type Display, type Lean, type Palette, captionsShown, graphStyle, isGroupId, leanEdge } from "../lib/graph";
import { type FitNode, MIN_READABLE_ZOOM, PAD, type Box, NARROW_CANVAS, REFERENCE_CANVAS, type PlacedCaption, type Positions, SMALL_GRAPH_NODES, STEEP_LABEL_RAD, type Tilted, USUAL, amountOn, fitsReadable, layoutToFit, lineNeeds, maxFitZoom, overviewStep, placeCaptions, pointBox, tiltedMeet, untilted } from "../lib/graphFit";
import { graphKey } from "../lib/shortcuts";
import type { NodeStyleKey } from "../lib/meaning";
import { NODE_STYLES } from "../lib/meaning";
import { MARK_COLOURS, MARK_WORDS, type MarkColour, type Pins } from "../lib/workspace";
import type { MenuItem, PointAction } from "../lib/pointMenu";
import { Minimap } from "./Minimap";
import { FollowMarks, type PointActions, PointBar, markBoxes } from "./PointBar";
import { type LayoutRequest, type LayoutResult, isLatestLayout, nextLayout, supersedeLayouts } from "./layoutWork";

/** Where a drawn point is in the window (its centre), or null where it is not drawn. */
function placeOf(cy: Core, id: string): { x: number; y: number } | null {
  const el = cy.getElementById(id);
  if (el.empty() || !el.isNode()) return null;
  const box = cy.container()?.getBoundingClientRect();
  const p = el.renderedPosition();
  return box ? { x: box.left + p.x, y: box.top + p.y } : null;
}

const MARK_CLASSES = MARK_COLOURS.map((c) => `mark-${c}`).join(" ");

export type Selection = { type: "node" | "edge"; id: string } | null;

export interface GraphControls {
  fit: () => void;
  relayout: () => void;
  png: () => string;
  /** A snip (ADR-0075): the part of the graph in the window as it is drawn now (the route lit,
   * the selection), without the investigator's marks or a hover; and the points in it. */
  snap: () => { png: string; points: string[] } | null;
  focus: (id: string) => boolean;
  /** A point kept where it stands while points are opened or hidden (dragged, or "Pin it here"); "Lay out again" frees it. */
  pinned: (id: string) => boolean;
  pin: (id: string, on: boolean) => void;
  /** Where a drawn point is in the window, to open its menu there. */
  placeOf: (id: string) => { x: number; y: number } | null;
}

/* The views the app works out (opening, a lead chosen, F) keep captions between 12 and 14 px on
 * screen, 16 in a graph of a few points (before: from 9.6 to 20.8 px; ADR-0067). Below the lower bound a
 * view of a larger graph shows less of it instead; a small one (`SMALL_GRAPH_NODES`), and "Fit",
 * show it whole, the captions that matter most drawn over it at a readable size
 * (`placeCaptions` in lib/graphFit.ts) and any other where the pointer is (ADR-0089). */
/** "Fit" shows even the largest graph whole (as an overview: labels are not readable). */
const MIN_OVERVIEW_ZOOM = CAMERA_MIN_ZOOM;
/** Above this many nodes the view is not adjusted to avoid cutting nodes (cost). */
const UNCUT_MAX_NODES = 1500;
const MOVE_MS = 350;
/** `?debug=1`: the graph is exposed for tests and layout decisions are logged. */
const DEBUG = typeof window !== "undefined" && new URLSearchParams(window.location.search).has("debug");

/** The zoom a graph's points and lines are drawn for now (`overviewStep`), 1 at their own size. */
const drawnFor = new WeakMap<Core, number>();

function draw(cy: Core, captions: boolean, zoom: number) {
  drawnFor.set(cy, zoom);
  cy.style(graphStyle(readPalette(), reducedMotion(), captions, zoom));
}

/** Works something out from the graph with every point and line at its own size: where things go and
 * what fits never depends on how large a small view draws them. */
function atTrueSize<T>(cy: Core, f: () => T): T {
  const zoom = drawnFor.get(cy) ?? 1;
  if (zoom === 1) return f();
  draw(cy, false, 1);
  try {
    return f();
  } finally {
    // The view may have moved meanwhile, and been drawn for its new zoom.
    if (!cy.destroyed() && drawnFor.get(cy) === 1 && !captionsShown(cy.zoom())) draw(cy, false, overviewStep(cy.zoom(), false));
  }
}

/** Lays the graph out from left to right (lib/graphFit.ts: tighter where that shows it whole). */
function layOut(cy: Core) {
  return atTrueSize(cy, () => layOutNow(cy));
}
function layOutNow(cy: Core) {
  const nodes = cy.nodes().map((n) => {
    // With its caption, so a tall caption never touches the point below it.
    const d = n.layoutDimensions({ nodeDimensionsIncludeLabels: true });
    // The ring round a labelled point is part of it: no amount is written over it.
    const ring = 2 * (n.numericStyle("outline-width") > 0 ? n.numericStyle("outline-width") + n.numericStyle("outline-offset") : 0);
    return { id: n.id(), size: Math.max(n.outerWidth(), n.outerHeight()) + ring, w: d.w, h: d.h };
  });
  const edges = () =>
    cy.edges().map((e) => {
      const turn: unknown = e.data("turn");
      return {
        id: e.id(),
        source: e.source().id(),
        target: e.target().id(),
        // Heavier flows pull straighter, so the main trail reads as a line.
        weight: Number(e.data("weight") ?? 1),
        label: e.style("label") || e.style("source-label") || e.style("target-label") ? String(e.data("label") ?? "") : "",
        labelDy: Number(e.data("labelDy") ?? -8),
        ...(typeof turn === "number" ? { turn } : {}),
      };
    });
  // Every word on every line where that is read whole, else fewer of them, never smaller ones.
  // A graph small enough for a narrower window's canvas is laid out for that one.
  for (const [canvas, lean, over] of [
    [NARROW_CANVAS, 0, false],
    [REFERENCE_CANVAS, 0, false],
    [REFERENCE_CANVAS, 1, false],
    [REFERENCE_CANVAS, 2, false],
    [REFERENCE_CANVAS, 2, true],
  ] as const) {
    if (canvas === NARROW_CANVAS && nodes.length > SMALL_GRAPH_NODES) continue;
    wordEdges(cy, lean);
    const at = layoutToFit(nodes, edges(), canvas, over || nodes.length > SMALL_GRAPH_NODES);
    if (!(lean === 2 && over) && nodes.length <= SMALL_GRAPH_NODES && !fitsReadable(nodes, at, canvas)) continue;
    moveTo(cy, at);
    if (lean === 2) wordEdges(cy, lean, roomy(cy, nodes, at));
    return;
  }
}

/** The lines with room for the amount all the same, where the others had to go without: clear of
 * every point, every caption and the other amounts; a comb's lines all together, as they share its turn. */
function roomy(cy: Core, nodes: readonly FitNode[], at: Positions): Set<string> {
  const of = new Map(nodes.map((n) => [n.id, n]));
  const taken = nodes.flatMap((n) => {
    const [p, all] = [at.get(n.id)!, pointBox(n, at.get(n.id)!)];
    const under = p.y + n.size / 2;
    return [{ x1: p.x - n.size / 2, x2: p.x + n.size / 2, y1: all.y1, y2: under }, { ...all, y1: under }].map(untilted);
  });
  const out = new Set<string>();
  const combs = new Map<string, EdgeSingular[]>();
  cy.edges().forEach((e) => {
    if (e.isLoop() || !at.has(e.source().id()) || !at.has(e.target().id())) return;
    if (e.data("turn") === undefined) return;
    const shared = e.hasClass("fan-in") ? `in:${e.target().id()}` : `out:${e.source().id()}`;
    (combs.get(shared) ?? combs.set(shared, []).get(shared)!).push(e);
  });
  const long = (e: EdgeSingular) => {
    const [s, t] = [e.source().id(), e.target().id()];
    const { label, turn } = leanEdge(e.data(), 1);
    return at.get(t)!.x - at.get(s)!.x >= lineNeeds({ id: e.id(), source: s, target: t, weight: 1, label, ...(turn === undefined ? {} : { turn }) }, of.get(s)!, of.get(t)!, false, 0);
  };
  for (const lines of combs.values()) if (lines.every(long)) for (const e of lines) out.add(e.id());
  cy.edges().forEach((e) => {
    const [a, b] = [at.get(e.source().id()), at.get(e.target().id())];
    if (e.isLoop() || e.data("turn") !== undefined || !a || !b) return;
    const { label, labelDy } = leanEdge(e.data(), 1);
    const amount = amountOn(label, labelDy, a, b);
    if (taken.some((o) => tiltedMeet(amount, o, 2))) return;
    taken.push(amount);
    out.add(e.id());
  });
  return out;
}

/** The lines' words at a leanness (lib/graph.ts), kept for lines drawn later. */
function wordEdges(cy: Core, lean: Lean, amounts: ReadonlySet<string> = new Set()) {
  cy.scratch("_lean", { lean, amounts });
  cy.batch(() => {
    cy.edges().forEach((e) => {
      const d = leanEdge(e.data(), amounts.has(e.id()) ? 1 : lean);
      if (d) e.data(d);
    });
  });
}

function moveTo(cy: Core, at: Positions) {
  cy.batch(() => {
    cy.nodes().forEach((n) => {
      const p = at.get(n.id());
      if (p) n.position({ x: p.x, y: p.y });
    });
  });
}

/** Measures the captions of these points again. Cytoscape keeps the size of a caption that got a
 * line more (a branch hidden: "+… hidden by you") until long after it is drawn, and cuts the new
 * line at the old size. */
function measureAgain(cy: Core, points: cytoscape.NodeCollection) {
  if (points.empty()) return;
  const r = (cy as unknown as { renderer: () => { recalculateRenderedStyle?: (els: cytoscape.NodeCollection, cached: boolean) => void } }).renderer();
  r.recalculateRenderedStyle?.(points, false);
  (points as unknown as { dirtyBoundingBoxCache?: () => void }).dirtyBoundingBoxCache?.();
}

/** How far past the points and captions of a small graph a curved line may reach: less than the
 * room the view keeps around the graph (`PAD`) at the smallest readable size. */
const CURVE_REACH = 14;

const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

function readPalette(): Palette {
  const css = getComputedStyle(document.documentElement);
  const v = (name: string) => css.getPropertyValue(name).trim() || "#888";
  const nodes = Object.fromEntries(
    (Object.keys(NODE_STYLES) as NodeStyleKey[]).map((k) => [k, v(`--n-${k}`)]),
  ) as Record<NodeStyleKey, string>;
  return {
    ink: v("--ink"),
    muted: v("--muted"),
    surface: v("--surface"),
    trail: v("--trail"),
    route: v("--route"),
    select: v("--select"),
    labelled: v("--n-labelled"),
    nodes,
    marks: Object.fromEntries(MARK_COLOURS.map((c) => [c, v(`--mark-${c}`)])) as Record<MarkColour, string>,
  };
}

type Eles = Pick<cytoscape.Collection, "boundingBox" | "empty" | "nonempty">;

/** A caption shown over the graph while captions are not drawn (ADR-0089): a point's under
 * it, an amount above its line, where they are on the canvas. */
type Peek = { id: string; text: string; x: number; y: number; edge: boolean };

function peekOf(cy: Core, id: string | null): Peek | null {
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
type Named = PlacedCaption & { lines: string[] };

/** Points drawn this large or larger hold a quarter of the money or more (`nodeSize` in lib/graph.ts). */
const LARGE = 41;
/** Under this zoom points are drawn larger than the room between them. */
const CROWDED_ZOOM = 0.12;
/** The most captions looked at for a place (the rest are the smallest points of a large graph). */
const NAMED_MOST = 60;
/** The legend's button, in the bottom left corner. */
const legendBox = (h: number) => ({ x1: 0, y1: h - PAD.bottom, x2: 116, y2: h });
let measuring: CanvasRenderingContext2D | null = null;

/** The captions of the points that matter most, where they are clear of each other: what is
 * chosen, the start, the points a label names (warnings first), the main route and what holds a large
 * part of the money, then the ends and the other points, the largest first. */
function namedPoints(cy: Core, marks: readonly Box[]): Named[] {
  measuring ??= document.createElement("canvas").getContext("2d");
  if (!measuring) return [];
  measuring.font = `${NAMED_PX}px "Atkinson Hyperlegible Next", system-ui, sans-serif`;
  const ctx = measuring;
  const rank = (n: cytoscape.NodeSingular) => {
    if (n.selected()) return 0;
    if (n.hasClass("seed")) return 1;
    // The answer's own end, before the points on the way to it.
    if (n.hasClass("path") && n.hasClass("lead")) return 1.5;
    const named = Number(n.data("named") ?? 0);
    if (named > 0) return 4 - named;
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
  const points = visible.map((n) => {
    const p = n.renderedPosition();
    // A quiet point keeps the room of its own size only, and so does every point where hundreds are
    // drawn a few pixels apart: they would leave the names none.
    const own = n.hasClass("quiet") || cy.zoom() < CROWDED_ZOOM ? (Number(n.data("size") ?? 0) * cy.zoom()) / 2 : Infinity;
    const rx = Math.min(own, n.renderedOuterWidth() / 2);
    const ry = Math.min(own, n.renderedOuterHeight() / 2);
    return { id: n.id(), box: { x1: p.x - rx, x2: p.x + rx, y1: p.y - ry, y2: p.y + ry } };
  });
  const ranked = [...visible]
    .sort((a, b) => rank(a) - rank(b) || Number(b.data("size") ?? 0) - Number(a.data("size") ?? 0))
    .slice(0, NAMED_MOST);
  const place = (wrap: boolean): Named[] => {
    const lines = new Map<string, string[]>();
    const items = ranked.map((n) => {
      const text = String(n.data("short") ?? n.data("label") ?? "").split("\n");
      // "Likely service" over its address: narrower, a line more.
      const id = wrap && !n.hasClass("seed") ? / (\S+…\S+)$/.exec(text[0]!) : null;
      if (id) text.splice(0, 1, text[0]!.slice(0, id.index), id[1]!);
      const whole = id ? 2 : 1;
      lines.set(n.id(), text);
      const p = n.renderedPosition();
      const size = (ls: string[]) => ({ w: Math.min(NAMED_WIDEST, Math.ceil(Math.max(...ls.map((l) => ctx.measureText(l).width)))) + 8, h: ls.length * NAMED_LINE + 2 });
      return { id: n.id(), x: p.x, y: p.y, r: n.renderedOuterHeight() / 2, ...(n.hasClass("seed") ? { start: true } : rank(n) >= 5 ? { plain: true } : {}), ...(rank(n) < 5 ? { key: true } : {}), ...size(text), ...(text.length > whole ? { less: size(text.slice(0, whole)) } : {}) };
    });
    return placeCaptions(items, points, { width: w, height: h }, [legendBox(h), ...marks]).map((p) => {
      const text = lines.get(p.id)!;
      return { ...p, lines: p.less ? text.slice(0, -1) : text };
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
/** Their size on screen (the styles' `--text-xs`), the height of a line and the widest one. */
const NAMED_PX = 13;
const NAMED_LINE = 16;
const NAMED_WIDEST = 170;

/** What the opening view shows: the whole graph, or, when the whole graph would only fit with
 * captions too small to read, the start and the main route (the selected lead's, the answer's
 * route by ADR-0080), or, when even that is longer than the canvas, the end of the main route
 * and the part before it: the answer on screen (ADR-0082). */
export type OpeningFit = "whole" | "main" | "end";

/** A graph small enough to be shown whole on any canvas, its start and its ends never cut off. */
const isSmall = (cy: Core) => cy.nodes().length <= SMALL_GRAPH_NODES;

/** The middle of a view, along one axis, that does not cut the start in half: moved so the start is
 * whole, else so it is out of the picture, as long as the route's end stays whole. */
function uncutStart(start: Span, end: Span, c: number, half: number, pad: Span, zoom: number): number {
  const [lo, hi] = [c - half - pad.a / zoom, c + half + pad.b / zoom];
  const m = 4 / zoom;
  const moves = start.a < hi && start.b > hi ? [start.b + m - hi, start.a - m - hi] : start.a < lo && start.b > lo ? [start.a - m - lo, start.b + m - lo] : [];
  const by = moves.find((d) => end.a >= lo + d && end.b <= hi + d) ?? 0;
  return c + by;
}
interface Span {
  a: number;
  b: number;
}

/** The opening view. The whole graph, captions included, with a margin, if it is
 * small or if that keeps them readable; else the start and the main route at a readable size; and if
 * even that is longer than the canvas, the start with as much of the route as fits. */
function openingView(cy: Core): OpeningFit {
  return atTrueSize(cy, () => openingViewNow(cy));
}
function openingViewNow(cy: Core): OpeningFit {
  const all = cy.elements();
  if (all.empty()) return "whole";
  const w = Math.max(cy.width() - PAD.left - PAD.right, 100);
  const h = Math.max(cy.height() - PAD.top - PAD.bottom, 100);
  const fitOf = (b: { w: number; h: number }) => Math.min(w / Math.max(b.w, 1), h / Math.max(b.h, 1));
  if (isSmall(cy)) {
    view(cy, all, null, false, true);
    return "whole";
  }
  if (fitOf(all.boundingBox()) >= MIN_READABLE_ZOOM) {
    view(cy, all, null, false);
    return "whole";
  }
  const seed = cy.nodes(".seed");
  const main = seed.union(cy.elements(".path"));
  if (seed.empty()) {
    view(cy, main.nonempty() ? main : all, null, false);
    return "main";
  }
  const mb = main.boundingBox();
  if (fitOf(mb) >= MIN_READABLE_ZOOM) {
    view(cy, main, seed, false);
    return "main";
  }
  const sb = seed.boundingBox();
  const fromLeft = (sb.x1 + sb.x2) / 2 <= (mb.x1 + mb.x2) / 2;
  cy.stop(true);
  // (ADR-0082 let the whole main route open a little smaller, captions at 10 px; ADR-0089 keeps
  // every worked-out view at 12 px or more, so a route that long opens from its end.)
  // From the end: the answer sits at the edge the route ends at (the right going forward, the
  // left going back), the route reaching back across the canvas towards the start.
  const zoom = MIN_READABLE_ZOOM;
  const halfW = w / 2 / zoom;
  const halfH = h / 2 / zoom;
  const pathNodes = main.nodes();
  const far = pathNodes.max((n) => (fromLeft ? n.boundingBox().x2 : -n.boundingBox().x1)).ele;
  const eb = (far ?? seed).boundingBox();
  let cx = fromLeft ? eb.x2 - halfW + 24 / zoom : eb.x1 + halfW - 24 / zoom;
  // Down the page: the route's middle, unless that would cut the end.
  const mid = (mb.y1 + mb.y2) / 2;
  const lo = eb.y2 - halfH;
  const hi = eb.y1 + halfH;
  let cyy = lo > hi ? (eb.y1 + eb.y2) / 2 : Math.min(hi, Math.max(lo, mid));
  cx = uncutStart({ a: sb.x1, b: sb.x2 }, { a: eb.x1, b: eb.x2 }, cx, halfW, { a: PAD.left, b: PAD.right }, zoom);
  if (sb.x2 > cx - halfW && sb.x1 < cx + halfW) cyy = uncutStart({ a: sb.y1, b: sb.y2 }, { a: eb.y1, b: eb.y2 }, cyy, halfH, { a: PAD.top, b: PAD.bottom }, zoom);
  cy.viewport({ zoom, pan: { x: PAD.left + w / 2 - zoom * cx, y: PAD.top + h / 2 - zoom * cyy } });
  return "end";
}

/**
 * Show `eles` as large as fits, but never smaller than readable (unless `overview`). If they
 * do not fit readably, show as much as fits while keeping `focus` (e.g. the selected lead)
 * on screen.
 */
function view(cy: Core, eles: Eles, focus: Eles | null, animate: boolean, overview = false) {
  return atTrueSize(cy, () => viewNow(cy, eles, focus, animate, overview));
}
function viewNow(cy: Core, eles: Eles, focus: Eles | null, animate: boolean, overview: boolean) {
  if (eles.empty()) return;
  const w = Math.max(cy.width() - PAD.left - PAD.right, 100);
  const h = Math.max(cy.height() - PAD.top - PAD.bottom, 100);
  const fitOf = (b: { w: number; h: number }) => Math.min(w / Math.max(b.w, 1), h / Math.max(b.h, 1));
  let bb = eles.boundingBox();
  // A whole graph whose points and captions fit at a readable size is shown at that size: a line
  // that bows a little past them reaches into the room around the graph (`CURVE_REACH`), and the
  // captions are not all hidden for it.
  if (overview && fitOf(bb) < MIN_READABLE_ZOOM) {
    const points = cy.nodes().boundingBox({ includeLabels: true });
    if (fitOf(points) >= MIN_READABLE_ZOOM) bb = points;
  }
  const fitZoom = fitOf(bb);
  const zoom = Math.max(overview ? MIN_OVERVIEW_ZOOM : MIN_READABLE_ZOOM, Math.min(maxFitZoom(cy.nodes().length), fitZoom));
  let cx = bb.x1 + bb.w / 2;
  let cy_ = bb.y1 + bb.h / 2;
  if (zoom > fitZoom && focus && focus.nonempty()) {
    const f = focus.boundingBox();
    const halfW = w / 2 / zoom;
    const halfH = h / 2 / zoom;
    const m = 24 / zoom;
    const clamp = (v: number, lo: number, hi: number) => (lo > hi ? (lo + hi) / 2 : Math.min(hi, Math.max(lo, v)));
    cx = clamp(cx, f.x2 + m - halfW, f.x1 - m + halfW);
    cy_ = clamp(cy_, f.y2 + m - halfH, f.y1 - m + halfH);
  }
  // Nodes cut by the canvas edge read wrong (an amount half shown): move the view, a little,
  // so as few as possible are cut, keeping the focus in view.
  if (!overview && zoom > fitZoom && cy.nodes().length <= UNCUT_MAX_NODES) {
    const halfW = w / 2 / zoom;
    const halfH = h / 2 / zoom;
    const m = 10 / zoom;
    const f = focus && focus.nonempty() ? focus.boundingBox() : null;
    const boxes = cy.nodes().map((n) => n.boundingBox({ includeLabels: true }));
    const best = (c: number, half: number, lo: (b: (typeof boxes)[number]) => number, hi: (b: (typeof boxes)[number]) => number, fLo?: number, fHi?: number) => {
      const cuts = (x: number) => {
        const a = x - half;
        const z = x + half;
        return boxes.reduce((k, b) => k + ((lo(b) < a && hi(b) > a) || (lo(b) < z && hi(b) > z) ? 1 : 0), 0);
      };
      const keeps = (x: number) => fLo === undefined || fHi === undefined || (fLo >= x - half && fHi <= x + half);
      const options = [c];
      for (const b of boxes) {
        const a = c - half;
        const z = c + half;
        if (lo(b) < a && hi(b) > a) options.push(c + (lo(b) - m - a), c + (hi(b) + m - a));
        if (lo(b) < z && hi(b) > z) options.push(c + (hi(b) + m - z), c + (lo(b) - m - z));
      }
      let pick = c;
      let score = [cuts(c), 0];
      for (const x of options) {
        if (!keeps(x)) continue;
        const sc = [cuts(x), Math.abs(x - c)];
        if (sc[0]! < score[0]! || (sc[0] === score[0] && sc[1]! < score[1]!)) {
          pick = x;
          score = sc;
        }
      }
      return pick;
    };
    cx = best(cx, halfW, (b) => b.x1, (b) => b.x2, f?.x1, f?.x2);
    cy_ = best(cy_, halfH, (b) => b.y1, (b) => b.y2, f?.y1, f?.y2);
  }
  // Never show the start of the trace cut in half (its amount would read wrong): bring it
  // fully into view if the focus stays in view, else move it fully out.
  if (!overview) {
    const halfW = w / 2 / zoom;
    const halfH = h / 2 / zoom;
    const m = 12 / zoom;
    const f = focus && focus.nonempty() ? focus.boundingBox() : null;
    const keeps = (x: number, y: number) =>
      !f || (f.x1 >= x - halfW && f.x2 <= x + halfW && f.y1 >= y - halfH && f.y2 <= y + halfH);
    cy.nodes(".seed").forEach((n) => {
      const b = n.boundingBox({ includeLabels: true });
      // Cut: it crosses the canvas edge. Brought in, it clears the padding; moved out, it
      // clears the canvas edge.
      const fix = (lo: number, hi: number, c: number, half: number, padLo: number, padHi: number, other: number, horizontal: boolean) => {
        const edgeLo = c - half - padLo / zoom;
        const edgeHi = c + half + padHi / zoom;
        const cutLow = lo < edgeLo && hi > edgeLo;
        const cutHigh = hi > edgeHi && lo < edgeHi;
        if (!cutLow && !cutHigh) return c;
        const inside = cutLow ? lo - m + half : hi + m - half;
        const outside = cutLow ? hi + m + half + padLo / zoom : lo - m - half - padHi / zoom;
        const ok = (x: number) => (horizontal ? keeps(x, other) : keeps(other, x));
        return ok(inside) ? inside : ok(outside) ? outside : c;
      };
      cx = fix(b.x1, b.x2, cx, halfW, PAD.left, PAD.right, cy_, true);
      cy_ = fix(b.y1, b.y2, cy_, halfH, PAD.top, PAD.bottom, cx, false);
    });
  }
  const pan = { x: PAD.left + w / 2 - zoom * cx, y: PAD.top + h / 2 - zoom * cy_ };
  cy.stop(true);
  if (animate && !reducedMotion()) cy.animate({ zoom, pan }, { duration: MOVE_MS });
  else cy.viewport({ zoom, pan });
}

/**
 * Edges that would cross another node or label, or whose amount would land on another
 * amount, are bent: try curves of growing depth on either side and keep the first that is
 * clear. Larger flows are placed first, so they stay straight. Fans (combs) and loops keep
 * their own shape; their amounts count as already placed.
 */
function routeAroundNodes(cy: Core) {
  return atTrueSize(cy, () => routeAroundNodesNow(cy));
}
function routeAroundNodesNow(cy: Core) {
  type Box = { x1: number; y1: number; x2: number; y2: number };
  const grow = (b: Box, d: number): Box => ({ x1: b.x1 - d, y1: b.y1 - d, x2: b.x2 + d, y2: b.y2 + d });
  const inside = (p: Position, b: Box) => p.x > b.x1 && p.x < b.x2 && p.y > b.y1 && p.y < b.y2;
  const overlaps = (a: Box, b: Box) => a.x1 < b.x2 && b.x1 < a.x2 && a.y1 < b.y2 && b.y1 < a.y2;

  // Spatial grid: each check looks only at boxes near it (large graphs froze for seconds).
  const CELL = 160;
  class Grid<T> {
    private cells = new Map<string, { box: Box; item: T }[]>();
    add(box: Box, item: T) {
      for (let x = Math.floor(box.x1 / CELL); x <= Math.floor(box.x2 / CELL); x++)
        for (let y = Math.floor(box.y1 / CELL); y <= Math.floor(box.y2 / CELL); y++) {
          const k = `${x},${y}`;
          (this.cells.get(k) ?? this.cells.set(k, []).get(k)!).push({ box, item });
        }
    }
    at(p: Position) {
      return this.cells.get(`${Math.floor(p.x / CELL)},${Math.floor(p.y / CELL)}`) ?? [];
    }
    within(box: Box) {
      const out: { box: Box; item: T }[] = [];
      for (let x = Math.floor(box.x1 / CELL); x <= Math.floor(box.x2 / CELL); x++)
        for (let y = Math.floor(box.y1 / CELL); y <= Math.floor(box.y2 / CELL); y++)
          for (const e of this.cells.get(`${x},${y}`) ?? []) if (overlaps(e.box, box)) out.push(e);
      return out;
    }
  }
  const bodies = new Grid<string>();
  const labels = new Map<string, Box>();
  cy.nodes().forEach((n) => {
    bodies.add(grow(n.boundingBox({ includeLabels: true, includeOverlays: false }), 8), n.id());
    labels.set(n.id(), grow(n.boundingBox({ includeNodes: false, includeLabels: true, includeOverlays: false }), 4));
  });
  const placed = new Grid<Tilted>();

  /** Where the edge's amount would be drawn (rotated with the line, lifted above it). */
  const labelBox = (e: EdgeSingular, ctrl: Position | null): Tilted | null => {
    const label = String(e.data("label") ?? "");
    if (!label || !e.style("label")) return null;
    const s = e.source().position();
    const t = e.target().position();
    const mid = ctrl ? { x: (s.x + 2 * ctrl.x + t.x) / 4, y: (s.y + 2 * ctrl.y + t.y) / 4 } : undefined;
    return amountOn(label, Number(e.data("labelDy") ?? -8), s, t, mid);
  };
  /** The upright box round it, for the grid. */
  const round = (l: Tilted): Box => {
    const hw = l.hw * Math.abs(Math.cos(l.a)) + l.hh * Math.abs(Math.sin(l.a));
    const hh = l.hw * Math.abs(Math.sin(l.a)) + l.hh * Math.abs(Math.cos(l.a));
    return { x1: l.x - hw, x2: l.x + hw, y1: l.y - hh, y2: l.y + hh };
  };

  /** How badly a route collides: the amount over a node or another amount counts most, then
   * each point of the line inside a node or label. Stops counting at `limit`. */
  const cost = (e: EdgeSingular, ctrl: Position | null, limit = Infinity) => {
    const s = e.source().position();
    const t = e.target().position();
    const own = [e.source().id(), e.target().id()];
    const ownLabels = own.map((id) => labels.get(id)!).filter(Boolean);
    const lb = labelBox(e, ctrl);
    let c = 0;
    if (lb) {
      // Beside another point's caption is no collision: the room kept around it is for lines.
      const near = round(lb);
      c += 20 * bodies.within(near).filter((b) => !own.includes(b.item) && tiltedMeet(lb, untilted(grow(b.box, -6)))).length;
      c += 20 * placed.within(near).filter((b) => tiltedMeet(lb, b.item)).length;
      // Nor on the labels of its own two nodes (a short line from a labelled start node).
      c += 20 * ownLabels.filter((b) => tiltedMeet(lb, untilted(grow(b, -2)))).length;
    }
    for (let k = 3; k <= 57 && c < limit; k++) {
      const u = k / 60;
      const p = ctrl
        ? {
            x: (1 - u) * (1 - u) * s.x + 2 * (1 - u) * u * ctrl.x + u * u * t.x,
            y: (1 - u) * (1 - u) * s.y + 2 * (1 - u) * u * ctrl.y + u * u * t.y,
          }
        : { x: s.x + (t.x - s.x) * u, y: s.y + (t.y - s.y) * u };
      // An edge may touch its own nodes, but not run through their labels.
      if (ownLabels.some((b) => inside(p, b))) c += 1;
      if (bodies.at(p).some((b) => !own.includes(b.item) && inside(p, b.box))) c += 1;
      // Nor through an amount that has its place.
      if (placed.at(p).some((b) => tiltedMeet(b.item, { ...p, hw: 0, hh: 0, a: 0 }))) c += 1;
    }
    return c;
  };

  // What a curve may reach: the points and their captions, and around them the room that is left
  // on the canvas a small graph is laid out for (lib/graphFit.ts), so that the whole drawing still
  // opens at a readable size. A larger graph is not held to it: it does not open whole anyway.
  const nb = cy.nodes().boundingBox({ includeLabels: true, includeOverlays: false });
  const roomX = Math.max(0, (REFERENCE_CANVAS.width - PAD.left - PAD.right) / MIN_READABLE_ZOOM - nb.w) / 2;
  const roomY = Math.max(0, (REFERENCE_CANVAS.height - PAD.top - PAD.bottom) / MIN_READABLE_ZOOM - nb.h) / 2;
  const frame = isSmall(cy)
    ? { x1: nb.x1 - roomX - CURVE_REACH, x2: nb.x2 + roomX + CURVE_REACH, y1: nb.y1 - roomY - CURVE_REACH, y2: nb.y2 + roomY + CURVE_REACH }
    : { x1: -Infinity, x2: Infinity, y1: -Infinity, y2: Infinity };
  const edges = cy.edges().sort((a, b) => Number(b.data("amount") ?? 0) - Number(a.data("amount") ?? 0));
  edges.forEach((e) => {
    e.removeStyle("curve-style control-point-distances control-point-weights");
    // Amounts follow the line when it is nearly level; on steeper lines they stay level,
    // so they are never read at a slant.
    const s = e.source().position();
    const t = e.target().position();
    // A comb between two points too close for its turn (one was dragged there) runs straight.
    if (!e.isLoop() && (e.hasClass("fan-in") || e.hasClass("fan-out")) && !combFits(e)) e.style("curve-style", "straight");
    const steep = Math.abs(Math.atan2(t.y - s.y, Math.abs(t.x - s.x))) > STEEP_LABEL_RAD;
    if (steep !== e.hasClass("flat")) e.toggleClass("flat", steep);
  });
  // Combs and loops keep their shape; their amounts are fixed obstacles.
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) {
      const b = e.boundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false });
      if (b.w > 1 && b.h > 1) placed.add(b, untilted(b));
    }
  });
  edges.forEach((e) => {
    if (e.isLoop() || e.hasClass("fan-in") || e.hasClass("fan-out")) return;
    let ctrl: Position | null = null;
    let best = cost(e, null);
    if (best > 0) {
      const s = e.source().position();
      const t = e.target().position();
      const len = Math.hypot(t.x - s.x, t.y - s.y) || 1;
      const nx = -(t.y - s.y) / len;
      const ny = (t.x - s.x) / len;
      const mid = { x: (s.x + t.x) / 2, y: (s.y + t.y) / 2 };
      // The first clear curve, else the one that collides least (gentler curves win ties).
      let bend = 0;
      for (const c of [50, -50, 90, -90, 140, -140, 200, -200, 270, -270]) {
        const p = { x: mid.x + nx * c, y: mid.y + ny * c };
        // A curve never makes the drawing larger than its points and captions: a line bowed out
        // past them made a small graph too large to be read whole (its furthest point is half
        // way to the control point).
        const far = { x: mid.x + (nx * c) / 2, y: mid.y + (ny * c) / 2 };
        const half = e.numericStyle("width") / 2 + 2;
        if (far.x - half < frame.x1 || far.x + half > frame.x2 || far.y - half < frame.y1 || far.y + half > frame.y2) continue;
        const k = cost(e, p, best);
        if (k < best) {
          best = k;
          bend = c;
          ctrl = p;
          if (k === 0) break;
        }
      }
      // Same sign convention as Cytoscape: distance along the left-hand normal of
      // source→target (checked in the browser).
      if (ctrl) e.style({ "curve-style": "unbundled-bezier", "control-point-distances": bend, "control-point-weights": 0.5 });
    }
    const lb = labelBox(e, ctrl);
    if (lb) placed.add(round(lb), lb);
  });
}

/** Small changes (e.g. revealing a lead's route, which may also dissolve a small group) are
 * placed into the existing layout; larger ones (slider, grouping, "Show all") re-run it. */
const MAX_PLACED = 24;
const MAX_REMOVED = 6;

/**
 * Place new nodes into an existing left-to-right layout: each goes one column after what
 * pays it (or one before what it pays), in the nearest free slot above or below. When a new
 * route needs more columns than there are before the drawn node it reaches, everything from
 * that node rightwards moves right as a block (nothing else moves). Returns false if money
 * would still flow right to left; the caller then lays the whole graph out again.
 */
function placeNear(cy: Core, added: cytoscape.NodeCollection, pinned: ReadonlySet<string> = new Set()): boolean {
  return atTrueSize(cy, () => placeNearNow(cy, added, pinned));
}
function placeNearNow(cy: Core, added: cytoscape.NodeCollection, pinned: ReadonlySet<string>): boolean {
  type Box = { x1: number; y1: number; x2: number; y2: number };
  type N = cytoscape.NodeSingular;
  const box = (n: N, at?: Position): Box => {
    const b = n.boundingBox({ includeLabels: true, includeOverlays: false });
    if (!at) return b;
    const p = n.position();
    return { x1: b.x1 + at.x - p.x, x2: b.x2 + at.x - p.x, y1: b.y1 + at.y - p.y, y2: b.y2 + at.y - p.y };
  };
  const overlaps = (a: Box, b: Box, m = 14) => a.x1 < b.x2 + m && b.x1 < a.x2 + m && a.y1 < b.y2 + m && b.y1 < a.y2 + m;
  const pending = new Set(added.map((n) => n.id()));
  const isNew = (id: string) => pending.has(id);
  const old: N[] = [];
  cy.nodes().forEach((n) => {
    if (!isNew(n.id())) old.push(n);
  });
  const node = (id: string) => cy.getElementById(id) as N;
  const others = (c: cytoscape.CollectionReturnValue, self: string) => {
    const out: N[] = [];
    c.forEach((m) => {
      if (m.isNode() && m.id() !== self) out.push(m);
    });
    return out;
  };
  // Column spacing as the layout made it.
  let xs = [...new Set(old.map((n) => Math.round(n.position().x)))].sort((a, b) => a - b);
  const gaps = xs.slice(1).map((x, i) => x - xs[i]!).filter((g) => g > 40).sort((a, b) => a - b);
  const colGap = gaps.length ? gaps[Math.floor(gaps.length / 2)]! : 260;
  const snap = (x: number) => xs.find((c) => Math.abs(c - x) < colGap / 3) ?? x;

  // Flow order among the new nodes: senders first.
  const indeg = new Map<string, number>([...pending].map((id) => [id, 0]));
  added.forEach((n) => {
    for (const m of others(n.outgoers("node"), n.id())) if (indeg.has(m.id())) indeg.set(m.id(), indeg.get(m.id())! + 1);
  });
  const order: string[] = [];
  const queue = [...pending].filter((id) => indeg.get(id) === 0);
  while (queue.length) {
    const id = queue.shift()!;
    order.push(id);
    for (const m of others(node(id).outgoers("node"), id)) {
      if (!indeg.has(m.id())) continue;
      indeg.set(m.id(), indeg.get(m.id())! - 1);
      if (indeg.get(m.id()) === 0) queue.push(m.id());
    }
  }
  for (const id of pending) if (!order.includes(id)) order.push(id);

  // 1. Columns: one right of the rightmost sender, else one left of the leftmost receiver.
  const colX = new Map<string, number>();
  const columns = () => {
    colX.clear();
    for (const id of order) {
      const n = node(id);
      const from = others(n.incomers("node"), id)
        .map((m) => (isNew(m.id()) ? colX.get(m.id()) : m.position().x))
        .filter((x): x is number => x !== undefined);
      if (from.length) {
        colX.set(id, snap(Math.max(...from) + colGap));
        continue;
      }
      const to = others(n.outgoers("node"), id)
        .filter((m) => !isNew(m.id()))
        .map((m) => m.position().x);
      if (to.length) colX.set(id, snap(Math.min(...to) - colGap));
    }
  };
  // 2. Room: a drawn node paid by a new one must be at least half a column to its right.
  for (let round = 0; round < 8; round++) {
    columns();
    let need: { at: number; dx: number } | null = null;
    for (const id of order) {
      const x = colX.get(id);
      if (x === undefined) continue;
      for (const m of others(node(id).outgoers("node"), id)) {
        if (isNew(m.id())) continue;
        const mx = m.position().x;
        if (mx - x < colGap / 2 && (!need || mx < need.at)) need = { at: mx, dx: x + colGap - mx };
      }
    }
    if (!need) break;
    const { at, dx } = need;
    for (const m of old) {
      if (pinned.has(m.id())) continue;
      const p = m.position();
      if (p.x >= at - 1) m.position({ x: p.x + dx, y: p.y });
    }
    xs = xs.map((c) => (c >= at - 1 ? c + dx : c));
  }
  columns();

  // 3. Rows: the nearest free slot by the node it is attached to.
  const boxes: Box[] = old.map((n) => box(n));
  const done = new Set<string>();
  for (const id of order) {
    const x = colX.get(id);
    if (x === undefined) continue;
    const n = node(id);
    const placedNow = (m: N) => !isNew(m.id()) || done.has(m.id());
    const anchor = others(n.incomers("node"), id).find(placedNow) ?? others(n.outgoers("node"), id).find(placedNow);
    const y0 = anchor ? anchor.position().y : 0;
    const step = Math.max(40, box(n).y2 - box(n).y1 + 16);
    let y = y0;
    for (let k = 0; k < 60; k++) {
      const cand = y0 + (k % 2 === 0 ? 1 : -1) * Math.ceil(k / 2) * step;
      if (!boxes.some((b) => overlaps(box(n, { x, y: cand }), b))) {
        y = cand;
        break;
      }
    }
    n.position({ x, y });
    boxes.push(box(n));
    done.add(id);
  }
  // Anything not connected to a drawn node: below everything.
  let bottom = Math.max(...boxes.map((b) => b.y2), 0);
  for (const id of pending) {
    if (done.has(id)) continue;
    bottom += 80;
    node(id).position({ x: xs[0] ?? 0, y: bottom });
  }
  // Money always flows left to right.
  let ok = true;
  added.connectedEdges().forEach((e) => {
    if (e.isEdge() && !e.isLoop() && e.source().position().x >= e.target().position().x - 1) {
      ok = false;
      if (DEBUG) console.debug("placeNear: right to left", e.source().id(), "→", e.target().id());
    }
  });
  return ok;
}

/** Graphs with more nodes than this are laid out in a worker (dagre takes 1–2 s at 1,500+), by the
 * same code as the smaller ones here (layoutWork.ts). */
const BIG_GRAPH = 300;
let layoutWorker: Worker | null = null;

/** The same layout as `layOut`, computed off the main thread. Resolves to null when a newer
 * layout was requested, or the graph drawn another way, meanwhile (its result would be stale).
 * If the worker fails, the layout is made on this thread instead. */
function layoutOffThread(cy: Core): Promise<Map<string, Position> | null> {
  const id = nextLayout();
  const onThread = (): Map<string, Position> | null => {
    if (!isLatestLayout(id) || cy.destroyed()) return null;
    layOut(cy);
    return new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
  };
  let worker: Worker;
  try {
    layoutWorker ??= new Worker(new URL("./layout.worker.ts", import.meta.url), { type: "module" });
    worker = layoutWorker;
  } catch {
    return Promise.resolve(onThread());
  }
  const nodes = atTrueSize(cy, () =>
    cy.nodes().map((n) => {
      const d = n.layoutDimensions({ nodeDimensionsIncludeLabels: true });
      return { id: n.id(), w: d.w, h: d.h };
    }),
  );
  const edges = cy.edges().map((e) => ({
    id: e.id(),
    source: e.source().id(),
    target: e.target().id(),
    weight: Number(e.data("weight") ?? 1),
  }));
  return new Promise((resolve) => {
    const done = () => {
      worker.removeEventListener("message", on);
      worker.removeEventListener("error", broken);
      worker.removeEventListener("messageerror", broken);
    };
    const on = (ev: MessageEvent<LayoutResult>) => {
      if (ev.data.id !== id) return;
      done();
      if ("error" in ev.data) resolve(onThread());
      else resolve(isLatestLayout(id) ? new Map(ev.data.positions.map(([k, x, y]) => [k, { x, y }])) : null);
    };
    // The worker could not load or broke: a new one is made next time.
    const broken = () => {
      done();
      if (layoutWorker === worker) layoutWorker = null;
      resolve(onThread());
    };
    worker.addEventListener("message", on);
    worker.addEventListener("error", broken);
    worker.addEventListener("messageerror", broken);
    worker.postMessage({
      id,
      options: { rankDir: "LR", ...USUAL },
      nodes,
      edges,
    } satisfies LayoutRequest);
  });
}

/** Where every point stood, and how the lines were worded, while one set of points was drawn. */
interface Stood {
  at: Positions;
  words: unknown;
  /** The view then: a step back that brings or takes many points brings it too. None
   * where it was only opened where a larger graph had been left. */
  camera?: { zoom: number; pan: Position };
}
const STOOD_MOST = 20;

/** Whether every comb's line is long enough to turn between its two points: Cytoscape draws none
 * of a line that is not. */
function combsFit(cy: Core): boolean {
  return atTrueSize(cy, () => combsFitNow(cy));
}
function combsFitNow(cy: Core): boolean {
  let ok = true;
  cy.edges(".fan-in, .fan-out").forEach((e) => {
    if (!e.isLoop() && !combFits(e)) ok = false;
  });
  return ok;
}
function combFits(e: EdgeSingular): boolean {
  const [s, t] = [e.source(), e.target()];
  return t.position().x - s.position().x >= Math.abs(Number(e.data("turn") ?? 0)) + (s.outerWidth() + t.outerWidth()) / 2;
}

/** Re-enables Cytoscape's warnings after the last glide (glides can overlap). */
let warningsTimer: ReturnType<typeof setTimeout> | undefined;

/** Move nodes from `from` to where they are now, smoothly (or not at all if reduced motion). */
function glide(cy: Core, from: Map<string, Position>) {
  if (reducedMotion()) return;
  // While nodes pass each other, Cytoscape warns about edges it cannot draw for a frame.
  cytoscape.warnings(false);
  clearTimeout(warningsTimer);
  warningsTimer = setTimeout(() => cytoscape.warnings(true), MOVE_MS + 150);
  cy.nodes().forEach((n) => {
    const to = { ...n.position() };
    const start = from.get(n.id());
    if (!start || (Math.abs(start.x - to.x) < 0.5 && Math.abs(start.y - to.y) < 0.5)) return;
    n.position(start);
    n.animate({ position: to }, { duration: MOVE_MS, easing: "ease-in-out-cubic" });
  });
}

/** The faces the graph's captions are drawn in. Cytoscape measures a caption once and keeps the
 * measure, so a graph drawn before its fonts are in would keep the wider measures of a stand-in
 * font: captions wrapped onto more lines, and a small graph no longer fits whole. */
const GRAPH_FONTS = ['13px "Atkinson Hyperlegible Next"', '13px "Atkinson Hyperlegible Mono"'];
/** No longer than this is waited for the fonts: then the graph is drawn with what there is. */
const FONT_WAIT_MS = 2000;
let fontsIn: Promise<void> | null = null;
let fontsAreIn = false;

function graphFonts(): Promise<void> {
  fontsIn ??= (async () => {
    const fonts = typeof document === "undefined" ? undefined : document.fonts;
    if (fonts) {
      const wait = new Promise<void>((done) => setTimeout(done, FONT_WAIT_MS));
      const loaded = Promise.all(GRAPH_FONTS.map((f) => fonts.load(f))).then(
        () => undefined,
        () => undefined,
      );
      await Promise.race([loaded, wait]);
    }
    fontsAreIn = true;
  })();
  return fontsIn;
}

/** The trace graph, drawn once its captions' fonts are in. */
export function GraphCanvas(props: Parameters<typeof Canvas>[0]) {
  const [ready, setReady] = useState(fontsAreIn);
  useEffect(() => {
    if (ready) return;
    let on = true;
    void graphFonts().then(() => on && setReady(true));
    return () => {
      on = false;
    };
  }, [ready]);
  return ready ? <Canvas {...props} /> : <div className="canvas" aria-busy="true" />;
}

function Canvas({
  display,
  path,
  focusId,
  viewTarget,
  selected,
  onSelect,
  controls,
  busy = false,
  onOpen,
  camera = null,
  onCamera,
  minimap = true,
  onDragNode,
  onFit,
  onCaptions,
  onMenu,
  marks,
  pins,
  onPins,
  point,
}: {
  display: Display;
  /** Displayed ids on the selected lead's path. */
  path: { nodes: Set<string>; edges: Set<string> } | null;
  /** Displayed node to keep in view (the selected lead). */
  focusId: string | null;
  /** Displayed nodes to bring into view once (e.g. the members of an opened group). */
  viewTarget: { ids: string[] } | null;
  selected: Selection;
  onSelect: (s: Selection) => void;
  controls: RefObject<GraphControls | null>;
  /** Work on the graph is about to block the page: show that it is being arranged. */
  busy?: boolean;
  /** Open a group or run of addresses (Enter on it). */
  onOpen?: (id: string) => void;
  /** Where the graph was left (zoom and pan), to open there instead of the usual opening view. Read once. */
  camera?: Camera | null;
  /** Told where the graph is looked at, once a move has settled (the investigator's or the app's). */
  onCamera?: (c: Camera) => void;
  /** Show the overview in the corner while part of the graph is out of view. */
  minimap?: boolean;
  /** A point is being dragged: told where the pointer is in the window (null: not known).
   * At the end, true means it was dropped on something that takes it (the findings tray):
   * it then goes back where it was instead of staying where it was let go. */
  onDragNode?: (id: string, phase: "move" | "end", at: { x: number; y: number } | null) => boolean;
  /** Told what the view shows while it is the opening view ("main": the start and the main
   * route only, to keep the text readable; "end": the end of that route and the part before
   * route), and null once anything else moves it. */
  onFit?: (fit: OpeningFit | null) => void;
  /** Told whether captions are drawn: false while the view is too small for them (ADR-0089). */
  onCaptions?: (shown: boolean) => void;
  /** Open the menu of a drawn point (ADR-0073) at a place in the window: a right-click, or the
   * menu key or Shift+F10 on the selected point. */
  onMenu?: (id: string, at: { x: number; y: number }, on?: PointAction) => void;
  /** What a point offers, for the bar on the one chosen or pointed at and the + on every one that
   * can be followed further (components/PointBar.tsx): its menu's own actions. */
  point?: { actions: (id: string) => PointActions; onAct: (id: string, item: MenuItem) => void; followable: readonly string[]; busy: ReadonlyMap<string, string>; forward: boolean; menuOpen: boolean };
  /** The investigator's marks, by drawn point. */
  marks?: Readonly<Record<string, MarkColour>>;
  /** Points kept where the person put them, by drawn point (ADR-0073). Read once. */
  pins?: Pins | null;
  /** Told the kept points whenever one is pinned, moved or let go. */
  onPins?: (pins: Pins) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const cyRef = useRef<Core | null>(null);
  const nodeSet = useRef("");
  /** Positions to glide from after a layout (set by the update, used by the last effect). */
  const glideFrom = useRef<Map<string, Position> | null>(null);
  /** How the graph stood each time another set of points was drawn, the latest last: a step undone
   * ("Show everything" after "Show only its routes") finds every point where it was. */
  const stood = useRef(new Map<string, Stood>());
  /** The view has just been put back with it: the main route is not brought into view over it. */
  const viewBack = useRef(false);
  /** The view is still the one the page was left with, put back on opening. */
  const asLeft = useRef(false);
  const onSelectRef = useRef(onSelect);
  onSelectRef.current = onSelect;
  const focusRef = useRef(focusId);
  focusRef.current = focusId;
  const [arranging, setArranging] = useState(false);
  /** Positions of nodes the investigator dragged or pinned (the kept ones first). */
  const [keptPins] = useState(() => new Map<string, Position>(Object.entries(pins ?? {}).map(([id, p]) => [id, { ...p }])));
  const pinned = useRef(keptPins);
  const onPinsRef = useRef(onPins);
  onPinsRef.current = onPins;
  /** Tell the board the kept points (rounded: they are kept in the view state). */
  const tellPins = () =>
    onPinsRef.current?.(Object.fromEntries([...pinned.current].map(([id, p]) => [id, { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 }])));
  /** The kept camera, until the graph is first drawn and it is applied. */
  const openCamera = useRef(camera);
  /** The kept camera is the opening view: the views the opening would work out are skipped. */
  const holdView = useRef(camera !== null);
  const onCameraRef = useRef(onCamera);
  onCameraRef.current = onCamera;
  const onDragRef = useRef(onDragNode);
  onDragRef.current = onDragNode;
  const onFitRef = useRef(onFit);
  onFitRef.current = onFit;
  const onCaptionsRef = useRef(onCaptions);
  onCaptionsRef.current = onCaptions;
  /** Captions are not drawn at this zoom (ADR-0089): the stylesheet without them is in force. */
  const far = useRef(false);
  /** The point or amount under the pointer, and the selection, whose caption is shown over the
   * graph while captions are not drawn. */
  const hovered = useRef<string | null>(null);
  const selectedRef = useRef(selected);
  selectedRef.current = selected;
  const pointRef = useRef(point);
  pointRef.current = point;
  const [peek, setPeek] = useState<Peek | null>(null);
  const [named, setNamed] = useState<Named[]>([]);
  const peekFrame = useRef(0);
  /** The point whose bar is shown because the pointer is on it (or on its bar or its +). */
  const [pointed, setPointed] = useState<string | null>(null);
  const pointTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  /** Shown after a moment on a point, and kept long enough to reach the bar from it. */
  const pointAt = (id: string | null, now = false) => {
    clearTimeout(pointTimer.current);
    pointTimer.current = setTimeout(() => setPointed(id), now ? 0 : id ? 140 : 350);
  };
  /** Show the caption of what is under the pointer, else of the selection (next frame). */
  const showPeek = (cy: Core) => {
    cancelAnimationFrame(peekFrame.current);
    peekFrame.current = requestAnimationFrame(() => {
      if (cyRef.current !== cy) return;
      if (!far.current) {
        setNamed([]);
        setPeek(null);
        return;
      }
      const drawn = namedPoints(cy, pointRef.current ? markBoxes(cy, pointRef.current.followable, pointRef.current.busy, pointRef.current.forward ? 1 : -1) : []);
      setNamed(drawn);
      // What is chosen has its caption among those drawn, if it had room: not twice.
      const chosen = selectedRef.current?.id ?? null;
      setPeek(peekOf(cy, hovered.current ?? (drawn.some((n) => n.id === chosen) ? null : chosen)));
    });
  };
  /** Captions drawn or not, and the least size of points and lines, by the zoom; the stylesheet
   * changes only when one of them does. */
  const fitCaptions = (cy: Core) => {
    const off = !captionsShown(cy.zoom());
    const step = overviewStep(cy.zoom(), !off);
    const changed = off !== far.current;
    if (!changed && step === drawnFor.get(cy)) return;
    far.current = off;
    draw(cy, !off, step);
    if (changed) onCaptionsRef.current?.(!off);
  };
  /** Run `f` with every caption drawn (a picture of the graph has them, whatever the zoom). */
  const withCaptions = <T,>(cy: Core, f: () => T): T => {
    if (!far.current) return f();
    const step = drawnFor.get(cy) ?? 1;
    draw(cy, true, 1);
    try {
      return f();
    } finally {
      draw(cy, false, step);
    }
  };
  const onMenuRef = useRef(onMenu);
  onMenuRef.current = onMenu;
  const marksRef = useRef(marks);
  marksRef.current = marks;
  /** The opening view is still to be worked out (once the graph is laid out and its main route marked). */
  const needOpening = useRef(false);
  /** The graph's first layout is done (a large graph's comes from a worker, later). */
  const laidOut = useRef(false);
  /** The view on screen is the opening view: it is worked out again if the canvas changes size. */
  const atOpening = useRef(false);
  /** Works out again the last view this page made itself of the whole graph or a route, when the
   * canvas changes size (the legend opened under it); null once the person has moved the view. */
  const refit = useRef<((cy: Core) => void) | null>(null);
  const openUp = (cy: Core) => {
    needOpening.current = false;
    atOpening.current = true;
    onFitRef.current?.(openingView(cy));
  };
  /** Any other view: the opening's note no longer applies. */
  const leftOpening = () => {
    asLeft.current = false;
    refit.current = null;
    if (!atOpening.current) return;
    atOpening.current = false;
    onFitRef.current?.(null);
  };
  /** The graph, once created (the overview draws it). */
  const [cyNow, setCyNow] = useState<Core | null>(null);
  /** Opens the graph where it was left, if it was kept; false if there is nothing to restore. */
  const restoreCamera = (cy: Core) => {
    const c = openCamera.current;
    if (!c) return false;
    openCamera.current = null;
    cy.viewport({ zoom: c.zoom, pan: panFor(c, cy.width(), cy.height()) });
    asLeft.current = true;
    return true;
  };

  // Create the graph once.
  useEffect(() => {
    if (!host.current || cyRef.current) return;
    far.current = false;
    const cy = cytoscape({
      container: host.current,
      elements: [],
      style: graphStyle(readPalette(), reducedMotion()),
      minZoom: MIN_OVERVIEW_ZOOM,
      maxZoom: CAMERA_MAX_ZOOM,
      boxSelectionEnabled: false,
    });
    drawnFor.set(cy, 1);
    // A long press on a touch screen opens the same menu (ADR-0073); the lift that ends it is
    // not a tap (it would choose the point and move the view away).
    let held = false;
    cy.on("tapstart", () => {
      held = false;
    });
    cy.on("taphold", "node", (e) => {
      const o = e.originalEvent as Event | undefined;
      if (!onMenuRef.current || typeof TouchEvent === "undefined" || !(o instanceof TouchEvent)) return;
      held = true;
      // Cytoscape would select the point as the finger lifts: it may not, until that is over.
      const n = e.target as cytoscape.NodeSingular;
      n.unselectify();
      cy.one("tapend", () => setTimeout(() => n.selectify(), 0));
      const id = n.id();
      const t = o.touches[0] ?? o.changedTouches[0];
      const at = t ? { x: t.clientX, y: t.clientY } : placeOf(cy, id);
      if (at) onMenuRef.current(id, at);
    });
    cy.on("tap", "node", (e) => {
      if (held) {
        held = false;
        return;
      }
      onSelectRef.current({ type: "node", id: e.target.id() });
    });
    cy.on("tap", "edge", (e) => onSelectRef.current({ type: "edge", id: e.target.id() }));
    cy.on("tap", (e) => {
      if (e.target === cy) onSelectRef.current(null);
    });
    // A right-click (or a long press) on a point opens its menu there (ADR-0073). It does not
    // choose the point: choosing a lead moves the view to its route, which would move the point
    // away from under its menu.
    cy.on("cxttap", "node", (e) => {
      if (!onMenuRef.current) return;
      const id = e.target.id();
      const o = e.originalEvent as MouseEvent | undefined;
      const at = o && typeof o.clientX === "number" ? { x: o.clientX, y: o.clientY } : placeOf(cy, id);
      if (at) onMenuRef.current(id, at);
    });
    const noMenu = (e: Event) => {
      if (onMenuRef.current) e.preventDefault();
    };
    host.current.addEventListener("contextmenu", noMenu);
    // Cytoscape says nothing when the pointer leaves the canvas from over a point.
    host.current.addEventListener("mouseleave", () => {
      hovered.current = null;
      showPeek(cy);
    });
    // Where the graph is looked at, once a move (a drag, the wheel, a fit) has settled.
    let settle: ReturnType<typeof setTimeout> | undefined;
    cy.on("viewport", () => {
      fitCaptions(cy);
      showPeek(cy);
      clearTimeout(settle);
      settle = setTimeout(() => {
        if (cyRef.current !== cy || cy.width() === 0 || cy.height() === 0 || cy.nodes().empty()) return;
        onCameraRef.current?.(cameraOf(cy.zoom(), cy.pan(), cy.width(), cy.height()));
      }, 250);
    });
    cy.on("destroy", () => {
      clearTimeout(settle);
      cancelAnimationFrame(peekFrame.current);
      clearTimeout(pointTimer.current);
    });
    cy.on("mouseover", "edge", (e) => e.target.addClass("hover"));
    cy.on("mouseout", "edge", (e) => e.target.removeClass("hover"));
    // While captions are not drawn, the one under the pointer is shown over the graph (ADR-0089).
    cy.on("mouseover", "node, edge", (e) => {
      hovered.current = e.target.id();
      showPeek(cy);
    });
    cy.on("mouseover", "node", (e) => pointAt(e.target.id()));
    cy.on("mouseout", "node", () => pointAt(null));
    cy.on("grab", "node", () => clearTimeout(pointTimer.current));
    cy.on("drag", "node", () => pointAt(null, true));
    cy.on("mouseout", "node, edge", (e) => {
      if (hovered.current === e.target.id()) hovered.current = null;
      showPeek(cy);
    });
    cy.on("position", "node", () => {
      if (far.current) showPeek(cy);
    });
    // Where a dragged node was picked up, and where the pointer is in the window.
    const grabbedAt = new Map<string, Position>();
    const pointer = (e: cytoscape.EventObject): { x: number; y: number } | null => {
      const o = e.originalEvent as (MouseEvent & TouchEvent) | undefined;
      const t = o?.changedTouches?.[0] ?? o?.touches?.[0];
      if (t) return { x: t.clientX, y: t.clientY };
      if (o && typeof o.clientX === "number") return { x: o.clientX, y: o.clientY };
      const r = e.renderedPosition;
      const box = host.current?.getBoundingClientRect();
      return r && box ? { x: box.left + r.x, y: box.top + r.y } : null;
    };
    cy.on("grab", "node", (e) => {
      grabbedAt.set(e.target.id(), { ...e.target.position() });
    });
    cy.on("drag", "node", (e) => {
      onDragRef.current?.(e.target.id(), "move", pointer(e));
    });
    // A node the investigator moved stays where it was put (until "Reset layout"), unless it
    // was dropped on a finding: it then goes back.
    cy.on("dragfree", "node", (e) => {
      const id = e.target.id();
      const from = grabbedAt.get(id);
      grabbedAt.delete(id);
      if (onDragRef.current?.(id, "end", pointer(e)) && from) {
        e.target.position(from);
        return;
      }
      pinned.current.set(id, { ...e.target.position() });
      e.target.addClass("pinned");
      tellPins();
      routeAroundNodes(cy);
    });
    // The canvas changes size with the strips around it (notice, tools), not only the window.
    let reopen: ReturnType<typeof setTimeout> | undefined;
    const ro = new ResizeObserver(() => {
      cy.resize();
      // Still at the opening view (nothing moved it): worked out again for the new size, so
      // nothing is cut by a strip that came or went around the canvas.
      clearTimeout(reopen);
      reopen = setTimeout(() => {
        if (cyRef.current !== cy || cy.width() === 0 || cy.height() === 0) return;
        if (atOpening.current) openUp(cy);
        else refit.current?.(cy);
      }, 120);
    });
    ro.observe(host.current);
    cy.on("destroy", () => {
      ro.disconnect();
      clearTimeout(reopen);
    });
    // The investigator moving the view themselves (wheel, drag): it is no longer the opening view.
    const moved = () => leftOpening();
    host.current.addEventListener("wheel", moved, { passive: true });
    cy.on("dragpan", moved);
    cyRef.current = cy;
    setCyNow(cy);
    if (new URLSearchParams(window.location.search).has("debug")) {
      (window as unknown as { __chaintrailCy?: Core }).__chaintrailCy = cy;
      // The node the first view keeps on screen (the selected lead's), for the browser checks.
      (window as unknown as { __chaintrailFocus?: () => string | null }).__chaintrailFocus = () => focusRef.current ?? null;
    }
    const focus = () => (focusRef.current ? cy.getElementById(focusRef.current) : cy.nodes(".seed"));
    controls.current = {
      // The whole graph, however small: labels too small to read are left out.
      fit: () => {
        leftOpening();
        view(cy, cy.elements(), null, true, true);
        refit.current = () => view(cy, cy.elements(), null, false, true);
      },
      relayout: () => {
        pinned.current.clear();
        stood.current.clear();
        cy.nodes().removeClass("pinned");
        tellPins();
        cy.nodes().stop(true, true);
        const before = new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
        const finish = () => {
          routeAroundNodes(cy);
          leftOpening();
          const path = cy.elements(".path");
          view(cy, path.nonempty() && !isSmall(cy) ? path : cy.elements(), focus(), true, isSmall(cy));
          glide(cy, before);
        };
        if (cy.nodes().length > BIG_GRAPH) {
          setArranging(true);
          void layoutOffThread(cy).then((pos) => {
            if (!pos || cyRef.current !== cy) return;
            moveTo(cy, pos);
            finish();
            setArranging(false);
          });
          return;
        }
        // Drawn here and now: a worker's answer still on its way is out of date.
        supersedeLayouts();
        setArranging(false);
        layOut(cy);
        finish();
      },
      // Sharp but within the browser's canvas size limit (a too-large canvas silently
      // yields an empty image).
      // The image is an exhibit: nothing is dimmed or selected in it, whatever is on screen.
      png: () => {
        if (cy.elements().empty()) return "";
        const bb = cy.elements().boundingBox();
        const scale = Math.min(2, 16000 / Math.max(bb.w, bb.h, 1), Math.sqrt(120e6 / Math.max(bb.w * bb.h, 1)));
        const dim = cy.elements(".dim");
        const lit = cy.elements(".path");
        const hover = cy.elements(".hover");
        const sel = cy.elements(":selected");
        // Nor marked: the marks are the investigator's working notes (ADR-0073).
        const marked = cy.nodes().filter((n) => MARK_COLOURS.some((c) => n.hasClass(`mark-${c}`)));
        const markOf = new Map(marked.map((n) => [n.id(), MARK_COLOURS.find((c) => n.hasClass(`mark-${c}`))!]));
        cy.batch(() => {
          dim.removeClass("dim");
          lit.removeClass("path");
          hover.removeClass("hover");
          marked.removeClass(MARK_CLASSES);
          sel.unselect();
        });
        try {
          return withCaptions(cy, () => cy.png({ full: true, scale, bg: readPalette().surface }));
        } finally {
          cy.batch(() => {
            dim.addClass("dim");
            lit.addClass("path");
            marked.forEach((n) => {
              n.addClass(`mark-${markOf.get(n.id())}`);
            });
            sel.select();
          });
        }
      },
      snap: () => {
        if (cy.elements().empty()) return null;
        const hover = cy.elements(".hover");
        const marked = cy.nodes().filter((n) => MARK_COLOURS.some((c) => n.hasClass(`mark-${c}`)));
        const markOf = new Map(marked.map((n) => [n.id(), MARK_COLOURS.find((c) => n.hasClass(`mark-${c}`))!]));
        const ext = cy.extent();
        const points = cy
          .nodes(":visible")
          .filter((n) => {
            const p = n.position();
            return p.x >= ext.x1 && p.x <= ext.x2 && p.y >= ext.y1 && p.y <= ext.y2;
          })
          .map((n) => n.id());
        cy.batch(() => {
          hover.removeClass("hover");
          marked.removeClass(MARK_CLASSES);
        });
        try {
          return { png: withCaptions(cy, () => cy.png({ full: false, scale: 2, bg: readPalette().surface })), points };
        } finally {
          cy.batch(() => {
            hover.addClass("hover");
            marked.forEach((n) => {
              n.addClass(`mark-${markOf.get(n.id())}`);
            });
          });
        }
      },
      focus: (id: string) => {
        const el = cy.getElementById(id);
        if (el.empty()) return false;
        leftOpening();
        view(cy, el, el, true);
        return true;
      },
      pinned: (id: string) => pinned.current.has(id),
      pin: (id: string, on: boolean) => {
        const el = cy.getElementById(id);
        if (el.empty()) return;
        if (on) {
          pinned.current.set(id, { ...el.position() });
          el.addClass("pinned");
        } else {
          pinned.current.delete(id);
          el.removeClass("pinned");
        }
        tellPins();
      },
      placeOf: (id: string) => placeOf(cy, id),
    };
  }, [controls]);

  // Apply the drawn graph. Only a change in the set of nodes re-runs the layout.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.nodes().stop(true, true);
    const ids = display.elements
      .filter((e) => e.group === "nodes")
      .map((e) => String(e.data.id))
      .sort()
      .join("|");
    const first = nodeSet.current === "";
    const nodesChanged = ids !== nodeSet.current;
    const left: Stood = { at: new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }])), words: cy.scratch("_lean"), camera: asLeft.current ? undefined : { zoom: cy.zoom(), pan: { ...cy.pan() } } };
    // The bar of a point that was pointed at closes: the pointer is not on it any more, and the
    // point stands elsewhere. A chosen point keeps its bar.
    if (nodesChanged && !first) pointAt(null, true);
    if (nodesChanged && !first && laidOut.current) {
      stood.current.delete(nodeSet.current);
      stood.current.set(nodeSet.current, left);
      if (stood.current.size > STOOD_MOST) stood.current.delete(stood.current.keys().next().value!);
    }
    // The first drawing opens on the opening view, unless the graph opens where it was left.
    if (first && nodesChanged && !openCamera.current) needOpening.current = true;
    nodeSet.current = ids;
    const before = new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
    const want = new Map(display.elements.map((e) => [String(e.data.id), e]));
    let structure = false;
    const reworded = new Set<string>();
    cy.batch(() => {
      cy.elements().forEach((el) => {
        if (!want.has(el.id())) {
          cy.remove(el);
          structure = true;
        }
      });
      for (const [id, def] of want) {
        const el = cy.getElementById(id);
        if (el.empty()) {
          cy.add(def);
          structure = true;
        } else {
          const { id: _id, source: _s, target: _t, ...rest } = def.data;
          if (el.isNode() && rest.label !== el.data("label")) reworded.add(id);
          el.data(rest);
          el.classes(def.classes ?? "");
        }
      }
    });
    measureAgain(cy, cy.nodes().filter((n) => reworded.has(n.id())));
    const words = cy.scratch("_lean") as { lean: Lean; amounts: ReadonlySet<string> } | undefined;
    wordEdges(cy, words?.lean ?? 0, words?.amounts);
    const added = cy.nodes().filter((n) => !before.has(n.id()));
    const removed = [...before.keys()].filter((id) => cy.getElementById(id).empty()).length;
    const pins = () =>
      cy.nodes().forEach((n) => {
        const p = pinned.current.get(n.id());
        if (p) n.position(p);
      });
    const back = nodesChanged && !first ? stood.current.get(ids) : undefined;
    if (back) {
      const w = back.words as typeof words;
      wordEdges(cy, w?.lean ?? 0, w?.amounts);
      moveTo(cy, back.at);
      pins();
    }
    if (
      back ||
      (nodesChanged &&
        !first &&
        removed <= MAX_REMOVED &&
        added.length <= MAX_PLACED &&
        placeNear(cy, added, new Set(pinned.current.keys())) &&
        combsFit(cy))
    ) {
      // The same points as before: where they stood. Or a few nodes revealed (e.g. the route to a
      // selected lead): place them next to what is already drawn and move nothing else. "Reset
      // layout" gives the full layout again.
      // A worker's layout still on its way was made for the graph before: not applied.
      supersedeLayouts();
      setArranging(false);
      added.forEach((n) => {
        const old = n.neighborhood("node").filter((m) => before.has(m.id())).first();
        if (old.nonempty()) before.set(n.id(), before.get(old.id())!);
      });
      glideFrom.current = before;
      if (back && removed + added.length > MAX_REMOVED) {
        viewBack.current = back.camera !== undefined;
        leftOpening();
        cy.stop(true);
        if (!back.camera) view(cy, cy.elements(), focusRef.current ? cy.getElementById(focusRef.current) : cy.nodes(".seed"), true, isSmall(cy));
        else if (reducedMotion()) cy.viewport(back.camera);
        else cy.animate(back.camera, { duration: MOVE_MS });
      }
    } else if (nodesChanged && cy.nodes().length > BIG_GRAPH) {
      // Large graph: lay out in a worker; meanwhile new nodes wait next to a neighbour.
      cy.nodes().forEach((n) => {
        if (before.has(n.id())) return;
        const old = n.neighborhood("node").filter((m) => before.has(m.id())).first();
        if (old.nonempty()) n.position(before.get(old.id())!);
      });
      setArranging(true);
      void layoutOffThread(cy).then((pos) => {
        if (!pos || cyRef.current !== cy) return;
        cy.nodes().stop(true, true);
        const from = new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
        cy.batch(() => {
          cy.nodes().forEach((n) => {
            const p = pos.get(n.id());
            if (p) n.position(p);
          });
          pins();
        });
        routeAroundNodes(cy);
        laidOut.current = true;
        const onPath = cy.elements(".path");
        const focus = focusRef.current ? cy.getElementById(focusRef.current) : cy.nodes(".seed");
        if (first && restoreCamera(cy)) holdView.current = false;
        else if (needOpening.current) openUp(cy);
        else {
          leftOpening();
          view(cy, onPath.nonempty() ? onPath : cy.elements(), focus, !first);
        }
        if (!first) glide(cy, from);
        setArranging(false);
      });
      return;
    } else if (nodesChanged) {
      supersedeLayouts();
      setArranging(false);
      layOut(cy);
      pins();
      // New nodes appear from a neighbour that was already drawn.
      cy.nodes().forEach((n) => {
        if (before.has(n.id())) return;
        const old = n.neighborhood("node").filter((m) => before.has(m.id())).first();
        if (old.nonempty()) before.set(n.id(), before.get(old.id())!);
      });
      if (!first) glideFrom.current = before;
      laidOut.current = true;
      const focus = focusRef.current ? cy.getElementById(focusRef.current) : cy.nodes(".seed");
      // The first view waits for the main route to be marked (the effect below).
      if (!(first && restoreCamera(cy)) && !needOpening.current) {
        leftOpening();
        view(cy, cy.elements(), focus, !first, isSmall(cy));
      }
    }
    // Re-route only when lines were added or removed (labels changing alone keep their place).
    if (structure) routeAroundNodes(cy);
  }, [display]);

  // Touch screens: the graph starts locked so a swipe scrolls the page; "Move graph" unlocks
  // panning, zooming and dragging.
  const coarse = typeof window !== "undefined" && (window.matchMedia?.("(pointer: coarse)").matches ?? false);
  const [locked, setLocked] = useState(coarse);
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.userPanningEnabled(!locked);
    cy.userZoomingEnabled(!locked);
    cy.autoungrabify(locked);
  }, [locked]);

  // Follow the theme, and the system's "reduce motion" setting.
  useEffect(() => {
    const motion = window.matchMedia?.("(prefers-reduced-motion: reduce)");
    const restyle = () => cyRef.current && draw(cyRef.current, !far.current, drawnFor.get(cyRef.current) ?? 1);
    motion?.addEventListener("change", restyle);
    // The theme chosen in Settings, or the system's under "As the system" (`lib/theme.ts`).
    const offTheme = onThemeChange(restyle);
    return () => {
      motion?.removeEventListener("change", restyle);
      offTheme();
    };
  }, []);

  // Clean up on unmount.
  useEffect(
    () => () => {
      cyRef.current?.destroy();
      cyRef.current = null;
      nodeSet.current = "";
      controls.current = null;
    },
    [controls],
  );

  // Highlight the selected lead's path and dim everything else.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.batch(() => {
      cy.elements().removeClass("path dim");
      if (!path) return;
      cy.elements().forEach((el) => {
        const id: string = el.id();
        const on = el.group() === "nodes" ? path.nodes.has(id) : path.edges.has(id);
        el.addClass(on ? "path" : "dim");
      });
    });
    showPeek(cy);
    // The opening view, once the graph is laid out and its main route marked.
    if (needOpening.current) {
      if (laidOut.current) openUp(cy);
      return;
    }
    // Opening where the graph was left: the selected lead's path is not brought into view then
    // (choosing a lead afterwards brings it into view as usual).
    const held = holdView.current;
    if (held && !openCamera.current) holdView.current = false;
    const back = viewBack.current;
    viewBack.current = false;
    if (path && !held && !back) {
      leftOpening();
      const show = (animate: boolean) => {
        const eles = cy.elements(".path");
        const focus = focusId ? cy.getElementById(focusId) : null;
        view(cy, eles.nonempty() ? eles : cy.elements(), focus, animate, isSmall(cy));
      };
      show(true);
      refit.current = () => show(false);
    }
  }, [display, path, focusId]);

  // Bring newly opened nodes into view (once per request).
  const shownTarget = useRef<{ ids: string[] } | null>(null);
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy || !viewTarget || shownTarget.current === viewTarget) return;
    shownTarget.current = viewTarget;
    let eles = cy.collection();
    for (const id of viewTarget.ids) eles = eles.union(cy.getElementById(id));
    if (eles.nonempty()) {
      leftOpening();
      view(cy, eles, eles.first(), true);
    }
  }, [display, viewTarget]);

  // Reflect the selection.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.elements().unselect();
    if (selected) cy.getElementById(selected.id).select();
    showPeek(cy);
  }, [selected, display]);

  // The investigator's marks and pins (ADR-0073), drawn again whenever the graph is.
  useEffect(() => {
    const cy = cyRef.current;
    if (!cy) return;
    cy.batch(() => {
      cy.nodes().removeClass(`${MARK_CLASSES} pinned`);
      for (const [id, c] of Object.entries(marks ?? {})) cy.getElementById(id).addClass(`mark-${c}`);
      for (const id of pinned.current.keys()) cy.getElementById(id).addClass("pinned");
    });
  }, [display, marks]);

  // Last: once the view has been worked out on the new layout, let nodes glide there.
  useEffect(() => {
    const cy = cyRef.current;
    const from = glideFrom.current;
    glideFrom.current = null;
    if (cy && from) glide(cy, from);
  }, [display]);

  // Keyboard: arrows move along the money (right: where it went, left: where it came from,
  // up/down: neighbours in the same column), Escape clears. Each move is announced.
  const [said, setSaid] = useState("");
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const cy = cyRef.current;
    if (!cy) return;
    if (e.key === "Escape") {
      onSelectRef.current(null);
      setSaid("Selection cleared");
      return;
    }
    // Enter opens a selected group or run of addresses.
    if (e.key === "Enter" && selected?.type === "node" && isGroupId(selected.id) && onOpen) {
      e.preventDefault();
      onOpen(selected.id);
      setSaid("Opened");
      return;
    }
    // F and R act only here, with the graph in focus, so typing elsewhere never sets them off.
    const letter = graphKey(e);
    if (letter === "frame") {
      e.preventDefault();
      // What is selected in the graph, or the place the selected lead ends at.
      const shown = selected?.id ?? focusRef.current;
      if (shown && controls.current?.focus(shown)) setSaid("The selection is in view");
      else {
        controls.current?.fit();
        setSaid("The whole graph is in view");
      }
      return;
    }
    // The menu key or Shift+F10: the selected point's menu (ADR-0073).
    if ((e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) && selected?.type === "node" && onMenuRef.current) {
      e.preventDefault();
      const at = placeOf(cy, selected.id);
      if (at) onMenuRef.current(selected.id, at);
      return;
    }
    if (letter === "relayout") {
      e.preventDefault();
      controls.current?.relayout();
      setSaid("The graph is laid out again");
      return;
    }
    if (!["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"].includes(e.key)) return;
    e.preventDefault();
    const current = selected?.type === "node" ? cy.getElementById(selected.id) : cy.collection();
    let next: cytoscape.NodeSingular | undefined;
    if (current.empty() || !current.isNode()) {
      const start = focusRef.current ? cy.getElementById(focusRef.current) : cy.nodes(".seed");
      next = (start.nonempty() ? start : cy.nodes()).first() as cytoscape.NodeSingular;
    } else {
      const n = current as cytoscape.NodeSingular;
      const p = n.position();
      const byAmount = (edges: cytoscape.EdgeCollection, end: "source" | "target") => {
        let best: cytoscape.EdgeSingular | undefined;
        edges.forEach((x) => {
          if (!x.isLoop() && (!best || Number(x.data("amount") ?? 0) > Number(best.data("amount") ?? 0))) best = x;
        });
        return best ? (end === "source" ? best.source() : best.target()) : undefined;
      };
      if (e.key === "ArrowRight") next = byAmount(n.outgoers("edge"), "target");
      else if (e.key === "ArrowLeft") next = byAmount(n.incomers("edge"), "source");
      else {
        const up = e.key === "ArrowUp";
        let gap = Infinity;
        cy.nodes().forEach((m) => {
          const q = m.position();
          if (m.id() === n.id() || Math.abs(q.x - p.x) >= 80 || (up ? q.y >= p.y : q.y <= p.y)) return;
          if (Math.abs(q.y - p.y) < gap) {
            gap = Math.abs(q.y - p.y);
            next = m;
          }
        });
      }
    }
    if (!next) {
      setSaid(e.key === "ArrowRight" ? "No further step" : e.key === "ArrowLeft" ? "This is where the funds start" : "No more in this column");
      return;
    }
    onSelectRef.current({ type: "node", id: next.id() });
    controls.current?.focus(next.id());
    const mark = marksRef.current?.[next.id()];
    setSaid(String(next.data("said") ?? next.data("label") ?? next.id()).replace(/\n/g, ", ") + (mark ? `, marked ${MARK_WORDS[mark].toLowerCase()} by you` : ""));
  };

  // The bar's point: the one under the pointer, else the one chosen.
  const drawnNode = (id: string | null) => (id !== null && display.elements.some((e) => e.group === "nodes" && e.data.id === id) ? id : null);
  const barId = drawnNode(pointed) ?? drawnNode(selected?.type === "node" ? selected.id : null);
  const out = point?.forward === false ? -1 : 1;
  return (
    <>
      <div
        ref={host}
        className={locked ? "canvas locked" : "canvas"}
        role="application"
        tabIndex={0}
        aria-roledescription="trace graph"
        aria-label="Trace graph. Arrow keys move between addresses: right follows the funds onward, left goes back towards the start, up and down move within a column. Escape clears the selection. F brings the selection into view, or the whole graph when nothing is selected. R lays the graph out again. Tab goes to what can be done with the selected point. The menu key or Shift+F10 opens its whole menu."
        onKeyDown={onKeyDown}
      />
      {point && cyNow && barId !== null && (
        <PointBar cy={cyNow} id={barId} out={out} actions={point.actions(barId)} onAct={point.onAct} onMenu={(id, at, on) => onMenu?.(id, at, on)} onPoint={(id) => pointAt(id, id !== null)} />
      )}
      {point && cyNow && <FollowMarks cy={cyNow} ids={point.followable} busy={point.busy} out={out} actions={point.actions} onAct={point.onAct} onPoint={(id) => pointAt(id)} />}
      <div className="sr-only" aria-live="polite">
        {said}
      </div>
      {named.length > 0 && (
        // The same words as each point's own caption, which the walk with the keys says.
        <div className="graph-names" aria-hidden="true">
          <svg className="graph-name-lines">
            {named.map((n) => n.line && n.id !== peek?.id && <line key={n.id} data-id={n.id} x1={n.line.x1} y1={n.line.y1} x2={n.line.x2} y2={n.line.y2} />)}
          </svg>
          {named
            .filter((n) => n.id !== peek?.id)
            .map((n) => (
              <div key={n.id} className="graph-name" data-id={n.id} style={{ left: n.x, top: n.y }}>
                {n.lines.map((l, i) => (
                  <span key={i}>{l}</span>
                ))}
              </div>
            ))}
        </div>
      )}
      {peek && (
        <div
          className={peek.edge ? "graph-peek edge" : "graph-peek"}
          style={{ left: peek.x, top: peek.y }}
          aria-hidden="true"
          data-peek={peek.id}
        >
          {peek.text}
        </div>
      )}
      {minimap && cyNow && <Minimap cy={cyNow} />}
      {coarse && (
        <button type="button" className="btn graph-lock" aria-pressed={!locked} onClick={() => setLocked((l) => !l)}>
          {locked ? "Move graph" : "Done moving"}
        </button>
      )}
      {(arranging || busy) && (
        <div className="arranging" role="status">
          Arranging the graph…
        </div>
      )}
    </>
  );
}
