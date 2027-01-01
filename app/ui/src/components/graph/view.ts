// What the view shows: a set of points as large as fits, the opening view, the start never cut.

import type cytoscape from "cytoscape";
import type { Core } from "cytoscape";
import { MIN_ROUTE_ZOOM } from "../../lib/graph";
import { MIN_READABLE_ZOOM, PAD, SMALL_GRAPH_NODES, maxFitZoom } from "../../lib/graphFit";
import { CAMERA_MIN_ZOOM } from "../../lib/camera";
import { inRows } from "./arrange";
import { MOVE_MS, atTrueSize, bigScreen, reducedMotion } from "./draw";

/* The views the app works out (opening, a lead chosen, F) keep captions between 12 and 14 px on
 * screen, 16 in a graph of a few points (before: from 9.6 to 20.8 px; ADR-0067). Below the lower bound a
 * view of a larger graph shows less of it instead; a small one (`SMALL_GRAPH_NODES`), and "Fit",
 * show it whole, the captions that matter most drawn over it at a readable size
 * (`placeCaptions` in lib/graphFit.ts) and any other where the pointer is (ADR-0089). */
/** "Fit" shows even the largest graph whole (as an overview: labels are not readable). */
export const MIN_OVERVIEW_ZOOM = CAMERA_MIN_ZOOM;

/** Above this many nodes the view is not adjusted to avoid cutting nodes (cost). */
const UNCUT_MAX_NODES = 1500;

/** The height of a name with its amount, over the main route (px on screen). */
const NAMES_OVER = 58;

type Eles = Pick<cytoscape.Collection, "boundingBox" | "empty" | "nonempty">;

/** What the opening view shows: the whole graph, or, when the whole graph would only fit with
 * captions too small to read, the start and the main route (the selected lead's, the answer's
 * route by ADR-0080), or, when even that is longer than the canvas, the end of the main route
 * and the part before it: the answer on screen (ADR-0082). */
export type OpeningFit = "whole" | "main" | "end";

/** A graph small enough to be shown whole on any canvas, its start and its ends never cut off. */
export const isSmall = (cy: Core) => cy.nodes().length <= SMALL_GRAPH_NODES;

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
export function openingView(cy: Core): OpeningFit {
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
  // Side routes set in blocks beside each other (lib/mainRows.ts) are drawn to be seen whole, the main names over them.
  if (opensWrapped(cy)) {
    view(cy, all, null, false, true);
    return "whole";
  }
  const seed = cy.nodes(".seed");
  const main = seed.union(cy.elements(".path"));
  if (seed.empty()) {
    view(cy, main.nonempty() ? main : all, null, false);
    return "main";
  }
  const mb = main.boundingBox();
  if (fitOf(mb) >= MIN_READABLE_ZOOM || routeFitsWhole(cy, main)) {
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

/** Whether side routes stand in blocks beside the first (arrange.ts), and the whole is large enough to open on. */
export function opensWrapped(cy: Core): boolean {
  const b = cy.elements().boundingBox();
  const zoom = Math.min((cy.width() - PAD.left - PAD.right) / Math.max(b.w, 1), (cy.height() - PAD.top - PAD.bottom) / Math.max(b.h, 1));
  return ((cy.scratch("_wrapped") as Map<string, number> | undefined)?.size ?? 0) > 0 && zoom >= WRAPPED_ZOOM;
}
/** The least size such a graph opens whole at. */
const WRAPPED_ZOOM = 0.2;

/** Whether `eles` are the main route and it is shown whole though its captions need drawing over it. */
function routeFitsWhole(cy: Core, eles: Eles): boolean {
  const route = cy.elements(".path");
  if (route.empty() || !cy.nodes(".seed").union(route).same(eles as cytoscape.Collection)) return false;
  const b = route.boundingBox();
  const w = Math.max(cy.width() - PAD.left - PAD.right, 100);
  const h = Math.max(cy.height() - PAD.top - PAD.bottom - NAMES_OVER, 100);
  const zoom = Math.min(w / Math.max(b.w, 1), h / Math.max(b.h, 1));
  return zoom >= MIN_ROUTE_ZOOM && zoom < MIN_READABLE_ZOOM;
}

/**
 * Show `eles` as large as fits, but never smaller than readable (unless `overview`). If they
 * do not fit readably, show as much as fits while keeping `focus` (e.g. the selected lead)
 * on screen.
 */
/** Whether all of `eles` can be seen as the drawing stands. */
export function inView(cy: Core, eles: Eles): boolean {
  if (eles.empty()) return false;
  const seen = cy.extent();
  const b = eles.boundingBox({ includeLabels: false });
  return b.x1 >= seen.x1 && b.x2 <= seen.x2 && b.y1 >= seen.y1 && b.y2 <= seen.y2;
}

/** Whether all of the graph is seen large enough to follow its lines, its main names drawn over it. */
export function wholeIsReadable(cy: Core): boolean {
  const b = cy.elements().boundingBox();
  return Math.min((cy.width() - PAD.left - PAD.right) / Math.max(b.w, 1), (cy.height() - PAD.top - PAD.bottom - NAMES_OVER) / Math.max(b.h, 1)) >= JOINED_ZOOM;
}
/** The least size a graph is shown whole at after a trace joined it. */
const JOINED_ZOOM = 0.35;

export function view(cy: Core, eles: Eles, focus: Eles | null, animate: boolean, overview = false) {
  return atTrueSize(cy, () => viewNow(cy, eles, focus, animate, overview));
}
function viewNow(cy: Core, eles: Eles, focus: Eles | null, animate: boolean, whole: boolean) {
  if (eles.empty()) return;
  const overview = whole || routeFitsWhole(cy, eles);
  const w = Math.max(cy.width() - PAD.left - PAD.right, 100);
  const h = Math.max(cy.height() - PAD.top - PAD.bottom, 100);
  const fitOf = (b: { w: number; h: number }) => Math.min(w / Math.max(b.w, 1), h / Math.max(b.h, 1));
  let bb: { x1: number; y1: number; w: number; h: number } = eles.boundingBox();
  // A whole graph whose points and captions fit at a readable size is shown at that size: a line
  // that bows a little past them reaches into the room around the graph (`CURVE_REACH`), and the
  // captions are not all hidden for it.
  if (overview && fitOf(bb) < MIN_READABLE_ZOOM) {
    const points = cy.nodes().boundingBox({ includeLabels: true });
    if (fitOf(points) >= MIN_READABLE_ZOOM) bb = points;
    // The straight main route is the top of its graph: room over it for its own names, which are
    // drawn over a graph this small and have the side routes' lines under them (ADR-0116).
    else if (inRows(cy)) {
      const over = NAMES_OVER / fitOf(bb);
      bb = { x1: bb.x1, w: bb.w, y1: bb.y1 - over, h: bb.h + over };
    }
  }
  const fitZoom = fitOf(bb);
  const zoom = Math.max(overview ? MIN_OVERVIEW_ZOOM : MIN_READABLE_ZOOM, Math.min(maxFitZoom(cy.nodes().length) * bigScreen(cy), fitZoom));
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
