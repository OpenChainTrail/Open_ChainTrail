// The graph's overview in the corner of the board: every point drawn small, the selected
// lead's route in its own colour, and a frame where the view is. A click or a drag on it
// moves the view there. It appears only while part of the graph is out of view and in a corner
// with no point under it, and it is
// display only (lib/minimap.ts): a point's place in it states nothing the graph does not.
//
// The keyboard has the same moves in the graph itself (arrows, F, the Fit and Start buttons),
// so the overview is a pointer's shortcut and is kept out of the tab order and from screen
// readers.

import type { Core, EdgeCollection } from "cytoscape";
import { onThemeChange } from "../lib/theme";
import { type PointerEvent, useEffect, useRef, useState } from "react";
import {
  type Box,
  MINIMAP_HEIGHT,
  MINIMAP_MIN_CANVAS,
  MINIMAP_MIN_NODES,
  MINIMAP_WIDTH,
  type MapFit,
  type OverviewPlace,
  fitMap,
  frameOnMap,
  fromMap,
  overviewPlace,
  panToCentre,
  partlyOutOfView,
  toMap,
  viewExtent,
} from "../lib/minimap";

/** Model units the graph may stick out of the view (a label's edge) with no overview shown. */
const SLACK = 12;

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || "#888";
}

export function Minimap({ cy }: { cy: Core }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const fit = useRef<MapFit | null>(null);
  const [shown, setShown] = useState(false);
  const shownRef = useRef(false);
  const [place, setPlace] = useState<OverviewPlace>("bottom-right");
  const placeRef = useRef<OverviewPlace>("bottom-right");

  useEffect(() => {
    let frame = 0;
    const draw = () => {
      frame = 0;
      if (cy.destroyed()) return;
      const nodes = cy.nodes();
      const w = cy.width();
      const h = cy.height();
      const graph: Box | null = nodes.length >= MINIMAP_MIN_NODES ? nodes.boundingBox({ includeLabels: false }) : null;
      const extent = viewExtent(cy.zoom(), cy.pan(), w, h);
      const roomy = w >= MINIMAP_MIN_CANVAS.w && h >= MINIMAP_MIN_CANVAS.h;
      // Off the points: a corner with none under it, else not drawn at all.
      const at =
        graph !== null && roomy && partlyOutOfView(graph, extent, SLACK)
          ? overviewPlace(
              // What is chosen is never covered, its caption neither.
              nodes.map((n) => n.renderedBoundingBox({ includeLabels: n.selected() || (n.hasClass("path") && n.hasClass("lead")), includeOverlays: false })),
              w,
              h,
              nodes.map((n) => n.renderedBoundingBox({ includeLabels: true, includeOverlays: false })),
            )
          : null;
      const show = at !== null;
      if (show !== shownRef.current) {
        shownRef.current = show;
        setShown(show);
      }
      const el = canvas.current;
      if (!show || !graph || !el) return;
      if (at !== placeRef.current) {
        placeRef.current = at;
        setPlace(at);
      }
      const ratio = window.devicePixelRatio || 1;
      if (el.width !== Math.round(MINIMAP_WIDTH * ratio)) {
        el.width = Math.round(MINIMAP_WIDTH * ratio);
        el.height = Math.round(MINIMAP_HEIGHT * ratio);
      }
      const ctx = el.getContext("2d");
      if (!ctx) return;
      const f = fitMap(graph, MINIMAP_WIDTH, MINIMAP_HEIGHT);
      fit.current = f;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, MINIMAP_WIDTH, MINIMAP_HEIGHT);
      const muted = cssVar("--muted");
      const trail = cssVar("--trail");
      const ink = cssVar("--ink");
      const route = cssVar("--route");
      const select = cssVar("--select");
      // Lines first, faint; the selected lead's route over them in its own.
      const line = (edges: EdgeCollection, colour: string, width: number, alpha: number) => {
        ctx.globalAlpha = alpha;
        ctx.strokeStyle = colour;
        ctx.lineWidth = width;
        ctx.beginPath();
        edges.forEach((e) => {
          const a = toMap(f, e.source().position("x"), e.source().position("y"));
          const b = toMap(f, e.target().position("x"), e.target().position("y"));
          ctx.moveTo(a.x, a.y);
          ctx.lineTo(b.x, b.y);
        });
        ctx.stroke();
      };
      line(cy.edges().not(".path"), muted, 1, 0.35);
      line(cy.edges(".path"), route, 2, 0.9);
      ctx.globalAlpha = 1;
      // Points as small blocks in their own colour, never smaller than can be seen.
      nodes.forEach((n) => {
        const p = toMap(f, n.position("x"), n.position("y"));
        const s = Math.max(3, Math.min(10, n.width() * f.scale));
        ctx.globalAlpha = n.hasClass("dim") ? 0.35 : 1;
        ctx.fillStyle = n.hasClass("seed") ? ink : String(n.style("background-color"));
        ctx.fillRect(p.x - s / 2, p.y - s / 2, s, s);
        if (n.selected() || n.hasClass("lead")) {
          ctx.globalAlpha = 1;
          ctx.strokeStyle = n.selected() ? select : ink;
          ctx.lineWidth = n.selected() ? 2 : 1;
          ctx.strokeRect(p.x - s / 2 - 1, p.y - s / 2 - 1, s + 2, s + 2);
        }
      });
      ctx.globalAlpha = 1;
      // Where the view is.
      const r = frameOnMap(f, extent);
      ctx.fillStyle = trail;
      ctx.globalAlpha = 0.1;
      ctx.fillRect(r.x1, r.y1, r.x2 - r.x1, r.y2 - r.y1);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = trail;
      ctx.lineWidth = 1.5;
      ctx.strokeRect(r.x1, r.y1, r.x2 - r.x1, r.y2 - r.y1);
    };
    const later = () => {
      if (!frame) frame = requestAnimationFrame(draw);
    };
    const events = "viewport position add remove select unselect class resize style";
    cy.on(events, later);
    // The theme can change while the graph is open.
    const offTheme = onThemeChange(later);
    later();
    return () => {
      if (!cy.destroyed()) cy.off(events, later);
      offTheme();
      if (frame) cancelAnimationFrame(frame);
    };
  }, [cy]);

  // A press or a drag on the overview centres the view on that point, at the same zoom.
  const moveTo = (e: PointerEvent<HTMLCanvasElement>) => {
    const f = fit.current;
    if (!f || cy.destroyed()) return;
    const box = e.currentTarget.getBoundingClientRect();
    const at = fromMap(f, e.clientX - box.left, e.clientY - box.top);
    cy.stop(true);
    cy.pan(panToCentre(cy.zoom(), at.x, at.y, cy.width(), cy.height()));
  };
  return (
    <div className={`minimap ${place}`} hidden={!shown} aria-hidden="true" title="Overview of the whole graph: click or drag to move the view">
      <canvas
        ref={canvas}
        width={MINIMAP_WIDTH}
        height={MINIMAP_HEIGHT}
        style={{ width: MINIMAP_WIDTH, height: MINIMAP_HEIGHT }}
        onPointerDown={(e) => {
          e.preventDefault();
          e.currentTarget.setPointerCapture(e.pointerId);
          moveTo(e);
        }}
        onPointerMove={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) moveTo(e);
        }}
        onPointerUp={(e) => e.currentTarget.releasePointerCapture(e.pointerId)}
      />
    </div>
  );
}
