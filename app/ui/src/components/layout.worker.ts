// Lays out large trace graphs off the main thread, so the page stays responsive while dagre
// works (about 1–2 s for 1,500+ addresses). Same options as the on-thread layout, but not the
// same engine: this worker runs the installed @dagrejs/dagre (3.1.3, graphlib 4.0.6), while the
// on-thread layout in GraphCanvas.tsx runs the copy of dagre that cytoscape-dagre 4.1.0 bundles
// (dagre 3.0.0, graphlib 4.0.1), which npm audit and Dependabot do not see. So a graph just above
// BIG_GRAPH may be placed a little differently from one just below it (display only). One engine
// for both is a ROADMAP item, after a visual check of the graphs.

import { type LayoutRequest, layoutAnswer } from "./layoutWork";

self.onmessage = (e: MessageEvent<LayoutRequest>) => {
  (self as unknown as Worker).postMessage(layoutAnswer(e.data));
};
