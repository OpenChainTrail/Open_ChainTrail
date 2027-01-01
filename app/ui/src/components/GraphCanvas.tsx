// The trace graph: Cytoscape with a left-to-right dagre layout (time flows to the right).
// Draws the *display* graph (lib/graph.ts buildDisplay), not the raw report graph.
//
// One Cytoscape instance lives for the whole trace. When the drawn graph changes, it is
// updated in place: if only edges or labels change nothing moves; if nodes are added or
// removed, the layout is recomputed and nodes glide to their new places (so the reader can
// follow what moved) instead of the picture being replaced.
//
// This file is the canvas on the page; its parts are in graph/: `shared.ts` what they share and
// remember, `events.ts` the pointer and the window, `update.ts` a change of the drawn graph,
// `arrange.ts` where points stand, `lines.ts` how lines bend, `view.ts` and `opening.ts` what is in
// view, `names.ts` and `Captions.tsx` the captions over a small view, `controls.ts` what the board asks for, `keys.ts`.

import { type RefObject, useEffect, useRef, useState } from "react";
import type { Core } from "cytoscape";
import { onThemeChange } from "../lib/theme";
import { glide, inRows } from "./graph/arrange";
import { makeControls } from "./graph/controls";
import { DEBUG, MARK_CLASSES, draw, drawnFor } from "./graph/draw";
import { coarsePointer, createGraph } from "./graph/events";
import { fontsAreIn, graphFonts } from "./graph/fonts";
import { onGraphKey } from "./graph/keys";
import { Captions } from "./graph/Captions";
import type { Named, Peek } from "./graph/names";
import { leftOpening, openUp } from "./graph/opening";
import { type GraphCanvasProps, type GraphControls, type Shared, newShared, pointAt, showPeek } from "./graph/shared";
import { drawDisplay } from "./graph/update";
import { inView, isSmall, opensWrapped, view, wholeIsReadable } from "./graph/view";
import { Minimap } from "./Minimap";
import { FollowMarks, PointBar } from "./PointBar";

export type { OpeningFit } from "./graph/view";
export type { GraphControls, Selection, ViewTarget } from "./graph/shared";

/** The trace graph, drawn once its captions' fonts are in. */
export function GraphCanvas(props: GraphCanvasProps) {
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

/** The graph itself: created once, then told of every change. */
function useGraph(g: Shared, host: RefObject<HTMLDivElement | null>, controls: RefObject<GraphControls | null>, display: GraphCanvasProps["display"]) {
  // Create the graph once.
  useEffect(() => {
    if (!host.current || g.cy) return;
    const cy = createGraph(g, host.current);
    g.cy = cy;
    g.setCyNow(cy);
    if (DEBUG) {
      (window as unknown as { __chaintrailCy?: Core }).__chaintrailCy = cy;
      // The node the first view keeps on screen (the selected lead's), for the browser checks.
      (window as unknown as { __chaintrailFocus?: () => string | null }).__chaintrailFocus = () => g.now.focusId ?? null;
    }
    controls.current = makeControls(g, cy);
  }, [g, host, controls]);

  // Apply the drawn graph. Only a change in the set of nodes re-runs the layout.
  useEffect(() => {
    if (g.cy) drawDisplay(g, g.cy, display);
  }, [g, display]);

  // Follow the theme, and the system's "reduce motion" setting.
  useEffect(() => {
    const motion = window.matchMedia?.("(prefers-reduced-motion: reduce)");
    const restyle = () => g.cy && draw(g.cy, !g.far, drawnFor.get(g.cy) ?? 1);
    motion?.addEventListener("change", restyle);
    // The theme chosen in Settings, or the system's under "As the system" (`lib/theme.ts`).
    const offTheme = onThemeChange(restyle);
    return () => {
      motion?.removeEventListener("change", restyle);
      offTheme();
    };
  }, [g]);

  // Clean up on unmount.
  useEffect(
    () => () => {
      g.cy?.destroy();
      g.cy = null;
      g.nodeSet = "";
      controls.current = null;
    },
    [g, controls],
  );
}

/** An end that took at least this part (a quarter) of the chosen one keeps its full colour. */
const NOTABLE_END = 4;

/** Highlight the selected lead's path and dim everything else; bring it into view. */
function markPath(g: Shared, cy: Core, path: GraphCanvasProps["path"], focusId: string | null, kept: boolean) {
  cy.batch(() => {
    cy.elements().removeClass("path dim");
    if (!path) return;
    // A group of ends that together hold more than the chosen one stays as strong as it is, and so do
    // the lines to it: 59% stood pale beside a bright route of 3.60%. An end that took a good part of
    // what the chosen one did stays as strong too: pale reads as "does not count" (45.78% beside 54.02%).
    const end = focusId === null ? null : cy.getElementById(focusId);
    const carried = end?.nonempty() ? Math.max(0, ...end.connectedEdges().toArray().map((e) => (path.edges.has(e.id()) ? Number(e.data("amount") ?? 0) : 0))) : 0;
    const larger = (n: { data: (k: string) => unknown }) => carried > 0 && (Number(n.data("mass") ?? 0) > carried || Number(n.data("ended") ?? 0) >= carried / NOTABLE_END);
    cy.elements().forEach((el) => {
      const id: string = el.id();
      const on = el.group() === "nodes" ? path.nodes.has(id) : path.edges.has(id);
      const strong = !on && (el.group() === "nodes" ? larger(el) : el.connectedNodes().toArray().some(larger));
      if (!strong) el.addClass(on ? "path" : "dim");
    });
  });
  showPeek(g, cy);
  // The opening view, once the graph is laid out and its main route marked.
  if (g.needOpening) {
    if (g.laidOut) openUp(g, cy);
    g.shownFor = focusId;
    return;
  }
  // Opening where the graph was left: the selected lead's path is not brought into view then
  // (choosing a lead afterwards brings it into view as usual).
  const held = g.holdView;
  if (held && !g.openCamera) g.holdView = false;
  const back = g.viewBack;
  g.viewBack = false;
  // A small graph that was changed, or one whose side routes stand in blocks, with the same lead chosen, is
  // shown whole again: a branch that came or moved is never left out of the picture.
  const changed = (isSmall(cy) || opensWrapped(cy)) && g.shownFor === focusId;
  g.shownFor = focusId;
  // Nor for a click on a point of the route that is lit already: the drawing stays under the pointer.
  // Nor for one on a point whose whole route is in view: there is nothing to bring.
  const tapped = g.tapped;
  g.tapped = false;
  if (path && !held && !back && !kept && !(tapped && inView(cy, cy.elements(".path")))) {
    leftOpening(g);
    const show = (animate: boolean) => {
      const eles = cy.elements(".path");
      const focus = focusId ? cy.getElementById(focusId) : null;
      view(cy, eles.nonempty() && !changed ? eles : cy.elements(), focus, animate, isSmall(cy) || changed);
    };
    show(true);
    g.refit = () => show(false);
  }
}

/** What is lit, in view, chosen and marked on it, in this order after each drawing. */
function useChoice(g: Shared, { display, path, pathKept = false, focusId, viewTarget, selected, marks, several }: GraphCanvasProps) {
  useEffect(() => {
    if (g.cy) markPath(g, g.cy, path, focusId, pathKept);
  }, [g, display, path, focusId, pathKept]);

  // Bring newly opened nodes into view (once per request).
  const shownTarget = useRef<GraphCanvasProps["viewTarget"]>(null);
  useEffect(() => {
    const cy = g.cy;
    if (!cy || !viewTarget || shownTarget.current === viewTarget) return;
    shownTarget.current = viewTarget;
    let eles = cy.collection();
    // A point drawn as part of another (gathered) is where that one is.
    for (const id of viewTarget.ids) eles = eles.union(cy.getElementById(display.nodeOf.get(id) ?? id));
    if (eles.nonempty() && !(viewTarget.ifOut && inView(cy, eles))) {
      leftOpening(g);
      // After a trace joined: the whole way from the start, where that can be read, else what is new.
      if (viewTarget.joined && inRows(cy) && wholeIsReadable(cy)) {
        view(cy, cy.elements(), null, true, true);
        g.refit = () => view(cy, cy.elements(), null, false, true);
      } else view(cy, eles, eles.first(), true);
    }
  }, [g, display, viewTarget]);

  // Reflect the selection.
  useEffect(() => {
    const cy = g.cy;
    if (!cy) return;
    cy.elements().unselect();
    if (selected) cy.getElementById(selected.id).select();
    showPeek(g, cy);
  }, [g, selected, display]);

  // The investigator's marks and pins (ADR-0073), drawn again whenever the graph is.
  useEffect(() => {
    const cy = g.cy;
    if (!cy) return;
    cy.batch(() => {
      cy.nodes().removeClass(`${MARK_CLASSES} pinned`);
      for (const [id, c] of Object.entries(marks ?? {})) cy.getElementById(id).addClass(`mark-${c}`);
      for (const id of g.pinned.keys()) cy.getElementById(id).addClass("pinned");
    });
  }, [g, display, marks]);

  // Several points chosen together (ADR-0146).
  useEffect(() => {
    const cy = g.cy;
    if (!cy) return;
    cy.batch(() => {
      cy.nodes().removeClass("several");
      for (const id of several ?? []) cy.getElementById(id).addClass("several");
    });
  }, [g, display, several]);

  // Last: once the view has been worked out on the new layout, let nodes glide there.
  useEffect(() => {
    const from = g.glideFrom;
    g.glideFrom = null;
    if (g.cy && from) glide(g.cy, from);
  }, [g, display]);
}

/** Touch screens: the graph starts locked so a swipe scrolls the page; "Move graph" unlocks
 * panning, zooming and dragging. */
function useLock(g: Shared, choosing: boolean) {
  const coarse = typeof window !== "undefined" && coarsePointer();
  const [locked, setLocked] = useState(coarse);
  useEffect(() => {
    const cy = g.cy;
    if (!cy) return;
    // While points are being chosen a drag draws a box: it moves neither the view nor a point.
    cy.userPanningEnabled(!locked && !choosing);
    cy.userZoomingEnabled(!locked);
    cy.autoungrabify(locked || choosing);
    cy.boxSelectionEnabled(choosing || !coarse);
  }, [g, locked, choosing, coarse]);
  return { coarse, locked, setLocked };
}

function Canvas(props: GraphCanvasProps) {
  const { display, selected, controls, busy = false, minimap = true, onMenu, point } = props;
  const host = useRef<HTMLDivElement>(null);
  const [arranging, setArranging] = useState(false);
  const [peek, setPeek] = useState<Peek | null>(null);
  const [named, setNamed] = useState<Named[]>([]);
  /** The point whose bar is shown because the pointer is on it (or on its bar or its +). */
  const [pointed, setPointed] = useState<string | null>(null);
  /** The graph, once created (the overview draws it). */
  const [cyNow, setCyNow] = useState<Core | null>(null);
  const [g] = useState(() => newShared(props, { setPeek, setNamed, setPointed, setArranging, setCyNow }));
  g.now = props;
  useGraph(g, host, controls, display);
  const { coarse, locked, setLocked } = useLock(g, props.choosing === true);
  useChoice(g, props);
  const [said, setSaid] = useState("");

  // The bar's point: the one under the pointer, else the one chosen.
  const drawnNode = (id: string | null) => (id !== null && display.elements.some((e) => e.group === "nodes" && e.data.id === id) ? id : null);
  const barId = drawnNode(pointed) ?? drawnNode(selected?.type === "node" ? selected.id : null);
  const out = point?.forward === false ? -1 : 1;
  return (
    <>
      <div
        ref={host}
        className={`canvas${locked ? " locked" : ""}${props.choosing ? " choosing" : ""}`}
        role="application"
        tabIndex={0}
        aria-roledescription="trace graph"
        aria-label="Trace graph. Arrow keys move between addresses: right follows the funds onward, left goes back towards the start, up and down move within a column. Escape clears the selection. Space takes the selected point among several to hide, mark or gather together. F brings the selection into view, or the whole graph when nothing is selected. R lays the graph out again. Tab goes to what can be done with the selected point. The menu key or Shift+F10 opens its whole menu."
        onKeyDown={(e) => onGraphKey(g, controls.current, e, setSaid)}
      />
      {point && cyNow && barId !== null && (
        <PointBar cy={cyNow} id={barId} out={out} actions={point.actions(barId)} onAct={point.onAct} onMenu={(id, at, on) => onMenu?.(id, at, on)} onPoint={(id) => pointAt(g, id, id !== null)} />
      )}
      {point && cyNow && <FollowMarks cy={cyNow} ids={point.followable} busy={point.busy} out={out} actions={point.actions} onAct={point.onAct} onPoint={(id) => pointAt(g, id)} />}
      <div className="sr-only" aria-live="polite">
        {said}
      </div>
      <Captions named={named} peek={peek} />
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
