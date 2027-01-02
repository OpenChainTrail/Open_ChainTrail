// What the parts of the graph canvas share: what the page last told it, the drawn graph, and what
// is remembered between two drawings. One object for the whole life of a canvas, changed in place.

import type { RefObject } from "react";
import type { Core, Position } from "cytoscape";
import type { Camera } from "../../lib/camera";
import { type Display, captionsShown } from "../../lib/graph";
import { type Box, type Positions, overviewStep } from "../../lib/graphFit";
import type { MenuItem, PointAction } from "../../lib/pointMenu";
import type { MarkColour, Pins } from "../../lib/workspace";
import { type PointActions, markBoxes } from "../PointBar";
import { draw, drawnFor } from "./draw";
import { type Named, type Peek, namedPoints, peekOf } from "./names";
import type { OpeningFit } from "./view";

export type Selection = { type: "node" | "edge"; id: string } | null;

/** How much one press of + or − zooms. */
export const ZOOM_STEP = 1.3;

export interface GraphControls {
  fit: () => void;
  /** Closer (above 1) or further away, about the middle of the view. */
  zoom: (by: number) => void;
  relayout: () => void;
  png: () => string;
  /** A snip (ADR-0075): the part of the graph in the window as it is drawn now (the route lit,
   * the selection), without the investigator's marks or a hover; and the points in it. */
  snap: () => { png: string; points: string[] } | null;
  focus: (id: string) => boolean;
  /** Moves the picture by as little as brings this point into it; not at all where it is in it. */
  reveal: (id: string) => void;
  /** A point kept where it stands while points are opened or hidden (dragged, or "Pin it here"); "Lay out again" frees it. */
  pinned: (id: string) => boolean;
  pin: (id: string, on: boolean) => void;
  /** Where a drawn point is in the window, to open its menu there. */
  placeOf: (id: string) => { x: number; y: number } | null;
  /** Where on the canvas a box of this size stands over nothing drawn; null: nowhere; undefined: the
   * graph is not drawn yet, or still moves. */
  emptyPlace: (size: { w: number; h: number }) => { x: number; y: number } | null | undefined;
  /** Whether a box on the canvas is over nothing drawn. */
  isClear: (box: Box) => boolean;
  /** Calls back once the view or a point has moved and come to rest; returns how to stop that. */
  onSettled: (f: () => void) => () => void;
}

/** Points to bring into view; `ifOut`: only where they are not in view as the drawing stands. */
export interface ViewTarget {
  ids: readonly string[];
  ifOut?: boolean;
  /** A trace has just joined the graph with them. */
  joined?: boolean;
}

/** What the page gives the graph and is told by it. */
export interface GraphCanvasProps {
  display: Display;
  /** Displayed ids on the selected lead's path. */
  path: { nodes: Set<string>; edges: Set<string> } | null;
  /** It was lit before and only stays lit, a point on it chosen: nothing is brought into view. */
  pathKept?: boolean;
  /** Displayed node to keep in view (the selected lead). */
  focusId: string | null;
  /** Displayed nodes to bring into view once (e.g. the members of an opened group). */
  viewTarget: ViewTarget | null;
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
  /** Several points chosen together (ADR-0146), by drawn point. */
  several?: readonly string[];
  /** A drag draws a box round points and a press adds one, without Shift too. */
  choosing?: boolean;
  /** Points boxed (`add`), or one pressed with Shift or while choosing. */
  onSeveral?: (ids: string[], add: boolean) => void;
  /** None of them any more. */
  onSeveralDone?: () => void;
  /** The investigator's marks, by drawn point. */
  marks?: Readonly<Record<string, MarkColour>>;
  /** Points kept where the person put them, by drawn point (ADR-0073). Read once. */
  pins?: Pins | null;
  /** Told the kept points whenever one is pinned, moved or let go. */
  onPins?: (pins: Pins) => void;
}

/** Where every point stood, and how the lines were worded, while one set of points was drawn. */
export interface Stood {
  at: Positions;
  words: unknown;
  /** Its side routes in blocks of their own then (`Rows.wrapped`): their lines go round the others. */
  wrapped?: unknown;
  /** The view then: a step back that brings or takes many points brings it too. None
   * where it was only opened where a larger graph had been left. */
  camera?: { zoom: number; pan: Position };
}
export const STOOD_MOST = 20;

/** What the parts have the page show (React's own setters). */
export interface Shown {
  setPeek: (p: Peek | null) => void;
  setNamed: (n: Named[]) => void;
  setPointed: (id: string | null) => void;
  setArranging: (on: boolean) => void;
  setCyNow: (cy: Core) => void;
}

export interface Shared extends Shown {
  /** The graph, from its creation until the canvas is closed. */
  cy: Core | null;
  /** What the page gave last. */
  now: GraphCanvasProps;
  /** The points drawn, as one word: the layout is made again only when it changes. */
  nodeSet: string;
  /** Positions to glide from after a layout (set by the update, used by the last effect). */
  glideFrom: Map<string, Position> | null;
  /** How the graph stood each time another set of points was drawn, the latest last: a step undone
   * ("Show everything" after "Show only its routes") finds every point where it was. */
  stood: Map<string, Stood>;
  /** The view has just been put back with it: the main route is not brought into view over it. */
  viewBack: boolean;
  /** The lead the view was last worked out for (`markPath`). */
  shownFor: string | null | undefined;
  /** The view is still the one the page was left with, put back on opening. */
  asLeft: boolean;
  /** Positions of nodes the investigator dragged or pinned (the kept ones first). */
  pinned: Map<string, Position>;
  /** The kept camera, until the graph is first drawn and it is applied. */
  openCamera: Camera | null;
  /** The kept camera is the opening view: the views the opening would work out are skipped. */
  holdView: boolean;
  /** A point or line was just clicked on the drawing (not chosen in a list or by a key). */
  tapped: boolean;
  /** Captions are not drawn at this zoom (ADR-0089): the stylesheet without them is in force. */
  far: boolean;
  /** The point or amount under the pointer, whose caption is shown over the graph while captions
   * are not drawn (else the selection's). */
  hovered: string | null;
  peekFrame: number;
  pointTimer: ReturnType<typeof setTimeout> | undefined;
  /** The opening view is still to be worked out (once the graph is laid out and its main route marked). */
  needOpening: boolean;
  /** The graph's first layout is done (a large graph's comes from a worker, later). */
  laidOut: boolean;
  /** The view on screen is the opening view: it is worked out again if the canvas changes size. */
  atOpening: boolean;
  /** Works out again the last view this page made itself of the whole graph or a route, when the
   * canvas changes size (the legend opened under it); null once the person has moved the view. */
  refit: ((cy: Core) => void) | null;
}

export function newShared(now: GraphCanvasProps, shown: Shown): Shared {
  return {
    ...shown,
    cy: null,
    now,
    nodeSet: "",
    glideFrom: null,
    stood: new Map(),
    viewBack: false,
    shownFor: undefined,
    asLeft: false,
    pinned: new Map(Object.entries(now.pins ?? {}).map(([id, p]) => [id, { ...p }])),
    openCamera: now.camera ?? null,
    tapped: false,
    holdView: (now.camera ?? null) !== null,
    far: false,
    hovered: null,
    peekFrame: 0,
    pointTimer: undefined,
    needOpening: false,
    laidOut: false,
    atOpening: false,
    refit: null,
  };
}

/** Tell the board the kept points (rounded: they are kept in the view state). */
export function tellPins(g: Shared) {
  g.now.onPins?.(Object.fromEntries([...g.pinned].map(([id, p]) => [id, { x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 }])));
}

/** Shown after a moment on a point, and kept long enough to reach the bar from it. */
export function pointAt(g: Shared, id: string | null, now = false) {
  clearTimeout(g.pointTimer);
  g.pointTimer = setTimeout(() => g.setPointed(id), now ? 0 : id ? 140 : 350);
}

/** Show the caption of what is under the pointer, else of the selection (next frame). */
export function showPeek(g: Shared, cy: Core) {
  cancelAnimationFrame(g.peekFrame);
  g.peekFrame = requestAnimationFrame(() => {
    if (g.cy !== cy) return;
    if (!g.far) {
      g.setNamed([]);
      g.setPeek(null);
      return;
    }
    const drawn = namedPoints(cy, g.now.point ? markBoxes(cy, g.now.point.followable, g.now.point.busy, g.now.point.forward ? 1 : -1) : []);
    g.setNamed(drawn);
    // What is chosen has its caption among those drawn, if it had room: not twice.
    const chosen = g.now.selected?.id ?? null;
    g.setPeek(peekOf(cy, g.hovered ?? (drawn.some((n) => n.id === chosen) ? null : chosen)));
  });
}

/** Captions drawn or not, and the least size of points and lines, by the zoom; the stylesheet
 * changes only when one of them does. */
export function fitCaptions(g: Shared, cy: Core) {
  const off = !captionsShown(cy.zoom());
  const step = overviewStep(cy.zoom(), !off);
  const changed = off !== g.far;
  if (!changed && step === drawnFor.get(cy)) return;
  g.far = off;
  draw(cy, !off, step);
  if (changed) g.now.onCaptions?.(!off);
}

/** Run `f` with every caption drawn (a picture of the graph has them, whatever the zoom). */
export function withCaptions<T>(g: Shared, cy: Core, f: () => T): T {
  if (!g.far) return f();
  const step = drawnFor.get(cy) ?? 1;
  draw(cy, true, 1);
  try {
    return f();
  } finally {
    draw(cy, false, step);
  }
}

/** The point a view keeps in sight: where the selected lead ends, else the start. */
export function leadOrStart(g: Shared, cy: Core) {
  return g.now.focusId ? cy.getElementById(g.now.focusId) : cy.nodes(".seed");
}
