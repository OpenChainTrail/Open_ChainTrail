// The trace's graph as a picture for reports (ADR-0058): the same points, lines, groups and
// words as the board's Graph tab (`buildDisplay`, with the tab's own default of what is too
// small to draw), laid out left to right and handed to the report writers as plain shapes and
// text. The PDF and the HTML file draw it as vectors, so it stays sharp at any zoom and
// nothing is loaded. Display only: it states what the graph states, and the report's tables
// hold every transfer whether or not it is drawn here.

import { Graph, layout } from "@dagrejs/dagre";
import { formatInt } from "./format";
import { type AnyTrace, NODE_SHAPES, buildDisplay, defaultMinShareBp } from "./graph";
import { NODE_STYLES, type NodeStyleKey } from "./meaning";
import { toTrace } from "./model";
import { weakLabelled } from "./routeTable";
import { LABELLED, NODE_COLOURS } from "./reportStyle";

/** Text sizes of the picture, in its own units (the app's graph pixels). */
export const GRAPH_FONT = 12;
const LINE = 14.5;
/** About this many units per character (Atkinson Hyperlegible at `GRAPH_FONT`). */
const CHAR = 7;
const LABEL_CHARS = 21;
const WIDE_LABEL_CHARS = 30;

export interface GraphPoint {
  x: number;
  y: number;
  /** The shape's width and height. */
  size: number;
  key: NodeStyleKey;
  /** Its kind's colour, or that of an end at an address a label names (as its bar). */
  colour: string;
  /** The shape's outline as an SVG path around (0, 0). */
  shape: string;
  /** Name, short id and amount, as on the graph; drawn centred under the shape. */
  lines: string[];
  /** An end of the trace (a lead): a heavier outline. */
  lead: boolean;
  /** How the outline is drawn: dashed for an inferred identification, dotted where the trace
   * stopped at a limit, double for a group or funds at rest. */
  outline: "solid" | "dashed" | "dotted" | "double";
  /** Named from a third-party label: an outer ring. */
  ring: boolean;
  /** Drawn pale: funds at rest, a stop at a limit, a point on another chain not shown there. */
  pale: boolean;
}

export interface GraphLine {
  /** The line as an SVG path, and its arrowhead as a closed one. */
  path: string;
  head: string;
  width: number;
  /** Dash pattern: likely change, a swap or a cross-chain link; null: a plain transfer. */
  dash: number[] | null;
  /** The amount on the line ("" on small flows of a busy graph), and where its middle is. */
  label: string;
  lx: number;
  ly: number;
}

export interface GraphPicture {
  width: number;
  height: number;
  points: GraphPoint[];
  lines: GraphLine[];
  /** The kinds of point drawn, for the key. */
  kinds: { key: NodeStyleKey; colour: string; name: string; shape: string }[];
  /** Which line and outline styles appear, for the key. */
  marks: { change: boolean; swap: boolean; bridge: boolean; inferred: boolean; ring: boolean; lead: boolean };
  /** Points of the trace: drawn one by one, standing in a group or a run, and not drawn. */
  shown: number;
  total: number;
  hidden: number;
  /** Flows under this share (basis points) of the traced amount are not drawn; 0: all are. */
  minShareBp: number;
}

const f = (n: number) => (Math.round(n * 100) / 100).toString();

function polygon(points: [number, number][]): string {
  return `${points.map(([x, y], i) => `${i === 0 ? "M" : "L"} ${f(x)} ${f(y)}`).join(" ")} Z`;
}

function regular(n: number, r: number, turn = 0): string {
  return polygon(Array.from({ length: n }, (_, i): [number, number] => [r * Math.cos(turn + (2 * Math.PI * i) / n), r * Math.sin(turn + (2 * Math.PI * i) / n)]));
}

function roundRect(w: number, h: number, r: number): string {
  const x = w / 2;
  const y = h / 2;
  return `M ${f(-x + r)} ${f(-y)} L ${f(x - r)} ${f(-y)} Q ${f(x)} ${f(-y)} ${f(x)} ${f(-y + r)} L ${f(x)} ${f(y - r)} Q ${f(x)} ${f(y)} ${f(x - r)} ${f(y)} L ${f(-x + r)} ${f(y)} Q ${f(-x)} ${f(y)} ${f(-x)} ${f(y - r)} L ${f(-x)} ${f(-y + r)} Q ${f(-x)} ${f(-y)} ${f(-x + r)} ${f(-y)} Z`;
}

/** A kind's shape (the graph's, `NODE_SHAPES`) as an SVG path centred on (0, 0), `size` across. */
export function shapePath(key: NodeStyleKey, size: number): string {
  const r = size / 2;
  switch (NODE_SHAPES[key]) {
    case "diamond":
      return polygon([
        [0, -r],
        [r, 0],
        [0, r],
        [-r, 0],
      ]);
    case "octagon":
      return regular(8, r, Math.PI / 8);
    case "triangle":
      return polygon([
        [0, -r],
        [r, r * 0.86],
        [-r, r * 0.86],
      ]);
    case "hexagon":
      return regular(6, r);
    case "concave-hexagon":
      return polygon([
        [-r, -r * 0.8],
        [r, -r * 0.8],
        [r * 0.6, 0],
        [r, r * 0.8],
        [-r, r * 0.8],
        [-r * 0.6, 0],
      ]);
    case "round-pentagon":
      return regular(5, r, -Math.PI / 2);
    case "rhomboid":
      return polygon([
        [-r * 0.6, -r * 0.8],
        [r, -r * 0.8],
        [r * 0.6, r * 0.8],
        [-r, r * 0.8],
      ]);
    case "round-tag":
      return polygon([
        [-r, -r * 0.7],
        [r * 0.45, -r * 0.7],
        [r, 0],
        [r * 0.45, r * 0.7],
        [-r, r * 0.7],
      ]);
    case "barrel":
      return roundRect(size, size * 0.86, r * 0.55);
    case "round-rectangle":
      return roundRect(size, size * 0.82, r * 0.3);
    default: {
      // An ellipse: four curves.
      const k = r * 0.5523;
      return `M ${f(-r)} 0 C ${f(-r)} ${f(-k)} ${f(-k)} ${f(-r)} 0 ${f(-r)} C ${f(k)} ${f(-r)} ${f(r)} ${f(-k)} ${f(r)} 0 C ${f(r)} ${f(k)} ${f(k)} ${f(r)} 0 ${f(r)} C ${f(-k)} ${f(r)} ${f(-r)} ${f(k)} ${f(-r)} 0 Z`;
    }
  }
}

/** A label line cut to `n` characters a line, at spaces where it can. */
function wrap(text: string, n: number): string[] {
  const out: string[] = [];
  let line = "";
  for (const word of text.split(" ")) {
    let w = word;
    while (w.length > n) {
      if (line) out.push(line);
      line = "";
      out.push(w.slice(0, n));
      w = w.slice(n);
    }
    if (!line) line = w;
    else if (line.length + 1 + w.length <= n) line += ` ${w}`;
    else {
      out.push(line);
      line = w;
    }
  }
  if (line) out.push(line);
  return out;
}

const DASHES: Record<string, number[]> = { change: [7, 4], swap: [2, 3], bridge: [12, 4, 2, 4] };

/** The points of a line, rounded at its corners. */
function curve(p: [number, number][]): string {
  if (p.length < 3) return p.map(([x, y], i) => `${i === 0 ? "M" : "L"} ${f(x)} ${f(y)}`).join(" ");
  let d = `M ${f(p[0]![0])} ${f(p[0]![1])}`;
  for (let i = 1; i < p.length - 1; i += 1) {
    const [x, y] = p[i]!;
    const [nx, ny] = p[i + 1]!;
    const last = i === p.length - 2;
    d += ` Q ${f(x)} ${f(y)} ${f(last ? nx : (x + nx) / 2)} ${f(last ? ny : (y + ny) / 2)}`;
  }
  return d;
}

/** Where the line from `from` towards the centre `c` meets a circle of radius `r` around `c`. */
function onCircle(from: [number, number], c: [number, number], r: number): [number, number] {
  const dx = from[0] - c[0];
  const dy = from[1] - c[1];
  const len = Math.hypot(dx, dy) || 1;
  return [c[0] + (dx / len) * r, c[1] + (dy / len) * r];
}

/** The trace's graph, laid out; null when there is nothing to draw (no transfer followed). */
/** A point's lines with "(Low)" after the name of a low-confidence label: the line before the
 * point's short address. */
function marked(lines: string[], address: string | undefined): string[] {
  if (!address) return lines;
  const at = lines.findIndex((l) => l.startsWith(address.slice(0, 4)) && l.endsWith(address.slice(-4)));
  const name = at < 0 ? 0 : at - 1;
  return lines.map((l, i) => (i === name ? `${l} (Low)` : l));
}

/** Space between the picture's columns, and a closer one for the short report, where a graph
 * that would be too wide to read upright may still fit (`narrow`). */
const RANK_SPACE = 64;
const RANK_SPACE_NARROW = 22;

export function graphPicture(view: AnyTrace, narrow = false): GraphPicture | null {
  const t = toTrace(view);
  const minShareBp = defaultMinShareBp(t);
  const display = buildDisplay(t, { minShareBp, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
  const nodes = display.elements.filter((e) => e.group === "nodes");
  const edges = display.elements.filter((e) => e.group === "edges" && e.data.source !== e.data.target);
  if (nodes.length < 2 || edges.length === 0) return null;

  // Points named by a label of low confidence: said in the picture as in every list (ADR-0083).
  const weak = weakLabelled(t);
  const low = new Map(t.graph.nodes.flatMap((n): [string, string][] => (n.entity && n.address && weak.has(n.address) ? [[n.id, n.address]] : [])));

  const g = new Graph({ multigraph: true });
  g.setGraph({ rankdir: "LR", nodesep: 14, ranksep: narrow ? RANK_SPACE_NARROW : RANK_SPACE, edgesep: 12, marginx: 14, marginy: 6 });
  g.setDefaultEdgeLabel(() => ({}));
  const made = new Map<string, Omit<GraphPoint, "x" | "y"> & { below: number }>();
  const sizes = new Map<string, { width: number; size: number }>();
  for (const el of nodes) {
    const classes = new Set(String(el.classes ?? "").split(" "));
    const key = (Object.keys(NODE_STYLES) as NodeStyleKey[]).find((k) => classes.has(k)) ?? "address";
    const chain = classes.has("chain");
    const labelled = classes.has("stop-labelled");
    const size = chain ? 30 : Math.max(22, Math.round(Number(el.data.size ?? 30) * 0.8));
    const wide = chain || classes.has("group") || key === "transaction" || key === "remote";
    const lines = marked(String(el.data.label ?? "").split("\n"), low.get(String(el.data.id)))
      .flatMap((l) => wrap(l, wide ? WIDE_LABEL_CHARS : LABEL_CHARS));
    const below = 5 + lines.length * LINE;
    const width = Math.max(size, ...lines.map((l) => l.length * CHAR)) + 6;
    sizes.set(String(el.data.id), { width, size });
    made.set(String(el.data.id), {
      size,
      key,
      colour: labelled ? LABELLED : NODE_COLOURS[key],
      shape: chain ? roundRect(size * 1.5, size * 0.55, size * 0.27) : shapePath(key, size),
      lines,
      lead: classes.has("lead"),
      outline: classes.has("inference")
        ? "dashed"
        : classes.has("unexplored") || classes.has("cross-not_known")
          ? "dotted"
          : classes.has("group") || classes.has("at_rest")
            ? "double"
            : "solid",
      ring: classes.has("attribution"),
      pale: chain || classes.has("at_rest") || (classes.has("unexplored") && !labelled) || [...classes].some((c) => c.startsWith("cross-") && c !== "cross-delivered"),
      below,
    });
  }
  // A box holds the shape and, under it, room for the longest words of any point: every shape
  // then sits as far above its box's middle, and a line between two of a row runs level.
  const room = Math.max(...[...made.values()].map((m) => m.below));
  for (const [id, s] of sizes) g.setNode(id, { width: s.width, height: s.size + room });
  for (const el of edges) {
    const classes = new Set(String(el.classes ?? "").split(" "));
    const label = classes.has("minor") ? "" : String(el.data.label ?? "");
    g.setEdge(
      String(el.data.source),
      String(el.data.target),
      { weight: Number(el.data.weight ?? 1), minlen: 1, labelpos: "c", width: label ? label.length * CHAR + 8 : 0, height: label ? LINE + 2 : 0 },
      String(el.data.id),
    );
  }
  layout(g);

  const points: GraphPoint[] = [];
  const at = new Map<string, GraphPoint>();
  for (const [id, m] of made) {
    const n = g.node(id) as { x: number; y: number };
    const { below: _below, ...rest } = m;
    // The shape sits at the top of its box.
    const p = { ...rest, x: n.x, y: n.y - room / 2 };
    points.push(p);
    at.set(id, p);
  }
  const lines: GraphLine[] = [];
  const marks = { change: false, swap: false, bridge: false, inferred: false, ring: false, lead: false };
  for (const el of edges) {
    const e = g.edge({ v: String(el.data.source), w: String(el.data.target), name: String(el.data.id) }) as
      | { points: { x: number; y: number }[]; x?: number; y?: number }
      | undefined;
    const from = at.get(String(el.data.source));
    const to = at.get(String(el.data.target));
    if (!e || !from || !to) continue;
    const classes = new Set(String(el.classes ?? "").split(" "));
    const width = Math.max(0.9, Math.min(7, Number(el.data.width ?? 1.25) * 0.7));
    const head = 5 + width * 1.2;
    // The line was laid between the boxes' middles: moved up to run between the shapes'.
    const up = room / 2;
    const inner = e.points.slice(1, -1).map((p): [number, number] => [p.x, p.y - up]);
    const a: [number, number] = [from.x, from.y];
    const b: [number, number] = [to.x, to.y];
    const start = onCircle(inner[0] ?? b, a, from.size / 2 + 3);
    const tip = onCircle(inner[inner.length - 1] ?? a, b, to.size / 2 + (to.ring ? 6 : 3));
    const before = inner[inner.length - 1] ?? start;
    const ang = Math.atan2(tip[1] - before[1], tip[0] - before[0]);
    const base: [number, number] = [tip[0] - Math.cos(ang) * head, tip[1] - Math.sin(ang) * head];
    const wing = head * 0.42;
    const role = ["change", "swap", "bridge"].find((r) => classes.has(r));
    if (role) marks[role as "change" | "swap" | "bridge"] = true;
    const label = classes.has("minor") ? "" : String(el.data.label ?? "");
    lines.push({
      path: curve([start, ...inner, base]),
      head: polygon([
        tip,
        [base[0] - Math.sin(ang) * wing, base[1] + Math.cos(ang) * wing],
        [base[0] + Math.sin(ang) * wing, base[1] - Math.cos(ang) * wing],
      ]),
      width,
      dash: role ? DASHES[role]! : null,
      label,
      lx: e.x ?? (start[0] + tip[0]) / 2,
      ly: e.y !== undefined ? e.y - up : (start[1] + tip[1]) / 2,
    });
  }
  for (const p of points) {
    if (p.outline === "dashed") marks.inferred = true;
    if (p.ring) marks.ring = true;
    if (p.lead) marks.lead = true;
  }
  const size = g.graph() as { width?: number; height?: number };
  const seen = new Set(points.filter((p) => p.colour !== LABELLED).map((p) => p.key));
  const labelledEnd = points.some((p) => p.colour === LABELLED);
  return {
    width: Math.ceil(size.width ?? 0),
    height: Math.ceil(size.height ?? 0),
    points,
    lines,
    kinds: [
      ...(Object.keys(NODE_STYLES) as NodeStyleKey[]).filter((k) => seen.has(k)).map((key) => ({ key, colour: NODE_COLOURS[key], name: NODE_STYLES[key].name, shape: shapePath(key, 10) })),
      ...(labelledEnd ? [{ key: "unexplored" as const, colour: LABELLED, name: "Not followed, at a labelled address", shape: shapePath("unexplored", 10) }] : []),
    ],
    marks,
    shown: display.shown,
    total: display.total,
    hidden: display.hidden + display.unlinked,
    minShareBp,
  };
}

/** What the picture shows and what it leaves out, in words under it. `inTable`: the report's own
 * transfer table holds every transfer. No longer in either form than before: a line more made the picture
 * smaller, and it lost its amounts. */
export function graphCaption(p: GraphPicture, forward: boolean, inTable: boolean): string[] {
  const out: string[] = [];
  const grouped = p.total - p.shown - p.hidden;
  out.push(
    `The trace as the app's Graph tab draws it, ${forward ? "from the start on the left to where the funds went" : "from the sources on the left to the traced funds on the right"}: ${formatInt(p.shown)} of its ${formatInt(p.total)} points drawn one by one${grouped > 0 ? `, ${formatInt(grouped)} standing in a group or a run of addresses` : ""}${p.hidden > 0 ? `, ${formatInt(p.hidden)} not drawn${p.minShareBp > 0 ? ` (flows under ${p.minShareBp / 100}% of the traced amount)` : ""}` : ""}. A line is as thick as its share of the traced amount; the amount on it is the traced amount it carried. ${inTable ? "Every transfer is in the transfer table." : "Every transfer is in the Excel workbook."}`,
  );
  const marks: string[] = ["Solid line: a transfer."];
  if (p.marks.change) marks.push("Long dashes: likely change returned to the sender (inferred).");
  if (p.marks.swap) marks.push("Dots: a swap into another asset.");
  if (p.marks.bridge) marks.push("Dash-dot: a cross-chain link, as the bridge's record states it.");
  if (p.marks.lead) marks.push("Dark outline: an end of the trace (a lead).");
  if (p.marks.inferred) marks.push("Dashed outline: identified by inference, not a fact.");
  if (p.marks.ring) marks.push("Outer ring: named by a third-party label, a lead and not proof of ownership.");
  out.push(marks.join(" "));
  return out;
}

// ---- The words of the picture, printed where they do not cover each other (ADR-0085) ------------

/** The space between a point's lines, in the picture's units. */
export const GRAPH_LINE = LINE;

export interface GraphText {
  /** For each point (in `points` order), the lines printed: all, its first only, or none. */
  lines: string[][];
  /** For each line (in `lines` order), whether its amount is printed. */
  amounts: boolean[];
  /** The space between a point's lines, in the picture's units: wider than `GRAPH_LINE` when the
   * text is printed larger than the layout allowed for. */
  gap: number;
  /** Points whose words, or some of them, were left out. */
  dropped: number;
}

/** Which words of the picture to print when names are `nameSize` and amounts `amountSize` high, in
 * the picture's own units, so that no word covers another or a point: the start first, then the
 * ends of the trace, labelled points and the rest; a point that has no room keeps its first line,
 * or none; an amount on a line that has no room is left out. Every point and transfer is still in
 * the report's tables. `width` measures a text at a size, in the same units. */
export function graphText(p: GraphPicture, nameSize: number, amountSize: number, width: (text: string, size: number, bold: boolean) => number): GraphText {
  type B = { x0: number; y0: number; x1: number; y1: number };
  const taken: B[] = p.points.map((n) => ({ x0: n.x - n.size / 2, y0: n.y - n.size / 2, x1: n.x + n.size / 2, y1: n.y + n.size / 2 }));
  const hits = (b: B, skip?: number) => taken.some((t, i) => i !== skip && b.x0 < t.x1 && t.x0 < b.x1 && b.y0 < t.y1 && t.y0 < b.y1);
  const gap = Math.max(LINE, nameSize * 1.2);
  const block = (n: GraphPoint, lines: string[]): B[] =>
    lines.map((text, k) => {
      const w = width(text, nameSize, k === 0);
      const base = n.y + n.size / 2 + 5 + (k + 1) * gap;
      return { x0: n.x - w / 2 - 1, y0: base - nameSize * 0.95, x1: n.x + w / 2 + 1, y1: base + nameSize * 0.25 };
    });
  const rank = (n: GraphPoint) => (n.key === "seed" ? 0 : n.lead ? 1 : n.ring ? 2 : 3);
  const order = p.points.map((_, i) => i).sort((a, b) => rank(p.points[a]!) - rank(p.points[b]!) || a - b);
  const lines: string[][] = p.points.map(() => []);
  let dropped = 0;
  for (const i of order) {
    const n = p.points[i]!;
    let kept: string[] = [];
    for (const tryLines of [n.lines, n.lines.slice(0, 1)]) {
      const boxes = block(n, tryLines);
      if (tryLines.length > 0 && !boxes.some((b) => hits(b, i))) {
        kept = tryLines;
        taken.push(...boxes);
        break;
      }
    }
    if (kept.length < n.lines.length) dropped++;
    lines[i] = kept;
  }
  const amounts = p.lines.map((l) => {
    if (!l.label) return false;
    const w = width(l.label, amountSize, false);
    const b = { x0: l.lx - w / 2 - 1.5, y0: l.ly - amountSize * 0.7, x1: l.lx + w / 2 + 1.5, y1: l.ly + amountSize * 0.55 };
    if (hits(b)) return false;
    taken.push(b);
    return true;
  });
  return { lines, amounts, gap, dropped };
}
