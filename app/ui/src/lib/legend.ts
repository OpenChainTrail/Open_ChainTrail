// Which marks the legend explains: those of the graph as drawn, read from its points and lines, so
// that it never says a colour or a line that is not there.

import type { CrossStatus } from "./cross";
import { CROSS_ORDER } from "./cross";
import { type Display, NODE_SHAPES } from "./graph";
import type { NodeStyleKey } from "./meaning";
import { NODE_STYLES } from "./meaning";

export interface LegendMarks {
  /** Kinds of points, in the legend's order. */
  kinds: NodeStyleKey[];
  /** An end not followed, at an address a label names. */
  labelledStop: boolean;
  groups: boolean;
  runs: boolean;
  bundles: boolean;
  swap: boolean;
  change: boolean;
  cross: ReadonlySet<CrossStatus>;
  /** The numbers of the traces followed on. */
  followed: number[];
  inferred: boolean;
  labelled: boolean;
  /** An amount on a point that moves on through flows not drawn. */
  hidden: boolean;
}

export function legendMarks(d: Display): LegendMarks {
  const kinds = new Set<string>();
  const points = new Set<string>();
  const lines = new Set<string>();
  const followed = new Set<number>();
  let hidden = false;
  let inferred = false;
  for (const e of d.elements) {
    const classes = String(e.classes ?? "").split(" ");
    const seen = e.group === "nodes" ? points : lines;
    for (const c of classes) seen.add(c);
    if (e.group !== "nodes") continue;
    // A run is a pill and a bundle a stack, whatever kind of points they hold.
    if (!classes.some((c) => c === "stop-labelled" || c === "chain" || c === "bundle"))
      for (const c of classes) if (c in NODE_SHAPES) kinds.add(c);
    if (/ hidden( by you)?$/m.test(String(e.data.label))) hidden = true;
    // Not followed and at rest have outlines of their own, whatever they were named by.
    if (classes.includes("inference") && !classes.some((c) => c === "unexplored" || c === "at_rest")) inferred = true;
    const trace = /^t(\d+)~/.exec(String(e.data.id));
    if (trace) followed.add(Number(trace[1]));
  }
  const group = [...d.groups.values()].map((g) => g.kind);
  return {
    kinds: (Object.keys(NODE_STYLES) as NodeStyleKey[]).filter((k) => kinds.has(k)),
    labelledStop: points.has("stop-labelled"),
    groups: group.includes("group"),
    runs: group.includes("chain"),
    bundles: group.includes("bundle"),
    swap: lines.has("swap"),
    change: lines.has("change"),
    cross: new Set(CROSS_ORDER.filter((s) => lines.has(`cross-${s}`))),
    followed: [...followed].sort((a, b) => a - b),
    inferred,
    labelled: points.has("attribution"),
    hidden,
  };
}
