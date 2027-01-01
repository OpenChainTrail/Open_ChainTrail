// Trace graph → what is drawn. Pure functions, unit-tested.
//
// Two layers:
// 1. The trace report's graph: every address and transfer the trace touched (complete).
// 2. The *display* graph built here, which keeps large traces readable:
//    - flows below a share of the traced amount are hidden (with a notice);
//    - many small leaf branches of one parent are grouped into one node;
//    - runs of plain pass-through addresses are collapsed into one node.
//    Groups and chains expand on click. The main route to every lead the user selects is
//    revealed and stays drawn, so the graph does not jump around: its addresses are never
//    hidden or grouped (plain pass-through runs on it stay collapsed, highlighted). The
//    leads panel always lists every lead.
//
// Meaning is encoded by shape AND colour AND border (never colour alone):
// what a node is (category), what happened there (lead kind), and how sure we are
// (dashed border = inferred, solid = fact or label). A cross-chain link (a bridge to who
// receives on the other chain) is a dash-dot line whose marker and words say how far it is
// known (lib/cross.ts).

import type { EdgeSingular, ElementDefinition, NodeSingular, StylesheetJsonBlock } from "cytoscape";
import type { AccountTraceView, TraceView } from "../api/types";
import { CROSS_SHORT, type CrossStatus } from "./cross";
import { distinctShortIds, formatShare, formatUnitsShort, formatUtcDate, parseUnits, shareBasisPoints, shortId } from "./format";
import { LABELLED_GLYPH, SIGNS, type Sign, glyphSvg, glyphUri, signOf } from "./glyphs";
import { NODE_STYLES, type NodeStyleKey, drawnStyle, nodeStyleKey } from "./meaning";
import { type MAsset, type MEdge, type MNode, type Trace, type WeakNames, assetKey, groupByAsset, isAtStart, namedByWeak, nodeAmountText, seedAmountAt, toTrace, weakLabelled } from "./model";
import { clipName, drawnName, shortLabel, traceNames } from "./names";
import { MARK_COLOURS, type MarkColour } from "./workspace";
import { nodeSpoken } from "./spoken";
import { traceMark } from "./join";
import { bundleAt, isBundleId, mainPoints, routeBundles } from "./bundles";

/** Any trace: the model, or a Bitcoin or account view (converted once, cached). */
export type AnyTrace = Trace | TraceView | AccountTraceView;

export interface Palette {
  /** The investigator's marks (ADR-0073), by colour. */
  marks?: Record<MarkColour, string>;
  ink: string;
  muted: string;
  surface: string;
  trail: string;
  /** The main route. */
  route: string;
  /** What is chosen. */
  select: string;
  /** An end at an address a label names. */
  labelled: string;
  nodes: Record<NodeStyleKey, string>;
}

export const NODE_SHAPES: Record<NodeStyleKey, string> = {
  seed: "diamond",
  sanctioned: "octagon",
  // Not the triangle of a danger sign: the label is a source's word, mostly Medium or Low, and the
  // picture may not claim more than it does. Its colour and the flag inside tell it apart.
  crime: "ellipse",
  mixer: "hexagon",
  exchange: "round-rectangle",
  mining: "barrel",
  defi: "round-pentagon",
  contract: "round-rectangle",
  service: "round-rectangle",
  unidentified: "round-rectangle",
  busy: "round-rectangle",
  at_rest: "ellipse",
  unexplored: "ellipse",
  transaction: "round-tag",
  swap: "concave-hexagon",
  origin: "barrel",
  remote: "rhomboid",
  address: "ellipse",
};

/** Labels of dimmed points and lines: ink at this opacity over the paper is 5:1 or more. */
export const DIM_TEXT_OPACITY = 0.86;

/** Shapes of dimmed points: four fifths of their strength (it was half, and they read as switched
 * off, though they can hold real money): the route shows by its line and its outline. Its outline and the dimmed lines carry
 * the 3:1 a mark needs, in the muted ink at `DIM_LINE_OPACITY` (checked in colours.test.ts). */
export const DIM_SHAPE_OPACITY = 0.8;
export const DIM_LINE_OPACITY = 0.8;

/** Captions drawn smaller than this on screen are hidden rather than shown as a blur (ADR-0089;
 * 12 px since 2026-12-22, it was 11). The canvas hides them itself, by the zoom (`captionsShown`):
 * Cytoscape's own "min-zoomed-font-size" goes by texture levels in powers of two, so it drew
 * captions down to half their size. The views the app works out keep them at this size or more;
 * a smaller view, such as the whole of a large graph, shows a point's caption where the pointer
 * is, and those of the start, the main route and the ends at a size to read wherever they
 * are clear of each other (lib/graphFit.ts, components/graph/names.ts). */
export const MIN_CAPTION_PX = 12;

/** Captions and amounts are drawn at this size in the graph's own units. */
export const CAPTION_UNITS = 13;

/** The longest name with its short address beside it that a caption holds on one line. */
const KIND_AND_ID = 27;

/** Whether captions are drawn at a zoom: at `MIN_CAPTION_PX` on screen or more (a hair's
 * allowance for rounding, so that a view worked out at exactly that size shows them). */
export function captionsShown(zoom: number): boolean {
  return zoom * CAPTION_UNITS >= MIN_CAPTION_PX - 0.05;
}

/** Graphs with more original nodes than this start with small flows hidden. */
export const LARGE_GRAPH_NODES = 40;
/** Default "hide flows under" steps for large graphs (basis points of the traced amount):
 * the smallest one that brings the drawn graph down to READABLE_NODES is used. The small
 * steps first (before: a fan-in of 355 addresses drew 9 of them at 1%,
 * while 0.1% draws 34 and still fits). */
export const DEFAULT_MIN_BP_STEPS = [0, 10, 25, 50, 100, 200, 300, 500, 750, 1000];
/** About as many nodes as fit on one screen at a readable zoom. */
export const READABLE_NODES = 40;
/** Leaf siblings of one kind under one parent before they are grouped. */
const GROUP_OVER = 4;
/** Largest leaves kept visible when a group is formed. */
const GROUP_KEEP = 2;
/** Beside the main route alone (`mainOnly`): more ends of one name or kind than this are one point. */
const STACK_OVER = 2;
/** What leaves a point there with less than this share is said in words on it (basis points), and
 * where a label names some of it, less than this. */
const NOTED_BP = 200;
const NOTED_LABELLED_BP = 50;
/** An end right beside the main route is drawn on its own from this share on. */
const BESIDE_BP = 100;
/** A main route of up to this many points is drawn whole, no run of addresses in it collapsed. */
const MAIN_WHOLE = 8;
/** Shortest run of pass-through addresses that is collapsed. */
const CHAIN_MIN = 3;
/** What a label can say of a point that has to be seen first. */
const DANGER: ReadonlySet<NodeStyleKey> = new Set(["sanctioned", "crime", "mixer"]);
/** Where a lead has no point of its own (never drawn). */
const NO_POINT = { seed: false, kind: "address", category: null, lead: null } as const;
/** Edges below this share get no permanent label in busy graphs (shown on hover). */
const LABEL_MIN_BP = 100;
const BUSY_EDGES = 20;
/** Edges meeting at one node before their labels move to the unshared end. */
const FAN = 3;
/** Fan combs: shortest and longest stub before the trunk (px), and the room around amounts. */
const MIN_TURN = 112;
const MAX_TURN = 200;
const STUB_GAP = 8;
const ARROW_ROOM = 8;

/** How a line's words are drawn: on one line; the number of transfers under the amount; and the
 * same without an amount one of its two points already says. How many transfers a line stands for
 * is always written: seven payments are never drawn as one. */
const LEAN = [0, 1, 2] as const;
export type Lean = (typeof LEAN)[number];
/** The shortest comb of a fan drawn lean. */
const LEAN_TURN = 48;

/** What a line's data becomes at a leanness (`buildDisplay` writes it for each); `dated`: the main
 * route's lines with their days under the amount. */
export function leanEdge(data: Record<string, unknown>, lean: Lean, dated = false): EdgeWords {
  if (dated && data.dated) return (data.dated as EdgeWords[])[lean]!;
  return (lean === 0 ? data.fuller : (data.leaner as unknown[] | undefined)?.[lean - 1]) as EdgeWords;
}

/** A line's words as drawn, how far above the line they stand, and a fan's comb for them. */
export interface EdgeWords {
  label: string;
  labelDy: number;
  turn?: number;
  stubOffset?: number;
}

/** Width of an edge amount label (13px monospace, with its background padding): its widest line's. */
export function labelWidth(label: string): number {
  return Math.max(...label.split("\n").map((l) => l.length)) * 8 + 6;
}
/** Its height, likewise. */
export function labelHeight(label: string): number {
  return CAPTION_UNITS * label.split("\n").length + 5;
}

const max = (...xs: bigint[]): bigint => xs.reduce((a, b) => (b > a ? b : a));
/** Larger first (for sorts). */
const desc = (a: bigint, b: bigint): number => (b > a ? 1 : b < a ? -1 : 0);

function basis(t: Trace, n: MNode): "fact" | "inference" | "attribution" | "none" {
  if (!n.lead) return n.entity ? "attribution" : "none";
  const lead = t.leads[n.lead.index];
  return lead ? lead.claim.kind : "none";
}

/** The picture a label gives a point (lib/glyphs.ts). */
export const signAt = (t: Trace, n: MNode): Sign | null => signOf(drawnStyle(t, n), n.category, basis(t, n) === "attribution");
/** Of several drawn as one: the one they share. */
function signOfAll(t: Trace, members: readonly MNode[]): Sign | null {
  const first = members[0] ? signAt(t, members[0]) : null;
  return members.every((m) => signAt(t, m) === first) ? first : null;
}
const signClass = (s: Sign | null) => (s ? `sign-${s}` : "");

/** A name without the short address at its end that stands for `id`, however long that is written. */
export function withoutId(name: string, id: string): string {
  const m = /^(.+?) (\S+)…(\S+)$/.exec(name);
  return m && id.startsWith(m[2]!) && id.endsWith(m[3]!) ? m[1]! : name;
}

/** Share of the traced amount as a fraction, for sizes only (from integers; never shown). */
function sizeShare(part: bigint, total: bigint): number {
  if (total <= 0n) return 0;
  const p = part > total ? total : part < 0n ? 0n : part;
  return Number((p * 1_000_000_000_000n) / total) / 1e12;
}

function nodeSize(equiv: bigint, seedAmount: bigint): number {
  return Math.round(24 + 34 * Math.sqrt(sizeShare(equiv, seedAmount)));
}

/** The arrowhead's width in pixels for a line `width` thick: a little wider than the line, so a
 * thick line gets a slim head and not a large one (the owner's choice, ADR-0041). */
export function arrowWidth(width: number): number {
  return 1.6 * width + 9;
}

/** The "arrow-scale" that draws `arrowWidth(width)`: Cytoscape sizes heads from the line's width
 * (about 0.3 × max((width × 13.37)^0.9, 29) pixels at scale 1). */
export function arrowScale(width: number): number {
  return Math.round((arrowWidth(width) / 0.3 / Math.max(Math.pow(width * 13.37, 0.9), 29)) * 1000) / 1000;
}

function edgeWidth(equiv: bigint, seedAmount: bigint): number {
  return Math.round((1.25 + 9 * Math.sqrt(sizeShare(equiv, seedAmount))) * 10) / 10;
}

/** The traced amount at a node, as a seed equivalent: what passed through it, or what ended
 * there if more. A node where part of the funds stopped but more moved on shows the larger. */
export function nodeEquiv(n: MNode): bigint {
  return max(n.lead?.equiv ?? 0n, n.equivIn, n.equivOut);
}

/** The same in the node's own asset (for its label). */
export function nodeAmount(n: MNode): bigint {
  return max(n.leadAmount, n.amountIn, n.amountOut);
}

/** A point's amount for its caption: the start of the trace received the traced amount, so it
 * is captioned with it (before: the start read "1,995.64 USDT" where everything else said
 * 2,000: what moved on from it is less by the small branches and fees, which the accounting
 * lists). Any other point: `nodeAmount`. */
export function startAmount(t: Trace, n: MNode): bigint {
  const amount = nodeAmount(n);
  if (!n.seed || !n.asset || assetKey(n.asset) !== assetKey(t.seedAsset)) return amount;
  return max(amount, seedAmountAt(t, n));
}

/** "1.20 ETH", or "1.20 ETH + 300.00 USDT" for transfers in several assets. Bitcoin lines
 * carry the number only (one asset; the legend and the PNG say BTC). */
function amountsLabel(xs: { asset: MAsset; amount: bigint }[], unit = true): string {
  return groupByAsset(xs)
    .map((x) => `${formatUnitsShort(x.amount, x.asset.decimals)}${unit ? ` ${x.asset.symbol}` : ""}`)
    .join(" + ");
}

/** Every route by which the traced funds reached a lead from the start: the lead and all
 * its ancestors (forward: what sent funds to it, transitively; backward: what it funded on
 * the way to the start). Siblings of the same transactions are not on it. */
export function leadPath(view: AnyTrace, leadIndex: number): { nodes: Set<string>; edges: Set<string> } {
  const t = toTrace(view);
  const nodes = new Set<string>();
  const edges = new Set<string>();
  const start = nodeForLead(t, leadIndex);
  if (!t.leads[leadIndex] || !start) return { nodes, edges };
  const forward = t.direction === "forward";
  // Edges by the node they lead back from.
  const back = new Map<string, MEdge[]>();
  for (const e of t.graph.edges) {
    if (e.source === e.target) continue;
    const from = forward ? e.target : e.source;
    (back.get(from) ?? back.set(from, []).get(from)!).push(e);
  }
  const queue = [start.id];
  nodes.add(start.id);
  while (queue.length) {
    const id = queue.pop()!;
    for (const e of back.get(id) ?? []) {
      edges.add(e.id);
      const next = forward ? e.source : e.target;
      if (!nodes.has(next)) {
        nodes.add(next);
        queue.push(next);
      }
    }
  }
  addCrossLinks(t, leadIndex, nodes, edges);
  return { nodes, edges };
}

/** A lead at a bridge: its cross-chain links belong to what is shown for it (where the bridge's
 * records send these funds on). */
function addCrossLinks(t: Trace, leadIndex: number, nodes: Set<string>, edges: Set<string>) {
  for (const e of t.graph.edges) {
    if (e.cross?.lead !== leadIndex) continue;
    edges.add(e.id);
    nodes.add(e.target);
  }
}

/** The main route from a lead back to the start: at each step the largest transfer on the
 * lead's path. This is what must be drawn to show the lead; other routes are drawn if large
 * enough (tiny side transfers of the same transactions would only add clutter). */
export function leadSpine(view: AnyTrace, leadIndex: number): { nodes: Set<string>; edges: Set<string> } {
  const t = toTrace(view);
  const path = leadPath(t, leadIndex);
  const nodes = new Set<string>();
  const edges = new Set<string>();
  const start = nodeForLead(t, leadIndex);
  if (!start) return { nodes, edges };
  const forward = t.direction === "forward";
  let cur = start.id;
  nodes.add(cur);
  for (;;) {
    const back = t.graph.edges.filter(
      (e) => path.edges.has(e.id) && e.source !== e.target && (forward ? e.target === cur : e.source === cur),
    );
    if (back.length === 0) break;
    const e = back.reduce((a, b) => (b.equiv > a.equiv ? b : a));
    const next = forward ? e.source : e.target;
    edges.add(e.id);
    if (nodes.has(next)) break;
    nodes.add(next);
    cur = next;
  }
  addCrossLinks(t, leadIndex, nodes, edges);
  return { nodes, edges };
}

/** The graph node where a lead ends (several leads can end at one address). */
export function nodeForLead(view: AnyTrace, leadIndex: number): MNode | undefined {
  const t = toTrace(view);
  const at = t.graph.nodes.find((n) => n.lead && (n.lead.index === leadIndex || n.lead.others.includes(leadIndex)));
  if (at) return at;
  // Money counted at another start (ADR-0095) is no end at a point: it is shown at the start
  // it reached, by that start's address (in the lead's asset), else its transaction.
  const l = t.leads[leadIndex];
  if (!l || !isAtStart(l)) return undefined;
  const same = (n: MNode) => n.asset === null || n.asset.contract === l.asset.contract;
  return (
    t.graph.nodes.find((n) => n.address !== null && n.address === l.address && same(n)) ??
    t.graph.nodes.find((n) => n.kind === "transaction" && n.txid !== null && n.txid === l.txid)
  );
}

export function edgeById(view: AnyTrace, id: string): MEdge | undefined {
  return toTrace(view).graph.edges.find((e) => e.id === id);
}

export function nodeById(view: AnyTrace, id: string): MNode | undefined {
  return toTrace(view).graph.nodes.find((n) => n.id === id);
}

// ---- display graph ----------------------------------------------------------------------

export interface DisplayOptions {
  /** Hide flows below this share of the traced amount (basis points). */
  minShareBp: number;
  /** Group small leaf branches and collapse plain chains. */
  simplify: boolean;
  /** The answer's route (ADR-0116): its lines carry their dates and it is marked for the layout. */
  main?: { nodes: ReadonlySet<string>; edges: ReadonlySet<string> };
  /** Only that route point by point, with the ends right beside it; what else leaves it is gathered
   * where it leaves and opens one route at a time (`routeBundles`). Only with `simplify` and `main`. */
  mainOnly?: boolean;
  /** Draw who paid beside a trace of one point (the board; a report prints the payment in words). */
  payer?: boolean;
  /** Group, chain and bundle ids the user expanded. */
  expanded: ReadonlySet<string>;
  /** Report node ids that must stay visible and ungrouped (revealed lead routes). */
  keep: ReadonlySet<string>;
  /** Report edge ids drawn whatever their size (revealed lead routes). */
  keepEdges: ReadonlySet<string>;
  /** Points the investigator's workspace leaves out (ADR-0073: `leftOut` in lib/workspace.ts):
   * never drawn, whatever `keep` says. */
  leftOut?: ReadonlySet<string>;
  /** Points whose onward branch the investigator hid: no transfer on from them is drawn (what
   * moved on is written on them, as for flows hidden by size). */
  cut?: ReadonlySet<string>;
  /** Points the investigator hid themselves (ADR-0146, in `leftOut` too): what went to them is
   * written on the point it left. */
  gone?: ReadonlySet<string>;
  /** Points the investigator had drawn as one (ADR-0146). */
  gather?: readonly (readonly string[])[];
}

export interface DisplayGroup {
  id: string;
  kind: "group" | "chain" | "bundle";
  /** Report node ids it stands for, largest first. */
  members: string[];
  /** Traced value entering the group, as a seed equivalent (shares and sizes). */
  equiv: bigint;
  /** Chains: traced value leaving the last address (the rest left in hidden branches or
   * went to fees), as a seed equivalent. Groups and bundles: same as `equiv`. */
  equivOut: bigint;
  /** The same in the transfers' own assets. */
  amounts: { asset: MAsset; amount: bigint }[];
  amountsOut: { asset: MAsset; amount: bigint }[];
  styleKey: NodeStyleKey;
  /** Bundles: how many of its points a label names. */
  labelled?: number;
  /** Bundles beside the main route alone: how many of its points money ended at. */
  ends?: number;
  /** Gathered by the investigator (`gather`), not by the drawing. */
  own?: boolean;
}

export interface Display {
  elements: ElementDefinition[];
  /** Report node id → displayed node id (itself, a group or a chain). */
  nodeOf: Map<string, string>;
  /** Report edge id → displayed edge id (edges inside a collapsed run map to its line). */
  edgeOf: Map<string, string>;
  /** Displayed edge id → the report edges it actually draws (its own transfers only). */
  edgeMembers: Map<string, string[]>;
  groups: Map<string, DisplayGroup>;
  /** Report nodes not drawn because their flows are below the threshold. */
  hidden: number;
  /** Report nodes not linked to the start by any flow (cannot be drawn at any setting). */
  unlinked: number;
  /** Report nodes the workspace leaves out (hidden by the investigator, ADR-0073). */
  leftOut: number;
  /** What leaves a drawn point and is too little for a bundle of its own beside the main route: the
   * bundle's id (opened like any other) and how many points it is, by the drawn point that says so. */
  noted: Map<string, { id: string; points: number }>;
  /** Only the main route is drawn, the rest gathered (`DisplayOptions.mainOnly`). */
  mainOnly: boolean;
  /** Report nodes drawn individually. */
  shown: number;
  total: number;
}

const GATHER = "gather:";
/** A point the investigator had several drawn as (ADR-0146). */
export const isGathered = (id: string) => id.startsWith(GATHER);
/** One of the points a gathered point stands for: what `ungather` in lib/workspace.ts takes. */
export const gatheredWith = (id: string) => id.slice(GATHER.length);
const isGroupId = (id: string) => isGathered(id) || id.startsWith("group:") || id.startsWith("chain:") || isBundleId(id);
export { isGroupId };

/** The part of an amount going into the points of `inside` that has not been in one of them before: money that went
 * from one through a point between them into another is one money, counted once. What went on from a point is taken
 * from all that came in there in proportion. */
function firstTime(edges: readonly MEdge[], inside: Set<string>, toward: (e: MEdge) => string, away: (e: MEdge) => string) {
  const ONE = 10n ** 12n;
  // How much of what each other point got had been inside, in parts of ONE.
  const been = new Map<string, bigint>();
  const at = (id: string) => (inside.has(id) ? ONE : (been.get(id) ?? 0n));
  const into = new Map<string, MEdge[]>();
  for (const e of edges) if (e.source !== e.target && !inside.has(away(e))) (into.get(away(e)) ?? into.set(away(e), []).get(away(e))!).push(e);
  // Each round carries it one step further; money that goes in circles settles, so the rounds have an end.
  for (let round = 0, changed = true; changed && round < 200; round++) {
    changed = false;
    for (const [id, es] of into) {
      const all = es.reduce((s, e) => s + e.equiv, 0n);
      const now = all > 0n ? es.reduce((s, e) => s + e.equiv * at(toward(e)), 0n) / all : 0n;
      if (now !== at(id)) {
        been.set(id, now);
        changed = true;
      }
    }
  }
  return (n: bigint, e: MEdge) => (n * (ONE - at(toward(e)))) / ONE;
}

export function buildDisplay(view: AnyTrace, o: DisplayOptions): Display {
  const t = toTrace(view);
  const fwd = t.direction === "forward";
  const seedAmount = t.seedAmount;
  const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
  const away = (e: MEdge) => (fwd ? e.target : e.source);
  const toward = (e: MEdge) => (fwd ? e.source : e.target);
  const share = (equiv: bigint) => Number(shareBasisPoints(equiv, seedAmount));

  // 1. Hide small flows, then keep what is still connected to the seed. What the workspace
  //    leaves out is not drawn at all, nor anything on from a point whose branch is hidden.
  const out = o.leftOut ?? new Set<string>();
  const cut = o.cut ?? new Set<string>();
  const kept = t.graph.edges.filter(
    (e) =>
      (share(e.equiv) >= o.minShareBp || o.keepEdges.has(e.id)) &&
      !out.has(e.source) &&
      !out.has(e.target) &&
      (e.source === e.target || !cut.has(toward(e))),
  );
  const visible = new Set<string>();
  // Start points too: a trace of every output of a large batch has many small ones. Keep
  // those with a large enough flow or amount, and always at least the largest.
  const touched = new Set(kept.flatMap((e) => [e.source, e.target]));
  const seeds = t.graph.nodes.filter((n) => n.seed).sort((a, b) => desc(nodeEquiv(a), nodeEquiv(b)));
  const queue = seeds
    .filter((n, i) => i === 0 || touched.has(n.id) || share(nodeEquiv(n)) >= o.minShareBp || o.keep.has(n.id))
    .map((n) => n.id);
  queue.forEach((id) => visible.add(id));
  // A point kept while a followed trace was on the board (ADR-0074) goes with that trace.
  const keep = [...o.keep].filter((id) => byId.has(id) && !out.has(id));
  keep.forEach((id) => visible.add(id));
  queue.push(...keep);
  while (queue.length) {
    const id = queue.shift()!;
    for (const e of kept) {
      if (e.source === e.target || toward(e) !== id) continue;
      const next = away(e);
      if (!visible.has(next)) {
        visible.add(next);
        queue.push(next);
      }
    }
  }
  let edges = kept.filter((e) => visible.has(e.source) && visible.has(e.target));
  // Nodes no flow links to the start, whatever the threshold (should not happen; counted
  // apart so the notice never blames the slider for them).
  const linked = new Set(t.graph.nodes.filter((n) => n.seed).map((n) => n.id));
  for (let grew = true; grew; ) {
    grew = false;
    for (const e of t.graph.edges) {
      if (linked.has(toward(e)) && !linked.has(away(e))) {
        linked.add(away(e));
        grew = true;
      }
    }
  }

  // Children (away from the seed) and parents, ignoring self-transfers.
  const children = new Map<string, MEdge[]>();
  const parents = new Map<string, MEdge[]>();
  const tie = () => {
    children.clear();
    parents.clear();
    for (const e of edges) {
      if (e.source === e.target) continue;
      (children.get(toward(e)) ?? children.set(toward(e), []).get(toward(e))!).push(e);
      (parents.get(away(e)) ?? parents.set(away(e), []).get(away(e))!).push(e);
    }
  };
  tie();

  const nodeOf = new Map<string, string>();
  const groups = new Map<string, DisplayGroup>();
  const noted: Display["noted"] = new Map();
  let notedPoints = 0;
  const mainOnly = o.simplify && o.mainOnly === true && o.main !== undefined;
  const bundleOf = (id: string, members: string[], apart = false): DisplayGroup => {
    members.sort((a, b) => desc(nodeEquiv(byId.get(a)!), nodeEquiv(byId.get(b)!)));
    const inside = new Set(members);
    const first = apart ? firstTime(edges, inside, toward, away) : (n: bigint) => n;
    const into = edges
      .filter((e) => inside.has(away(e)) && !inside.has(toward(e)))
      .map((e) => ({ asset: e.asset, equiv: first(e.equiv, e), amount: first(e.amount, e) }))
      .filter((e) => e.amount > 0n || e.equiv > 0n);
    const equiv = into.reduce((s, e) => s + e.equiv, 0n);
    const amounts = groupByAsset(into.map((e) => ({ asset: e.asset, amount: e.amount })));
    const labelled = members.filter((m) => byId.get(m)!.entity && byId.get(m)!.category !== "unknown_service").length;
    return { id, kind: "bundle", members, equiv, equivOut: equiv, amounts, amountsOut: amounts, styleKey: "address", labelled };
  };

  // What the investigator gathered comes first: a point of it is in no other group.
  const gathered = new Set<string>();
  for (const ids of o.gather ?? []) {
    const members = ids.filter((id) => visible.has(id) && !byId.get(id)!.seed && !gathered.has(id));
    if (members.length < 2) continue;
    const id = `${GATHER}${ids[0]}`;
    groups.set(id, { ...bundleOf(id, members, true), own: true });
    for (const m of members) {
      nodeOf.set(m, id);
      gathered.add(m);
    }
  }

  if (mainOnly) {
    // The main route, the ends right beside it, every warning's route, what is kept and what was
    // opened; the rest in bundles, the smallest said in words on the point they leave.
    const drawn = new Set([...beside(t, o.main!.nodes), ...keep, ...gathered].filter((id) => visible.has(id)));
    const worth = (id: string) => byId.get(id)!.lead?.equiv ?? 0n;
    const small: string[] = [];
    for (const [id, { at, members }] of routeBundles(visible, drawn, parents, toward, worth, o.expanded)) {
      const g = bundleOf(id, members);
      const ends = members.filter((m) => byId.get(m)!.lead).length;
      if (ends === 0 || share(g.equiv) < (g.labelled ? NOTED_LABELLED_BP : NOTED_BP)) {
        noted.set(at, { id, points: members.length });
        small.push(...members);
      } else {
        members.forEach((m) => nodeOf.set(m, id));
        groups.set(id, { ...g, ends });
      }
    }
    for (const id of small) visible.delete(id);
    notedPoints = small.length;
    // A small payment from what is gathered to another point drawn is not drawn either.
    const apart = (e: MEdge) => {
      if (gathered.has(e.source) || gathered.has(e.target)) return false;
      const [a, b] = [nodeOf.get(e.source), nodeOf.get(e.target)];
      return (a !== undefined || b !== undefined) && a !== b && share(e.equiv) < NOTED_BP && !groups.get(nodeOf.get(away(e)) ?? "")?.id.startsWith(bundleAt(toward(e)));
    };
    edges = edges.filter((e) => visible.has(e.source) && visible.has(e.target) && !apart(e));
    tie();
  }

  const weak = weakLabelled(t);
  if (o.simplify) {
    // 2. Group leaf branches: same parent, same kind, many of them.
    for (const [parent, out] of children) {
      const leaves = new Map<string, MEdge[]>();
      for (const e of out) {
        const c = away(e);
        const n = byId.get(c);
        if (!n || n.seed || nodeOf.has(c) || o.keep.has(c) || children.has(c) || (parents.get(c)?.length ?? 0) !== 1) continue;
        // Beside the main route alone, ends that read the same are one point; those a label names
        // only with others of that name, known as surely.
        const key = mainOnly && n.entity && n.category !== "unknown_service" ? `${nodeStyleKey(n)} ${n.entity}${namedByWeak(weak, n) ? " low" : ""}` : nodeStyleKey(n);
        (leaves.get(key) ?? leaves.set(key, []).get(key)!).push(e);
      }
      for (const [key, list] of leaves) {
        if (list.length <= (mainOnly ? STACK_OVER : GROUP_OVER)) continue;
        const id = `group:${parent}:${key}`;
        if (o.expanded.has(id)) continue;
        list.sort((a, b) => desc(a.equiv, b.equiv));
        const members = mainOnly ? list : list.slice(GROUP_KEEP);
        const equiv = members.reduce((s, e) => s + e.equiv, 0n);
        const amounts = groupByAsset(members.map((e) => ({ asset: e.asset, amount: e.amount })));
        groups.set(id, {
          id,
          kind: "group",
          members: members.map(away),
          equiv,
          equivOut: equiv,
          amounts,
          amountsOut: amounts,
          styleKey: nodeStyleKey(byId.get(away(members[0]!))!),
        });
        members.forEach((e) => nodeOf.set(away(e), id));
      }
    }

    // 3. Collapse runs of plain pass-through addresses.
    const wholeMain = mainOnly && o.main!.nodes.size <= MAIN_WHOLE;
    const plain = (id: string) => {
      const n = byId.get(id);
      return (
        !!n &&
        !(wholeMain && o.main!.nodes.has(id)) &&
        !n.seed &&
        !n.lead &&
        !n.entity &&
        n.kind === "address" &&
        !nodeOf.has(id) &&
        (parents.get(id)?.length ?? 0) === 1 &&
        (children.get(id)?.length ?? 0) === 1
      );
    };
    for (const id of visible) {
      if (!plain(id)) continue;
      const up = toward(parents.get(id)![0]!);
      if (plain(up)) continue; // not the start of a run
      const run = [id];
      let cur = id;
      for (;;) {
        const next = away(children.get(cur)![0]!);
        if (!plain(next)) break;
        run.push(next);
        cur = next;
      }
      if (run.length < CHAIN_MIN) continue;
      const cid = `chain:${run[0]}`;
      if (o.expanded.has(cid)) continue;
      const first = parents.get(run[0]!)![0]!;
      const last = children.get(run[run.length - 1]!)![0]!;
      groups.set(cid, {
        id: cid,
        kind: "chain",
        members: run,
        equiv: first.equiv,
        equivOut: last.equiv,
        amounts: [{ asset: first.asset, amount: first.amount }],
        amountsOut: [{ asset: last.asset, amount: last.amount }],
        styleKey: "address",
      });
      run.forEach((m) => nodeOf.set(m, cid));
    }
  }

  // 4. Emit nodes.
  const elements: ElementDefinition[] = [];
  /** Traced value moving on from each drawn node (forward: out of it; backward: into it),
   * as a seed equivalent and in its own asset. */
  const onward = new Map<string, { equiv: bigint; amount: bigint; asset: MAsset | null }>();
  let shown = 0;
  /** Beside the main route alone, how much of the traced money an end holds, as the lists say it. */
  const percent = (equiv: bigint) => (mainOnly ? ` ${formatShare(equiv, t.shareBase)}` : "");
  // Endpoints often share a name ("Likely service"): a short id tells them apart, longer only
  // where two drawn under the same name would read the same.
  const ids = distinctShortIds(
    [...visible]
      .filter((id) => !nodeOf.has(id) && byId.get(id)!.entity)
      .map((id) => {
        const n = byId.get(id)!;
        return { key: id, id: n.address ?? n.txid ?? id, group: clipName(n.label) };
      }),
  );
  const traceName = traceNames(t);
  // In a large graph what is off the main routes is drawn quietly where it is seen whole.
  const mainOnes = t.graph.nodes.length > LARGE_GRAPH_NODES ? mainRoutes(t) : null;
  const quiet = (id: string) => mainOnes !== null && !mainOnes.has(id);
  for (const id of visible) {
    if (nodeOf.has(id)) continue;
    nodeOf.set(id, id);
    const n = byId.get(id)!;
    const styleKey = nodeStyleKey(n);
    const b = basis(t, n);
    // The traced transaction (all-outputs traces) stands for the whole traced amount,
    // including outputs too small to follow.
    const whole = n.seed && n.kind === "transaction";
    const equiv = whole ? seedAmountAt(t, n) : nodeEquiv(n);
    const amount = whole ? seedAmountAt(t, n) : startAmount(t, n);
    if (!whole)
      onward.set(id, { equiv: fwd ? n.equivOut : n.equivIn, amount: fwd ? n.amountOut : n.amountIn, asset: n.asset });
    shown++;
    const text = `${nodeAmountText(n, amount)}${n.lead && !n.seed && n.lead.equiv === equiv ? percent(equiv) : ""}`;
    // A court caption is its first words on the graph, the whole caption in the details
    // (ADR-0068); the short id under it tells points with one name apart.
    // A point of a trace the person followed on (ADR-0074) carries that trace's number.
    // Once, where that trace begins: on every name of it the number was most of what was read (ADR-0188).
    const begins = n.followed !== undefined && (parents.get(id) ?? []).some((e) => byId.get(e.source === id ? e.target : e.source)?.followed !== n.followed);
    const mark = begins ? `${traceMark(n.followed!)} ` : "";
    // Where two points read the same, the name already ends in the short address that tells them
    // apart: it is not printed a second time under it. The start has its label's name under the
    // word, where another point has its short address (one line more would widen every column).
    // A shared name too long to show that address beside it keeps its own words, and the address
    // stands under it as under any labelled point: three points all reading "Addresses on the
    // affidavit's tr…" could not be told apart. One line
    // holding both would widen the column, and a report's graph with it.
    const told = traceName.get(n.id);
    const shortIdOf = ids.get(id);
    const toldId = told !== undefined && shortIdOf !== undefined && told.includes(shortIdOf);
    const idTold = toldId && told === clipName(told);
    // A name from a label of low confidence says so, as every list does (ADR-0083).
    const low = namedByWeak(weak, n);
    const said = (x: string) => drawnName(x, low);
    const own = said(toldId && !idTold ? shortLabel(n.label) : (told ?? shortLabel(n.label)));
    // The start says which address or transaction it is beside the word, in few enough
    // characters for one line: a line more under it moved the columns of a fitted graph.
    const startId = n.address ?? n.txid;
    // A labelled start says it too, its label's name on the line under it.
    // A point named only by what it is ("Likely service (busy wallet)") says which one beside
    // the name, in place of the bracket the details repeat: five points reading the same could
    // not be told apart.
    // A name too long for that on one line keeps its address under it, as a labelled point does.
    const bare = (x: string) => x.replace(/\s*\([^)]*\)|, owner [a-z]*…?/, "");
    const beside = toldId ? bare(told!) : `${bare(own)} ${shortIdOf}`;
    const kindOnly =
      !n.seed && n.category === "unknown_service" && n.address !== null && n.address !== undefined && shortIdOf !== undefined && beside.length <= KIND_AND_ID;
    const which = kindOnly ? beside : own;
    // In the whole caption a labelled start keeps the word alone on its line, its label under it and
    // its address under that: beside the word the address widened the column, and a report's graph
    // with it onto a page of its own.
    const startName = startId ? `Start ${shortId(startId, 4, 4)}` : "Start";
    const name = n.seed ? startName : mark + which;
    // Its label's name without the address `traceNames` adds where two points share a name: the
    // address stands on its own line already, and is said once.
    const startOwn = told !== undefined && startId ? said(withoutId(told, startId)) : own;
    const labelledStart = n.seed && n.entity && startId ? `Start\n${startOwn}\n${shortId(startId, 4, 4)}\n${text}` : null;
    const spokenName = n.followed !== undefined ? `${n.label} (trace ${n.followed}, followed on by you)` : n.label;
    elements.push({
      group: "nodes",
      data: {
        id,
        label: labelledStart ?? (n.entity && !idTold && !kindOnly ? `${name}\n${n.seed ? own : ids.get(id)!}\n${text}` : `${name}\n${text}`),
        // Its name and amount alone, for a view too small for whole captions (lib/graphFit.ts).
        short: `${name}\n${text}`,
        // What the keyboard walk says: the full name, and the marks the drawing shows only as a
        // border (basis) or a colour (kind, category), in their visible words.
        said: nodeSpoken(t, n, n.entity ? `${spokenName}\n${ids.get(id)!}\n${text}` : `${spokenName}\n${text}`),
        size: nodeSize(equiv, seedAmount),
        // Whether a label names it, a warning first: its caption goes before a plain address's.
        named: DANGER.has(styleKey) ? 2 : n.entity && n.category !== "unknown_service" ? 1 : 0,
        isLead: n.lead ? 1 : 0,
        // What ended here: a large end is never drawn pale beside the route chosen (`markPath`).
        ...(n.lead ? { ended: Number(n.lead.equiv) } : {}),
        ...(o.main?.nodes.has(id) ? { main: fwd ? 1 : -1 } : {}),
      },
      classes: [
        styleKey,
        n.lead ? "lead" : "",
        // Not followed, at an address a label names: in the colour of its bar, so the end the
        // answer leads with is not the palest point of its graph.
        drawnStyle(t, n) === "labelled" ? "stop-labelled" : "",
        signClass(signAt(t, n)),
        b,
        n.cross ? `cross-${n.cross.status}` : "",
        cut.has(id) ? "cut" : "",
        n.followed !== undefined ? "followed" : "",
        quiet(id) && !n.seed ? "quiet" : "",
      ]
        .filter(Boolean)
        .join(" "),
    });
  }
  const likelyServices = t.graph.nodes.filter(likelyService).length;
  for (const g of groups.values()) {
    if (g.kind === "chain")
      onward.set(g.id, { equiv: g.equiv, amount: g.amounts[0]?.amount ?? 0n, asset: g.amounts.length === 1 ? g.amounts[0]!.asset : null });
    const label =
      g.kind === "chain"
        ? `${g.members.length} addresses in a row`
        : g.own
          ? `${g.members.length} ${t.chain === "bitcoin" ? "addresses" : "points"}\ngathered by you`
          : g.kind === "bundle"
            ? `+${g.members.length} ${t.chain === "bitcoin" ? "addresses" : "points"}`
            : mainOnly
              ? stackName(g.members.map((m) => byId.get(m)!), g.styleKey, weak, likelyServices)
              : `${g.members.length} more: ${NODE_STYLES[g.styleKey].name.toLowerCase()}`;
    const services = g.kind === "bundle" ? g.members.filter((m) => likelyService(byId.get(m)!)).length : 0;
    const inside = [g.labelled ? `${g.labelled} named` : "", services > 0 ? `${services} likely ${services === 1 ? "service" : "services"}` : ""].filter(Boolean).join(", ");
    // A share beside some of a kind reads as the kind's whole share, which the answer says (62.62% beside 78.04%). A bundle's
    // arrow has its amount.
    const part = g.kind === "group" && g.members.every((m) => likelyService(byId.get(m)!)) && g.members.length < likelyServices;
    const worth = mainOnly && g.kind === "bundle" ? "" : `\n${amountsLabel(g.amounts)}${part ? "" : percent(g.equiv)}`;
    elements.push({
      group: "nodes",
      data: {
        id: g.id,
        label: `${label}${worth}${inside ? `\n${inside}` : ""}`,
        ...(g.kind === "bundle" ? { short: `${label}\n${amountsLabel(g.amounts)}` } : {}),
        size: nodeSize(g.equiv, seedAmount),
        // How much its ends hold together: a group with more than the chosen end is not dimmed beside it.
        mass: Number(g.equiv),
        isLead: 0,
        ...(o.main && g.members.some((m) => o.main!.nodes.has(m)) ? { main: fwd ? 1 : -1 } : {}),
      },
      classes: [g.styleKey, g.kind === "bundle" ? "group bundle" : g.kind, g.kind === "group" ? signClass(signOfAll(t, g.members.map((m) => byId.get(m)!))) : ""].filter(Boolean).join(" "),
    });
  }

  // 5. Emit edges. Transfers between the same two drawn nodes (several transactions, or
  //    members of a group or chain) are drawn as one combined edge with their total.
  const edgeOf = new Map<string, string>();
  interface Merged {
    source: string;
    target: string;
    equiv: bigint;
    amounts: { asset: MAsset; amount: bigint }[];
    members: MEdge[];
  }
  const merged = new Map<string, Merged>();
  for (const e of edges) {
    const s = nodeOf.get(e.source)!;
    const tg = nodeOf.get(e.target)!;
    if (s === tg && isGroupId(s)) {
      // Inside a chain: highlight maps to the chain node's incoming edge (set below).
      continue;
    }
    const key = `${s}|${tg}`;
    const m = merged.get(key) ?? merged.set(key, { source: s, target: tg, equiv: 0n, amounts: [], members: [] }).get(key)!;
    // An address paying itself again and again moves the same coins each time: the total
    // is the largest single move, not the sum.
    if (s === tg) {
      if (e.equiv > m.equiv) {
        m.equiv = e.equiv;
        m.amounts = [{ asset: e.asset, amount: e.amount }];
      }
    } else {
      m.equiv += e.equiv;
      m.amounts = groupByAsset([...m.amounts, { asset: e.asset, amount: e.amount }]);
    }
    m.members.push(e);
  }
  const busy = merged.size > BUSY_EDGES;
  const edgeMembers = new Map<string, string[]>();
  // Where several edges meet at one node, their amounts would pile up there: put the label
  // at the other, unshared end (by each source for a fan-in, by each target for a fan-out).
  const inDeg = new Map<string, number>();
  const outDeg = new Map<string, number>();
  for (const m of merged.values()) {
    if (m.source === m.target) continue;
    inDeg.set(m.target, (inDeg.get(m.target) ?? 0) + 1);
    outDeg.set(m.source, (outDeg.get(m.source) ?? 0) + 1);
  }
  // A line's amount is in the asset of the point it leaves (shown on that point), so it
  // carries no unit, as for Bitcoin; lines out of a swap, or with several assets, say theirs.
  const unitNeeded = (m: Merged) => {
    if (m.amounts.length !== 1) return true;
    const from = byId.get(m.members[0]!.source);
    return !from?.asset || assetKey(from.asset) !== assetKey(m.amounts[0]!.asset);
  };
  // A cross-chain link says how far it is known instead of an amount (the amount is on the
  // point it leads to); links of different outcomes drawn as one line (into a group) say so.
  const crossOf = (m: Merged): CrossStatus | "mixed" | null => {
    const statuses = new Set<CrossStatus>();
    for (const e of m.members) {
      if (e.role.role !== "bridge") return null;
      statuses.add(e.role.status);
    }
    return statuses.size === 1 ? [...statuses][0]! : "mixed";
  };
  // What each drawn point's caption says, to know which amounts a line repeats.
  const captionOf = new Map(elements.map((el) => [String(el.data.id), String(el.data.label).split("\n")]));
  /** The day of a line's transfers, or the first and the last. */
  const daysOf = (m: Merged): string => {
    const times = m.members.flatMap((e) => (e.time === null ? [] : [e.time])).sort((a, b) => a - b);
    if (times.length === 0) return "";
    const [first, last] = [formatUtcDate(times[0]!), formatUtcDate(times[times.length - 1]!)];
    return first === last ? first : `${first} to\n${last}`;
  };
  const isMain = (m: Merged) => o.main !== undefined && m.source !== m.target && m.members.some((e) => o.main!.edges.has(e.id));
  /** The words on a line. `lean` (lib/graphFit.ts: a graph that needs the room to be read whole):
   * 1 writes how many transfers it stands for under the amount, 2 also leaves out an amount that
   * one of its two points already says. Pointing at the line, or choosing it, shows all of it. */
  const labelOf = (m: Merged, lean = 0) => {
    const cross = crossOf(m);
    if (cross)
      return (cross === "mixed" ? "bridge: several outcomes" : CROSS_SHORT[cross]) + (m.members.length > 1 ? ` (${m.members.length} transfers)` : "");
    const amounts = amountsLabel(m.amounts, unitNeeded(m));
    if (lean > 0 && m.source !== m.target) {
      const said = [m.source, m.target].some((id) => captionOf.get(id)?.some((l) => l === amounts || l.startsWith(`${amounts} `)));
      const several = m.members.length > 1 ? `(${m.members.length} tx)` : "";
      return [lean > 1 && said ? "" : amounts, several].filter(Boolean).join("\n");
    }
    return (
      amounts +
      (m.members.length > 1 ? (m.source === m.target ? `, to itself ${m.members.length} times` : ` (${m.members.length} tx)`) : "")
    );
  };
  // A fan's stubs are as long as its widest amount needs: the amount sits between the
  // node and the trunk, never over the node or across the trunk.
  const sizeOf = new Map<string, number>();
  for (const el of elements) if (el.group === "nodes") sizeOf.set(String(el.data.id), Number(el.data.size ?? 30));
  const fanTurns = LEAN.map(() => new Map<string, number>());
  // Beside the main route alone no line is a comb's: they leave the straight route in a curve.
  if (!mainOnly) for (const m of merged.values()) for (const lean of LEAN) {
    if (m.source === m.target) continue;
    const fanTurn = fanTurns[lean]!;
    const fanIn = (inDeg.get(m.target) ?? 0) >= FAN && (outDeg.get(m.source) ?? 0) === 1;
    const fanOut = (outDeg.get(m.source) ?? 0) >= FAN && (inDeg.get(m.target) ?? 0) === 1;
    if (!fanIn && !fanOut) continue;
    const end = fanIn ? m.source : m.target;
    const need = (sizeOf.get(end) ?? 30) / 2 + STUB_GAP + labelWidth(labelOf(m, lean)) + STUB_GAP + (fanOut ? ARROW_ROOM : 0);
    const key = fanIn ? `in:${m.target}` : `out:${m.source}`;
    fanTurn.set(key, Math.min(MAX_TURN, Math.max(fanTurn.get(key) ?? (lean > 0 ? LEAN_TURN : MIN_TURN), need)));
  }
  for (const [key, m] of merged) {
    const first = m.members[0]!;
    const single = m.members.length === 1 && !isGroupId(m.source) && !isGroupId(m.target);
    const id = single ? first.id : `agg|${key}`;
    m.members.forEach((e) => edgeOf.set(e.id, id));
    edgeMembers.set(
      id,
      m.members.map((e) => e.id),
    );
    const bp = share(m.equiv);
    const roles = new Set(m.members.map((e) => e.role.role));
    const peel = m.members.every((e) => e.peel);
    const loop = m.source === m.target;
    const minor = busy && bp < LABEL_MIN_BP;
    const fanIn = !mainOnly && (inDeg.get(m.target) ?? 0) >= FAN && (outDeg.get(m.source) ?? 0) === 1;
    const fanOut = !mainOnly && (outDeg.get(m.source) ?? 0) >= FAN && (inDeg.get(m.target) ?? 0) === 1;
    const width = loop ? Math.min(edgeWidth(m.equiv, seedAmount), 3) : edgeWidth(m.equiv, seedAmount);
    // Its words, and for a fan where the comb turns and where the amount sits on the stub.
    // A link to another chain says how far it is known, not a day.
    const days = crossOf(m) ? "" : daysOf(m);
    const main = isMain(m);
    // Beside the main route alone a small line's amount is read by pointing at it.
    const sideLabel = m.members.length === 1 && bp < NOTED_BP && !crossOf(m) ? "" : labelOf(m, 1);
    const wordsAt = (lean: Lean, dated = false) => {
      const label = main && (mainOnly || dated) ? [labelOf(m, mainOnly || lean > 0 ? 1 : 0), days].filter(Boolean).join("\n") : mainOnly ? sideLabel : labelOf(m, lean);
      const fanTurn = fanTurns[lean]!;
      return {
        label,
        // Clear of the line and its arrow, however thick the line is.
        labelDy: -Math.round(6 + 1.6 * width + (labelHeight(label) - labelHeight("")) / 2),
        turn: fanIn ? fanTurn.get(`in:${m.target}`) : fanOut ? -(fanTurn.get(`out:${m.source}`) ?? MIN_TURN) : undefined,
        stubOffset:
          fanIn || fanOut
            ? Math.round(
                (sizeOf.get(fanIn ? m.source : m.target) ?? 30) / 2 + STUB_GAP + (fanOut ? ARROW_ROOM : 0) + labelWidth(label) / 2,
              )
            : undefined,
      };
    };
    const drawnAs = LEAN.map((lean) => wordsAt(lean));
    const cross = crossOf(m);
    elements.push({
      group: "edges",
      data: {
        id,
        source: m.source,
        target: m.target,
        ...drawnAs[0],
        // All its words, whatever is drawn; and the same line with fewer (`leanEdges`).
        full: [labelOf(m), days].filter(Boolean).join("\n"),
        fuller: drawnAs[0],
        leaner: drawnAs.slice(1),
        ...(main && !mainOnly ? { dated: LEAN.map((lean) => wordsAt(lean, true)) } : {}),
        ...(main ? { main: 1 } : {}),
        width,
        arrowScale: arrowScale(width),
        weight: 1 + Math.round(bp / 100),
        // For ordering only (largest flows are routed first): never shown.
        amount: Number(m.equiv),
        count: m.members.length,
      },
      classes: [
        roles.size === 1 ? first.role.role : "payment",
        cross ? `cross-${cross}` : "",
        peel ? "peel" : "",
        loop ? "loop" : "",
        minor ? "minor" : "",
        !loop && fanIn ? "fan-in" : "",
        !loop && fanOut ? "fan-out" : "",
        !minor && !loop && fanIn ? "lbl-src" : "",
        !minor && !loop && fanOut ? "lbl-tgt" : "",
        m.members.some((e) => e.followed !== undefined) ? "followed" : "",
        m.members.every((e) => quiet(e.source) || quiet(e.target)) ? "quiet" : "",
      ]
        .filter(Boolean)
        .join(" "),
    });
  }
  // Funds moving on from a node by flows not drawn (hidden by the slider): say how much on
  // the node, so value never silently disappears from the drawing.
  const drawn = new Map<string, { equiv: bigint; amount: bigint }>();
  for (const m of merged.values()) {
    if (m.source === m.target) continue;
    const at = fwd ? m.source : m.target;
    const d = drawn.get(at) ?? { equiv: 0n, amount: 0n };
    d.equiv += m.equiv;
    d.amount += m.amounts.reduce((s, x) => s + x.amount, 0n);
    drawn.set(at, d);
  }
  const notable = max(1n, seedAmount / 200n);
  // What went to the points the investigator hid, by the drawn point it left.
  const toGone = new Map<string, MEdge[]>();
  if (o.gone?.size)
    for (const e of t.graph.edges) {
      const at = nodeOf.get(toward(e));
      if (at !== undefined && o.gone.has(away(e)) && !visible.has(away(e))) (toGone.get(at) ?? toGone.set(at, []).get(at)!).push(e);
    }
  for (const el of elements) {
    if (el.group !== "nodes") continue;
    const id = String(el.data.id);
    const hid = toGone.get(id);
    if (hid) el.data.label = `${el.data.label}\n+${amountsLabel(groupByAsset(hid.map((e) => ({ asset: e.asset, amount: e.amount }))), true)} hidden by you`;
    const smaller = (groups.get(id)?.members ?? [id]).reduce((k, m) => k + (noted.get(m)?.points ?? 0), 0);
    if (smaller > 0) {
      el.data.label = `${el.data.label}\n+${smaller} smaller`;
      continue;
    }
    const on = onward.get(id);
    if (!on) continue;
    const seen = drawn.get(id) ?? { equiv: 0n, amount: 0n };
    const d = { equiv: (hid ?? []).reduce((s, e) => s + e.equiv, seen.equiv), amount: (hid ?? []).reduce((s, e) => s + e.amount, seen.amount) };
    // A branch the investigator hid is said whatever its size: it was there a moment ago.
    if (on.equiv - d.equiv <= 0n || (on.equiv - d.equiv < notable && !cut.has(id))) continue;
    // In the node's own asset when it has one (always for Bitcoin), else as an equivalent.
    const text = on.asset
      ? `${formatUnitsShort(on.amount - d.amount, on.asset.decimals)} ${on.asset.symbol}`
      : `${formatUnitsShort(on.equiv - d.equiv, t.seedAsset.decimals)} ${t.seedAsset.symbol} equivalent`;
    // A branch the investigator hid says so: it comes back from the point's menu.
    el.data.label = `${el.data.label}\n+${text} hidden${cut.has(id) ? " by you" : ""}`;
  }

  // Edges inside a chain highlight as the chain's incoming edge.
  for (const e of edges) {
    if (edgeOf.has(e.id)) continue;
    const c = nodeOf.get(e.source)!;
    const incoming = [...merged.values()].find((m) => m.target === c || m.source === c);
    if (incoming) edgeOf.set(e.id, edgeOf.get(incoming.members[0]!.id)!);
  }

  const paid = o.payer ? payerElements(t) : [];
  if (paid.length > 0) {
    // Straight across, the start at the right (as a main route traced back stands).
    elements[0]!.data.main = -1;
    elements.push(...paid);
  }

  return {
    elements,
    nodeOf,
    edgeOf,
    edgeMembers,
    groups,
    hidden: t.graph.nodes.filter((n) => !visible.has(n.id) && linked.has(n.id) && !out.has(n.id)).length - notedPoints,
    unlinked: t.graph.nodes.filter((n) => !visible.has(n.id) && !linked.has(n.id)).length,
    leftOut: t.graph.nodes.filter((n) => !visible.has(n.id) && linked.has(n.id) && out.has(n.id)).length,
    noted,
    mainOnly,
    shown,
    total: t.graph.nodes.length,
  };
}

/** Who made the payment, beside a trace that got no further than the address paid: one point alone
 * is no picture of a payment. Display only: outside the traced graph, so it cannot be chosen. A
 * Bitcoin payment spent from several addresses says how many, never one picked from them. */
function payerElements(t: Trace): ElementDefinition[] {
  const start = t.starts[0];
  const at = t.graph.nodes[0];
  if (t.direction !== "forward" || t.graph.nodes.length !== 1 || t.starts.length !== 1 || !start || !at) return [];
  const p = start.payers;
  const count = p ? p.count : start.from ? 1 : 0;
  const one = p?.addresses[0] ?? start.from;
  if (count === 0 || !one) return [];
  const label = count === 1 ? `Paid by\n${shortId(one, 4, 4)}` : `Paid by\n${count} addresses`;
  const size = nodeSize(start.traced, start.traced);
  const words = `${formatUnitsShort(start.amount, t.seedAsset.decimals)} ${t.seedAsset.symbol}${start.time === null ? "" : `\n${formatUtcDate(start.time)}`}`;
  const width = edgeWidth(start.traced, start.traced);
  const drawn = { label: words, labelDy: -Math.round(6 + 1.6 * width + (labelHeight(words) - labelHeight("")) / 2) };
  return [
    { group: "nodes", data: { id: PAYER_ID, label, short: label, said: label.replaceAll("\n", " "), size, named: 0, isLead: 0, main: -1 }, classes: "address payer" },
    {
      group: "edges",
      data: { id: `${PAYER_ID}-line`, source: PAYER_ID, target: at.id, ...drawn, full: words, fuller: drawn, leaner: LEAN.slice(1).map(() => drawn), width, arrowScale: arrowScale(width), weight: 100, amount: Number(start.traced), count: 1, main: 1 },
      classes: "payment payer",
    },
  ];
}
const PAYER_ID = "payer";

/** The points drawn beside a route when only it is drawn: every start, the route, the ends right
 * beside it with a share to speak of, and the whole way to every point a warning is about and to
 * the largest end of every trace followed on from here. */
function beside(t: Trace, main: ReadonlySet<string>): Set<string> {
  const drawn = new Set([...t.graph.nodes.filter((n) => n.seed).map((n) => n.id), ...main]);
  const near = new Map<string, Set<string>>();
  for (const e of t.graph.edges)
    for (const [a, b] of [[e.source, e.target], [e.target, e.source]] as const) if (a !== b) (near.get(a) ?? near.set(a, new Set()).get(a)!).add(b);
  for (const n of t.graph.nodes) {
    const by = near.get(n.id);
    if (n.lead && by?.size === 1 && main.has([...by][0]!) && Number(shareBasisPoints(n.lead.equiv, t.seedAmount)) >= BESIDE_BP) drawn.add(n.id);
    if (DANGER.has(nodeStyleKey(n))) for (const id of routeToNode(t, n.id).nodes) drawn.add(id);
  }
  // A trace followed on from one of its points is drawn to its own largest end.
  const followed = new Map<number, MNode>();
  for (const n of t.graph.nodes) {
    const best = n.followed === undefined ? undefined : followed.get(n.followed);
    if (n.followed !== undefined && n.lead && (!best || n.lead.equiv > best.lead!.equiv)) followed.set(n.followed, n);
  }
  for (const n of followed.values()) for (const id of routeToNode(t, n.id).nodes) drawn.add(id);
  return drawn;
}

/** The chosen lead's share, where a group drawn beside its route holds more than it does; else null. */
export function smallerThanGroup(t: Trace, d: Display, lead: number | null): string | null {
  const l = lead === null ? undefined : t.leads[lead];
  if (!l || !d.mainOnly) return null;
  return [...d.groups.values()].some((g) => g.kind !== "chain" && g.equiv > l.equiv) ? formatShare(l.equiv, t.shareBase) : null;
}

/** An end told to be a service by its behaviour alone. */
const likelyService = (n: MNode): boolean => n.lead !== undefined && n.lead !== null && n.label.startsWith("Likely service");

/** What several ends drawn as one point are, in the words each of them has on its own. */
function stackName(members: readonly MNode[], key: NodeStyleKey, weak: WeakNames, likelyServices: number): string {
  const n = members.length;
  const first = members[0]!;
  if (first.entity && first.category !== "unknown_service") return `${n} × ${drawnName(shortLabel(first.entity), namedByWeak(weak, first))}`;
  if (key === "unidentified")
    return members.every(likelyService) ? `${n}${n < likelyServices ? ` of ${likelyServices}` : ""} likely services` : `${n} unidentified services`;
  if (key === "busy") {
    const paying = members.filter((m) => m.label.startsWith("Wallet that pays many people")).length;
    return paying === 0 ? `${n} busy wallets` : paying === n ? `${n} wallets that pay many people` : `${n} wallets, owner unknown`;
  }
  if (key === "unexplored") return `${n} not followed`;
  if (key === "at_rest") return `${n} with funds at rest`;
  return `${n}: ${NODE_STYLES[key].name.toLowerCase()}`;
}

/** "Show every route": no flow hidden, unless that is more than `EVERY_MOST` points even with like
 * ends grouped and runs collapsed: then the usual share, as the line above the graph says. */
export function everyRouteBp(t: Trace): number {
  return t.graph.nodes.length > EVERY_MOST && drawnAt(t, 0) > EVERY_MOST ? defaultMinShareBp(t) : 0;
}
const EVERY_MOST = 300;

/** Whether a trace opens on its main route alone: it is large, or drawn whole it would be more points
 * than a graph that is read whole (`readWhole`: `SMALL_GRAPH_NODES` in lib/graphFit.ts). */
export function opensOnMainRoute(view: AnyTrace, readWhole: number): boolean {
  const t = toTrace(view);
  const points = t.graph.nodes.length;
  return t.leads.length > 0 && (points > LARGE_GRAPH_NODES || (points > readWhole && drawnAt(t, defaultMinShareBp(t)) > readWhole));
}

/** How many points are drawn at a threshold before anything is chosen or opened. */
function drawnAt(t: Trace, minShareBp: number): number {
  if (t.graph.nodes.length <= LARGE_GRAPH_NODES) return t.graph.nodes.length;
  const d = buildDisplay(t, { minShareBp, simplify: true, expanded: new Set(), keep: new Set(), keepEdges: new Set() });
  return d.elements.filter((e) => e.group === "nodes").length;
}

/** The points of a trace's main routes (`mainPoints` in lib/bundles.ts), worked out once. */
const mainOf = new WeakMap<Trace, ReadonlySet<string>>();
function mainRoutes(t: Trace): ReadonlySet<string> {
  const known = mainOf.get(t);
  if (known) return known;
  const warned = t.leads.flatMap((_, i) => (DANGER.has(nodeStyleKey(nodeForLead(t, i) ?? NO_POINT)) ? [i] : []));
  const main = mainPoints(t, (i) => leadSpine(t, i).nodes, warned);
  mainOf.set(t, main);
  return main;
}

/** Report path → displayed ids. */
export function displayPath(d: Display, path: { nodes: Set<string>; edges: Set<string> }) {
  const nodes = new Set<string>();
  const edges = new Set<string>();
  path.nodes.forEach((id) => {
    const x = d.nodeOf.get(id);
    if (x) nodes.add(x);
  });
  path.edges.forEach((id) => {
    const x = d.edgeOf.get(id);
    if (x) edges.add(x);
  });
  return { nodes, edges };
}

/** Default display threshold for a trace: nothing hidden in small graphs; in large ones the
 * smallest step that keeps the simplified graph readable (the user can lower it). */
export function defaultMinShareBp(view: AnyTrace): number {
  const t = toTrace(view);
  if (t.graph.nodes.length <= LARGE_GRAPH_NODES) return 0;
  return DEFAULT_MIN_BP_STEPS.find((bp) => drawnAt(t, bp) <= READABLE_NODES) ?? DEFAULT_MIN_BP_STEPS.at(-1)!;
}

// ---- style ------------------------------------------------------------------------------

/** A main route longer than the canvas at a readable size is still shown whole, from its start to
 * its end, down to this zoom; its names are drawn over it at a readable size, as in a small graph
 * (ADR-0116). A longer one opens from its end. */
export const MIN_ROUTE_ZOOM = 0.15;
/** The smallest a point or line is on screen in a view too small for captions (ADR-0082): the
 * main routes stand out, everything else stays there and quiet. */
const OVERVIEW_PX = { seed: 24, main: 15, group: 13, quiet: 5, line: 2, quietLine: 1 } as const;
/** A point is never drawn up to more than this (graph units; with its border a little under the
 * least room between two rows), so that no two of them touch in a view of a very long route (`MIN_ROUTE_ZOOM`); a smaller view
 * is only an overview, and its points stay large enough to see. */
const OVERVIEW_MOST = { point: 74, group: 66, border: 6, groupBorder: 14 } as const;

/** Points and lines at a zoom (`OVERVIEW_PX`): their own size, or what the smallest one takes. */
function overview(zoom: number): StylesheetJsonBlock[] {
  const px = (n: number) => n / zoom;
  // (Drawn for a step of the zoom, up to a third of a halving under it: `overviewStep`.)
  const tiny = zoom < MIN_ROUTE_ZOOM / 1.27;
  const upTo = (n: number, most: number) => (tiny ? n : Math.min(n, most));
  const size = (e: NodeSingular) => {
    const least = e.hasClass("seed") ? OVERVIEW_PX.seed : e.hasClass("group") ? OVERVIEW_PX.group : e.hasClass("quiet") ? OVERVIEW_PX.quiet : OVERVIEW_PX.main;
    const most = e.hasClass("seed") ? Infinity : e.hasClass("group") ? OVERVIEW_MOST.group : OVERVIEW_MOST.point;
    return Math.max(Number(e.data("size") ?? 0), upTo(px(least), most));
  };
  // How much of the money a line carries stays its thickness: a main line grows with its share.
  const thick = (e: EdgeSingular) => {
    const w = Number(e.data("width") ?? 1);
    return Math.max(w, px(e.hasClass("quiet") ? OVERVIEW_PX.quietLine : OVERVIEW_PX.line + 0.55 * w));
  };
  // A head stays in proportion to the line it is on.
  const head = (e: EdgeSingular) => arrowScale(thick(e));
  return [
    { selector: "node", style: { width: size, height: size } as never },
    { selector: "node.lead, node.seed", style: { "border-width": Math.max(3, upTo(px(1.5), OVERVIEW_MOST.border)) } },
    { selector: "node.group", style: { "border-width": Math.max(6, upTo(px(3.5), OVERVIEW_MOST.groupBorder)) } },
    { selector: "node.chain", style: { width: Math.max(54, px(24)), height: Math.max(20, px(9)) } },
    { selector: "edge", style: { width: thick, "arrow-scale": head } as never },
    { selector: "edge.quiet", style: { "line-opacity": DIM_LINE_OPACITY } },
  ];
}

export function graphStyle(p: Palette, still = false, captions = true, zoom = 1): StylesheetJsonBlock[] {
  // `still`: the system asks for reduced motion, so nothing fades (ADR-0036 stage 6).
  // `captions`: false at a zoom that would draw them under `MIN_CAPTION_PX` (ADR-0089); they keep
  // their room (the views and the layout measure them), only they are not drawn.
  // `zoom`: that zoom, for the smallest points and lines a small view draws (`overview`).
  const fade = still ? 0 : 150;
  const nodeColor = (k: NodeStyleKey) => {
    // The kind's picture inside the point, in the paper's colour (display only, lib/glyphs.ts).
    const glyph = glyphUri(k, p.surface);
    return {
      selector: `node.${k}`,
      style: {
        "background-color": p.nodes[k],
        shape: NODE_SHAPES[k] as never,
        ...(glyph
          ? { "background-image": glyph, "background-width": "58%", "background-height": "58%", "background-fit": "none", "background-clip": "none" }
          : {}),
      } as never,
    };
  };
  return [
    {
      selector: "node",
      style: {
        width: "data(size)",
        height: "data(size)",
        label: "data(label)",
        "font-family": "Atkinson Hyperlegible Next, system-ui, sans-serif",
        "font-size": CAPTION_UNITS,
        color: p.ink,
        "text-wrap": "wrap",
        // Narrow labels: wide ones reach under neighbouring edges.
        "text-max-width": "120px",
        "text-valign": "bottom",
        "text-margin-y": 6,
        "text-background-color": p.surface,
        "text-background-opacity": 0.9,
        "text-background-padding": "2px",
        "text-background-shape": "roundrectangle",
        "border-width": 2,
        "border-color": p.surface,
        "transition-property": "opacity, border-color, border-width",
        "transition-duration": fade,
      },
    },
    ...(Object.keys(NODE_SHAPES) as NodeStyleKey[]).map(nodeColor),
    // Inferred identifications get a dashed outline; facts and labels a solid one.
    { selector: "node.lead", style: { "border-width": 3, "border-color": p.ink } },
    { selector: "node.inference", style: { "border-style": "dashed" } },
    // Named by a label: an outer ring, so a name on the graph is never read as
    // an on-chain fact (the details give the source).
    {
      selector: "node.attribution",
      style: {
        "outline-width": 2,
        "outline-style": "solid",
        "outline-color": p.ink,
        "outline-offset": 3,
        "outline-opacity": 0.7,
      } as never,
    },
    {
      selector: "node.at_rest",
      style: { "border-style": "double", "border-width": 5, "border-color": p.nodes.at_rest, "background-opacity": 0.35 },
    },
    // Outside the trace: drawn, never chosen (`payerElements`).
    { selector: ".payer", style: { events: "no" } },
    { selector: "node.unexplored", style: { "border-style": "dotted", "background-opacity": 0.35, "border-color": p.muted } },
    {
      // Its own colour, a name tag inside and a dotted ink outline: never told by colour alone.
      selector: "node.stop-labelled",
      style: {
        "background-color": p.labelled,
        "background-opacity": 1,
        "border-color": p.ink,
        "background-image": glyphSvg(LABELLED_GLYPH, p.surface),
        "background-width": "58%",
        "background-height": "58%",
        "background-fit": "none",
      } as never,
    },
    // What the label says it is, in place of its kind's picture.
    ...(Object.keys(SIGNS) as Sign[]).map((s) => ({
      selector: `node.sign-${s}`,
      style: { "background-image": glyphSvg(SIGNS[s], p.surface), "background-width": "62%", "background-height": "62%", "background-fit": "none", "background-clip": "none" } as never,
    })),
    { selector: "node.seed", style: { "border-width": 3, "border-color": p.ink } },
    // Who receives on another chain: its own shape; filled only where that chain shows the
    // funds delivered, hollow where the bridge's record is all there is.
    { selector: "node.remote", style: { "border-width": 2, "border-color": p.nodes.remote, "text-max-width": "170px" } },
    {
      selector: "node.cross-recorded, node.cross-not_delivered, node.cross-not_known",
      style: { "background-opacity": 0.2 },
    },
    { selector: "node.cross-not_known", style: { "border-style": "dotted" } },
    // Long names (chains, transactions) may use a wider label.
    { selector: "node.chain, node.transaction, node.group", style: { "text-max-width": "190px" } },
    // Groups look stacked (double outline); chains are pills. Both expand on click.
    { selector: "node.group", style: { "border-style": "double", "border-width": 6, "border-color": p.muted } },
    {
      selector: "node.chain",
      style: {
        shape: "round-rectangle",
        width: 54,
        height: 20,
        "background-color": p.surface,
        "border-width": 2,
        "border-style": "dashed",
        "border-color": p.trail,
      },
    },
    {
      selector: "edge",
      style: {
        width: "data(width)",
        "line-color": p.trail,
        // Arrows mid-edge: they never hide under a node's label or pile up where many
        // edges meet, and the flow direction (left to right) stays clear.
        // Slim open heads in ink, so the direction reads against the line's own colour.
        "target-arrow-shape": "none",
        "mid-target-arrow-shape": "vee",
        "mid-target-arrow-color": p.ink,
        "target-arrow-color": p.ink,
        "arrow-scale": "data(arrowScale)" as never,
        "curve-style": "bezier",
        "control-point-step-size": 36,
        opacity: 0.8,
        label: "data(label)",
        "font-family": "Atkinson Hyperlegible Mono, ui-monospace, monospace",
        "font-size": CAPTION_UNITS,
        color: p.ink,
        "text-wrap": "wrap",
        "text-rotation": "autorotate",
        "text-margin-y": "data(labelDy)" as never,
        "source-text-rotation": "autorotate",
        "source-text-offset": 84,
        "source-text-margin-y": "data(labelDy)" as never,
        "target-text-rotation": "autorotate",
        "target-text-offset": 84,
        "target-text-margin-y": "data(labelDy)" as never,
        "text-background-color": p.surface,
        "text-background-opacity": 0.92,
        "text-background-padding": "2px",
        "text-background-shape": "roundrectangle",
        "transition-property": "opacity, line-color, width",
        "transition-duration": fade,
      },
    },
    // Fans (3+ edges meeting at one node) are drawn as a comb: one trunk and a straight stub
    // per branch, so no line runs diagonally through the other branches' labels. The amount
    // sits on each branch's own stub (by each source of a fan-in, each target of a fan-out).
    {
      selector: "edge.fan-in, edge.fan-out",
      style: {
        "curve-style": "taxi",
        "taxi-direction": "horizontal",
        "taxi-turn-min-distance": 4,
        "target-arrow-shape": "vee",
        "mid-target-arrow-shape": "none",
      },
    },
    // A line with corners: on its middle the arrow would point down or up (lines.ts).
    { selector: "edge.turned", style: { "target-arrow-shape": "vee", "mid-target-arrow-shape": "none" } },
    { selector: "edge.fan-in, edge.fan-out", style: { "taxi-turn": "data(turn)" as never } },
    {
      selector: "edge.lbl-src",
      style: { label: "", "source-label": "data(label)", "source-text-offset": "data(stubOffset)" as never, "source-text-rotation": "none" },
    },
    {
      selector: "edge.lbl-tgt",
      style: { label: "", "target-label": "data(label)", "target-text-offset": "data(stubOffset)" as never, "target-text-rotation": "none" },
    },
    // A trace the person followed on from a point (ADR-0074): dotted, before the kinds below, so a
    // change, a swap or a bridge in it keeps its own pattern.
    { selector: "edge.followed", style: { "line-style": "dashed", "line-dash-pattern": [1, 5], "line-cap": "round" } },
    { selector: "edge.change", style: { "line-style": "dashed", "line-dash-pattern": [7, 4] } },
    // Value exchanged into another asset (into and out of a swap node): dotted.
    { selector: "edge.swap", style: { "line-style": "dashed", "line-dash-pattern": [2, 3] } },
    // A cross-chain link: dash-dot, with a marker for how far it is known (filled arrow:
    // arrived; hollow arrow: recorded only; bar: not delivered; hollow circle: not known) and
    // the same in words on the line.
    // Its markers keep their full shapes (filled or hollow), a little larger than the slim heads.
    { selector: "edge.bridge", style: { "line-style": "dashed", "line-dash-pattern": [12, 4, 2, 4], "mid-target-arrow-shape": "triangle" } },
    { selector: "edge.bridge.fan-in, edge.bridge.fan-out, edge.bridge.turned", style: { "mid-target-arrow-shape": "none", "target-arrow-shape": "triangle" } },
    {
      selector: "edge.cross-recorded, edge.cross-not_known, edge.cross-mixed",
      style: { "mid-target-arrow-fill": "hollow", "target-arrow-fill": "hollow" },
    },
    { selector: "edge.cross-not_delivered", style: { "mid-target-arrow-shape": "tee" } },
    { selector: "edge.cross-not_known", style: { "mid-target-arrow-shape": "circle" } },
    {
      selector: "edge.cross-not_delivered.fan-in, edge.cross-not_delivered.fan-out, edge.cross-not_delivered.turned",
      style: { "mid-target-arrow-shape": "none", "target-arrow-shape": "tee" },
    },
    {
      selector: "edge.cross-not_known.fan-in, edge.cross-not_known.fan-out, edge.cross-not_known.turned",
      style: { "mid-target-arrow-shape": "none", "target-arrow-shape": "circle" },
    },
    { selector: "edge.flat", style: { "text-rotation": "none" } },
    // Beside a straight main route: the amount over the level piece at one end of the line.
    { selector: "edge.at-src", style: { label: "", "source-label": "data(label)", "source-text-offset": "data(spotOffset)" as never, "source-text-rotation": "none" } },
    { selector: "edge.at-tgt", style: { label: "", "target-label": "data(label)", "target-text-offset": "data(spotOffset)" as never, "target-text-rotation": "none" } },
    // Self-transfers loop over the top: arrows arrive from the left, labels sit below.
    { selector: "edge.loop", style: { label: "", "loop-direction": "0deg", "loop-sweep": "-50deg", "text-margin-y": -14 } },
    { selector: "edge.loop.hover, edge.loop:selected", style: { label: "data(label)" } },
    { selector: "edge.minor", style: { label: "" } },
    // Amounts on the selected lead's route are always shown.
    { selector: "edge.minor.hover, edge.minor.path, edge.minor:selected", style: { label: "data(label)" } },
    {
      selector: "edge.minor.fan-in.hover, edge.minor.fan-in.path, edge.minor.fan-in:selected",
      style: { label: "", "source-label": "data(label)", "source-text-offset": "data(stubOffset)" as never, "source-text-rotation": "none" },
    },
    {
      selector: "edge.minor.fan-out.hover, edge.minor.fan-out.path, edge.minor.fan-out:selected",
      style: { label: "", "target-label": "data(label)", "target-text-offset": "data(stubOffset)" as never, "target-text-rotation": "none" },
    },
    // Pointed at or chosen, a line says all its words, whatever the room left it (`Lean`).
    { selector: "edge.hover, edge:selected", style: { label: "data(full)", "z-index": 20 } },
    { selector: "edge.fan-in.hover, edge.fan-in:selected, edge.at-src.hover, edge.at-src:selected", style: { label: "", "source-label": "data(full)" } },
    { selector: "edge.fan-out.hover, edge.fan-out:selected, edge.at-tgt.hover, edge.at-tgt:selected", style: { label: "", "target-label": "data(full)" } },
    ...(captions || zoom >= 1 ? [] : overview(zoom)),
    // Dimmed: shapes and lines fade, labels stay readable (at least 4.5:1 against the paper
    // in both themes, checked in graph.test.ts).
    // Half strength, not a quarter: a dimmed point still reads as there (ADR-0082).
    { selector: "node.dim", style: { "background-opacity": DIM_SHAPE_OPACITY, "border-color": p.muted, "border-opacity": DIM_LINE_OPACITY, "background-image-opacity": 0.6, "text-opacity": DIM_TEXT_OPACITY } },
    { selector: "edge.dim", style: { opacity: 1, "line-color": p.muted, "target-arrow-color": p.muted, "line-opacity": DIM_LINE_OPACITY, "text-opacity": DIM_TEXT_OPACITY } },
    {
      selector: "edge.path",
      style: {
        "line-color": p.route,
        // A band of its colour along it: the route is wider than any other line, not only another
        // colour.
        "underlay-color": p.route,
        "underlay-opacity": 0.2,
        "underlay-padding": captions ? 5 : 4 / zoom,
        opacity: 1,
        "z-index": 10,
      },
    },
    { selector: "node.path", style: { "border-color": p.route, "border-width": captions ? 4 : Math.max(4, 2 / zoom), opacity: 1, "z-index": 10 } },
    // The investigator's marks (ADR-0073): a ring of colour behind the point, never over its own
    // colours and borders (those say what the point is); its word is in the details and said aloud.
    ...MARK_COLOURS.map((c) => ({
      selector: `node.mark-${c}`,
      style: {
        "underlay-color": p.marks?.[c] ?? p.select,
        "underlay-opacity": 0.55,
        "underlay-padding": 9,
        "underlay-shape": "ellipse",
        opacity: 1,
      } as never,
    })),
    { selector: "edge.hover", style: { opacity: 1, "line-opacity": 1, "text-opacity": 1, "z-index": 20 } },
    {
      // One of several chosen together (ADR-0146): a broken ring, so it is not taken for the one chosen.
      selector: "node.several",
      style: {
        "outline-width": captions ? 3 : Math.max(3, 2.5 / zoom),
        "outline-style": "dashed",
        "outline-color": p.select,
        "outline-offset": 5,
        "outline-opacity": 1,
        opacity: 1,
      } as never,
    },
    {
      // Chosen: a heavy ring in the ink of the page clear of the point, and a pale wash. Its own
      // colours and border stay (they say what it is).
      selector: "node:selected",
      style: {
        "outline-width": captions ? 4 : Math.max(4, 2.5 / zoom),
        "outline-style": "solid",
        "outline-color": p.select,
        "outline-offset": 3,
        "outline-opacity": 1,
        "overlay-color": p.select,
        "overlay-opacity": 0.1,
        "overlay-padding": 6,
      } as never,
    },
    { selector: "edge:selected", style: { "overlay-color": p.select, "overlay-opacity": 0.22, "overlay-padding": 6 } },
    ...(captions ? [] : [{ selector: "node, edge", style: { "text-opacity": 0, "text-background-opacity": 0 } }]),
  ];
}

/**
 * The main route from the start to a report node (largest transfer at each step), as report
 * node and edge ids: what has to be drawn to show that node in context.
 */
export function routeToNode(view: AnyTrace, id: string): { nodes: Set<string>; edges: Set<string> } {
  const t = toTrace(view);
  const fwd = t.direction === "forward";
  const byId = new Map(t.graph.nodes.map((n) => [n.id, n]));
  const nodes = new Set([id]);
  const edges = new Set<string>();
  let cur = id;
  for (let i = 0; i < 500 && !byId.get(cur)?.seed; i++) {
    let best: MEdge | undefined;
    for (const e of t.graph.edges)
      if (e.source !== e.target && (fwd ? e.target : e.source) === cur && (!best || e.equiv > best.equiv)) best = e;
    if (!best) break;
    edges.add(best.id);
    const prev = fwd ? best.source : best.target;
    if (nodes.has(prev)) break;
    nodes.add(prev);
    cur = prev;
  }
  return { nodes, edges };
}

/** A search that reads as an amount ("16.9", "1,000.5", "0,25"): the amount in base units and how
 * many decimals were typed, or null. */
export function amountQuery(query: string, decimals: number): { units: bigint; typed: number } | null {
  const q = query.trim().replace(/\s/g, "");
  if (!/^[\d.,]+$/.test(q) || !/\d/.test(q)) return null;
  const units = parseUnits(q, decimals);
  if (units === null) return null;
  const thousands = /^[1-9]\d{0,2}(,\d{3})+(\.\d*)?$/.test(q);
  const point = q.includes(".") ? q.length - q.indexOf(".") - 1 : !thousands && q.includes(",") ? q.length - q.indexOf(",") - 1 : 0;
  return { units, typed: point };
}

/** Report nodes matching a search (address, transaction id, label or name, or an amount), best
 * match first. An amount matches a point that received or sent an amount of the traced asset
 * that begins with it ("16.9" finds 16.9 and 16.95, never 116.9); a match to the last digit first. */
export function findNodes(view: AnyTrace, query: string): MNode[] {
  const q = query.trim().toLowerCase();
  const t = toTrace(view);
  const amount = amountQuery(q, t.seedAsset.decimals);
  if (q.length < 4 && !amount) return [];
  const step = amount ? 10n ** BigInt(t.seedAsset.decimals - amount.typed) : 1n;
  const amountScore = (n: MNode) => {
    if (!amount) return 0;
    const sums = [n.equivIn, n.equivOut].filter((a) => a > 0n);
    if (sums.includes(amount.units)) return 2;
    return sums.some((a) => a - (a % step) === amount.units) ? 1 : 0;
  };
  const score = (n: MNode) => {
    const ids = [n.address, n.txid, n.cross?.recipient].filter(Boolean).map((s) => s!.toLowerCase());
    if (q.length >= 4) {
      if (ids.includes(q)) return 3;
      if (ids.some((s) => s.startsWith(q) || s.endsWith(q))) return 2;
      // Captions hold amounts: an amount is matched by its value, not as text in a caption.
      const named = !amount && (n.label.toLowerCase().includes(q) || (n.entity ?? "").toLowerCase().includes(q));
      if (ids.some((s) => s.includes(q)) || named) return 1;
    }
    return amountScore(n);
  };
  return t.graph.nodes
    .map((n) => ({ n, s: score(n) }))
    .filter((x) => x.s > 0)
    .sort((a, b) => b.s - a.s || desc(max(a.n.equivIn, a.n.equivOut), max(b.n.equivIn, b.n.equivOut)))
    .map((x) => x.n);
}
