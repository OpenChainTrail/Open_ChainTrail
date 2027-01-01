// The stylesheet the graph is drawn with, and the small steps the other parts share.

import type cytoscape from "cytoscape";
import type { Core } from "cytoscape";
import { type Lean, type Palette, captionsShown, graphStyle, leanEdge } from "../../lib/graph";
import { type Positions, REFERENCE_CANVAS, overviewStep } from "../../lib/graphFit";
import { type NodeStyleKey, NODE_STYLES } from "../../lib/meaning";
import { MARK_COLOURS, type MarkColour } from "../../lib/workspace";

export const MOVE_MS = 350;

/** `?debug=1`: the graph is exposed for tests and layout decisions are logged. */
export const DEBUG = typeof window !== "undefined" && new URLSearchParams(window.location.search).has("debug");

export const MARK_CLASSES = MARK_COLOURS.map((c) => `mark-${c}`).join(" ");

/** Where a drawn point is in the window (its centre), or null where it is not drawn. */
export function placeOf(cy: Core, id: string): { x: number; y: number } | null {
  const el = cy.getElementById(id);
  if (el.empty() || !el.isNode()) return null;
  const box = cy.container()?.getBoundingClientRect();
  const p = el.renderedPosition();
  return box ? { x: box.left + p.x, y: box.top + p.y } : null;
}

export const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

export function readPalette(): Palette {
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

/** How much larger the graph alone on the whole screen may be drawn, names included: a screen across the
 * room is read from further away. 1 on the page. */
export function bigScreen(cy: Core): number {
  const host = cy.container();
  if (!host?.closest(".board.full")) return 1;
  return Math.min(2.5, Math.max(1, Math.min(cy.width() / REFERENCE_CANVAS.width, cy.height() / REFERENCE_CANVAS.height)));
}

/** The zoom a graph's points and lines are drawn for now (`overviewStep`), 1 at their own size. */
export const drawnFor = new WeakMap<Core, number>();

export function draw(cy: Core, captions: boolean, zoom: number) {
  drawnFor.set(cy, zoom);
  cy.style(graphStyle(readPalette(), reducedMotion(), captions, zoom));
}

/** Works something out from the graph with every point and line at its own size: where things go and
 * what fits never depends on how large a small view draws them. */
export function atTrueSize<T>(cy: Core, f: () => T): T {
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

/** The lines' words at a leanness, the main route's with their days (`dated`; lib/graph.ts), kept for lines drawn later. */
export function wordEdges(cy: Core, lean: Lean, amounts: ReadonlySet<string> = new Set(), dated = false) {
  cy.scratch("_lean", { lean, amounts, dated });
  cy.batch(() => {
    cy.edges().forEach((e) => {
      const d = leanEdge(e.data(), amounts.has(e.id()) ? 1 : lean, dated);
      if (d) e.data(d);
    });
  });
}

export function moveTo(cy: Core, at: Positions) {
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
export function measureAgain(cy: Core, points: cytoscape.NodeCollection) {
  if (points.empty()) return;
  const r = (cy as unknown as { renderer: () => { recalculateRenderedStyle?: (els: cytoscape.NodeCollection, cached: boolean) => void } }).renderer();
  r.recalculateRenderedStyle?.(points, false);
  (points as unknown as { dirtyBoundingBoxCache?: () => void }).dirtyBoundingBoxCache?.();
}
