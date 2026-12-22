// Lays out large trace graphs off the main thread, so the page stays responsive while dagre
// works (about 1–2 s for 1,500+ addresses): the same code and the same dagre as the layout of
// smaller graphs on the thread (layoutWork.ts, lib/graphFit.ts).

import { type LayoutRequest, layoutAnswer } from "./layoutWork";

self.onmessage = (e: MessageEvent<LayoutRequest>) => {
  (self as unknown as Worker).postMessage(layoutAnswer(e.data));
};
