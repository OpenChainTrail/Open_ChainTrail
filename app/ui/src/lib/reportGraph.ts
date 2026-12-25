// The trace's graph as a picture for reports (ADR-0058): the same points, lines, groups and
// words as the board's Graph tab (`buildDisplay`, with the tab's own default of what is too
// small to draw), its main route straight across as there (ADR-0116), handed to the
// report writers as plain shapes and text. The PDF and the HTML file draw it as vectors, so it stays sharp at any zoom and
// nothing is loaded. Display only: it states what the graph states, and the report's tables
// hold every transfer whether or not it is drawn here.

import { formatInt } from "./format";
import { type AnyTrace, type EdgeWords, NODE_SHAPES, buildDisplay, defaultMinShareBp, leadSpine, opensOnMainRoute } from "./graph";
import { SMALL_GRAPH_NODES } from "./graphFit";
import { rowsByColumn } from "./mainRows";
import { NODE_STYLES, type NodeStyleKey } from "./meaning";
import { type Trace, toTrace } from "./model";
import { weakLabelled } from "./routeTable";
import { LABELLED, NODE_COLOURS } from "./reportStyle";
import { answerLead } from "./story";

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
  /** Lines drawn in white inside it (`flagPath`); null: none. */
  sign: string | null;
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
  /** On the main route: in the route's colour, drawn over the others. */
  main: boolean;
  /** The amount over the line, the day under it on the main route ("" on small flows of a busy
   * graph), and where the middle of its words is. */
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
  kinds: { key: NodeStyleKey; colour: string; name: string; shape: string; sign: string | null }[];
  /** Which line and outline styles appear, for the key. */
  marks: { change: boolean; swap: boolean; bridge: boolean; inferred: boolean; ring: boolean; lead: boolean };
  /** The main route alone is drawn one by one, the rest in groups: as the Graph tab opens it. */
  mainOnly: boolean;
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

/** The flag inside a point with a crime label, as on screen (`GLYPHS.crime`): in a grey print its
 * colour does not tell it from any other address. Lines without a fill, around (0, 0). */
export function flagPath(size: number): string {
  const k = size / 30;
  const at = (x: number, y: number) => `${f(x * k)} ${f(y * k)}`;
  return `M ${at(-5, -8)} L ${at(-5, 9)} M ${at(-5, -7)} L ${at(6, -7)} L ${at(3, -3)} L ${at(6, 1)} L ${at(-5, 1)}`;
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

/** How round a line's corners are. */
const CORNER = 9;

/** A line through `p`, its corners rounded. */
function bent(p: [number, number][]): string {
  let d = `M ${f(p[0]![0])} ${f(p[0]![1])}`;
  for (let i = 1; i < p.length - 1; i += 1) {
    const [a, c, b] = [p[i - 1]!, p[i]!, p[i + 1]!];
    const toward = (q: [number, number]): [number, number] => {
      const len = Math.hypot(q[0] - c[0], q[1] - c[1]) || 1;
      const r = Math.min(CORNER, len / 2);
      return [c[0] + ((q[0] - c[0]) / len) * r, c[1] + ((q[1] - c[1]) / len) * r];
    };
    const [from, to] = [toward(a), toward(b)];
    d += ` L ${f(from[0])} ${f(from[1])} Q ${f(c[0])} ${f(c[1])} ${f(to[0])} ${f(to[1])}`;
  }
  const end = p[p.length - 1]!;
  return `${d} L ${f(end[0])} ${f(end[1])}`;
}

/** A point's lines with "(Low)" after the name of a low-confidence label: the line before the
 * point's short address. */
function marked(lines: string[], address: string | undefined): string[] {
  if (!address) return lines;
  const at = lines.findIndex((l) => l.startsWith(address.slice(0, 4)) && l.endsWith(address.slice(-4)));
  const name = at < 0 ? 0 : at - 1;
  return lines.map((l, i) => (i === name ? `${l} (Low)` : l));
}

/** Room beside the captions of a column, and a closer one for the short report, where a graph that
 * would be too wide to read upright may still fit (`narrow`). */
const COLUMN_ROOM = 14;
const COLUMN_ROOM_NARROW = 6;
/** The least room between a caption and the point under it. */
const ROW_ROOM = 14;
/** An arrowhead and a little of its line, beside an amount. */
const ARROW_ROOM = 26;
/** Between two lines that turn in the same gap. */
const TURN_APART = 7;
/** A smaller difference in height than this is no turn. */
const LEVEL_WITHIN = 4;
const MARGIN = 14;
/** The widest and highest picture an upright page still draws at a size to read (`graphInline` in lib/pdf.ts). */
export const UPRIGHT = { width: 770, height: 750 };

/** How high an amount's words are, and how far their middle is over the line. */
export const amountLines = (label: string): string[] => (label ? label.split("\n") : []);
const AMOUNT_LINE = 12.5;

/** The trace's graph as the Graph tab opens it; null when there is nothing to draw (no transfer
 * followed). The main route has its days where the page has the width for them. */
export function graphPicture(view: AnyTrace, narrow = false): GraphPicture | null {
  const t = toTrace(view);
  const dated = drawn(t, narrow, true);
  if (!dated || dated.width <= UPRIGHT.width) return dated;
  const bare = drawn(t, narrow, false)!;
  return narrow || bare.width <= UPRIGHT.width ? bare : dated;
}

function drawn(t: Trace, narrow: boolean, dated: boolean): GraphPicture | null {
  const answer = answerLead(t);
  const mainOnly = answer !== null && opensOnMainRoute(t, SMALL_GRAPH_NODES);
  const minShareBp = mainOnly ? 0 : defaultMinShareBp(t);
  const display = buildDisplay(t, { minShareBp, simplify: true, ...(answer === null ? {} : { main: leadSpine(t, answer) }), mainOnly, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
  const nodes = display.elements.filter((e) => e.group === "nodes");
  const edges = display.elements.filter((e) => e.group === "edges" && e.data.source !== e.data.target);
  if (nodes.length < 2 || edges.length === 0) return null;

  // Points named by a label of low confidence: said in the picture as in every list (ADR-0083).
  const weak = weakLabelled(t);
  const low = new Map(t.graph.nodes.flatMap((n): [string, string][] => (n.entity && n.address && weak.has(n.address) ? [[n.id, n.address]] : [])));

  const made = new Map<string, Omit<GraphPoint, "x" | "y"> & { below: number }>();
  const sizes = new Map<string, { width: number; size: number }>();
  const chains = new Set<string>();
  for (const el of nodes) {
    const classes = new Set(String(el.classes ?? "").split(" "));
    const key = (Object.keys(NODE_STYLES) as NodeStyleKey[]).find((k) => classes.has(k)) ?? "address";
    const chain = classes.has("chain");
    if (chain) chains.add(String(el.data.id));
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
      sign: key === "crime" && !chain && !labelled ? flagPath(size) : null,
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
  // The words over a line: with the day on the main route where asked, never without the amount.
  const wordsOf = (el: (typeof edges)[number]): string => {
    if (String(el.classes ?? "").split(" ").includes("minor")) return "";
    const own = String(el.data.label ?? "");
    if (!el.data.main) return own;
    if (!dated) return own.replace(/\n\d{4}-.*$/, "");
    return (el.data.dated as EdgeWords[] | undefined)?.[1]?.label ?? own;
  };
  const words = new Map(edges.map((el) => [String(el.data.id), wordsOf(el)]));
  const main = new Set(nodes.filter((el) => el.data.main).map((el) => String(el.data.id)));
  // Room over a point for the words of the lines that end or begin at its height.
  const over = new Map<string, number>();
  for (const el of edges) {
    const high = amountLines(words.get(String(el.data.id))!).length * AMOUNT_LINE + 8;
    for (const id of [el.data.id, el.data.source, el.data.target].map(String)) if (high > 8) over.set(id, Math.max(over.get(id) ?? 0, main.has(id) ? 0 : high));
  }
  const at = rowsByColumn(
    nodes.map((el) => {
      const id = String(el.data.id);
      const [m, z] = [made.get(id)!, sizes.get(id)!];
      return { id, size: z.size, w: z.width, h: z.size + m.below };
    }),
    edges.map((el) => ({ id: String(el.data.id), source: String(el.data.source), target: String(el.data.target), weight: Number(el.data.weight ?? 1), label: words.get(String(el.data.id))! })),
    { main, starts: nodes.filter((el) => String(el.classes ?? "").split(" ").includes("seed")).map((el) => String(el.data.id)), forward: t.direction === "forward", over, level: true },
    ROW_ROOM,
  );
  // Columns from left to right: going back, the start's is the last.
  const last = Math.max(...at.column.values());
  const columnOf = (id: string) => (t.direction === "forward" ? at.column.get(id)! : last - at.column.get(id)!);
  /** Half the shape's width: a run is a pill, wider than high. */
  const halfOf = (id: string) => (chains.has(id) ? 0.75 : 0.5) * sizes.get(id)!.size;
  const half: number[] = Array.from({ length: last + 1 }, () => 0);
  for (const [id, z] of sizes) half[columnOf(id)] = Math.max(half[columnOf(id)]!, z.width / 2);

  // Each line's heights column by column, and where it turns: beside the point it shares with others.
  const degree = new Map<string, number>();
  for (const el of edges) {
    for (const k of [`out ${el.data.source}`, `in ${el.data.target}`]) degree.set(k, (degree.get(k) ?? 0) + 1);
  }
  const ways = edges.map((el) => {
    const [id, source, target] = [String(el.data.id), String(el.data.source), String(el.data.target)];
    const [from, to] = [columnOf(source), columnOf(target)];
    const step = to >= from ? 1 : -1;
    const lanes = at.lanes.get(id) ?? [];
    // The lanes are kept from the start's side on.
    const between = (t.direction === "forward") === step > 0 ? lanes : [...lanes].reverse();
    const heights = from === to ? [at.y.get(source)!, at.y.get(target)!] : [at.y.get(source)!, ...between, at.y.get(target)!];
    // From one point to several it turns beside that one, its amount at the other's height; else the other way round.
    const early = main.has(source) || (!main.has(target) && degree.get(`out ${source}`)! > 1);
    return { el, id, source, target, from, to, step, heights, early, label: words.get(id)! };
  });
  type Way = (typeof ways)[number];
  /** The gap a way crosses after its `k`th height (`g` is left of column `g + 1`). */
  const gapAt = (w: Way, k: number) => (w.from === w.to ? w.from : Math.min(w.from + k * w.step, w.from + (k + 1) * w.step));
  /** Whether a way runs on after its `k`th height without a turn. */
  const isLevel = (w: Way, k: number) => Math.abs(w.heights[k]! - w.heights[k + 1]!) < LEVEL_WITHIN;
  const turners = new Map<string, string[]>();
  const sideOf = (w: Way) => (w.from === w.to || w.early === w.step > 0 ? "left" : "right");
  const groupOf = (w: Way) => (w.early ? `out ${w.source}` : `in ${w.target}`);
  for (const w of ways)
    for (let k = 0; k + 1 < w.heights.length; k++) {
      if (isLevel(w, k)) continue;
      const key = `${gapAt(w, k)} ${sideOf(w)}`;
      const list = turners.get(key) ?? turners.set(key, []).get(key)!;
      if (!list.includes(groupOf(w))) list.push(groupOf(w));
    }
  const turnRoom = (g: number, side: string) => (turners.get(`${g} ${side}`)?.length ?? 0) * TURN_APART;
  // How far apart the columns stand: their captions clear of each other and of the lines' turns, and
  // every amount between two neighbours over its own level piece of line.
  const room = narrow ? COLUMN_ROOM_NARROW : COLUMN_ROOM;
  const wide = (label: string) => Math.max(0, ...amountLines(label).map((l) => l.length)) * CHAR;
  const x: number[] = [MARGIN + half[0]!];
  for (let g = 0; g < last; g++) {
    let apart = half[g]! + half[g + 1]! + room + turnRoom(g, "left") + turnRoom(g, "right");
    for (const w of ways) {
      if (w.heights.length !== 2 || w.from === w.to || gapAt(w, 0) !== g || !w.label) continue;
      const [l, r] = w.step > 0 ? [w.source, w.target] : [w.target, w.source];
      const level = isLevel(w, 0);
      const need = wide(w.label) + ARROW_ROOM;
      // Beside a turn the amount starts past it, else it has the whole way between the two shapes.
      apart = Math.max(apart, level ? halfOf(l) + need + halfOf(r) : sideOf(w) === "left" ? half[g]! + turnRoom(g, "left") + need + halfOf(r) : halfOf(l) + need + turnRoom(g, "right") + half[g + 1]!);
    }
    x.push(x[g]! + apart);
  }
  const turnX = (w: Way, g: number) => {
    const side = sideOf(w);
    const n = turners.get(`${g} ${side}`)!.indexOf(groupOf(w)) + 1;
    return side === "left" ? x[g]! + half[g]! + n * TURN_APART : x[g + 1]! - half[g + 1]! - n * TURN_APART;
  };

  const points: GraphPoint[] = [];
  for (const [id, m] of made) {
    const { below: _below, ...rest } = m;
    points.push({ ...rest, x: x[columnOf(id)]!, y: at.y.get(id)! });
  }
  const lines: (Omit<GraphLine, "path" | "head"> & { way: [number, number][]; tip: [number, number]; head: number })[] = [];
  const marks = { change: false, swap: false, bridge: false, inferred: false, ring: false, lead: false };
  const lineWidth = (el: (typeof edges)[number]) => Math.max(0.9, Math.min(7, Number(el.data.width ?? 1.25) * 0.7));
  /** The main line at its thickest. */
  const thickest = Math.max(0, ...ways.filter((w) => w.el.data.main === 1).map((w) => lineWidth(w.el)));
  for (const w of ways) {
    const classes = new Set(String(w.el.classes ?? "").split(" "));
    const width = lineWidth(w.el);
    const head = 5 + width * 1.2;
    // It arrives from the side it came from; one within a column goes round its right side.
    const arrives = w.from === w.to ? -1 : w.step;
    const start: [number, number] = [x[w.from]! + w.step * (halfOf(w.source) + 3), w.heights[0]!];
    const tip: [number, number] = [x[w.to]! - arrives * (halfOf(w.target) + (made.get(w.target)!.ring ? 6 : 3)), w.heights[w.heights.length - 1]!];
    const base: [number, number] = [tip[0] - arrives * head, tip[1]];
    // As on the Graph tab, a side line that turns leaves and reaches a point of the main route on the
    // point itself, under the main line: never as if it joined that line half way.
    const turns = w.heights.some((_h, k) => k + 1 < w.heights.length && !isLevel(w, k));
    const under = (id: string) => (turns && main.has(id) && w.el.data.main !== 1 ? Math.min(0.36 * sizes.get(id)!.size, (thickest + width) / 2 + 3) : 0);
    const y = [...w.heights];
    y[0]! += under(w.source);
    y[y.length - 1]! += under(w.target);
    start[1] = y[0]!;
    base[1] = tip[1] = y[y.length - 1]!;
    // (A diamond is narrower there: its line starts on it all the same.)
    if (y[0] !== w.heights[0]) start[0] -= w.step * (under(w.source) + 3);
    const way: [number, number][] = [start];
    for (let k = 0; k + 1 < w.heights.length; k++) {
      if (isLevel(w, k)) continue;
      const tx = turnX(w, gapAt(w, k));
      way.push([tx, y[k]!], [tx, y[k + 1]!]);
    }
    way.push(base);
    // The amount over a level piece that is this line's own, the longest: never the one it shares
    // with the lines that turn beside it, where it would read as theirs.
    const level = Array.from({ length: way.length / 2 }, (_, i) => i * 2).filter((i, _k, all) => all.length === 1 || i !== (w.early ? 0 : way.length - 2));
    const long = (i: number) => Math.abs(way[i + 1]![0] - way[i]![0]);
    const piece = level.reduce((a, b) => (long(b) > long(a) ? b : a));
    const [p, q] = [way[piece]!, way[piece + 1]!];
    const role = ["change", "swap", "bridge"].find((r) => classes.has(r));
    if (role) marks[role as "change" | "swap" | "bridge"] = true;
    lines.push({
      way,
      tip,
      head,
      width,
      dash: role ? DASHES[role]! : null,
      main: w.el.data.main === 1,
      label: w.label,
      lx: (p[0] + q[0]) / 2,
      ly: p[1] - width / 2 - 3 - (amountLines(w.label).length * AMOUNT_LINE) / 2,
    });
  }
  // The main route over the lines that join it.
  lines.sort((a, b) => Number(a.main) - Number(b.main));
  const top = Math.min(...points.map((p) => p.y - p.size / 2 - (p.ring ? 5 : 0)), ...lines.filter((l) => l.label).map((l) => l.ly - (amountLines(l.label).length * AMOUNT_LINE) / 2));
  const bottom = Math.max(...points.map((p) => p.y + p.size / 2 + 5 + p.lines.length * LINE), ...lines.flatMap((l) => l.way.map(([, y]) => y + l.width / 2)));
  const down = 6 - top;
  for (const p of points) p.y += down;
  const drawnLines = lines.map(({ way, tip, head, ...l }): GraphLine => {
    const [bx, by] = way[way.length - 1]!;
    const wing = head * 0.42;
    return {
      ...l,
      ly: l.ly + down,
      path: bent(way.map(([px, py]) => [px, py + down])),
      head: polygon([[tip[0], tip[1] + down], [bx, by + down - wing], [bx, by + down + wing]]),
    };
  });
  for (const p of points) {
    if (p.outline === "dashed") marks.inferred = true;
    if (p.ring) marks.ring = true;
    if (p.lead) marks.lead = true;
  }
  const right = x[last]! + half[last]! + turnRoom(last, "left") + MARGIN;
  const seen = new Set(points.filter((p) => p.colour !== LABELLED).map((p) => p.key));
  const labelledEnd = points.some((p) => p.colour === LABELLED);
  return {
    width: Math.ceil(right),
    height: Math.ceil(bottom + down + 6),
    points,
    lines: drawnLines,
    kinds: [
      ...(Object.keys(NODE_STYLES) as NodeStyleKey[]).filter((k) => seen.has(k)).map((key) => ({ key, colour: NODE_COLOURS[key], name: NODE_STYLES[key].name, shape: shapePath(key, 10), sign: key === "crime" ? flagPath(10) : null })),
      ...(labelledEnd ? [{ key: "unexplored" as const, colour: LABELLED, name: "Not followed, at a labelled address", shape: shapePath("unexplored", 10), sign: null }] : []),
    ],
    marks,
    mainOnly,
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
  const route = p.mainOnly ? "The main route, straight across, with what leaves it in groups: the trace as the app's Graph tab opens it" : `The trace as the app's Graph tab draws it${p.lines.some((l) => l.main) ? ", its main route straight across" : ""}`;
  out.push(
    `${route}, ${forward ? "from the start on the left to where the funds went" : "from the sources on the left to the traced funds on the right"}: ${formatInt(p.shown)} of its ${formatInt(p.total)} points drawn one by one${grouped > 0 ? `, ${formatInt(grouped)} standing in a group or a run of addresses` : ""}${p.hidden > 0 ? `, ${formatInt(p.hidden)} not drawn${p.minShareBp > 0 ? ` (flows under ${p.minShareBp / 100}% of the traced amount)` : ""}` : ""}. A line is as thick as its share of the traced amount; the amount on it is the traced amount it carried. ${inTable ? "Every transfer is in the transfer table." : "Every transfer is in the Excel workbook."}`,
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

/** The space between an amount and the day under it, printed `size` high. */
export const amountGap = (size: number) => size * 1.15;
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
    const rows = amountLines(l.label);
    const w = Math.max(...rows.map((text) => width(text, amountSize, false)));
    const h = ((rows.length - 1) * amountGap(amountSize)) / 2;
    const b = { x0: l.lx - w / 2 - 1.5, y0: l.ly - h - amountSize * 0.7, x1: l.lx + w / 2 + 1.5, y1: l.ly + h + amountSize * 0.55 };
    if (hits(b)) return false;
    taken.push(b);
    return true;
  });
  return { lines, amounts, gap, dropped };
}
