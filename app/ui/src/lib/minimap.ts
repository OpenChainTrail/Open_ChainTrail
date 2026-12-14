// The graph's overview in a corner of the board (the minimap): the whole graph drawn small,
// with a frame where the view is. Display only: it draws where the graph's points are and
// moves the view, and states nothing the graph does not. These are its sums, apart from
// Cytoscape and the canvas, so they can be tested.

export interface Box {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** How the graph's model space maps onto the overview: a uniform scale and an offset, the
 * graph centred in the overview with `pad` pixels around it. */
export interface MapFit {
  scale: number;
  dx: number;
  dy: number;
}

/** The overview's size in CSS pixels (the styles hold the same). */
export const MINIMAP_WIDTH = 184;
export const MINIMAP_HEIGHT = 124;
export const MINIMAP_PAD = 8;
/** The view's frame never draws smaller than this, so it can always be seen and grabbed. */
export const MIN_FRAME = 6;
/** Below this many points there is nothing to find one's way through: no overview. */
export const MINIMAP_MIN_NODES = 4;

/** Scale and offset that fit `graph` in a `w` × `h` overview. A graph of no width or height
 * (one point, one column) is centred at the scale its other side allows. */
export function fitMap(graph: Box, w: number, h: number, pad = MINIMAP_PAD): MapFit {
  const gw = Math.max(graph.x2 - graph.x1, 1);
  const gh = Math.max(graph.y2 - graph.y1, 1);
  const scale = Math.min((w - 2 * pad) / gw, (h - 2 * pad) / gh);
  // The graph's middle at the overview's middle.
  return {
    scale,
    dx: w / 2 - ((graph.x1 + graph.x2) / 2) * scale,
    dy: h / 2 - ((graph.y1 + graph.y2) / 2) * scale,
  };
}

/** A point of the graph's model space on the overview. */
export function toMap(fit: MapFit, x: number, y: number): { x: number; y: number } {
  return { x: x * fit.scale + fit.dx, y: y * fit.scale + fit.dy };
}

/** A point of the overview in the graph's model space. */
export function fromMap(fit: MapFit, x: number, y: number): { x: number; y: number } {
  return { x: (x - fit.dx) / fit.scale, y: (y - fit.dy) / fit.scale };
}

/** The part of the graph's model space the view shows, from Cytoscape's zoom and pan and the
 * view's size in pixels. */
export function viewExtent(zoom: number, pan: { x: number; y: number }, width: number, height: number): Box {
  return { x1: -pan.x / zoom, y1: -pan.y / zoom, x2: (width - pan.x) / zoom, y2: (height - pan.y) / zoom };
}

/** The view's frame on the overview, never smaller than `MIN_FRAME` (centred where it is). */
export function frameOnMap(fit: MapFit, extent: Box): Box {
  const a = toMap(fit, extent.x1, extent.y1);
  const b = toMap(fit, extent.x2, extent.y2);
  const grow = (lo: number, hi: number) => {
    if (hi - lo >= MIN_FRAME) return [lo, hi] as const;
    const mid = (lo + hi) / 2;
    return [mid - MIN_FRAME / 2, mid + MIN_FRAME / 2] as const;
  };
  const [x1, x2] = grow(a.x, b.x);
  const [y1, y2] = grow(a.y, b.y);
  return { x1, y1, x2, y2 };
}

/** The pan that puts the model point (x, y) at the centre of a `width` × `height` view. */
export function panToCentre(zoom: number, x: number, y: number, width: number, height: number): { x: number; y: number } {
  return { x: width / 2 - x * zoom, y: height / 2 - y * zoom };
}

/** True when some of the graph is out of the view (the overview then has something to show).
 * `slack`: model units the graph may stick out (a label's edge) without counting. */
export function partlyOutOfView(graph: Box, extent: Box, slack = 0): boolean {
  return graph.x1 < extent.x1 - slack || graph.y1 < extent.y1 - slack || graph.x2 > extent.x2 + slack || graph.y2 > extent.y2 + slack;
}
