// The trace graph: Cytoscape with a left-to-right dagre layout (time flows to the right).
// Draws the *display* graph (lib/graph.ts buildDisplay), not the raw report graph.
//
// One Cytoscape instance lives for the whole trace. When the drawn graph changes, it is
// updated in place: if only edges or labels change nothing moves; if nodes are added or
// removed, the layout is recomputed and nodes glide to their new places (so the reader can
// follow what moved) instead of the picture being replaced.

import { type KeyboardEvent, type RefObject, useEffect, useRef, useState } from "react";
import { onThemeChange } from "../lib/theme";
import { CAMERA_MAX_ZOOM, type Camera, cameraOf, panFor } from "../lib/camera";
import cytoscape, { type Core, type Position } from "cytoscape";
import { type Display, type Lean, captionsShown, graphStyle, isGroupId } from "../lib/graph";
import { type Positions, overviewStep } from "../lib/graphFit";
import { graphKey } from "../lib/shortcuts";
import { MARK_COLOURS, MARK_WORDS, type MarkColour, type Pins } from "../lib/workspace";
import type { MenuItem, PointAction } from "../lib/pointMenu";
import { Minimap } from "./Minimap";
import { FollowMarks, type PointActions, PointBar, markBoxes } from "./PointBar";
import { supersedeLayouts } from "./layoutWork";
import { fontsAreIn, graphFonts } from "./graph/fonts";
import { MARK_CLASSES, MOVE_MS, draw, drawnFor, measureAgain, moveTo, placeOf, readPalette, reducedMotion, wordEdges } from "./graph/draw";
import { BIG_GRAPH, MAX_PLACED, MAX_REMOVED, combsFit, glide, layOut, layoutOffThread, placeNear } from "./graph/arrange";
import { routeAroundNodes } from "./graph/lines";
import { MIN_OVERVIEW_ZOOM, type OpeningFit, isSmall, openingView, view } from "./graph/view";
import { type Named, type Peek, namedPoints, peekOf } from "./graph/names";

export type { OpeningFit };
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

/** Where every point stood, and how the lines were worded, while one set of points was drawn. */
interface Stood {
  at: Positions;
  words: unknown;
  /** The view then: a step back that brings or takes many points brings it too. None
   * where it was only opened where a larger graph had been left. */
  camera?: { zoom: number; pan: Position };
}
const STOOD_MOST = 20;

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
