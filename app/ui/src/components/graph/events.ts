// What the pointer, the finger and the window do to the graph: choosing a point, its menu, its bar
// and caption, dragging it, moving the view, and the canvas changing size.

import cytoscape, { type Core, type Position } from "cytoscape";
import { CAMERA_MAX_ZOOM, cameraOf } from "../../lib/camera";
import { graphStyle } from "../../lib/graph";
import { drawnFor, placeOf, readPalette, reducedMotion } from "./draw";
import { routeAroundNodes } from "./lines";
import { leftOpening, openUp } from "./opening";
import { type Shared, fitCaptions, pointAt, showPeek, tellPins } from "./shared";
import { MIN_OVERVIEW_ZOOM } from "./view";

/** A graph with nothing in it yet, and everything that is listened for on it. */
export function createGraph(g: Shared, host: HTMLElement): Core {
  g.far = false;
  const cy = cytoscape({
    container: host,
    elements: [],
    style: graphStyle(readPalette(), reducedMotion()),
    minZoom: MIN_OVERVIEW_ZOOM,
    maxZoom: CAMERA_MAX_ZOOM,
    // Shift and a drag draw a box (ADR-0146); on a touch screen only while points are being chosen.
    boxSelectionEnabled: !coarsePointer(),
  });
  drawnFor.set(cy, 1);
  onTap(g, cy, host);
  onBox(g, cy);
  onHover(g, cy, host);
  onView(g, cy, host);
  onDrag(g, cy, host);
  onResize(g, cy, host);
  return cy;
}

/** The device is pointed at with a finger. */
export const coarsePointer = () => window.matchMedia?.("(pointer: coarse)").matches ?? false;

/** Shift, Ctrl or ⌘ was held, or points are being chosen: a press takes one more. */
const takesSeveral = (g: Shared, e: cytoscape.EventObject) => {
  const o = e.originalEvent as MouseEvent | undefined;
  return Boolean(g.now.onSeveral) && (g.now.choosing || Boolean(o?.shiftKey || o?.ctrlKey || o?.metaKey));
};

/** A box drawn round points: they are chosen together. */
function onBox(g: Shared, cy: Core) {
  const boxed = new Set<string>();
  cy.on("box", "node", (e) => {
    if (boxed.size === 0)
      setTimeout(() => {
        const ids = [...boxed];
        boxed.clear();
        if (g.cy !== cy) return;
        // Cytoscape selects what it boxed: the one point chosen stays the one chosen.
        cy.elements().unselect();
        if (g.now.selected) cy.getElementById(g.now.selected.id).select();
        g.now.onSeveral?.(ids, true);
      }, 0);
    const n = e.target as cytoscape.NodeSingular;
    boxed.add(n.id());
    if (n.hasClass("payer") || n.hasClass("seed")) boxed.delete(n.id());
  });
}

/** Choosing a point or a line, and a point's menu (a right-click, or a long press). */
function onTap(g: Shared, cy: Core, host: HTMLElement) {
  // A long press on a touch screen opens the same menu (ADR-0073); the lift that ends it is
  // not a tap (it would choose the point and move the view away).
  let held = false;
  // Chosen by a click on the drawing: it stays where it is if what is chosen is in view.
  const choose = (what: { type: "node" | "edge"; id: string }) => {
    g.tapped = true;
    setTimeout(() => {
      g.tapped = false;
    }, 1000);
    g.now.onSelect(what);
  };
  cy.on("tapstart", () => {
    held = false;
  });
  cy.on("taphold", "node", (e) => {
    const o = e.originalEvent as Event | undefined;
    if (!g.now.onMenu || typeof TouchEvent === "undefined" || !(o instanceof TouchEvent)) return;
    held = true;
    // Cytoscape would select the point as the finger lifts: it may not, until that is over.
    const n = e.target as cytoscape.NodeSingular;
    n.unselectify();
    cy.one("tapend", () => setTimeout(() => n.selectify(), 0));
    const id = n.id();
    const t = o.touches[0] ?? o.changedTouches[0];
    const at = t ? { x: t.clientX, y: t.clientY } : placeOf(cy, id);
    if (at) g.now.onMenu(id, at);
  });
  cy.on("tap", "node", (e) => {
    if (held) {
      held = false;
      return;
    }
    if (takesSeveral(g, e)) {
      const n = e.target as cytoscape.NodeSingular;
      // Cytoscape selects a point as it is pressed.
      setTimeout(() => {
        if (g.now.selected?.id !== n.id()) n.unselect();
      }, 0);
      if (!n.hasClass("payer") && !n.hasClass("seed")) g.now.onSeveral?.([n.id()], false);
      return;
    }
    choose({ type: "node", id: e.target.id() });
  });
  cy.on("tap", "edge", (e) => choose({ type: "edge", id: e.target.id() }));
  cy.on("tap", (e) => {
    if (e.target !== cy || takesSeveral(g, e)) return;
    g.now.onSeveralDone?.();
    g.now.onSelect(null);
  });
  // A right-click (or a long press) on a point opens its menu there (ADR-0073). It does not
  // choose the point: choosing a lead moves the view to its route, which would move the point
  // away from under its menu.
  cy.on("cxttap", "node", (e) => {
    if (!g.now.onMenu) return;
    const id = e.target.id();
    const o = e.originalEvent as MouseEvent | undefined;
    const at = o && typeof o.clientX === "number" ? { x: o.clientX, y: o.clientY } : placeOf(cy, id);
    if (at) g.now.onMenu(id, at);
  });
  const noMenu = (e: Event) => {
    if (g.now.onMenu) e.preventDefault();
  };
  host.addEventListener("contextmenu", noMenu);
}

/** The bar and the caption of what is under the pointer. */
function onHover(g: Shared, cy: Core, host: HTMLElement) {
  // Cytoscape says nothing when the pointer leaves the canvas from over a point.
  host.addEventListener("mouseleave", () => {
    g.hovered = null;
    showPeek(g, cy);
  });
  cy.on("mouseover", "edge", (e) => e.target.addClass("hover"));
  cy.on("mouseout", "edge", (e) => e.target.removeClass("hover"));
  // While captions are not drawn, the one under the pointer is shown over the graph (ADR-0089).
  cy.on("mouseover", "node, edge", (e) => {
    g.hovered = e.target.id();
    showPeek(g, cy);
  });
  cy.on("mouseover", "node", (e) => pointAt(g, e.target.id()));
  cy.on("mouseout", "node", () => pointAt(g, null));
  cy.on("grab", "node", () => clearTimeout(g.pointTimer));
  cy.on("drag", "node", () => pointAt(g, null, true));
  cy.on("mouseout", "node, edge", (e) => {
    if (g.hovered === e.target.id()) g.hovered = null;
    showPeek(g, cy);
  });
  cy.on("position", "node", () => {
    if (g.far) showPeek(g, cy);
  });
}

/** The view moved: captions by its zoom, and the board told once it has settled. */
function onView(g: Shared, cy: Core, host: HTMLElement) {
  // Where the graph is looked at, once a move (a drag, the wheel, a fit) has settled.
  let settle: ReturnType<typeof setTimeout> | undefined;
  cy.on("viewport", () => {
    fitCaptions(g, cy);
    showPeek(g, cy);
    clearTimeout(settle);
    settle = setTimeout(() => {
      if (g.cy !== cy || cy.width() === 0 || cy.height() === 0 || cy.nodes().empty()) return;
      g.now.onCamera?.(cameraOf(cy.zoom(), cy.pan(), cy.width(), cy.height()));
    }, 250);
  });
  cy.on("destroy", () => {
    clearTimeout(settle);
    cancelAnimationFrame(g.peekFrame);
    clearTimeout(g.pointTimer);
  });
  // The investigator moving the view themselves (wheel, drag): it is no longer the opening view.
  const moved = () => leftOpening(g);
  host.addEventListener("wheel", moved, { passive: true });
  cy.on("dragpan", moved);
}

/** Dragging a point: it stays where it is put, or goes back when it was dropped on a finding. */
function onDrag(g: Shared, cy: Core, host: HTMLElement) {
  // Where a dragged node was picked up, and where the pointer is in the window.
  const grabbedAt = new Map<string, Position>();
  const pointer = (e: cytoscape.EventObject): { x: number; y: number } | null => {
    const o = e.originalEvent as (MouseEvent & TouchEvent) | undefined;
    const t = o?.changedTouches?.[0] ?? o?.touches?.[0];
    if (t) return { x: t.clientX, y: t.clientY };
    if (o && typeof o.clientX === "number") return { x: o.clientX, y: o.clientY };
    const r = e.renderedPosition;
    const box = host.getBoundingClientRect();
    return r && box ? { x: box.left + r.x, y: box.top + r.y } : null;
  };
  cy.on("grab", "node", (e) => {
    grabbedAt.set(e.target.id(), { ...e.target.position() });
  });
  cy.on("drag", "node", (e) => {
    g.now.onDragNode?.(e.target.id(), "move", pointer(e));
  });
  // A node the investigator moved stays where it was put (until "Reset layout"), unless it
  // was dropped on a finding: it then goes back.
  cy.on("dragfree", "node", (e) => {
    const id = e.target.id();
    const from = grabbedAt.get(id);
    grabbedAt.delete(id);
    if (g.now.onDragNode?.(id, "end", pointer(e)) && from) {
      e.target.position(from);
      return;
    }
    g.pinned.set(id, { ...e.target.position() });
    e.target.addClass("pinned");
    tellPins(g);
    routeAroundNodes(cy);
  });
}

function onResize(g: Shared, cy: Core, host: HTMLElement) {
  // The canvas changes size with the strips around it (notice, tools), not only the window.
  let reopen: ReturnType<typeof setTimeout> | undefined;
  const again = () => {
    if (g.cy !== cy || cy.width() === 0 || cy.height() === 0) return;
    // Points still gliding to their places: worked out from where they are now, the view would
    // miss where they stop (the start was lost when small branches were ungrouped).
    if (cy.nodes(":animated").nonempty()) reopen = setTimeout(again, 60);
    else if (g.atOpening) openUp(g, cy);
    else g.refit?.(cy);
  };
  const ro = new ResizeObserver(() => {
    cy.resize();
    // Still at the opening view (nothing moved it): worked out again for the new size, so
    // nothing is cut by a strip that came or went around the canvas.
    clearTimeout(reopen);
    reopen = setTimeout(again, 120);
  });
  ro.observe(host);
  cy.on("destroy", () => {
    ro.disconnect();
    clearTimeout(reopen);
  });
}
