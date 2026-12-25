// The layout worker's work, apart from the worker (so it can be tested), and the numbering
// that tells a worker's answer from one made for an older graph.

// Held at 3.1.3: 3.1.5 stands two side routes of the demo's USDT trace the other way up, which prints 13 amounts at 1280 px, not the 14 e2e/drawn.e2e.mjs asks for.
import { Graph, layout } from "@dagrejs/dagre";

export interface LayoutRequest {
  id: number;
  options: { rankDir: string; nodeSep: number; rankSep: number; edgeSep: number };
  nodes: { id: string; w: number; h: number }[];
  edges: { id: string; source: string; target: string; weight: number }[];
}

export type LayoutResult = { id: number; positions: [string, number, number][] } | { id: number; error: string };

/** Lays out one request; a failure is an answer too, so the page never waits for nothing. */
export function layoutAnswer(req: LayoutRequest, run: (g: Graph) => void = layout): LayoutResult {
  const { id, options, nodes, edges } = req;
  try {
    const g = new Graph({ multigraph: true });
    g.setGraph({
      rankdir: options.rankDir,
      nodesep: options.nodeSep,
      ranksep: options.rankSep,
      edgesep: options.edgeSep,
    });
    g.setDefaultEdgeLabel(() => ({}));
    for (const n of nodes) g.setNode(n.id, { width: n.w, height: n.h });
    for (const x of edges) {
      if (x.source === x.target) continue;
      g.setEdge(x.source, x.target, { weight: x.weight, minlen: 1 }, x.id);
    }
    run(g);
    const positions: [string, number, number][] = nodes.map((n) => {
      const v = g.node(n.id) as { x: number; y: number };
      return [n.id, v.x, v.y];
    });
    return { id, positions };
  } catch (e) {
    return { id, error: e instanceof Error ? e.message : String(e) };
  }
}

let layoutSeq = 0;

/** A layout is asked for: its number. */
export function nextLayout(): number {
  return ++layoutSeq;
}

/** The graph was drawn another way meanwhile: answers asked for before are out of date. */
export function supersedeLayouts(): void {
  layoutSeq++;
}

export function isLatestLayout(id: number): boolean {
  return id === layoutSeq;
}
