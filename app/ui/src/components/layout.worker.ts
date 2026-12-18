// Lays out large trace graphs off the main thread, so the page stays responsive while dagre
// works (about 1–2 s for 1,500+ addresses). Same options as the on-thread layout.

import { type LayoutRequest, layoutAnswer } from "./layoutWork";

self.onmessage = (e: MessageEvent<LayoutRequest>) => {
  (self as unknown as Worker).postMessage(layoutAnswer(e.data));
};
