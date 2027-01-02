// What the board can have the graph do: fit it, lay it out again, take a picture of it, show or
// keep a point.

import type { Core } from "cytoscape";
import { type Box, PAD, clearOf, emptyPlace } from "../../lib/graphFit";
import { MARK_COLOURS } from "../../lib/workspace";
import { supersedeLayouts } from "../layoutWork";
import { forWorker, glide, layOut, layoutOffThread } from "./arrange";
import { MARK_CLASSES, MOVE_MS, moveTo, placeOf, readPalette, reducedMotion } from "./draw";
import { routeAroundNodes } from "./lines";
import { linesSeen } from "./names";
import { leftOpening } from "./opening";
import { type GraphControls, type Shared, leadOrStart, tellPins, withCaptions } from "./shared";
import { isSmall, opensWrapped, view } from "./view";

/** After the last move of the view or a point, when it is taken to be at rest. */
const SETTLED_MS = 300;

/** How far a span moves to stand in a picture `size` wide, off its edge by the margins; nothing
 * where all of it is in the picture already. Its start comes first where it is the longer one. */
export function intoView(start: number, end: number, size: number, before: number, after: number): number {
  if (start >= 0 && end <= size) return 0;
  return start < 0 ? before - start : Math.max(size - after - end, before - start);
}

export function makeControls(g: Shared, cy: Core): GraphControls {
  return {
    // The whole graph, however small: labels too small to read are left out.
    fit: () => {
      leftOpening(g);
      view(cy, cy.elements(), null, true, true);
      g.refit = () => view(cy, cy.elements(), null, false, true);
    },
    zoom: (by) => {
      leftOpening(g);
      cy.zoom({ level: Math.min(cy.maxZoom(), Math.max(cy.minZoom(), cy.zoom() * by)), renderedPosition: { x: cy.width() / 2, y: cy.height() / 2 } });
    },
    relayout: () => relayoutGraph(g, cy),
    png: () => pngOf(g, cy),
    snap: () => snapOf(g, cy),
    focus: (id: string) => {
      const el = cy.getElementById(id);
      if (el.empty()) return false;
      leftOpening(g);
      view(cy, el, el, true);
      return true;
    },
    reveal: (id: string) => {
      const el = cy.getElementById(id);
      if (el.empty()) return;
      const box = el.renderedBoundingBox();
      const by = { x: intoView(box.x1, box.x2, cy.width(), PAD.left, PAD.right), y: intoView(box.y1, box.y2, cy.height(), PAD.top, PAD.bottom) };
      if (by.x === 0 && by.y === 0) return;
      leftOpening(g);
      cy.stop(true);
      if (reducedMotion()) cy.panBy(by);
      else cy.animate({ panBy: by }, { duration: MOVE_MS });
    },
    pinned: (id: string) => g.pinned.has(id),
    pin: (id: string, on: boolean) => {
      const el = cy.getElementById(id);
      if (el.empty()) return;
      if (on) {
        g.pinned.set(id, { ...el.position() });
        el.addClass("pinned");
      } else {
        g.pinned.delete(id);
        el.removeClass("pinned");
      }
      tellPins(g);
    },
    placeOf: (id: string) => placeOf(cy, id),
    emptyPlace: (size) => (cy.elements().empty() || g.needOpening || cy.animated() || cy.elements().is(":animated") ? undefined : emptyPlace(size, { width: cy.width(), height: cy.height() }, drawnOn(cy), linesSeen(cy, cy.width(), cy.height()))),
    isClear: (box) => clearOf(box, drawnOn(cy), linesSeen(cy, cy.width(), cy.height())),
    onSettled: (f) => {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const on = () => {
        clearTimeout(timer);
        timer = setTimeout(f, SETTLED_MS);
      };
      cy.on("viewport position", on);
      return () => {
        clearTimeout(timer);
        cy.off("viewport position", on);
      };
    },
  };
}

/** What is drawn on the canvas: the points and amounts, the captions over them and the overview. */
function drawnOn(cy: Core): Box[] {
  const at = cy.container()!.getBoundingClientRect();
  const over = [...(cy.container()!.parentElement?.querySelectorAll(".graph-name, .minimap:not([hidden])") ?? [])].map((e) => {
    const r = e.getBoundingClientRect();
    return { x1: r.left - at.left, x2: r.right - at.left, y1: r.top - at.top, y2: r.bottom - at.top };
  });
  const drawn = cy.nodes(":visible").map((n) => n.renderedBoundingBox({ includeLabels: true, includeOverlays: false }));
  const amounts = cy.edges(":visible").toArray().flatMap((e) => (Number(e.style("text-opacity")) > 0 && e.data("label") ? [e.renderedBoundingBox({ includeNodes: false, includeEdges: false, includeLabels: true, includeOverlays: false })] : []));
  return [...over, ...drawn, ...amounts];
}

/** Lays the whole graph out again, kept points let go. */
function relayoutGraph(g: Shared, cy: Core) {
  g.pinned.clear();
  g.stood.clear();
  cy.nodes().removeClass("pinned");
  tellPins(g);
  cy.nodes().stop(true, true);
  const before = new Map(cy.nodes().map((n) => [n.id(), { ...n.position() }]));
  const finish = () => {
    routeAroundNodes(cy);
    leftOpening(g);
    const path = cy.elements(".path");
    const whole = isSmall(cy) || opensWrapped(cy);
    view(cy, path.nonempty() && !whole ? path : cy.elements(), leadOrStart(g, cy), true, whole);
    glide(cy, before);
  };
  if (forWorker(cy)) {
    g.setArranging(true);
    void layoutOffThread(cy).then((pos) => {
      if (!pos || g.cy !== cy) return;
      moveTo(cy, pos);
      finish();
      g.setArranging(false);
    });
    return;
  }
  // Drawn here and now: a worker's answer still on its way is out of date.
  supersedeLayouts();
  g.setArranging(false);
  layOut(cy);
  finish();
}

/** The whole graph as a picture. Sharp but within the browser's canvas size limit (a too-large
 * canvas silently yields an empty image). It is an exhibit: nothing is dimmed or selected in it,
 * whatever is on screen. */
function pngOf(g: Shared, cy: Core): string {
  if (cy.elements().empty()) return "";
  const bb = cy.elements().boundingBox();
  const scale = Math.min(2, 16000 / Math.max(bb.w, bb.h, 1), Math.sqrt(120e6 / Math.max(bb.w * bb.h, 1)));
  const dim = cy.elements(".dim");
  const lit = cy.elements(".path");
  const hover = cy.elements(".hover");
  const several = cy.nodes(".several");
  const sel = cy.elements(":selected");
  // Nor marked: the marks are the investigator's working notes (ADR-0073).
  const marked = cy.nodes().filter((n) => MARK_COLOURS.some((c) => n.hasClass(`mark-${c}`)));
  const markOf = new Map(marked.map((n) => [n.id(), MARK_COLOURS.find((c) => n.hasClass(`mark-${c}`))!]));
  cy.batch(() => {
    dim.removeClass("dim");
    lit.removeClass("path");
    hover.removeClass("hover");
    several.removeClass("several");
    marked.removeClass(MARK_CLASSES);
    sel.unselect();
  });
  try {
    return withCaptions(g, cy, () => cy.png({ full: true, scale, bg: readPalette().surface }));
  } finally {
    cy.batch(() => {
      dim.addClass("dim");
      several.addClass("several");
      lit.addClass("path");
      marked.forEach((n) => {
        n.addClass(`mark-${markOf.get(n.id())}`);
      });
      sel.select();
    });
  }
}

/** The part of the graph on screen, as it is drawn now, without marks or a hover. */
function snapOf(g: Shared, cy: Core): { png: string; points: string[] } | null {
  if (cy.elements().empty()) return null;
  const hover = cy.elements(".hover");
  const several = cy.nodes(".several");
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
    several.removeClass("several");
    marked.removeClass(MARK_CLASSES);
  });
  try {
    return { png: withCaptions(g, cy, () => cy.png({ full: false, scale: 2, bg: readPalette().surface })), points };
  } finally {
    cy.batch(() => {
      hover.addClass("hover");
      several.addClass("several");
      marked.forEach((n) => {
        n.addClass(`mark-${markOf.get(n.id())}`);
      });
    });
  }
}
